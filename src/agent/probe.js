'use strict';
// Run one failing test of a CommonJS project and print what the project's
// functions got and gave back, as probe.py does for Python. Wrapped are the
// functions that a module exports and the methods of exported classes. What a
// module calls inside of itself goes past the wrapping and is not seen.
const Module = require('module');
const path = require('path');
const util = require('util');
const { writeSync } = require('fs');

const ROOT = process.cwd() + path.sep;
const ROWS = 14, WIDE = 110, KEEP = 3000;
const FILE = path.resolve(process.argv[1]);
const { then } = Promise.prototype;
let calls = [];
let depth = 0, ended = 0;
let spot = ''; // The line of the test that called last.

const inside = (file) => file.slice(ROOT.length).split(path.sep).join('/');
const isTest = (file) => {
  const parts = inside(file).toLowerCase().split('/');
  const name = parts.pop();
  return parts.some((p) => /^(tests?|__tests__|specs?|testdata|fixtures)$/.test(p))
    || /^test_|^tests\.|^[^.]*_(test|spec)(\.|$)|\.(test|spec)\./.test(name);
};
const kind = (file) => {
  if (!file.startsWith(ROOT) || inside(file).split('/').includes('node_modules')) return null;
  return isTest(file) || file === FILE ? 'test' : 'own';
};

const flat = (text) => {
  text = String(text).replace(/\s+/g, ' ').trim();
  return text.length > WIDE ? text.slice(0, WIDE - 2).replace(/[\ud800-\udbff]$/, '') + ' …' : text;
};
const show = (value) => {
  try {
    // The project's own way to print a value would be one more call.
    return flat(util.inspect(value, {
      depth: 3, breakLength: Infinity, maxArrayLength: 12, maxStringLength: 200, customInspect: false,
    }));
  } catch {
    return '<' + typeof value + '>';
  }
};
const raised = (error) => {
  try {
    if (error instanceof Error) return flat(`raised ${error.name}: ${error.message}`);
  } catch { /* An error may refuse to tell. */ }
  return 'raised ' + show(error);
};

// The nearest line of a test on the stack, or the last one where there is none.
function caller() {
  const most = Error.stackTraceLimit;
  Error.stackTraceLimit = 60;
  const stack = String(new Error().stack);
  Error.stackTraceLimit = most;
  for (const line of stack.split('\n')) {
    const at = line.indexOf(ROOT);
    const found = at >= 0 && line.slice(at).match(/^(.+?):(\d+):\d+\)?$/);
    if (found && kind(found[1]) === 'test') return found[1] + ':' + found[2];
  }
  return spot;
}

// Drop calls of the older half. The outermost ones stay, since they hold the
// rest, and so does the last call of each function.
function cut() {
  const old = calls.slice(0, KEEP / 2);
  const keep = new Set([...old.filter((c) => !c.depth).slice(-KEEP / 4), ...latest(calls)]);
  let top = null;
  for (const call of old) {
    if (!call.depth) top = call;
    if (!keep.has(call) && top) top.cut = Math.min(top.cut, call.depth);
  }
  calls = old.filter((c) => keep.has(c)).concat(calls.slice(KEEP / 2));
}

function run(name, place, args, go) {
  if (!depth) spot = caller();
  const row = { depth, name, given: flat(args.map(show).join(', ')), out: 'did not return', spot, place, raised: false, ended: null, cut: KEEP };
  if (calls.length >= KEEP) cut();
  calls.push(row);
  const end = (out, failed) => { row.out = out; row.raised = failed; row.ended = ended++; };
  depth++;
  try {
    const result = go();
    if (util.types.isPromise(result)) {
      // It ends when the promise does.
      row.out = '-> Promise { <pending> }';
      then.call(result, (v) => end(`-> Promise { ${show(v)} }`, false), (e) => end(raised(e), true));
    } else {
      end('-> ' + show(result), false);
    }
    return result;
  } catch (error) {
    end(raised(error), true);
    throw error;
  } finally {
    depth--;
  }
}

const texts = new Map(); // The project's modules, as they were compiled.
// The file that a function is written in, or nothing for one of Node or of a
// package, which a module may hand on. A bound function shows no text.
function home(f, file) {
  const text = Function.prototype.toString.call(f);
  if (/^bound /.test(f.name) && text.includes('[native code]')) return file;
  if (texts.get(file).includes(text)) return file;
  for (const [other, all] of texts) if (all.includes(text)) return other;
  return null;
}

const seen = new WeakMap(); // From a function to what stands for it.
const watch = (f, name, place, self = (me) => me) => new Proxy(f, {
  apply: (target, me, args) => run(name, place, args, () => Reflect.apply(target, self(me), args)),
});

