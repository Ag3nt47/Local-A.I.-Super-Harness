"""Stand between SwitchBlade and a local model server and keep what passes, as JSON lines.

    python3 -B evals/assist/relay_log.py --to http://127.0.0.1:8080 --port 18080 --output passed.jsonl
    lash serve --base http://127.0.0.1:18080/v1 ...

Each line holds one request and its reply as the text that was sent, so that a later reading of
the replies can be scored without a model. The file holds questions and answers: use it for
benchmark questions only. Keys in headers are passed on and never written down.
"""
import argparse
from http.client import HTTPException
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import sys
import threading
import time
from urllib.error import HTTPError
from urllib.parse import urlsplit
from urllib.request import Request

sys.path.append(str(Path(__file__).resolve().parents[1]))
import compare  # noqa: E402

LOCAL = {"localhost", "127.0.0.1", "::1"}
PASSED_ON = ("Content-Type", "Accept", "Authorization")
MOST_BYTES = 16 << 20


def local(address):
    """Whether an address with an optional port names this machine."""
    try:
        url = urlsplit(address if "//" in address else "//" + address)
        return url.hostname in LOCAL and not url.username
    except ValueError:
        return False


class Handler(BaseHTTPRequestHandler):
    wbufsize = -1  # headers travel with the first part of the reply, so the relay adds no wait

    def log_message(self, *args):
        pass

    def refuse(self, status, why):
        body = json.dumps(dict(error=dict(message=why))).encode()
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def pass_on(self):
        # A web page can reach a loopback port under a name of its own.
        if not local(self.headers.get("Host", "")):
            return self.refuse(403, "This relay serves this machine only.")
        if not self.path.startswith("/") or self.path.startswith("//"):
            return self.refuse(400, "Send a path, not an address.")
        length = self.headers.get("Content-Length", "0")
        if "Transfer-Encoding" in self.headers or not length.isdigit() or int(length) > MOST_BYTES:
            return self.refuse(411, "Send the length of the body, at most 16 MB.")
        body = self.rfile.read(int(length))
        headers = {name: self.headers[name] for name in PASSED_ON if name in self.headers}
        request = Request(self.server.to + self.path, body if self.command == "POST" else None, headers,
                          method=self.command)
        row = dict(method=self.command, path=self.path, request=body.decode("utf-8", "replace"))
        start = time.perf_counter()
        try:
            response = compare.HTTP.open(request, timeout=self.server.wait)
        except HTTPError as error:
            response = error
        except (OSError, HTTPException):
            self.server.keep(dict(row, status=None, reply="", whole=False, seconds=round(time.perf_counter() - start, 6)))
            return self.refuse(502, "The model server did not answer.")
        with response:
            parts, whole = [], True
            try:
                self.send_response(response.status)
                for name in ("Content-Type", "Content-Length"):
                    if name in response.headers:
                        self.send_header(name, response.headers[name])
                self.end_headers()
                while part := response.read1(65536):
                    parts.append(part)
                    self.wfile.write(part)
                    self.wfile.flush()
            except (OSError, HTTPException):
                whole = False
            expected = response.headers.get("Content-Length")
            if expected and int(expected) != sum(map(len, parts)):
                whole = False
        self.server.keep(dict(row, status=response.status, reply=b"".join(parts).decode("utf-8", "replace"),
                              whole=whole, seconds=round(time.perf_counter() - start, 6)))

    do_GET = do_POST = pass_on


class Relay(ThreadingHTTPServer):
    daemon_threads = True

    def __init__(self, to, port, output, wait=600):
        url = urlsplit(to)
        if url.scheme != "http" or not local(to) or url.path.strip("/") or url.query:
            raise ValueError("Expected the address of a model server on this machine, such as http://127.0.0.1:8080")
        self.to, self.wait = to.rstrip("/"), wait
        self.lock, self.count = threading.Lock(), 0
        # Only the person who runs the measurement may read the replies.
        self.output = os.fdopen(os.open(output, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600), "w", encoding="utf-8")
        try:
            super().__init__(("127.0.0.1", port), Handler)
        except OSError:
            self.output.close()
            Path(output).unlink()
            raise

    def keep(self, row):
        with self.lock:
            self.count += 1
            self.output.write(json.dumps(dict(n=self.count, **row), ensure_ascii=False) + "\n")
            self.output.flush()

    def server_close(self):
        super().server_close()
        self.output.close()


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--to", required=True, help="Address of the model server, without /v1")
    parser.add_argument("--port", type=int, default=18080)
    parser.add_argument("--output", type=Path, required=True, help="A new JSON lines file")
    args = parser.parse_args()
    with Relay(args.to, args.port, args.output) as relay:
        print(f"http://127.0.0.1:{relay.server_port} passes on to {relay.to}", flush=True)
        try:
            relay.serve_forever()
        except KeyboardInterrupt:
            pass


if __name__ == "__main__":
    main()
