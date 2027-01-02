use super::{held, solve, Show};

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
        // A candidate that stops for a reason other than its data leaves the
        // question open: the guest may lack what it uses.
        "This Python 3 function halves a number. For instance half(8) is 4. Which body replaces ___? Reply with the letter only.\ndef half(n):\n    return ___\nA) n // 2\nB) n.halved()",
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
    answer("Each parcel is weighed on two scales. What integer comes out when this Python 3 code runs? Reply with just that integer.\nw = [3, 8, 5]\nprint(sum(w) * 2)", "32");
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

#[test]
fn a_story_does_not_change_what_is_asked() {
    let walk = "def ladder(n):\n    steps = []\n    while n > 1:\n        n = n // 2 if n % 2 == 0 else 3 * n + 1\n        steps.append(n)\n    return steps\ntrail = ladder(6)\npeak = max(trail)\nprint(len(trail), peak)";
    let stock = "stock = {'nut': 4, 'bolt': 9}\nfor name, delta in [('nut', 3), ('gear', 2), ('bolt', -4)]:\n    stock[name] = stock.get(name, 0) + delta\nlow = sorted(k for k, v in stock.items() if v < 6)";
    let ask = |header: &str, code: &str| solve(&format!("{header}\n{code}")).map(|p| p.1);
    for (header, code, expected) in [
        // The story uses words that would be conditions, forms or output
        // verbs if they stood in the question.
        ("A walker halves even numbers and triples odd ones before each step is recorded. Which two integers does this Python 3 script display? Give only the two integers separated by one space.", walk, "8 16"),
        ("Print jobs pile up at the copy shop. What ends up in peak once this Python snippet has run? Answer with the integer only.", walk, "16"),
        ("What is written to stdout by this Python code when it is run? Just the output line, nothing else.", walk, "8 16"),
        ("In this Python snippet, what is the list low once every statement has run? Reply with a JSON array only.", stock, "[\"bolt\", \"gear\"]"),
        ("What does stock hold at the end of this Python code? Give it as a JSON object only.", stock, "{\"nut\": 7, \"bolt\": 5, \"gear\": 2}"),
        ("After this Python runs, what is the value of `peak`? Integer only.", walk, "16"),
    ] {
        assert_eq!(ask(header, code).as_deref(), Some(expected), "{header}");
    }
    for header in [
        // The same words in the question itself keep their meaning.
        "What would this Python program print if n started at 7? Reply with the exact output line only.",
        "Suppose the 6 is changed to 7. What does this Python program print? Reply with the exact output line only.",
        "If the loop stopped early the trail would be shorter. What does this Python program print? Reply with the exact output line only.",
        "What does this Python program print after the first iteration? Reply with the exact output line only.",
        // A part of the output, a count of it or a judgement about it.
        "What does this Python program print? Reply with the last number only.",
        "How many characters does this Python program print? Reply with the integer only.",
        "Is the printed peak in this Python program even? Reply with the exact output line only.",
        "What is the length of trail in this Python program? Integer only.",
        "What does this Python program print with the 6 replaced by 7? Reply with the exact output line only.",
        "What does this Python program print when n is 7? Reply with the exact output line only.",
        // An aside that changes the run is not a note on the reply form.
        "What does this Python program print (with the 6 replaced by 7)? Reply with the exact output line only.",
        // The variable and the output are both named.
        "What does this Python program print for peak? Reply with the integer only.",
        // No reply form at all.
        "What does this Python program print?",
    ] {
        assert_eq!(ask(header, walk), None, "{header}");
    }
}

#[test]
fn a_call_written_in_the_question() {
    let module = "def fold(text, width):\n    out = []\n    for i in range(0, len(text), width):\n        out.append(text[i:i + width][::-1])\n    return '-'.join(out)\n\ndef weigh(xs):\n    return sum(i * x for i, x in enumerate(xs, 1))";
    let ask = |header: &str, code: &str| solve(&format!("{header}\n{code}")).map(|p| p.1);
    for (header, expected) in [
        ("In this Python module, what does fold('abcdefg', 3) return? Reply with the string only, without quotes.", "cba-fed-g"),
        ("What is the value of weigh([3, 1, 4]) in this Python code? Answer with the integer only.", "17"),
        ("What does weigh([2, 2]) evaluate to in this Python 3 file? Reply with a JSON array only.", ""),
    ] {
        let expected = (!expected.is_empty()).then_some(expected);
        assert_eq!(ask(header, module).as_deref(), expected, "{header}");
    }
    for (header, code) in [
        // The call is said to print, which this function does not do.
        ("What does fold('abcdefg', 3) print in this Python module? Reply with the string only.", module.to_owned()),
        // Two different calls.
        ("What do weigh([1]) and weigh([2]) return in this Python code? Answer with the integer only.", module.to_owned()),
        // The program already runs something, which could change the result.
        ("What does weigh([3, 1, 4]) return in this Python code? Answer with the integer only.", format!("{module}\nprint(weigh([1]))")),
        ("What does bump(2) return in this Python code? Answer with the integer only.", "seen = []\ndef bump(n):\n    seen.append(n)\n    return len(seen)\nbump(9)".to_owned()),
    ] {
        assert_eq!(ask(header, &code), None, "{header}");
    }
}

