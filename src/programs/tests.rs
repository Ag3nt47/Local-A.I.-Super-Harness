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
        // A module mention that is neither an import nor a supported call.
        "What does this Python 3 code print? Reply with the printed line only.\nimport heapq\nprint(heapq.merge([1], [2]))",
        // No stated reply form.
        "Here is a Python 3 loop that prints a total.\nprint(sum(range(4)))",
    ] {
        assert_eq!(solve(task), None, "{task}");
    }
}
