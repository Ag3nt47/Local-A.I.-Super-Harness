#!/usr/bin/env bash
# Install SwitchBlade for the current user. See INSTALL.md for source and scheduler options.
set -euo pipefail
umask 077
releases=https://github.com/Ag3nt47/Local-A.I.-Super-Harness/releases
bin="$HOME/.local/bin"
target="$bin/lash"
updater="$HOME/.local/share/lash/update.sh"
units="$HOME/.config/systemd/user"
label=io.github.ag3nt47.lash-update
plist="$HOME/Library/LaunchAgents/$label.plist"
os=$(uname -s)
source_build=0
schedule=0
check=0

die() { printf 'lash: %s\n' "$*" >&2; exit 1; }

disable() {
  case "$os" in
    Darwin)
      if launchctl print "gui/$UID/$label" >/dev/null 2>&1; then
        launchctl bootout "gui/$UID/$label"
      fi
      rm -f "$plist"
      ;;
    Linux)
      if [[ -e "$units/lash-update.timer" ]]; then
        systemctl --user disable --now lash-update.timer
        rm -f "$units/lash-update.timer" "$units/lash-update.service"
        systemctl --user daemon-reload
      fi
      ;;
  esac
  rm -f "$updater"
  echo "Automatic updates disabled. The installed executable was left in place."
}

enable() {
  mkdir -p "$(dirname "$updater")"
  cp "$0" "$updater.new.$$"
  mv -f "$updater.new.$$" "$updater"
  case "$os" in
    Linux)
      mkdir -p "$units"
      cat > "$units/lash-update.service" <<'UNIT'
[Unit]
Description=Check SwitchBlade for a new release
[Service]
Type=oneshot
ExecStart=/bin/bash %h/.local/share/lash/update.sh
UNIT
      cat > "$units/lash-update.timer" <<'UNIT'
[Unit]
Description=Check SwitchBlade daily
[Timer]
OnCalendar=daily
Persistent=true
RandomizedDelaySec=30m
[Install]
WantedBy=timers.target
UNIT
      systemctl --user daemon-reload
      systemctl --user enable --now lash-update.timer
      ;;
    Darwin)
      mkdir -p "$(dirname "$plist")"
      escaped=$(printf '%s' "$updater" | sed 's/\&/\&amp;/g;s/</\&lt;/g;s/>/\&gt;/g')
      cat > "$plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
  <key>Label</key><string>$label</string>
  <key>ProgramArguments</key><array><string>/bin/bash</string><string>$escaped</string></array>
  <key>StartCalendarInterval</key>
  <dict><key>Hour</key><integer>12</integer><key>Minute</key><integer>0</integer></dict>
</dict></plist>
PLIST
      plutil -lint "$plist"
      if launchctl print "gui/$UID/$label" >/dev/null 2>&1; then
        launchctl bootout "gui/$UID/$label"
      fi
      launchctl bootstrap "gui/$UID" "$plist"
      ;;
  esac
  echo "Daily automatic updates enabled."
}

download() {
  curl -fsSL --proto '=https' --proto-redir '=https' --connect-timeout 10 \
    --max-time 180 --max-filesize 134217728 -o "$2" "$releases/$1"
}

install_release() {
  case "$os" in Linux) platform=linux ;; Darwin) platform=macos ;; esac
  case "$(uname -m)" in
    x86_64|amd64) arch=x86_64 ;;
    arm64|aarch64) arch=arm64 ;;
    *) die "No binary for this CPU. Try --source." ;;
  esac
  download latest/download/SHA256SUMS "$tmp/checksums" ||
    die "No accessible release. Use --source from a checkout to build locally."
  entry=$(awk -v suffix="-$platform-$arch" '$2 ~ suffix "$" {print $1, $2}' "$tmp/checksums")
  [[ "$entry" =~ ^([0-9a-f]{64})\ lash-([0-9]+\.[0-9]+\.[0-9]+)-$platform-$arch$ ]] ||
    die "Missing or invalid release checksum."
  expected=${BASH_REMATCH[1]}
  version=${BASH_REMATCH[2]}
  file="lash-$version-$platform-$arch"
  if [[ -x "$target" ]]; then
    current=$("$target" --version)
    [[ "$current" =~ ^lash\ [0-9]+\.[0-9]+\.[0-9]+$ ]] || die "Unexpected executable at $target."
    if ! awk -v a="$version" -v b="${current#lash }" 'BEGIN {
      split(a, x, /[.]/); split(b, y, /[.]/)
      for (i=1; i<=3; i++) if (x[i]+0 != y[i]+0) exit !(x[i]+0 > y[i]+0)
      exit 1
    }'; then
      echo "$current is current or newer."
      return
    fi
  fi
  if ((check)); then
    echo "lash $version is available. Install it with: lash update"
    return
  fi
  download "download/v$version/$file" "$tmp/lash"
  if command -v sha256sum >/dev/null; then
    actual=$(sha256sum < "$tmp/lash")
  else
    actual=$(shasum -a 256 < "$tmp/lash")
  fi
  [[ "${actual%% *}" == "$expected" ]] || die "Release checksum mismatch. Nothing installed."
  chmod 755 "$tmp/lash"
  [[ $("$tmp/lash" --version) == "lash $version" ]] || die "Unexpected executable version."
}

case "$os" in Darwin|Linux) ;; *) die "Use install.ps1 on Windows." ;; esac
for arg in "$@"; do
  case "$arg" in
    --source) source_build=1 ;;
    --auto-update) schedule=1 ;;
    --check) check=1 ;;
    --disable-auto-update) disable; exit ;;
    *) die "Usage: bash install.sh [--source] [--auto-update] | --check | --disable-auto-update" ;;
  esac
done

mkdir -p "$bin"
tmp=$(mktemp -d "$bin/.lash.XXXXXXXX")
trap 'rm -rf "$tmp"' EXIT
if ((source_build)); then
  checkout=$(dirname "$0")
  (cd "$checkout" && cargo build --release --locked --target-dir target)
  cp "$checkout/target/release/lash" "$tmp/lash"
  chmod 755 "$tmp/lash"
  [[ $("$tmp/lash" --version) =~ ^lash\ [0-9]+\.[0-9]+\.[0-9]+$ ]] || die "Bad source build."
else
  install_release
fi
if [[ -f "$tmp/lash" ]]; then
  [[ ! -d "$target" ]] || die "$target is a directory."
  mv -f "$tmp/lash" "$target"
  echo "Installed $("$target" --version) at $target"
fi
if ((schedule)); then enable; fi