#[test]
fn only_what_cpython_would_also_answer() {
    let ask = |code: &str| {
        solve(&format!(
            "What does this Python program print? Reply with the exact output line only.\n{code}"
        ))
        .map(|p| p.1)
    };
    for (code, expected) in [
        ("seen = set()\norder = []\nfor ch in 'mississippi':\n    if ch not in seen:\n        seen.add(ch)\n        order.append(ch)\nprint(''.join(order), len(seen))", "misp 4"),
        ("a = {1, 2, 3, 4}\nb = {3, 4, 5}\nprint(sorted(a & b), sorted(a ^ b), len(a | b), 5 in a)", "[3, 4] [1, 2, 5] 5 False"),
        ("def safe(xs, i):\n    try:\n        return xs[i]\n    except IndexError:\n        return -1\nprint(safe([4, 5], 1), safe([4, 5], 7))", "5 -1"),
        ("def need(n):\n    if n < 0:\n        raise ValueError('below zero')\n    return n\ntry:\n    need(-1)\nexcept ValueError as err:\n    print('refused:', err)", "refused: below zero"),
    ] {
        assert_eq!(ask(code).as_deref(), Some(expected), "{code}");
    }
    for code in [
        // CPython orders a set by hash. The guest keeps insertion order.
        "tags = {'b', 'a', 'c'}\nprint(list(tags))",
        "print({3, 1, 2})",
        "def uniq(xs):\n    return list(set(xs))\nprint(uniq([3, 1, 3, 2]))",
        "t = tuple({9, 8})\nprint(t)",
        // The wording of an error the interpreter raised.
        "try:\n    value = int('4x')\nexcept ValueError as err:\n    print(err)",
        // Something the guest lacks must not pass for a handled error.
        "try:\n    from collections import OrderedDict\n    print('has')\nexcept Exception:\n    print('lacks')",
        "try:\n    print(len(5))\nexcept TypeError:\n    print('type')",
    ] {
        assert_eq!(ask(code), None, "{code}");
    }
    // The older reader of plain questions runs under the same checks.
    assert_eq!(
        solve("What does this Python code print? Answer only.\nprint(list({3, 1, 2}))"),
        None
    );
}

#[test]
fn console_output_and_values_in_javascript() {
    let sum = "const marks = [7, 2, 9, 4];\nconst kept = marks.filter(m => m > 3).map(m => m * 2);\nlet total = 0;\nfor (const k of kept) total += k;\nconsole.log(total);";
    let text = "const parts = ['ab', 'cd', 'ef'];\nconst joined = parts.map(p => p.toUpperCase()).reverse().join('+');\nconst size = joined.length;";
    let ask = |header: &str, code: &str| solve(&format!("{header}\n{code}")).map(|p| p.1);
    for (header, code, expected) in [
        ("What number does this JavaScript log? Number only.", sum, "40"),
        ("This JS snippet doubles the marks above three. What is printed to the console? Reply with the integer only.", sum, "40"),
        ("What is the value of joined in this JavaScript snippet? Reply with the string only, without quotes.", text, "EF+CD+AB"),
        ("What does size hold after this Node.js code runs? Integer only.", text, "8"),
        ("What does this JavaScript print? Reply with the exact output line only.", "const xs = [5, 1, 4];\nxs.sort((a, b) => a - b);\nconsole.log(xs.join('-'), xs.length);", "1-4-5 3"),
    ] {
        assert_eq!(ask(header, code).as_deref(), Some(expected), "{header}");
    }
    for (header, code) in [
        ("What would this JavaScript log if marks were empty? Number only.", sum),
        ("How many times does this JavaScript log? Number only.", sum),
        // The variable and the console are both named.
        ("What is the value of total that this JavaScript logs? Number only.", sum),
        // Node prints these differently from the text the guest builds.
        ("What does this JavaScript print? Reply with the exact output line only.", "console.log(-0);"),
        ("What does this JavaScript print? Reply with the exact output line only.", "console.log(10n ** 3n);"),
        ("What does this JavaScript print? Reply with the exact output line only.", "console.log('%d items', 4);"),
        ("What does this JavaScript print? Reply with the exact output line only.", "console.log([1, 2]);"),
        // Two languages named.
        ("What does this JavaScript print, unlike Python? Reply with the exact output line only.", "console.log(1);"),
    ] {
        assert_eq!(ask(header, code), None, "{header}");
    }
}

#[test]
fn rows_and_single_values_in_sqlite() {
    let trips = "CREATE TABLE trips(driver TEXT, km INTEGER);\nINSERT INTO trips VALUES ('ana', 12), ('ben', 30), ('ana', 8), ('cy', 30), ('ben', 1);\nSELECT driver FROM trips GROUP BY driver HAVING SUM(km) > 15 ORDER BY SUM(km) DESC, driver;";
    let ask = |header: &str, code: &str| solve(&format!("{header}\n{code}")).map(|p| p.1);
    assert_eq!(
        ask(
            "What does the final SQLite query return? Reply with a JSON array of strings only.",
            trips
        )
        .as_deref(),
        Some("[\"ben\",\"cy\",\"ana\"]")
    );
    assert_eq!(
        ask(
            "Which name does this SQLite query give? Reply with the string only.",
            "SELECT upper('mo') || 'e';"
        )
        .as_deref(),
        Some("MOe")
    );
    for header in [
        // A count of the rows, or one of them, is not the result itself.
        "How many rows does the final SQLite query return? Reply with the integer only.",
        "Which driver is in the first row the final SQLite query returns? Reply with the string only.",
        "What would the final SQLite query return if ben drove less? Reply with a JSON array of strings only.",
        "What does the final SQLite query return? Reply with a JSON array of integers only.",
        "What does the final SQLite query return? Reply with a JSON array of two strings only.",
    ] {
        assert_eq!(ask(header, trips), None, "{header}");
    }
}

