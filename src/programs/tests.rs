use super::solve;

fn answer(task: &str, expected: &str) {
    assert_eq!(
        solve(task).map(|p| p.1).as_deref(),
        Some(expected),
        "{task}"
    );
}

#[test]
fn execute_other_inputs_and_check_format() {
    answer("What does this JavaScript log? Only the number.\nPromise.resolve(8).then(x=>console.log(x*5))","40");
    answer("What does this JavaScript program log? Give the letters together with no spaces or quotes.\nqueueMicrotask(()=>console.log('Q')); console.log('Z');","ZQ");
    answer("In JavaScript, return the final value of result as a JSON array only.\nconst result = ['1','9'].map(x=>Number(x)+7);","[8,16]");
    answer("What does the last JavaScript expression evaluate to? Just a JSON array.\n[2,4,6].filter(z=>z>3)","[4,6]");
    answer("Which numbers does this SQLite query return? Return a JSON array only.\nWITH prices(cost) AS (VALUES (3),(9),(7)) SELECT lag(cost,1,0) OVER (ORDER BY cost) FROM prices ORDER BY cost DESC;","[7,3,0]");
    answer("What number does this SQLite query return? Give only the integer.\nSELECT sum(pts) FROM (SELECT 13 AS pts UNION ALL SELECT -3);","10");
    answer("In Python, give only the printed integers.\nsource=iter([1,2,-2,10,8])\nq=(v for v in source if v >= 2)\nprint(next(q), next(source), sum(q))","2 -2 18");
    answer("What integers does this Python snippet print? Give only the output.\nfrom heapq import heappushpop\nq=[1,3,2,9,4]\nprint(heappushpop(q,0),heappushpop(q,7),q[0])","0 1 2");
    answer("What line does this Python code print? Reply with that line alone.\nimport re\ntext = 'T5 T20'\ndef mult(m):\n    return str(int(m[1])*2)\nprint(re.sub(r'(?<=T)([0-9]+)',mult,text))","T10 T40");
    answer("In Python, each chunk has exactly 6 bytes. Fill in stop so no short chunks appear. Reply only with the integer.\nxs = [buf[j:j+6] for j in range(0, len(buf) - stop, 2)]","5");
}