function methods(owner, file, type, self) {
  for (const key of Object.getOwnPropertyNames(owner)) {
    const now = Object.getOwnPropertyDescriptor(owner, key);
    if (key === 'constructor' || key === 'prototype' || !now.configurable) continue;
    for (const way of ['value', 'get']) {
      if (typeof now[way] !== 'function' || seen.has(now[way]) || !home(now[way], file)) continue;
      now[way] = watch(now[way], `${type}.${key}`, [file, `${type}.${key}`], self);
      seen.set(now[way], now[way]);
    }
    Object.defineProperty(owner, key, now);
  }
}

function wrap(f, file, key) {
  if (typeof f !== 'function') return f;
  if (seen.has(f)) return seen.get(f);
  file = home(f, file);
  if (!file) return f;
  const name = String(f.name || key).replace(/^bound /, '');
  const type = /^class\b/.test(Function.prototype.toString.call(f));
  const out = new Proxy(f, {
    apply: (target, me, args) => run(key, [file, name], args, () => Reflect.apply(target, me, args)),
    construct: (target, args, by) => run('new ' + name, [file, type ? name + '.constructor' : name], args,
      () => Reflect.construct(target, args, by === out ? target : by)),
  });
  seen.set(f, out);
  seen.set(out, out);
  if (f.prototype) methods(f.prototype, file, name);
  // A static method reaches private fields through the class alone.
  methods(f, file, name, (me) => (me === out ? f : me));
  return out;
}

const compile = Module.prototype._compile;
Module.prototype._compile = function (text, file, ...rest) {
  if (kind(file) === 'own') texts.set(inside(file), text);
  const result = compile.call(this, text, file, ...rest);
  if (kind(file) !== 'own') return result;
  const out = this.exports;
  if (typeof out === 'function') {
    this.exports = wrap(out, inside(file), out.name || path.basename(file, path.extname(file)));
  } else if (out && typeof out === 'object') {
    for (const key of Object.keys(out)) {
      const now = Object.getOwnPropertyDescriptor(out, key);
      if (now.writable) out[key] = wrap(now.value, inside(file), key);
    }
  }
  return result;
};

// The last call of each function, by its end. What never ended would have
// ended after the rest, the innermost first.
function latest(rows) {
  const done = rows.filter((c) => c.ended !== null).sort((a, b) => a.ended - b.ended);
  const last = new Map();
  for (const row of done.concat(rows.filter((c) => c.ended === null).reverse())) {
    const key = row.place.join('\n');
    last.delete(key);
    last.set(key, row);
  }
  return [...last.values()];
}

function functions(rows) {
  return latest(rows).map((row, at) => (
    { path: row.place[0], name: row.place[1], ended: at, raised: row.raised }));
}

process.on('exit', () => {
  if (!calls.length) return;
  const { spot: end } = calls[calls.length - 1];
  const whole = calls.filter((c) => c.spot === end);
  let last = whole;
  // One line in a loop calls again and again. Its last pass tells enough.
  const starts = last.map((c, i) => (c.depth ? -1 : i)).filter((i) => i >= 0);
  const names = new Set(starts.map((i) => last[i].name));
  if (starts.length > 4 && names.size < starts.length) last = last.slice(starts[starts.length - names.size]);
  const most = last.reduce((a, c) => Math.max(a, c.depth), 0);
  const top = last.reduce((a, c) => Math.min(a, c.depth), most);
  // A level that calls were cut from would look whole.
  let deep = Math.max(top, last.reduce((a, c) => Math.min(a, c.cut - 1), most));
  while (deep > top && last.filter((c) => c.depth <= deep).length > ROWS) deep--;
  last = last.filter((c) => c.depth <= deep);
  // What led there, for things that keep a state: the calls before, unnested.
  const file = (at) => at.slice(0, at.lastIndexOf(':'));
  const room = ROWS - last.length;
  const before = room <= 0 ? [] : calls.slice(0, calls.indexOf(last[0]))
    .filter((c) => !c.depth && file(c.spot) === file(end)).slice(-room);
  const rows = before.concat(last).slice(-ROWS);
  const facts = JSON.stringify({ rows: rows.length, ran: functions([...new Set(before.concat(whole))]) });
  const text = rows.map((c) => '  '.repeat(c.depth) + `${c.name}(${c.given}) ${c.out}`);
  writeSync(2, ['', 'PROBE', facts, ...text, ''].join('\n'));
});

// A script on the command line has names that a file has not.
for (const name of [...Module.builtinModules, 'require', 'module', 'exports', '__filename', '__dirname']) {
  if (!['console', 'crypto', 'process'].includes(name)) delete globalThis[name];
}
process.argv = [process.argv[0], FILE];
process.execArgv = [];
Module._load(FILE, null, true);