#[test]
fn requirements_stated_in_other_ways() {
    let clamp = "def clamp_all(xs, lo, hi):\n    return [___ for x in xs]\n\nA. min(max(x, lo), hi)\nB. max(min(x, lo), hi)\nC. min(x, hi)\nD. max(x, lo)";
    let share = "def share(total, people):\n    return ___\n\n(A) total // people\n(B) int(total / people)\n(C) round(total / people)\n(D) total % people";
    let pay = "CREATE TABLE pay(name TEXT, dept TEXT, amount INTEGER);\nINSERT INTO pay VALUES ('al', 'x', 5), ('bea', 'x', 9), ('col', 'y', 7), ('di', 'y', 7), ('ed', 'x', 2);\nSELECT name FROM pay WHERE amount = (SELECT ___ FROM pay AS p WHERE p.dept = pay.dept) ORDER BY name;\n\nA. MAX(amount)\nB. MIN(amount)\nC. AVG(amount)\nD. COUNT(*)";
    let square = "total = 0\nfor n in [4, 9, 2]:\n    total = ___\nprint(total)\n\nA. total + n * n\nB. total + n\nC. n * n\nD. total * n";
    let head = "def head(xs):\n    return ___\n\nA. xs[0]\nB. xs[1]\nC. xs[-1]\nD. xs[2]";
    let ask = |header: &str, code: &str| solve(&format!("{header}\n{code}")).map(|p| p.1);
    for (header, code, expected) in [
        ("This Python 3 function has to pin every value into the range lo..hi: clamp_all([5, -2, 11], 0, 9) has to give [5, 0, 9]. Which expression fills the ___? Reply with the letter only.", clamp, "A"),
        ("clamp_all([5, -2, 11], 0, 9) => [5, 0, 9]. Pick the option for the ___ in this Python function. Reply with the letter only.", clamp, "A"),
        ("In this Python 3 function clamp_all([5, -2, 11], 0, 9) is expected to return [5, 0, 9]. Which expression is it? Answer A, B, C or D.", clamp, "A"),
        // The value before the call.
        ("The Python 3 function below ought to return [0, 9, 9] for clamp_all([-4, 9, 30], 0, 9). Which of the four options makes it do so? Reply with the letter only.", clamp, "A"),
        // Words decide where the examples do not: no floats on the way.
        ("Splitting a bill in Python 3 with integer arithmetic only, whatever the number of digits: share(9, 2) is 4 and share(8, 2) is 4. Which body is right? One letter.", share, "A"),
        ("I need the top earner of each department. With this SQLite data the query has to return bea, col and di, in that order. Which aggregate replaces ___? Reply with the letter only.", pay, "A"),
        ("This Python script should print 101. Which update belongs in the blank? Reply with the letter only.", square, "A"),
        // A candidate that fails on the data itself does not meet the example.
        ("This Python 3 function must return the first item: head([3, 4]) must be 3. Which expression fills the ___? Reply with the letter only.", head, "A"),
        ("A JavaScript monogram helper: initials(['ada', 'bo', 'cy']) should return 'ABC'. Which expression goes in the gap? Reply with the letter only.", "function initials(names) {\n  return names.map(n => ___).join('');\n}\n\nA. n[0].toUpperCase()\nB. n.toUpperCase()\nC. n[0]\nD. n.slice(1)", "A"),
    ] {
        assert_eq!(ask(header, code).as_deref(), Some(expected), "{header}");
    }
    // Another way of marking the gap.
    assert_eq!(
        ask("This Python 3 function must return the first item: head([3, 4]) must be 3. Which expression fills the gap? Reply with the letter only.", &head.replace("___", "<BLANK>")).as_deref(),
        Some("A")
    );
    for (header, code) in [
        // What the code does now is no requirement.
        ("This Python function currently misbehaves: clamp_all([5, -2, 11], 0, 9) returns [5, 5, 11]. Which expression fills the ___? Reply with the letter only.", clamp),
        ("clamp_all([5, -2, 11], 0, 9) returns [9, 9, 11] and it should return [5, 0, 9]. Which expression fills the ___ in this Python function? Reply with the letter only.", clamp),
        ("clamp_all([5, -2, 11], 0, 9) gives [5, 5, 11], which is wrong. Which expression fills the ___ in this Python function? Reply with the letter only.", clamp),
        // The reply is not a letter.
        ("This Python 3 function has to pin every value into the range lo..hi: clamp_all([5, -2, 11], 0, 9) must be [5, 0, 9]. Which expression fills the ___? Explain your choice.", clamp),
        ("This Python 3 function has to pin every value into the range lo..hi: clamp_all([5, -2, 11], 0, 9) must be [5, 0, 9]. What does option B return for that call? Reply with the JSON array only.", clamp),
        // Two candidates meet the example, and no words set them apart.
        ("Splitting a bill in Python 3: share(9, 2) is 4 and share(8, 2) is 4. Which body is right? One letter.", share),
        ("This Python 3 function must return some item of a pair: head([3, 3]) must be 3. Which expression fills the ___? Reply with the letter only.", head),
        // A result that may not be a float can still be reached through one.
        ("This Python 3 function never returns a float: share(9, 2) is 4 and share(8, 2) is 4. Which body is right? One letter.", share),
        // Rows without a stated order.
        ("With this SQLite data the query has to return bea, col, di. Which aggregate replaces ___? Reply with the letter only.", pay),
        // A value that is no complete value.
        ("This Python 3 function scales its input: clamp_all([1], 0, 9) must be 4 times shorter. Which expression fills the ___? Reply with the letter only.", clamp),
    ] {
        assert_eq!(ask(header, code), None, "{header}");
    }
}

fn ask(header: &str, code: &str) -> Option<String> {
    let before = solve(&format!("{header}\n{code}")).map(|p| p.1);
    let after = solve(&format!("{code}\n\n{header}")).map(|p| p.1);
    // The place of the program says nothing about the question.
    assert_eq!(before, after, "{header}");
    before
}

const JARS: &str =
    "jars = [40, 15, 22]\njars.sort()\nfor i, ml in enumerate(jars):\n    jars[i] = ml + i * 10";
const TILES: &str = "wide = 0\nfor side in (6, 2, 9):\n    wide += side\nprint(wide, side)";
const CREW: &str = "WITH crew(who, watch) AS (VALUES ('Ida', 2), ('Gus', 4), ('Lea', 3))\nSELECT who FROM crew WHERE watch > 2 ORDER BY watch;";