#[test]
fn reorder_choices_and_change_names() {
    answer("For Python I want independent empty lists. Give only a JSON array of correct letters in alphabetical order.\ndef buckets(m): return ___\nZ) [[] for j in range(m)]\nU) [[]] * m\nT) [list() for k in range(m)]",r#"["T","Z"]"#);
    answer("In Python, which expression makes every callback triple its argument and add its index? Letter only.\ncallbacks=[]\nfor j in range(3):\n    callbacks.append(___)\nX) lambda x,i=j: 3*x+i\nY) lambda x,i=j: 3*(x+i)","X");
    answer("In Python merge sorted overlapping integer ranges. Pick the letter only.\nrows=[]\nfor start,end in intervals:\n    if rows and ___:\n        rows[-1][1]=___\n    else:\n        rows.append([start,end])\nA) start <= rows[-1][1]+1, max(rows[-1][1],end)\nB) start <= rows[-1][1], max(rows[-1][1],end)","B");
    answer("In JavaScript I need promises in parallel and in input order when all succeed. send returns a Promise<string>. Letter only.\nasync function job(tasks){return ___;}\nW) Promise.all(tasks.map(send))\nV) Promise.race(tasks.map(send))","W");
    answer("In JavaScript which comparator puts lower weights first, then higher values first, preserving ties? Just a letter.\nitems.sort((x,y)=>___);\nP) (y.weight-x.weight)||(y.value-x.value)\nQ) (x.weight-y.weight)||(y.value-x.value)","Q");
    answer("For a SQLite anti-join I need accounts with no open item. Keys are non-null and open is 0 for open or 1 for closed. Letter only.\nSELECT a.key FROM accounts a LEFT JOIN items b ON b.owner=a.key ___\nP) AND b.open=1 WHERE b.key IS NULL\nR) AND b.open=0 WHERE b.key IS NULL","R");
}

#[test]
fn reject_ambiguous_or_unsupported_contracts() {
    for task in [
        "Explain this JavaScript snippet and give only the number.\nconsole.log(13)",
        "What is the last JavaScript expression? Give only the JSON array.\nnew Date()",
        "Which values left after this JavaScript loop? Only a JSON array.\nlet a=[], b=0; let z=[];",
        "Return only the integer for this SQLite query.\nSELECT 1,2",
        "What does this SQLite query return? Give a JSON array only.\nSELECT 1 UNION ALL SELECT 2",
        "In Python I need independent empty lists. Give only the correct letter.\ndef f(m): return ___\nA) [[] for _ in range(m)]\nB) [list() for i in range(m)]",
        "In Python, return empty lists. Only a JSON array of letters.\ndef foo(n): return ___\nA) []\nA) [[]]",
        "Which JavaScript comparator to use? Give a letter only.\nxs.sort((a,b)=>___)\nA) a.v-b.v\nB) b.v-a.v",
    ] { assert!(solve(task).is_none(),"{task}"); }
}

#[test]
fn narrative_questions_about_whole_programs() {
    // A lead-in, a question and a reply form in varied wording. The values
    // differ from every stored benchmark question.
    answer("A turnstile counts visitors in bursts. What number does this Python 3 script report at closing time? Reply with digits only.\ncount = 0\nfor burst in range(1, 2401):\n    count += burst % 7\n    count %= 1009\nprint(count)", "140");
    answer("Parcels are weighed in pairs. What does the Python 3 code print? Answer with the two integers separated by a space.\npairs = [(3, 9), (4, 4), (8, 1)]\nprint(sum(a * b for a, b in pairs), max(a - b for a, b in pairs))", "51 7");
    answer("The loop keeps only some readings. After this Python 3 code runs, what is kept? Give just a JSON array.\nreadings = [5, 12, 7, 30, 2]\nkept = [r * 2 for r in readings if r % 5]\nkept.reverse()", "[4, 14, 24]");
    answer("Orders are tallied by region. What dictionary is totals after this Python 3 code? Return a JSON object only.\ntotals = {}\nfor region, n in [('n', 2), ('s', 5), ('n', 4)]:\n    totals[region] = totals.get(region, 0) + n", "{\"n\": 6, \"s\": 5}");
    answer("A queue serves the smallest ticket first. What line does this Python 3 program print? Reply with that line alone.\nimport heapq\ntickets = [14, 3, 9, 3, 21]\nheapq.heapify(tickets)\nfirst = heapq.heappop(tickets)\nheapq.heappush(tickets, 1)\nprint(first, heapq.heapreplace(tickets, 30), tickets, heapq.nsmallest(2, tickets))", "3 1 [3, 14, 9, 21, 30] [3, 9]");
    answer("Two counters share one closure in this JavaScript snippet. What array ends up in seen? Answer with just the JSON array.\nconst make = () => { let n = 0; return () => ++n; };\nconst a = make(), b = make();\nconst seen = [a(), a(), b(), a() + b()];", "[1,2,1,5]");
    answer("Stock levels are netted per shelf in this SQLite report. What values come back, in order? Return only a JSON array of integers.\nWITH moves(shelf, qty) AS (VALUES (1, 5), (2, -3), (1, -2), (2, 9)) SELECT sum(qty) FROM moves GROUP BY shelf ORDER BY shelf;", "[3,6]");
}

#[test]
fn narrative_questions_that_stay_undecided() {
    for task in [
        // Two variables fit the question.
        "What is left after this Python 3 code? Is a or b larger? Give just a JSON array.\na = [1]\nb = [2]",
        // Asked about an English word that is also a variable.
        "After this Python 3 code runs, what is the end? Give just a JSON array.\nend = [1, 2]",
        // The reply form contradicts the output.
        "What does this Python 3 code print? Reply with digits only.\nprint('seven')",
        "What integers does this Python 3 code print? Reply with the two integers separated by a space.\nprint(1, 2, 3)",
        // Several printed lines leave the wanted one unclear.
        "What does this Python 3 code print? Reply with the printed line only.\nprint(1)\nprint(2)",
        // A hypothetical run.
        "What would this Python 3 code print if n were 3? Reply with digits only.\nn = 2\nprint(n)",
        // An object whose printed form includes a memory address.
        "What does this Python 3 code print? Reply with the printed line only.\nimport heapq\nprint(heapq.merge([1], [2]))",
        // No stated reply form.
        "Here is a Python 3 loop that prints a total.\nprint(sum(range(4)))",
    ] {
        assert_eq!(solve(task), None, "{task}");
    }
}

#[test]
fn stated_examples_single_out_one_candidate() {
    answer("This Python 3 helper must clamp a reading to a range. For instance clamp(12, 0, 10) is 10, clamp(-3, 0, 10) is 0 and clamp(4, 0, 10) is 4. Which body replaces ___? Reply with the letter only.\ndef clamp(v, lo, hi):\n    return ___\nA) min(lo, max(v, hi))\nB) max(lo, min(v, hi))\nC) max(v, min(lo, hi))\nD) min(v, hi)", "B");
    answer("My Python 3 function should total the even numbers only. For [3, 4, 7, 10] it must return 14. Which condition replaces ___? Answer with the single letter.\ndef evens(xs):\n    return sum(x for x in xs if ___)\nP) x % 2\nQ) x % 2 == 0\nR) x > 3\nS) not x", "Q");
    answer("In Python 3 I strip repeated spaces: 'a  b   c' must become 'a b c'. Only one of these replaces ___ correctly. Give just the letter.\ndef squeeze(s):\n    return ___\nA) s.replace('  ', ' ')\nB) ' '.join(s.split())\nC) s.strip()", "B");
    answer("This JavaScript helper must group words by length: byLen(['a', 'bb', 'c']) must give {1: ['a', 'c'], 2: ['bb']}. Which statement replaces ___? Reply with the letter only.\nfunction byLen(words) {\n  return words.reduce((acc, w) => { ___; return acc; }, {});\n}\nA) acc[w.length] = [w]\nB) (acc[w.length] ||= []).push(w)\nC) acc[w] = w.length", "B");
    answer("With this SQLite data the query must return exactly 30, 20 in that order. Which keyword replaces ___? Reply with the letter only.\nWITH t(v) AS (VALUES (10), (30), (20)) SELECT v FROM t WHERE v > 10 ORDER BY v ___;\nA) ASC\nB) DESC", "B");
    answer("This Python 3 function should return the minimum of every length-k window of a, for example low([5, 1, 4, 2], 2) must be [1, 1, 2]. Which condition belongs in the blank? Give the single letter.\nfrom collections import deque\n\ndef low(a, k):\n    q, out = deque(), []\n    for i, x in enumerate(a):\n        while q and ___:\n            q.pop()\n        q.append(i)\n        if q[0] <= i - k:\n            q.popleft()\n        if i >= k - 1:\n            out.append(a[q[0]])\n    return out\nA) a[q[0]] >= x\nB) a[q[-1]] >= x\nC) a[q[-1]] <= x", "B");
}

#[test]
fn stated_examples_that_do_not_decide() {
    for task in [
        // Two candidates meet the only example.
        "This Python 3 function doubles a number. For instance twice(2) is 4. Which body replaces ___? Reply with the letter only.\ndef twice(n):\n    return ___\nA) n * 2\nB) n + 2\nC) n - 1",
        // No candidate meets it.
        "This Python 3 function doubles a number. For instance twice(3) is 6. Which body replaces ___? Reply with the letter only.\ndef twice(n):\n    return ___\nA) n + 2\nB) n - 1",
        // The requirement is described in words only.
        "This Python 3 function must equal the sum of squares. Which body replaces ___? Reply with the letter only.\ndef sq(xs):\n    return ___\nA) sum(x * x for x in xs)\nB) sum(xs)",
        // A candidate that stops with an error leaves the question open.
        "This Python 3 function halves a number. For instance half(8) is 4. Which body replaces ___? Reply with the letter only.\ndef half(n):\n    return ___\nA) n // 2\nB) n // 0",
    ] {
        assert_eq!(solve(task), None, "{task}");
    }
}

#[test]
fn set_up_statements_and_reply_notes() {
    answer("A shop keeps stock in one table. Which names does the last SQLite statement return? Give a JSON array in output order only.\nCREATE TABLE stock(name TEXT, qty INT);\nINSERT INTO stock VALUES ('nut', 4), ('bolt', 0), ('cog', 9);\nUPDATE stock SET qty = qty + 1 WHERE name = 'bolt';\nSELECT name FROM stock WHERE qty < 5 ORDER BY qty, name;", "[\"bolt\",\"nut\"]");
    answer("What single integer is printed by this Python 3 code? Reply with the integer only (keep the minus sign if there is one).\nprint(-7 // 2 + 7 % -3)", "-6");
    answer("Which clean-up steps run? What does this Python 3 program print? Reply with the printed line only.\nlog = []\ndef src():\n    try:\n        yield 'a'\n        yield 'b'\n    finally:\n        log.append('shut')\ng = src()\nlog.append(next(g))\ng.close()\nprint(log)", "['a', 'shut']");
    for task in [
        // A question about anything but the last statement.
        "What does the first SQLite statement return? Give a JSON array only.\nCREATE TABLE t(v INT);\nSELECT 1;",
        // A set-up statement the guest does not allow.
        "Which numbers does the last SQLite statement return? Give a JSON array only.\nCREATE TABLE t(v INT);\nDROP TABLE t;\nSELECT 1;",
        // The last statement changes data.
        "Which numbers does the final SQLite statement return? Give a JSON array only.\nCREATE TABLE t(v INT);\nINSERT INTO t VALUES (1) RETURNING v;",
    ] {
        assert_eq!(solve(task), None, "{task}");
    }
}

#[test]
fn questions_asked_in_other_words() {
    // The asker's aim in a first sentence, and a note on writing the sign.
    answer("I want to see how floor division treats negatives before I rely on it. Which integer does this Python 3 code print? Answer with that integer alone, including a leading minus sign if it has one.\nprint(-9 // 4 - 1)", "-4");
    answer("Each parcel is weighed twice. What integer comes out when this Python 3 code runs? Reply with just that integer.\nw = [3, 8, 5]\nprint(sum(w) * 2)", "32");
    // The program works the question out and prints only that.
    answer("A stair climber takes 1 or 3 steps at a time. According to this Python 3 program, how many ways are there to climb 9 steps? Digits only.\ndef ways(n):\n    return 1 if n == 0 else sum(ways(n - s) for s in (1, 3) if s <= n)\nprint(ways(9))", "19");
    answer("What value does kept have once this JavaScript has run? Answer with a JSON array only.\nconst kept = [5, 12, 7].filter(v => v > 6);", "[12,7]");
    answer("Which products does this JavaScript keep? Write total's value as a JSON array and nothing else.\nconst total = [[1, 2], [3, 4]].map(([a, b]) => a * b);", "[2,12]");
    answer("What does this SQLite query produce? List the rows as strings in a JSON array, in the order they come out.\nWITH t(n) AS (VALUES ('b'),('a'),('c')) SELECT n || n FROM t ORDER BY n DESC;", "[\"cc\",\"bb\",\"aa\"]");
    for task in [
        // A condition on the program itself is still a different question.
        "Which integer does this Python 3 code print if the last line is removed? Answer with that integer alone.\nprint(1)\nprint(2)",
        // The program prints more than the one result it is said to work out.
        "According to this Python 3 program, how many ways are there? Digits only.\nprint(3)\nprint(4)",
        // The possessive must name a variable the program defines.
        "Write result's value as a JSON array and nothing else, in JavaScript.\nconst total = [1];",
    ] {
        assert_eq!(solve(task), None, "{task}");
    }
}
