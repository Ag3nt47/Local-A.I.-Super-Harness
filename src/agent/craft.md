Each card: a title, then the words that call for it, then how it is done and
where it goes wrong. A word with ! is enough alone. Otherwise two must appear.

## Overlapping ranges
when: interval! intervals! overlap! overlapping! ranges merge touch booking calendar slot
Sort by start. Keep the last range of the result. If the next one starts at or before its end, set the end to max(both ends), else append it. Decide first whether ranges that only touch count as overlapping, and whether the end belongs to the range. Two ranges overlap when a.start < b.end and b.start < a.end.

## Order by dependencies
when: topological! topo! dependency! dependencies! prerequisite! toposort! depends order cycle circular build graph
Count the open needs of each node. Start with those that have none, in a fixed order (sorted, or a heap for "smallest first"). Take one, append it, lower the count of what depends on it, and add it when the count reaches 0. If the result is shorter than the node list, the rest holds a cycle. Name nodes that are only mentioned as a need as well.

## Find a cycle and report it
when: cycle! circular! loop path report dependency
Walk depth first with three states: new, on the current path, finished. Meeting a node that is on the path closes a cycle: it is path[path.index(node):] + [node]. A plain visited set is not enough, because two ways to one node are no cycle.

## Shortest path
when: shortest! dijkstra! route! cheapest! path distance hops cost graph network
Same cost per step: breadth first with a queue. Costs that differ: a heap of (cost, node), skip a node that is popped with more than its best cost. Keep a came-from map and walk it backwards for the path. Return the agreed value for "unreachable", and cost 0 for start == goal.

## Tokenizer
when: tokenize! tokenizer! lexer! tokens! scan characters parse
Walk with an index i. Skip blanks. Read a whole number, name or string in an inner loop, and move i past it. Try two-character operators before one-character ones. Raise with the position for anything unknown, and for a string that never ends. End with an end token, so that the parser need not check the length.

## Expression parser with precedence
when: precedence! expression! evaluate! parser! operator parentheses calculator grammar unary
One function per level: expression handles + and -, term handles * and /, factor handles unary minus, numbers, names and parentheses. Each level loops while its operator is next: left = (op, left, right). That makes operators of one level group to the left. A power operator groups to the right: call the same level again for its right side. After parsing, anything left over is an error.

## Evaluate a syntax tree
when: interpreter! environment! closure! scope! ast! variables assign call eval
Write one function eval(node, env) that branches on the node kind. A scope holds its own names and a parent. Reading looks through the parents, defining writes to the innermost one, assigning writes where the name already lives. A function value keeps the scope it was made in, and each call gets a new scope whose parent is that one. Leave loops and functions through an exception or a marker value.

## Least recently used cache
when: lru! evict! eviction! cache! capacity recent least ttl
Keep the entries in order of use (OrderedDict, or Map in JavaScript). A read that hits moves the entry to the end. A write of a known key also moves it and must not evict. After adding a new key, drop the first entry while there are too many. With a time to live, drop expired entries before you count and treat them as a miss.

## Remember results
when: memoize! memo! recursion! recursive! fibonacci exponential slow repeated
Store results under the full set of arguments, with values that can be keys (tuples, not lists). Look for `key in memo`, not `if memo.get(key)`, because 0, None and "" are results too. Never use a mutable default argument as the store unless it should be shared by all calls.

## Dynamic programming
when: knapsack! subsequence! partition! edit-distance! minimum maximum ways coins weight budget best
Say in one sentence what best[i] means, for example "best value with the first i items". Fill in the empty case first. For each item, take the better of using it and leaving it out. In a single row, go down from the capacity to use an item once, and up to use it many times. To list the choice, keep what was chosen for each cell and walk back.

## Binary search
when: bisect! binary-search! sorted search insertion boundary lower upper
Search for the first index where the condition holds: lo = 0, hi = len. While lo < hi: mid = (lo + hi) // 2; if it holds at mid then hi = mid, else lo = mid + 1. lo is the answer, and len means "nowhere". bisect_left finds the first place not smaller, bisect_right the first place larger.