#[test]
fn a_program_anywhere_in_the_prompt() {
    let pump = "const flow = [4, 1, 3];\nconst peak = flow.map(f => f * f);\npeak.reverse();";
    for (task, expected) in [
        (format!("```python\n{JARS}\n```\n\nWhat is in jars at the end? JSON array only."), "[15, 32, 60]"),
        (format!("Three jars stand on a shelf (Python 3).\n\n{JARS}\n\nOnce the loop has ended, what does jars look like? Only a JSON array, please."), "[15, 32, 60]"),
        (format!("Q: python 3, exact output?\n\n    {}\n\nThanks!", TILES.replace('\n', "\n    ")), "17 9"),
        (format!("Hi all \u{2014} what array does peak refer to when this JavaScript is done? JSON, nothing else.\n{pump}"), "[9,1,16]"),
        (format!("{CREW}\n\nThat is SQLite. Who comes back, in order? A JSON array of strings."), "[\"Lea\",\"Gus\"]"),
        // Characters outside ASCII, in the program and around it.
        ("Which text does this Python 3 program print? Exact line only.\nprint('na\u{ef}ve'.upper()[:2], len('d\u{e9}j\u{e0}'))".to_owned(), "NA 4"),
    ] {
        assert_eq!(solve(&task).map(|p| p.1).as_deref(), Some(expected), "{task}");
    }
    for task in [
        // Two programs, and nothing that says which one is meant.
        format!("```python\n{JARS}\n```\n\n```python\n{TILES}\n```\n\nWhat does this print? Exact output only."),
        // The program ends in the middle of a statement.
        "What does this Python 3 program print? Exact output only.\nprint(sum([1, 2,".to_owned(),
    ] {
        assert_eq!(solve(&task), None, "{task}");
    }
}

#[test]
fn varied_requests_for_the_same_result() {
    for header in [
        "Work through this Python 3 program and write down the line it prints.",
        "You are given a Python 3 program. State its output.",
        "Floor tiles, laid by hand. Which two numbers appear on the screen? Python 3, just the numbers.",
        "I maintain this Python 3 script for my aunt. What will she see when she runs it? Only the exact line, please.",
        "How wide is the floor and what was the last side? The Python 3 program prints both on one line; send that line only.",
        "Think about when a loop variable stays alive. What does this Python 3 code print? Answer with the printed line only.",
    ] {
        assert_eq!(ask(header, TILES).as_deref(), Some("17 9"), "{header}");
    }
    for header in [
        "Show me the end state of jars for this Python 3 snippet, as a JSON array and without commentary.",
        "A list called jars is updated in place by this Python 3 snippet. What is it in the end? JSON array only.",
        "What does this Python 3 snippet leave in jars? Reply with a JSON array.",
        "For exercise 12 of my workbook I need jars once this Python 3 code has finished. JSON array, no spare words.",
    ] {
        let found = ask(header, JARS);
        let expected = (!header.contains("spare")).then_some("[15, 32, 60]");
        assert_eq!(found.as_deref(), expected, "{header}");
    }
    for header in [
        "Give the names as a JSON array. SQLite.",
        "Send the rows of this SQLite query back as a JSON array of strings, same order as the query.",
    ] {
        assert_eq!(ask(header, CREW).as_deref(), Some("[\"Lea\",\"Gus\"]"), "{header}");
    }
    let halve = "def halve(n):\n    return [n // 2, n - n // 2]";
    for header in [
        "halve(9) returns a list. Which one? Python 3, JSON array only.",
        "What comes back from halve(9) in Python 3? A JSON array only.",
    ] {
        assert_eq!(ask(header, halve).as_deref(), Some("[4, 5]"), "{header}");
    }
    // An expression over the variables is evaluated as it is written.
    assert_eq!(
        ask(
            "What is the value of `len(jars) + jars[0]` after this Python 3 code? Integer only.",
            JARS
        )
        .as_deref(),
        Some("18")
    );
}

#[test]
fn requests_that_want_more_than_the_program_gives() {
    for (code, headers) in [
        (TILES, &[
            // Other data, or another program.
            "What does this Python 3 program print if the 2 is a 3? Exact output only.",
            "The last side is really 5. What does this Python 3 program print? Exact output only.",
            "Someone took out the 2. What does this Python 3 program print, that 2 being gone? Exact output only.",
            "wide starts out at 100. What does this Python 3 program print? Exact output only.",
            "What does this Python 3 program print? wide was already ten. Exact output only.",
            "What does this Python 3 program print once \"side\" goes? Exact output only.",
            // Another moment of the run.
            "What is wide after two rounds of the loop in this Python 3 program? Integer only.",
            // A further step with the result, or a part of it.
            "What does this Python 3 program print, backwards? Exact output only.",
            "What does this Python 3 program print? Round to tens. Exact output only.",
            "What does this Python 3 program print? Put the numbers in brackets. Nothing else.",
            "What do the two numbers printed by this Python 3 program add up to? Integer only.",
            "What gap lies between the two numbers this Python 3 program prints? Integer only.",
            "What does this Python 3 program print? Reply with one more than that. Integer only.",
            "What is the longest number this Python 3 program prints? Integer only.",
            // The text of the program.
            "Which line of this Python 3 program prints? Just the number.",
            "What name does the loop variable of this Python 3 program have? One word only.",
        ][..]),
        (JARS, &[
            "What is jars after this Python 3 code, without the smallest? JSON array only.",
            "What was jars like prior to the loop in this Python 3 code? JSON array only.",
            "What is jars in this Python 3 code for jars = [1]? JSON array only.",
            "What is jars after this Python 3 code? Leave out the first. JSON array only.",
            "What are the indexes of jars after this Python 3 code? JSON array only.",
            "What is the value of jars[0] + ml after this Python 3 code, plus 1? Integer only.",
        ][..]),
        (CREW, &[
            "SQLite. Give the names sorted by length, as a JSON array.",
            "SQLite. Give the columns it returns as a JSON array.",
            "SQLite. Which names come back once Ida has watch 9? JSON array only.",
            "SQLite. Give the names that do not come back as a JSON array.",
        ][..]),
    ] {
        for header in headers {
            assert_eq!(ask(header, code), None, "{header}");
        }
    }
}

