const people = [{name: 'Ann', age: 31, tags: ['a', 'b']}, {name: 'Bob', age: 25, tags: []}];
const byAge = [...people].sort((x, y) => x.age - y.age || x.name.localeCompare(y.name));
const total = people.reduce((sum, {age}) => sum + age, 0);
const seen = new Map(), unique = new Set();
for (const [i, p] of people.entries()) { seen.set(p.name, i); p.tags.forEach(t => unique.add(t)); }
class Counter { constructor() { this.n = 0; } inc(by = 1) { this.n += by; return this; } get value() { return this.n; } }
function* odds(limit) { for (let i = 1; i < limit; i += 2) yield i; }
const text = 'The quick brown fox, 42 cats';
let caught = null;
try { null.x; } catch (e) { caught = e instanceof TypeError; } finally { caught = caught && true; }
const pending = [];
Promise.resolve(1).then(v => pending.push(v + 1));
console.log(`${byAge[0].name}:${total}`, [...odds(8)].join('|'), text.replace(/\d+/g, m => m * 2));
[byAge.map(p => p.name.toUpperCase()), Object.fromEntries(seen), [...unique], new Counter().inc().inc(4).value,
 text.split(/[ ,]+/).filter(w => w.length > 3).slice(-2), text.match(/(\w+) (\w+)/).slice(1), caught,
 JSON.parse(JSON.stringify({a: [1.5, null, 'x'], b: {c: true}})), Object.keys({x: 1, y: 2}).length,
 Math.max(...[3, 9, 2]), (7.256).toFixed(2), parseInt('2a', 16), Number('3.5') % 2, 2 ** 10, 7 / 2 | 0,
 'abc'.padStart(5, '*').at(-1), typeof undefined, [1, [2, [3]]].flat(Infinity).includes(3), [3, 1, 2].indexOf(1),
 Array.from({length: 3}, (_, i) => i * i), 'a-b'.split('-').reverse().join('+'), [1, 2, 3].some(n => n > 2),
 [1, 2, 3].every(Number.isInteger), Object.entries({k: 'v'})[0], structuredCloneless(people[0]).tags.length];
function structuredCloneless(value) { return {...value, tags: [...value.tags, 'c']}; }