## Money and rounding
when: money! cents! tax! invoice! rounding! currency! discount! round price total percent amount decimal
Count in whole cents or in Decimal, never add floats. Round once, at the point the rules name (per line or on the total), and say which way halves go: round() in Python goes to the even neighbor, so use Decimal.quantize with ROUND_HALF_UP for the common rule. When a sum is split, give what is left over to the first parts, one cent each, so that the parts add up. Keep the order of discount and tax that the rules give.

## Split fields with quotes
when: csv! quoted! quotes! delimiter! escape separator field comma split
split() cannot do this. Walk the characters with a flag for "inside quotes". Inside, a doubled quote stands for one quote and a single one ends the field. Outside, the separator ends a field. Keep empty fields, also the last one. When writing, quote a field that holds the separator, a quote or a line break, and double the quotes in it.

## Dates and durations
when: duration! timezone! leap! calendar! minutes hours days seconds date month week elapsed
Convert to one small unit first (seconds, minutes, days), compute, then format with divmod. A month has no fixed length: add months by year and month number, then lower the day to the last day of that month. Say whether the last day counts. For times past midnight, take the result modulo one day and carry the days.

## State machine
when: state! states! transition! workflow! status! machine event invalid allowed
Write the allowed moves as a table: {state: {event: next_state}}. One function looks the event up, raises the agreed error if it is missing, and only then changes the state. Do checks before changes, so that a refused move leaves everything as it was. Record history after the move.

## Undo and redo
when: undo! redo! history! revert command
Keep two stacks. Doing something pushes how to reverse it on undo and clears redo. Undo pops from undo, applies it and pushes to redo. Redo does the opposite. Store copies or reversible commands, not references to objects that change later. Nothing to undo is a plain no-op or the agreed error.

## Versions and snapshots
when: snapshot! version! versions! rollback! commit! branch! restore checkpoint history diff
Copy what can change before you store it, and again before you hand it out. Never edit a stored version. Version numbers go up and are not used again. A diff has three parts: added keys, removed keys, and keys in both whose values differ. A merge compares both sides with their common ancestor: a side that did not change gives way, and two different changes are a conflict.

## Transactions
when: transaction! commit! rollback! atomic! savepoint nested transfer
Write to a separate layer and read through it to the layers below. Commit folds the top layer into the one below, rollback drops it. Mark deletions with a special value, so that a read does not fall through to an older layer. Check every condition before the first change, or put the old values back if a later part fails.

## Double entry and balances
when: ledger! balance! debit! credit! account! transfer entries posting
Every booking has parts that add up to zero. Refuse it before storing anything if they do not. Derive balances from the entries, do not keep a second copy that can drift. A reversal is a new entry with opposite signs, not a deletion.

## Stock and reservations
when: inventory! stock! reserve! reservation! warehouse! fifo! quantity batch lot ship
Available is what is there minus what is reserved. A reservation lowers what is available, shipping lowers both. For first in, first out, take from the oldest batch and go on to the next until the amount is met. Find out whether there is enough before you take anything. Refuse zero and negative amounts.

## Rate limits and retries
when: rate-limit! throttle! backoff! retry! retries! window! bucket tokens requests limit
Sliding window: drop times that are not newer than now - window, then allow if fewer than the limit are left, and record only allowed ones. Token bucket: add elapsed * rate, cap at the size, then take one if there is one. Backoff: delay = min(cap, base * 2 ** attempt), with the first attempt counted as 0. n retries mean n + 1 tries. Pass the time in instead of reading the clock.

## Scheduler and priority queue
when: scheduler! priority! heap! heapq! queue! worker job task deadline
Heap entries need a tie-breaker: (priority, sequence number, item), because equal priorities would otherwise compare the items. heapq gives the smallest first, so negate for largest first. To cancel, mark an entry and skip it when it comes up. With several workers, give the next job to the one that is free first.

## Permissions
when: permission! permissions! role! roles! access! acl! grant deny allow user inherit
Collect all roles of the user, following inheritance with a visited set so that a circle ends. Decide in a fixed order: an explicit deny wins, then an allow, else no. Compare whole path segments, so that /team does not match /teams. Unknown users and roles have no rights.