#[test]
fn choices_that_words_or_errors_decide() {
    let fits = "def fits(boxes, room):\n    return ___\n\n1) sum(boxes) <= room\n2) sum(boxes) < room\n3) sum(boxes) + b <= room\n4) len(boxes) <= room";
    let round = "def crates(eggs):\n    return ___\n\nOptions:\nA) `eggs // 12`\nB) `-(-eggs // 12)`\nC) `round(eggs / 12)`\nD) `eggs // 12 + 1`";
    let odd = "def odd(n):\n    return ___\n\nA) n % 2 == 1\nB) n % 2 == 0\nC) n > 2";
    let late = "def late(jobs):\n    clock = worst = 0\n    for need, due in sorted(jobs, key=___):\n        clock += need\n        worst = max(worst, clock - due)\n    return worst\n\nA) lambda j: j[0]\nB) lambda j: j[1]\nC) lambda j: -j[0]";
    for (header, code, expected) in [
        // Digits as labels, and a candidate with a name nothing defines.
        ("fits([2, 3], 5) must be True and fits([4, 3], 5) must be False. Which number belongs in the blank of this Python 3 function? Reply with that number only.", fits, Some("1")),
        // One value stated for two calls.
        ("odd(3) and odd(7) should be True, odd(4) should be False. Which option fills the gap? Python 3, letter only.", odd, Some("A")),
        // The words name the task where the example fits two candidates.
        ("Eggs go into crates of 12 and every egg needs a place, so the number of crates is rounded up: crates(30) must be 3. Which option is right for this Python 3 function? Letter only.", round, None),
        ("late(jobs) must return the smallest worst overrun any order of the jobs can have; late([(3, 9), (2, 2)]) must be 0. Which sort key does that for every list? Python 3, letter only.", late, Some("B")),
        // A question for the candidate that does not work, or for another letter.
        ("odd(3) must be True. Which option is never correct? Python 3, letter only.", odd, None),
        ("odd(3) must be True and odd(4) must be False. What is the letter after the right option? Python 3, letter only.", odd, None),
        ("odd(3) should be True but the result is False. Which option causes that? Python 3, letter only.", odd, None),
    ] {
        assert_eq!(ask(header, code).as_deref(), expected, "{header}");
    }
}

#[test]
fn output_the_guest_and_cpython_write_differently() {
    let header = "What does this Python 3 program print? Exact output only.";
    // Output without a closing line break is complete.
    assert_eq!(
        ask(header, "for n in (3, 1):\n    print(n * 2, end='')").as_deref(),
        Some("62")
    );
    for code in [
        // A list that holds itself.
        "ring = [1]\nring.append(ring)\nprint(ring)",
        // A dictionary keyed by a set, written out.
        "print({frozenset({'b', 'a'}): 1})",
        // Two lines are no single answer.
        "print(1)\nprint(2, end='')",
    ] {
        assert_eq!(ask(header, code), None, "{code}");
    }
}

const SHELF: &str = "def tally(n):\n    return ___\n\nA) n * 2\nB) n * 3\nC) n + 2";

/// A question of each kind in two halves: what stands before the request, and
/// the request. The program comes last.
const TASKS: [(&str, &str, &str, &str); 4] = [
    (
        "",
        "What does this Python 3 program print? Exact output only.",
        TILES,
        "17 9",
    ),
    (
        "Three jars stand on a shelf.",
        "What is jars after this Python 3 code? JSON array only.",
        JARS,
        "[15, 32, 60]",
    ),
    (
        "",
        "Which names does this SQLite query return, in order? JSON array only.",
        CREW,
        "[\"Lea\",\"Gus\"]",
    ),
    (
        "tally(5) must be 15.",
        "Which option fills the blank of this Python 3 function? Letter only.",
        SHELF,
        "B",
    ),
];

#[test]
fn a_sentence_that_changes_the_task_is_never_skipped() {
    for note in [
        // An order that is neither the request nor a note on the reply.
        "Triple whatever comes out.",
        "Take six off it.",
        "Cube the outcome.",
        "Put a hash in front.",
        "Begin with fifty.",
        "Leave out whichever is smallest.",
        "Kindly supply the one after it.",
        // A statement about a part of the task or of its result.
        "The final one is a dummy.",
        "Two more turn up at the close.",
        "Each of them weighs double.",
        "It is off by three.",
        "That is only a half of it.",
        "All of this happens twice.",
        "The last step never runs.",
        "The opening value should have been four.",
        // The same with things of a story.
        "A spare one was put aside and has to be deducted.",
        "The clerk typed a nine for a one.",
        "Every price goes up by a tenth tomorrow.",
        "My boss wants the figure with tax.",
        "Half the parcels came back.",
        "Each parcel is weighed twice.",
        "Print jobs pile up while integers are halved.",
        // A further question, or a part of the result.
        "What would the next one be?",
        "How many digits does it have?",
        "Tell me what comes after that.",
        "I need the square of it.",
    ] {
        for (before, request, code, _) in TASKS {
            for task in [
                format!("{note} {before} {request}\n{code}"),
                format!("{before} {note} {request}\n{code}"),
                format!("{before} {request} {note}\n\n{code}"),
                format!("{before} {request}\n\n{code}\n\n{note}"),
            ] {
                assert_eq!(solve(&task), None, "{task}");
            }
        }
    }
}

#[test]
fn a_clause_joined_to_the_request_is_never_skipped() {
    for clause in [
        ", then triple it",
        ", and take six off",
        " and tack a zero on",
        ", less two",
        ", or its mirror image",
        " with a hundred knocked off",
        ", in base three",
        ", but backwards",
        " once you leave out the smallest",
        "; the first one does not count",
        " (minus one)",
        " and by how much does it miss fifty",
    ] {
        for (before, request, code, _) in TASKS {
            let joined = request.replacen('?', &format!("{clause}?"), 1);
            let task = format!("{before} {joined}\n{code}");
            assert_eq!(solve(&task), None, "{task}");
        }
    }
}

#[test]
fn harmless_remarks_leave_the_question_as_it_is() {
    for remark in [
        "Hello there!",
        "A carpenter cuts planks for garden sheds.",
        "Hikers sign a book at the hut.",
        "My cousin keeps bees and logs the honey per hive.",
        "I found this in an old notebook.",
        "This is for a workshop on scoping.",
        "Our intern wrote this during lunch.",
        "Exercise 7.",
    ] {
        for (before, request, code, expected) in TASKS {
            let task = format!("{remark} {before} {request}\n{code}");
            assert_eq!(
                solve(&task).map(|p| p.1).as_deref(),
                Some(expected),
                "{task}"
            );
        }
    }
    for remark in ["Thanks!", "Thanks in advance.", "Nothing else, please."] {
        for (before, request, code, expected) in TASKS {
            let task = format!("{before} {request} {remark}\n{code}");
            assert_eq!(
                solve(&task).map(|p| p.1).as_deref(),
                Some(expected),
                "{task}"
            );
        }
    }
}