## Route and pattern matching
when: router! wildcard! glob! pattern! route! segments url path match params
Split both sides into segments and compare them one by one. A literal must be equal, :name takes one segment, * takes the rest. Prefer literal over parameter over wildcard, whatever order the routes were added in. Ignore empty segments from double or closing slashes only if the rules say so. Decode values after splitting.

## Search index
when: index! inverted! search! ranking! tf-idf! score query terms documents tokens
Map each term to {document: count}. Use the same function to split and lower-case documents and queries. AND is the intersection of the document sets, starting with the smallest. OR is the union. Sort by score from high to low and then by id, so that ties are stable. Removing or replacing a document must take its old terms out.

## Text layout
when: wrap! justify! align! column! columns! width table padding pad render
Wrapping: add a word if the line, one blank and the word fit, else start a new line. A word longer than the width gets its own line or is cut, as the rules say. Measure columns over all rows and the header before you write. Do not leave blanks at line ends unless asked. To justify, spread the missing blanks from the left, and leave the last line as it is.

## Nested data
when: nested! deep! merge! flatten! recursive! dictionary keys json tree config
Recurse when both values are dictionaries, else the new value wins. Return a new object and copy branches you change, so that inputs stay as they are. Flattening needs a rule for lists, empty containers and keys that hold the separator. Test for the type, not for truth, because 0, "" and empty lists are values.

## Trees
when: tree! parent! children! ancestor! descendant! depth subtree node hierarchy
Keep children in a list per parent and look nodes up in a map by id. Children may be listed before their parents, so build all nodes first and link them after. Before moving a node, make sure that the new parent is not the node or below it. Depth first uses a stack, and pushes children in reverse to keep their order.

## Spread changes through dependents
when: recalculate! spreadsheet! invalidate! dirty! incremental! rebuild! dependents affected changed stale formula
Keep the reverse map: who uses this. From what changed, collect everything that uses it, directly or not. Then compute these in dependency order, each one once. If a result stays the same, what depends only on it need not be computed again. When a definition changes, remove its old links before adding new ones.

## Change an interface and its callers
when: rename! signature! parameter! argument! callers! interface! deprecate optional default
Change the definition first, then each caller, in the same step. Give a new parameter a default if old calls must keep working. Look for calls in all files, also those that pass the function around. Keyword arguments are clearer than one more position.

## Errors
when: raise! raises! exception! error! invalid! validate! throw reject message
Check inputs at the top and raise before anything changes. Raise exactly the type the rules name, and give new error types a sensible parent such as ValueError. Catch only what you can handle. In Python, bool is an int, so exclude it if only numbers are allowed. In JavaScript, use Number.isFinite and Number.isInteger.

## Iterators and generators
when: generator! iterator! lazy! yield! stream chunk batch pairwise
A generator does nothing until it is read, so checks at its top run late: put them in a plain function that returns the generator. An iterator can be read once. Give out the last, shorter chunk as well. Do not collect everything first if the source may be endless.

## Events
when: event! listener! subscribe! emit! publish! handler observer callback once
Go over a copy of the list of listeners, because one may remove itself while it runs. subscribe returns a function that removes exactly that one. once removes before it calls. Decide what happens when a listener fails: the others usually still run.

## JavaScript traps
when: javascript! node! js! require async promise sort
sort() compares as text: use (a, b) => a - b for numbers. Map keeps the order of insertion, a plain object puts number-like keys first. Compare with ===. Copy arrays before sort, reverse and splice, which change them in place. Every promise needs an await or a return. A default parameter is used for undefined, not for null. Export new functions in module.exports.

## Python traps
when: python! default mutable class copy sort
A default list or dict is shared by all calls: use None and create it inside. sorted() keeps equal items in order, so sort by the second key first, or by a tuple. Use (-score, name) for "highest first, then by name". Do not change a list while going over it. is compares identity, == compares values.

## Refactor without changing behavior
when: refactor! extract! duplicate! cleanup split simplify move
Make one kind of change at a time and run the checks after each. Move code first, change it later. Keep the old name as a thin wrapper until every caller is changed. Order of evaluation, error types and rounding are behavior too.