#[test]
fn a_question_gives_up_its_program() {
    let python = held("In Python, what does this print? Give only the number.\n```python\nboats = [4, 9]\nprint(max(boats))\n```").unwrap();
    assert_eq!(python.lang, "python");
    assert_eq!(python.code, "boats = [4, 9]\nprint(max(boats))");
    assert!(python.prose.contains("what does this print?"));
    assert!(python.options.is_empty());
    assert_eq!(python.subject(), Some(Show::Output));

    let javascript = held("Give the value of crates in JavaScript as JSON.\n```js\nconst crates = [2, 5].map(n => n * 3);\n```").unwrap();
    assert_eq!(javascript.lang, "javascript");
    assert_eq!(javascript.code, "const crates = [2, 5].map(n => n * 3);");
    assert!(javascript.prose.contains("value of crates"));
    assert_eq!(javascript.subject(), Some(Show::Value("crates".into())));

    let sql =
        held("Which number does this SQLite query return?\n```sql\nSELECT 6 + 5;\n```").unwrap();
    assert_eq!(sql.lang, "sqlite");
    assert_eq!(sql.code, "SELECT 6 + 5;");
    assert!(sql.prose.contains("Which number"));
    assert_eq!(sql.subject(), Some(Show::Output));

    // Candidates keep their order, and a heading over them is not code.
    let options = [
        ('C', "n % 2".to_owned()),
        ('A', "n > 2".to_owned()),
        ('B', "n < 2".to_owned()),
    ];
    for task in [
        "Which Python condition keeps the odd numbers? Letter only.\n```python\ndef odd(row):\n    return [n for n in row if ___]\n```\nC) n % 2\nA) n > 2\nB) n < 2",
        "Which Python condition keeps the odd numbers? Letter only.\n```python\ndef odd(row):\n    return [n for n in row if ___]\nOptions:\nC) n % 2\nA) n > 2\nB) n < 2\n```",
    ] {
        let gap = held(task).unwrap();
        assert_eq!(gap.code, "def odd(row):\n    return [n for n in row if ___]");
        assert_eq!(gap.options, options);
    }

    assert!(held("How many boats are in the harbour?").is_none());
    assert!(
        held("What does this Python code print?\n```python\n__sb = 1\nprint(__sb)\n```").is_none()
    );
}

#[test]
fn the_held_program_runs() {
    let value = |expr: &str| Show::Value(expr.to_owned());
    let run = |task: &str, show: &Show| {
        let program = held(task).unwrap();
        program.run(&program.code, show)
    };
    let python = "What does this Python code print?\n```python\nsails = {'red': 2}\nsails['blue'] = 7\nprint(sum(sails.values()))\n```";
    assert_eq!(run(python, &Show::Output).as_deref(), Ok("9"));
    // The value stands apart from what the program prints.
    assert_eq!(
        run(python, &value("sails")).as_deref(),
        Ok(r#"{"red": 2, "blue": 7}"#)
    );
    let javascript = "What does this JavaScript log?\n```js\nconst sails = ['b', 'a'].sort();\nconsole.log(sails.join('-'));\n```";
    assert_eq!(run(javascript, &Show::Output).as_deref(), Ok("a-b"));
    assert_eq!(
        run(javascript, &value("sails")).as_deref(),
        Ok(r#"["a","b"]"#)
    );
    let sql = "What does this SQLite query return?\n```sql\nWITH t(x) AS (VALUES (4),(1)) SELECT x FROM t ORDER BY x;\n```";
    assert_eq!(run(sql, &Show::Output).as_deref(), Ok("[1,4]"));

    // An edited copy runs in place of the program, and a failure is told.
    let program = held(python).unwrap();
    assert_eq!(program.run("print(3)", &Show::Output).as_deref(), Ok("3"));
    assert_eq!(
        program.run("print(1 / 0)", &Show::Output),
        Err(super::vm::Fault::NoAnswer)
    );
}

#[test]
fn a_question_with_two_programs_gives_up_none() {
    for task in [
        "What does this Python code print?\n```python\nprint(3)\n```\nAnd this?\n```python\nprint(4)\n```",
        "What does this Python code print?\nkites = [3, 1]\n```python\nprint(sum(kites))\n```",
        "What does this print in JavaScript?\n```js\nconsole.log(kites);\n```\nIt comes after:\nconst kites = 4;",
    ] {
        assert!(held(task).is_none(), "{task}");
    }
    // Words around the fence and a sample of the reply are no program.
    let task = "Kites are counted.\n```python\nprint([3, 1])\n```\nReply like this:\n[8, 9]";
    assert!(held(&format!("In Python, what is printed?\n{task}")).is_some());
}

#[test]
fn candidates_lose_the_backticks_around_them() {
    let gap = held("Which Python call gives the longest kite? Letter only.\n```python\ndef pick(kites):\n    return ___\n```\nA) `max(kites)`\nB) `min(kites)`").unwrap();
    assert_eq!(
        gap.options,
        [
            ('A', "max(kites)".to_owned()),
            ('B', "min(kites)".to_owned())
        ]
    );
}

#[test]
fn the_subject_is_what_the_question_asks_for() {
    let value = |expr: &str| Some(Show::Value(expr.to_owned()));
    for (words, lang, code, expected) in [
        // What the program writes comes first.
        (
            "What is written?",
            "python",
            "geese = 4\nprint(geese + 1)",
            Some(Show::Output),
        ),
        (
            "What appears?",
            "js",
            "const geese = 4;\nconsole.log(geese);",
            Some(Show::Output),
        ),
        (
            "Which rows come back?",
            "sql",
            "SELECT 4 AS geese;",
            Some(Show::Output),
        ),
        // Then a closing expression.
        (
            "What is the result?",
            "python",
            "geese = [4, 9]\nmax(geese) - min(geese)",
            value("max(geese) - min(geese)"),
        ),
        (
            "What is the result?",
            "js",
            "const geese = [4, 9];\ngeese.map(g => g % 4); // rest",
            value("geese.map(g => g % 4)"),
        ),
        // Then the one variable that is named.
        (
            "What does flock hold at the end?",
            "python",
            "geese = [4, 9]\nflock = [g * 2 for g in geese]",
            value("flock"),
        ),
        (
            "What does flock hold at the end?",
            "js",
            "const geese = [4, 9];\nconst flock = geese.map(g => g * 2);",
            value("flock"),
        ),
        // A print in a comment writes nothing, and a last call that only
        // changes a list has no value.
        (
            "What does flock hold at the end?",
            "python",
            "flock = [4]\n# print(flock)\nflock.append(9)",
            value("flock"),
        ),
        // Of several, the last one, if the question itself names it.
        (
            "The flock comes from geese. What does flock hold?",
            "python",
            "geese = [4, 9]\nflock = geese[::-1]",
            value("flock"),
        ),
        (
            "The flock comes from geese. What does geese hold?",
            "python",
            "geese = [4, 9]\nflock = geese[::-1]",
            None,
        ),
        // Nothing is named.
        (
            "What is left at the end?",
            "python",
            "geese = [4, 9]\nflock = geese[::-1]",
            None,
        ),
        // "total" may be a word of the question.
        (
            "What total do we get?",
            "js",
            "const geese = [4, 9];\nconst total = geese.length;",
            None,
        ),
    ] {
        let task = format!("{words}\n```{lang}\n{code}\n```");
        assert_eq!(held(&task).unwrap().subject(), expected, "{task}");
    }
}

#[test]
fn a_shown_expression_takes_effect_once() {
    for (task, expected) in [
        (
            "What is the result?\n```python\nrope = [5, 6, 7]\nrope.pop() + len(rope) # knots\n```",
            "9",
        ),
        (
            "What is the result?\n```js\nconst rope = [5, 6, 7];\nrope.pop() + rope.length; // knots\n```",
            "9",
        ),
    ] {
        let program = held(task).unwrap();
        let show = program.subject().unwrap();
        assert_eq!(
            program.run(&program.code, &show).as_deref(),
            Ok(expected),
            "{task}"
        );
    }
}

#[test]
fn javascript_keeps_its_refusals() {
    let program = held("What does this log?\n```js\nconsole.log(5);\n```").unwrap();
    let run = |code: &str, show: &Show| program.run(code, show);
    let refused = Err(super::vm::Fault::NoAnswer);
    for code in [
        "console.log(typeof Date);",
        "console.log(-0);",
        "console.log(12n);",
        "console.log('%s knots', 3);",
        "const knot = 'a';\nconsole.log(knot.constructor === String);",
    ] {
        assert_eq!(run(code, &Show::Output), refused, "{code}");
    }
    let knot = Show::Value("knot".to_owned());
    assert_eq!(run("const knot = typeof Date;", &knot), refused);
    assert_eq!(run("const knot = [3, 1];", &knot).as_deref(), Ok("[3,1]"));
    assert_eq!(run("console.log(5);", &Show::Output).as_deref(), Ok("5"));
}

#[test]
fn the_variable_that_is_finished_last_is_shown() {
    let value = |expr: &str| Some(Show::Value(expr.to_owned()));
    for (words, lang, code, expected) in [
        (
            "What does flock hold after the loop over geese?",
            "python",
            "flock = 0\ngeese = [4, 9]\nfor g in geese:\n    flock += g",
            value("flock"),
        ),
        (
            "What does flock hold after the loop over geese?",
            "python",
            "flock = []\ngeese = [4, 9]\nwhile geese:\n    flock.append(geese.pop())",
            value("flock"),
        ),
        (
            "What does flock hold after the loop over geese?",
            "js",
            "let flock = 0;\nconst geese = [4, 9];\nfor (const g of geese) {\n  flock += g;\n}",
            value("flock"),
        ),
        (
            "What is flock once geese is doubled?",
            "js",
            "let flock = 0;\nlet geese = [4, 9];\nflock = geese.length * 2;",
            value("flock"),
        ),
        (
            "What does flock hold after the pass over geese?",
            "js",
            "const flock = [];\nconst geese = [4, 9];\ngeese.forEach(g => { flock.push(g % 4); });",
            value("flock"),
        ),
        (
            "What does flock hold after the loop over geese?",
            "js",
            "let geese = [4, 9], flock;\nfor (const g of geese) flock = g;",
            value("flock"),
        ),
        // Sorting inside an assignment does not finish the sorted list.
        (
            "Sorting geese gives flock. What does flock hold?",
            "js",
            "const geese = [9, 4];\nconst flock = geese.sort();",
            value("flock"),
        ),
        // The body of a function does not run where it stands.
        (
            "What does geese hold once flock is known?",
            "python",
            "flock = 3\ngeese = [4, 9]\ndef grow(n):\n    flock = n\n    return flock",
            value("geese"),
        ),
        (
            "What does geese hold once flock is known?",
            "js",
            "let flock = 3;\nconst geese = [4, 9];\nfunction grow(n) {\n  flock = n;\n}",
            value("geese"),
        ),
        // The question points at one that is not finished last.
        (
            "What does geese hold after flock is counted?",
            "python",
            "geese = [4, 9]\nflock = 0\nfor g in geese:\n    flock += 1",
            None,
        ),
    ] {
        let task = format!("{words}\n```{lang}\n{code}\n```");
        assert_eq!(held(&task).unwrap().subject(), expected, "{task}");
    }
}

#[test]
fn a_slash_or_a_quote_in_a_literal_hides_no_output() {
    for (lang, code, writes) in [
        (
            "js",
            "const pond = `http://pond`; console.log(pond);\nconst flock = 3;",
            true,
        ),
        (
            "js",
            "const flock = \"it's\".split(/'/).length; console.log('a');",
            true,
        ),
        (
            "js",
            "const flock = 'a//b'.split(/\\/\\//); console.log(flock);",
            true,
        ),
        (
            "js",
            "const flock = `${`a` + `//`}`; console.log(flock);",
            true,
        ),
        (
            "js",
            "const geese = 8, flock = geese / 2 / 2; // console.log(flock)",
            false,
        ),
        ("js", "const flock = `console.log(3)`;", false),
        ("python", "geese = '#'; print(geese)\nflock = 3", true),
        ("python", "flock = 'print(3)'", false),
        ("python", "flock = \"\"\"\nprint('3')\n\"\"\"", false),
    ] {
        let task = format!("What does flock hold at the end?\n```{lang}\n{code}\n```");
        let expected = if writes {
            Show::Output
        } else {
            Show::Value("flock".to_owned())
        };
        assert_eq!(held(&task).unwrap().subject(), Some(expected), "{task}");
    }
}

#[test]
fn a_second_program_inside_the_words_gives_up_none() {
    let task = |words: &str| {
        format!(
            "What does this Python code print?\n```python\nkites = 3\nprint(kites)\n```\n{words}"
        )
    };
    for words in [
        "Here is a second version: print(4)",
        "`print(4)`",
        "And what about `print(max(kites, 8))` here?",
    ] {
        assert!(held(&task(words)).is_none(), "{words}");
    }
    // A call of the program itself, no call at all, or an edit.
    for words in [
        "The last call is `print( kites )`.",
        "Give what print() writes.",
        "What would it be if the last line were `print(kites * 2)`?",
    ] {
        assert!(held(&task(words)).is_some(), "{words}");
    }
    let query =
        "What does this SQLite query return?\n```sql\nSELECT 3;\n```\nAnd this one: `SELECT 4;`";
    assert!(held(query).is_none());
}

#[test]
fn a_value_that_json_cannot_show_is_no_answer() {
    let run = |lang: &str, code: &str| {
        let program = held(&format!("What is the result?\n```{lang}\n{code}\n```")).unwrap();
        program.run(&program.code, &program.subject().unwrap())
    };
    for code in [
        "const kites = new Set([1, 2]);\nkites",
        "const kites = new Map([[1, 2]]);\n[kites]",
        "const kites = async () => 3;\nkites()",
        "const kites = [NaN];\nkites",
        "const kites = [3, undefined];\nkites",
        "const kites = [1, , 2];\nkites",
        "const kites = { far: -0 };\nkites",
        "const kites = { fly() {} };\nkites",
    ] {
        assert_eq!(run("js", code), Err(super::vm::Fault::NoAnswer), "{code}");
    }
    for (lang, code, expected) in [
        ("js", "const kites = {};\nkites", "{}"),
        (
            "js",
            "const kites = { far: [1.5, null, true, 'x'] };\nkites",
            r#"{"far":[1.5,null,true,"x"]}"#,
        ),
        // A tuple without brackets, and a program with a `json` of its own.
        (
            "python",
            "kites = [4, 9, 2]\nmax(kites), min(kites)",
            "[9, 2]",
        ),
        ("python", "kites = [4, 9]\nmax(kites) # last", "9"),
        ("python", "json = [3]\njson", "[3]"),
    ] {
        assert_eq!(run(lang, code).as_deref(), Ok(expected), "{code}");
    }
}

#[test]
fn a_format_string_in_a_variable_is_declined() {
    let ask = |code: &str| {
        solve(&format!(
            "What does this JavaScript code print? Output only.\n```js\n{code}\n```"
        ))
        .map(|p| p.1)
    };
    assert_eq!(ask("const f = '%d';\nconsole.log(f, 3);"), None);
    assert_eq!(ask("const f = '5%% of';\nconsole.log(f, 3);"), None);
    let whole = "What does this JavaScript code print? Output only.\n```js\nconst f = '%d';\nconsole.log(f, 3);\n```";
    assert_eq!(crate::harness::plan(whole).answer, None);
    // Without a second argument, or behind the first, Node prints it as it is.
    assert_eq!(
        ask("const f = 'a%d';\nconsole.log(f);").as_deref(),
        Some("a%d")
    );
    assert_eq!(
        ask("const f = 'a%d';\nconsole.log(3, f);").as_deref(),
        Some("3 a%d")
    );
}

#[test]
fn a_broken_text_is_read_without_harm() {
    for js in [true, false] {
        for part in [
            "'\\é",
            "`${é",
            "`${`${",
            "/[é/",
            "/*é",
            "é//",
            "\"\"\"é",
            "x = '\\",
            "}`)]é",
            "{(é",
            "\\é'",
            "=> {é",
            "class é {",
            "let é = 1, b",
            "a = b = ('é",
            "`\\",
        ] {
            for code in [
                part.to_owned(),
                format!("{part}\n{part}{part}"),
                format!("n = 1;{part} n = 2"),
            ] {
                assert_eq!(super::settled::bare(&code, js).len(), code.len(), "{code}");
                super::settled::settled(&code, js);
            }
        }
    }
}

#[test]
fn a_description_may_stand_beside_a_program_but_a_change_may_not() {
    let code = "total = 0\nfor side in (6, 2, 9):\n    total += side\nprint(total, side)";
    let ask = |note: &str| {
        solve(&format!(
            "{note}\n\nWhat does this Python 3 program print? Exact output only.\n\n```python\n{code}\n```"
        ))
    };
    for note in [
        "Loops and sums.",
        "Loop handling in Python 3 again...",
        "Every parcel goes onto the scale that stands nearest the door.",
    ] {
        assert_eq!(ask(note), Some(("python", "17 9".to_owned())), "{note}");
    }
    for note in [
        "Our linter has now turned the += in the loop into -=.",
        "On my side the tuple holds another number.",
        "We never get to the third number.",
        "We only run the loop for the six.",
        "The porter typed a nine for a two.",
    ] {
        assert_eq!(ask(note), None, "{note}");
    }
}
