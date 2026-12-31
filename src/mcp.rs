//! `lash mcp`: the exact tools and the sandbox for any program that speaks
//! the Model Context Protocol, over its standard input and output. One
//! JSON-RPC message per line each way, answered in order. It reads no files,
//! opens no connection and calls no model.
use crate::harness::{self, pattern::Regex, Language, Plan};
use serde_json::{json, Value};
use std::io::{self, BufRead, Read, Write};
use std::panic;
use std::sync::LazyLock;

/// The revisions of the protocol spoken here. They are dates, so they compare
/// as text, and each has what the earlier ones brought.
const REVISIONS: [&str; 4] = [OLDEST, HINTS, STRUCTURE, NEWEST];
const OLDEST: &str = "2024-11-05";
/// Brought hints about what a tool does.
const HINTS: &str = "2025-03-26";
/// The only revision in which one line may hold several messages.
const BATCHES: &str = HINTS;
/// Brought titles and structured output.
const STRUCTURE: &str = "2025-06-18";
/// Lets an error leave out an id that could not be read. Until then it is
/// null, as JSON-RPC has it. The schemas of those revisions have no form for
/// such an error at all.
const NEWEST: &str = "2025-11-25";

const PARSE_ERROR: i32 = -32700;
const INVALID_REQUEST: i32 = -32600;
const METHOD_NOT_FOUND: i32 = -32601;
const INVALID_PARAMS: i32 = -32602;

/// The longest line, in bytes. That is far more than any tool takes, so that
/// the tool can say what is too long about its text.
const LINE: u64 = 1 << 20;
/// The longest question, in bytes, that all of the engine's tools look at.
const QUESTION: usize = 4096;
/// What the sandbox accepts: the longest program and the longest output, in
/// bytes, and the most SQL statements before the last one.
const PROGRAM: usize = 4352;
const OUTPUT: usize = 1024;
const STATEMENTS: usize = 32;

const INSTRUCTIONS: &str = "Pass questions with numbers, dates or logic to solve, word for word, and give its answer unchanged. When it has none, write a short program for run_python instead of calculating yourself.";
/// Never an error: the model is meant to go on by itself.
const DECLINED: &str = "No exact tool answers this question, so answer it yourself.\nIf it needs a calculation, write that as a program for run_python.";

/// Never an error either. A shorter question may well have an answer.
const TOO_LONG: &str = "The question is longer than 4096 bytes, and most exact tools read no further.\nSend only the part to compute, with every number it needs.";

/// Said after an output that the sandbox cannot vouch for.
const UNSURE: &str = "Real Python may print something else, for example where the order of a set shows, or where an error was caught that only the sandbox raises.\nTo be sure, sort the set with sorted() or take out the try block, and run it again.";

const INFINITE: &str = "The result holds an infinite number, and a JSON list has no form for it.\nKeep the numbers below 1e308, or leave that row out.";

/// Said of a program that leaves no room for the one that would watch it.
const UNSEEN: &str = "The program failed, and it is too long to find out why.\nSend a shorter one, or run its parts one by one.";

/// Something a model can call. Each takes one text, which leaves a small
/// model nothing to arrange.
struct Tool {
    name: &'static str,
    title: &'static str,
    /// One sentence. The example makes the second.
    about: &'static str,
    example: &'static str,
    argument: &'static str,
    /// What belongs in the argument.
    holds: &'static str,
    /// What the text is written in. A question for the engine has none.
    language: Option<Language>,
}

const TOOLS: [Tool; 4] = [
    Tool {
        name: "solve",
        title: "Solve exactly",
        about: "Computes the exact answer to a question about numbers, percentages, units, dates, times, schedules, logic or the output of a program, or says that it cannot.",
        example: r#"{"question": "What is 17.5% of 360?"}"#,
        argument: "question",
        holds: "The whole question, word for word, with every number and the form of the answer.",
        language: None,
    },
    Tool {
        name: "run_python",
        title: "Run Python",
        about: "Runs a Python program and returns what it prints, for calculations, counting, sorting or text work.",
        example: r#"{"code": "print(sum(n * n for n in range(1, 11)))"}"#,
        argument: "code",
        holds: "The whole program. It must print its result. math, re, json, itertools, collections, functools, decimal and statistics work. Files, network, input, dates, clock and random numbers do not. Keep it under 4,000 characters, 100,000 loop steps and 1,000 characters of output.",
        language: Some(Language::Python),
    },
    Tool {
        name: "run_javascript",
        title: "Run JavaScript",
        about: "Runs a JavaScript program and returns what console.log prints.",
        example: r#"{"code": "console.log([3, 1, 2].sort().join(' '))"}"#,
        argument: "code",
        holds: "The whole program. console.log takes text and numbers, so wrap lists and objects in JSON.stringify. There are no modules, files, network, dates, timers or random numbers. Keep it under 4,000 characters, 100,000 loop steps and 1,000 characters of output.",
        language: Some(Language::JavaScript),
    },
    Tool {
        name: "run_sql",
        title: "Run SQL",
        about: "Runs SQLite statements in an empty database and returns the one column of the last SELECT as a JSON list.",
        example: r#"{"query": "CREATE TABLE t(n); INSERT INTO t VALUES (3), (4); SELECT sum(n) FROM t"}"#,
        argument: "query",
        holds: "All statements, separated by semicolons. Create and fill the tables first, and end with a SELECT of one column. Join several columns with ||.",
        language: Some(Language::Sql),
    },
];

/// An error of the protocol, for the host. What a model should read and act
/// on is a tool result instead.
struct Fault(i32, String);

/// Answers until the input ends. A line that is no message gets an error, and
/// the next one is read as if nothing had happened.
pub fn serve(mut input: impl BufRead, mut output: impl Write) -> io::Result<()> {
    let mut session = Session { revision: OLDEST };
    let mut line = Vec::new();
    while next_line(&mut input, &mut line)? {
        let reply = if whole(&line) {
            session.line(&line)
        } else {
            let mut outline = Outline::default();
            outline.add(&line);
            while !whole(&line) && next_line(&mut input, &mut line)? {
                outline.add(&line);
            }
            let why = format!("The message is longer than {LINE} bytes. Send a shorter one.");
            session.refuse(&outline, Fault(INVALID_REQUEST, why))
        };
        if let Some(reply) = reply {
            writeln!(output, "{reply}")?;
            output.flush()?;
        }
    }
    Ok(())
}

/// Read a line, or as much of it as may be kept. False when the input ended.
fn next_line(input: &mut impl BufRead, line: &mut Vec<u8>) -> io::Result<bool> {
    line.clear();
    Ok(input.by_ref().take(LINE + 1).read_until(b'\n', line)? > 0)
}

fn whole(line: &[u8]) -> bool {
    line.len() as u64 <= LINE || line.ends_with(b"\n")
}

/// The top level of a message, with everything nested left out. It is what
/// remains of a line that is too long or too broken to read. Hosts wait for
/// an answer by the id of their request, and that stands at the top level,
/// before or after the parameters.
#[derive(Default)]
struct Outline {
    text: Vec<u8>,
    depth: usize,
    quoted: bool,
    escaped: bool,
}

impl Outline {
    fn add(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            let outer = self.depth < 2;
            match byte {
                _ if self.escaped => self.escaped = false,
                b'\\' if self.quoted => self.escaped = true,
                b'"' => self.quoted = !self.quoted,
                _ if self.quoted => {}
                b'{' | b'[' => self.depth += 1,
                b'}' | b']' => self.depth = self.depth.saturating_sub(1),
                _ => {}
            }
            if (outer || self.depth < 2) && self.text.len() < 4096 {
                self.text.push(byte);
            }
        }
    }

    fn message(&self) -> Value {
        serde_json::from_slice(&self.text).unwrap_or_default()
    }
}

enum Message<'a> {
    Request {
        id: &'a Value,
        method: &'a str,
        params: &'a Value,
    },
    /// A notification, or the reply to a request that was never sent.
    Silent,
    /// The id, if that much could be read, and what is wrong.
    Invalid(Option<&'a Value>, &'static str),
}

impl<'a> Message<'a> {
    fn read(message: &'a Value) -> Self {
        let has = |field: &str| message.get(field).is_some();
        let id = &message["id"];
        let id = Some(id).filter(|id| id.is_string() || integer(id));
        let invalid = |why| Self::Invalid(id, why);
        if !message.is_object() {
            return invalid("A message must be an object.");
        }
        if !has("method") && (has("result") || has("error")) {
            return Self::Silent;
        }
        if message["jsonrpc"] != "2.0" {
            return invalid("\"jsonrpc\" must be \"2.0\".");
        }
        if has("id") && id.is_none() {
            return invalid("\"id\" must be a string or an integer.");
        }
        let params = &message["params"];
        if !(params.is_object() || params.is_null()) {
            return invalid("\"params\" must be an object.");
        }
        match (message["method"].as_str(), id) {
            (None, _) => invalid("\"method\" must be a string."),
            (Some(_), None) => Self::Silent,
            (Some(method), Some(id)) => Self::Request { id, method, params },
        }
    }
}

/// Some languages write whole numbers as 7.0, and the schemas count that as an
/// integer. Beyond 2^53 a float may have lost digits, so the reply could carry
/// another id than the request.
fn integer(id: &Value) -> bool {
    let whole = |id: f64| id.fract() == 0.0 && id.abs() <= 9_007_199_254_740_992.0;
    id.is_i64() || id.is_u64() || id.as_f64().is_some_and(whole)
}

struct Session {
    /// The revision agreed on. Whoever skips that step gets the oldest forms.
    revision: &'static str,
}

impl Session {
    /// The reply to one line, if it gets one.
    fn line(&mut self, line: &[u8]) -> Option<Value> {
        if line.trim_ascii().is_empty() {
            return None;
        }
        match serde_json::from_slice(line) {
            Ok(Value::Array(batch)) => self.batch(&batch),
            Ok(message) => self.message(&message),
            Err(error) => {
                let mut outline = Outline::default();
                outline.add(line);
                self.refuse(&outline, Fault(PARSE_ERROR, format!("Not JSON: {error}.")))
            }
        }
    }

    fn batch(&mut self, batch: &[Value]) -> Option<Value> {
        if self.revision != BATCHES || batch.is_empty() {
            let why = "Send one message per line, not a list of them.";
            return Some(self.error(None, Fault(INVALID_REQUEST, why.into())));
        }
        let replies: Vec<Value> = batch.iter().filter_map(|m| self.message(m)).collect();
        (!replies.is_empty()).then(|| replies.into())
    }

    fn message(&mut self, message: &Value) -> Option<Value> {
        let (id, answer) = match Message::read(message) {
            Message::Silent => return None,
            Message::Invalid(id, why) => (id, Err(Fault(INVALID_REQUEST, why.into()))),
            Message::Request { id, method, params } => (Some(id), self.answer(method, params)),
        };
        Some(match answer {
            Ok(result) => json!({"jsonrpc": "2.0", "id": id, "result": result}),
            Err(fault) => self.error(id, fault),
        })
    }

    /// Turn down a line that was not read whole, by its id where that can be
    /// told, so that no host waits for an answer that never comes.
    fn refuse(&self, outline: &Outline, fault: Fault) -> Option<Value> {
        let message = outline.message();
        match Message::read(&message) {
            Message::Request { id, .. } => Some(self.error(Some(id), fault)),
            Message::Invalid(id, _) => Some(self.error(id, fault)),
            // Whatever is not JSON is no notification either.
            Message::Silent => (fault.0 == PARSE_ERROR).then(|| self.error(None, fault)),
        }
    }

    fn error(&self, id: Option<&Value>, Fault(code, message): Fault) -> Value {
        let error = json!({"code": code, "message": message});
        if id.is_none() && self.revision >= NEWEST {
            return json!({"jsonrpc": "2.0", "error": error});
        }
        json!({"jsonrpc": "2.0", "id": id, "error": error})
    }

    fn answer(&mut self, method: &str, params: &Value) -> Result<Value, Fault> {
        match method {
            "initialize" => self.initialize(params),
            "ping" => Ok(json!({})),
            "tools/list" => self.list(params),
            "tools/call" => self.call(params),
            _ => {
                let why = format!("Method not found: {}", clip(method));
                Err(Fault(METHOD_NOT_FOUND, why))
            }
        }
    }

    /// Agree on a revision: the one the client asks for, or else the newest.
    fn initialize(&mut self, params: &Value) -> Result<Value, Fault> {
        let Some(asked) = params["protocolVersion"].as_str() else {
            let why = "\"protocolVersion\" must be a string.";
            return Err(Fault(INVALID_PARAMS, why.into()));
        };
        self.revision = REVISIONS
            .into_iter()
            .find(|revision| *revision == asked)
            .unwrap_or(NEWEST);
        let mut server = json!({"name": "switchblade", "version": crate::VERSION});
        if self.revision >= STRUCTURE {
            server["title"] = "SwitchBlade".into();
        }
        Ok(json!({
            "protocolVersion": self.revision,
            "capabilities": {"tools": {"listChanged": false}},
            "serverInfo": server,
            "instructions": INSTRUCTIONS,
        }))
    }

    fn list(&self, params: &Value) -> Result<Value, Fault> {
        // All tools fit on one page, so no cursor was ever handed out.
        if params["cursor"].as_str().is_some_and(|c| !c.is_empty()) {
            return Err(Fault(INVALID_PARAMS, "There is no such page.".into()));
        }
        let tools: Vec<Value> = TOOLS.iter().map(|tool| self.describe(tool)).collect();
        Ok(json!({"tools": tools}))
    }

    fn describe(&self, tool: &Tool) -> Value {
        let mut listed = json!({
            "name": tool.name,
            "description": format!("{} Example: {}", tool.about, tool.example),
            "inputSchema": {
                "type": "object",
                "properties": {tool.argument: {"type": "string", "description": tool.holds}},
                "required": [tool.argument],
            },
        });
        if self.revision >= HINTS {
            listed["annotations"] = json!({"readOnlyHint": true, "openWorldHint": false});
        }
        if self.revision >= STRUCTURE {
            listed["title"] = tool.title.into();
            if tool.language.is_none() {
                listed["outputSchema"] = json!({
                    "type": "object",
                    "properties": {
                        "solved": {"type": "boolean"},
                        "answer": {"type": "string", "description": "The exact answer"},
                        "route": {"type": "string", "description": "The tool that computed it"},
                        "note": {"type": "string", "description": "What to do without an answer"},
                    },
                    "required": ["solved"],
                });
            }
        }
        listed
    }

    fn call(&self, params: &Value) -> Result<Value, Fault> {
        let name = params["name"].as_str().unwrap_or_default();
        let Some(tool) = TOOLS.iter().find(|tool| tool.name == name) else {
            let (name, names) = (clip(name), TOOLS.map(|tool| tool.name).join(", "));
            let why = format!("There is no tool {name:?}. The tools are {names}.");
            return Err(Fault(INVALID_PARAMS, why));
        };
        let arguments = &params["arguments"];
        if !(arguments.is_object() || arguments.is_null()) {
            let why = "\"arguments\" must be an object.";
            return Err(Fault(INVALID_PARAMS, why.into()));
        }
        let text = arguments[tool.argument].as_str().map(str::trim_end);
        let Some(text) = text.filter(|text| !text.is_empty()) else {
            let Tool {
                argument, example, ..
            } = tool;
            let why = format!(
                "{name} needs \"{argument}\", a string that is not empty.\nExample: {example}"
            );
            return Ok(result(&[&why], true));
        };
        let Some(language) = tool.language else {
            return Ok(self.solve(text));
        };
        Ok(run(language, unfenced(text)))
    }

    /// The answer stands alone in the first text, for hosts that show no more
    /// than that. The structured form says everything as well, for hosts that
    /// show a model nothing else.
    fn solve(&self, question: &str) -> Value {
        let (mut answer, structured) = match exact(harness::plan, question) {
            Some((route, answer)) => (
                result(&[&answer, &format!("route: {route}")], false),
                json!({"solved": true, "answer": answer, "route": route}),
            ),
            None => {
                let long = question.trim().len() > QUESTION;
                let note = if long { TOO_LONG } else { DECLINED };
                (
                    result(&[note], false),
                    json!({"solved": false, "note": note}),
                )
            }
        };
        if self.revision >= STRUCTURE {
            answer["structuredContent"] = structured;
        }
        answer
    }
}

fn result(texts: &[&str], failed: bool) -> Value {
    let content: Vec<Value> = texts
        .iter()
        .map(|text| json!({"type": "text", "text": text}))
        .collect();
    json!({"content": content, "isError": failed})
}

/// What the engine computes for a question, after the route it took. The
/// server has to outlive a question that trips one of the many readers behind
/// `plan`, and such a question has no exact answer.
fn exact(plan: fn(&str) -> Plan, question: &str) -> Option<(&'static str, String)> {
    if harness::python_command(question) {
        // The engine runs these as they are. Here only a sure output counts.
        let (command, code) = question.trim_start().split_once('\n')?;
        let literal = command.trim_end().ends_with(" literal");
        return harness::run_exactly(code, literal).map(|answer| ("python", answer));
    }
    let plan = panic::catch_unwind(|| plan(question)).ok()?;
    Some((plan.route, plan.answer?))
}

/// The result of a program. Python alone has things that the sandbox gets
/// through but may do in another way than the real one.
fn run(language: Language, code: &str) -> Value {
    if language == Language::Python {
        if let Some(output) = harness::run_exactly(code, false) {
            return result(&[&output], false);
        }
    }
    let output = match language {
        Language::Python => harness::run_doubtfully(code),
        _ => harness::run_code(language, code),
    };
    match (language, output) {
        (_, None) => result(&[&cause(language, code)], true),
        (Language::Python, Some(output)) => result(&[&output, UNSURE], false),
        (Language::Sql, Some(rows)) if serde_json::from_str::<Value>(&rows).is_err() => {
            result(&[INFINITE], true)
        }
        (_, Some(output)) => result(&[&output], false),
    }
}

/// A program without the code fence that small models like to put around it.
/// Nothing that starts with one could run.
fn unfenced(text: &str) -> &str {
    let fenced = text.trim_start().strip_prefix("```");
    let Some((_, body)) = fenced.and_then(|rest| rest.split_once('\n')) else {
        return text;
    };
    body.strip_suffix("```").unwrap_or(body).trim_end()
}

/// Enough of a text to recognize it, on one line.
fn clip(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    let line = words.join(" ");
    let short: String = line.chars().take(120).collect();
    if short.len() < line.len() {
        short + "..."
    } else {
        short
    }
}

/// Why a program gave nothing back, in at most two lines: what happened, and
/// what to change. The guests return only output, so the program runs again
/// inside one of ours, which reports how it ends.
fn cause(language: Language, code: &str) -> String {
    if code.len() > PROGRAM {
        let size = code.len();
        return format!("The program has {size} bytes, and the sandbox takes {PROGRAM}.\nSend a shorter one, without comments.");
    }
    match language {
        Language::Python => python(code),
        Language::JavaScript => javascript(code),
        Language::Sql => sql(code),
    }
}

/// What a program that was watched to its end did wrong. The report is the
/// error that stopped it, or else how many characters it printed.
fn ended(report: &str, print: &str, advice: &str) -> String {
    match report.parse::<usize>() {
        Err(_) => {
            let error = report.lines().next().unwrap_or_default();
            let error = error.trim_end_matches([' ', ':', '.']);
            format!("The program stopped with {error}.\n{advice}")
        }
        // A line break alone is no output either.
        Ok(0 | 1) => format!("The program printed nothing.\nPrint the result with {print}."),
        Ok(_) => format!("The program took too long, or its output is not plain text of at most {OUTPUT} bytes.\nDo less work, and print only the result."),
    }
}

/// The names that `python-vm/src/guard.rs` refuses where they stand for
/// something, rather than in a text or a comment.
static REFUSED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"\b(?:random|uuid|time|datetime|secrets|os|sys|hash|id|open|exec|eval|__import__|input)\b",
    )
    .expect("a fixed pattern")
});
/// Import statements up to the end of a line, which prose in a text seldom has.
static IMPORT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^[ \t]*(?:from[ \t]+([\w.]+)[ \t]+import\b|import[ \t]+([\w.]+(?:[ \t]*,[ \t]*[\w.]+)*)[ \t]*(?:\r?$|[;#]|as\b))")
        .expect("a fixed pattern")
});

/// The names that the sandbox's Python knows by itself, and its keywords.
const KNOWN: &str = "ArithmeticError AssertionError AttributeError BaseException BlockingIOError Ellipsis EnvironmentError Exception False FileExistsError FileNotFoundError IOError ImportError IndexError IsADirectoryError KeyError KeyboardInterrupt LookupError MemoryError ModuleNotFoundError NameError None NotADirectoryError NotImplemented NotImplementedError OSError OverflowError PermissionError RecursionError RuntimeError StopIteration SyntaxError SystemExit TimeoutError True TypeError UnboundLocalError UnicodeDecodeError UnicodeEncodeError ValueError ZeroDivisionError abs all any ascii bin bool bytes callable chr classmethod complex delattr dict divmod enumerate filter float format frozenset getattr hasattr hex int isinstance issubclass iter len list locals map max min next object oct ord pow print property range repr reversed round set setattr slice sorted staticmethod str sum super tuple type zip __name__ and as assert async await break class continue def del elif else except finally for from global if import in is lambda nonlocal not or pass raise return try while with yield";
static NAME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b[^\W\d]\w*").expect("a fixed pattern"));

/// The first name that a program reads without having it. The sandbox stops
/// there without a word. Where a value for some names lets the program go on,
/// the last of the fewest names that do so is the missing one.
fn undefined(code: &str, goes_on: impl Fn(&[&str]) -> bool) -> Option<&str> {
    let mut names: Vec<&str> = Vec::new();
    for word in NAME.find_iter(code).map(|word| word.as_str()) {
        let known = KNOWN.split(' ').any(|known| known == word) || REFUSED.is_match(word);
        if !known && !names.contains(&word) {
            names.push(word);
        }
    }
    if names.is_empty() || !goes_on(&names) {
        return None;
    }
    let counts: Vec<usize> = (1..names.len()).collect();
    Some(names[counts.partition_point(|&count| !goes_on(&names[..count]))])
}

fn python(code: &str) -> String {
    let run = harness::run_doubtfully;
    let indented = |code: &str| code.replace('\n', "\n ");
    // This one has to come first, which it cannot do inside another program.
    let code = &code.replace("from __future__ import annotations", "");
    let watched = format!(
        "_say = print
_end = 'SyntaxError: return outside a function'
_size = 0
def print(*texts, sep=' ', end='\\n', **rest):
 global _size
 _text = sep.join([str(text) for text in texts]) + end
 if [1 for _rest in _text.split(' at 0x')[1:] if _rest.lstrip('0123456789abcdef')[:1] == '>']: raise TypeError('it printed a function or an object without __repr__')
 _size += len(_text)
 if _size > {OUTPUT}: raise OverflowError('it printed more than {OUTPUT} characters')
try:
 {}
 pass
except BaseException as error:
 _end = type(error).__name__ + ': ' + str(error)[:300]
else:
 _end = _size
finally:
 _say(_end)",
        indented(code)
    );
    if watched.len() > PROGRAM {
        return UNSEEN.into();
    }
    if let Some(report) = run(&watched) {
        return ended(&report, "print()", "Correct that and run it again.");
    }
    let missing = IMPORT
        .captures_iter(code)
        .filter_map(|c| c.get(1).or(c.get(2)))
        .flat_map(|modules| modules.as_str().split(','))
        .map(str::trim)
        .find(|module| run(&format!("import {module}\nprint(0)")).is_none());
    if let Some(module) = missing {
        return format!("The sandbox has no module {module}.\nWrite the program without it. math, re, json, itertools, collections, functools, decimal and statistics work.");
    }
    let readable =
        |code: &str| run(&format!("if 0:\n {}\n pass\nprint(0)", indented(code))).is_some();
    if readable(code) {
        let with = |names: &[&str]| format!("{}=0\n{watched}", names.join("="));
        if let Some(name) = undefined(code, |names| run(&with(names)).is_some()) {
            return format!("The name {name} is not defined.\nDefine or import it first, or correct its spelling.");
        }
        return "The program did not get to its end. It needs too much time or memory, or something that the sandbox lacks.\nDo less work in fewer loop steps, with simpler means.".into();
    }
    // Renaming tells a name from the same word in a text or a comment.
    let readable_with = |kept: &str| {
        readable(&REFUSED.replace_all(code, |found: &regex::Captures| {
            let end = if &found[0] == kept { "" } else { "_" };
            format!("{}{end}", &found[0])
        }))
    };
    if !readable_with("") {
        return "Python cannot read this program, so it has a syntax error.\nCheck its brackets, quotes, colons and indentation, and send only code.".into();
    }
    let mut names: Vec<&str> = REFUSED.find_iter(code).map(|m| m.as_str()).collect();
    names.sort_unstable();
    names.dedup();
    names.retain(|name| !readable_with(name));
    format!("The sandbox refuses any use of {}.\nThere are no files, input, clock or random numbers, so write the values into the program. A variable needs another name.", names.join(" and "))
}

fn javascript(code: &str) -> String {
    let watched = format!(
        "let $size = 0;
const $say = console.log;
{{
 const console = {{ log(...texts) {{
  if (texts.some(text => text !== null && /object|function/.test(typeof text)))
   throw new TypeError('console.log takes only text and numbers, so use JSON.stringify');
  $size += texts.map(String).join(' ').length + 1;
  if ($size > {OUTPUT}) throw new RangeError('it printed more than {OUTPUT} characters');
 }} }};
 try {{
  eval({});
  $say($size);
 }} catch ($error) {{
  const $line = /<input>:(\\d+)/.exec($error && $error.stack);
  $say(String($error).slice(0, 300) + ($line ? ' on line ' + $line[1] : ''));
 }}
}}",
        Value::from(code)
    );
    if watched.len() > PROGRAM {
        return UNSEEN.into();
    }
    match harness::run_code(Language::JavaScript, &watched) {
        Some(report) => ended(&report, "console.log()", "Correct that. There are no modules, files, timers, dates, random numbers or await outside a function."),
        None => "The program did not get to its end. A loop or a recursion went on for too long, or a promise failed.\nDo less work, and catch every error.".into(),
    }
}

/// The statements of a script. A semicolon in a text, a name or a comment ends
/// none.
fn statements(script: &str) -> Vec<&str> {
    let (mut all, mut start, mut at) = (Vec::new(), 0, 0);
    while let Some(found) = script[at..].find([';', '\'', '"', '`', '[', '-', '/']) {
        at += found;
        let rest = &script[at..];
        let (open, close) = match rest.as_bytes() {
            [b';', ..] => {
                all.push(&script[start..at]);
                (start, at) = (at + 1, at + 1);
                continue;
            }
            [b'-', b'-', ..] => ("--", "\n"),
            [b'/', b'*', ..] => ("/*", "*/"),
            [b'[', ..] => ("[", "]"),
            [b'-' | b'/', ..] => {
                at += 1;
                continue;
            }
            _ => (&rest[..1], &rest[..1]),
        };
        let inside = &rest[open.len()..];
        at = match inside.find(close) {
            Some(end) => at + open.len() + end + close.len(),
            None => script.len(),
        };
    }
    all.push(&script[start..]);
    all.retain(|statement| !statement.trim().is_empty());
    all.iter().map(|statement| statement.trim()).collect()
}

/// Whether nothing but comments is left of a statement.
fn comment(mut text: &str) -> bool {
    loop {
        let (rest, close) = match (text.strip_prefix("--"), text.strip_prefix("/*")) {
            (Some(rest), _) => (rest, "\n"),
            (_, Some(rest)) => (rest, "*/"),
            _ => return text.is_empty(),
        };
        text = rest
            .split_once(close)
            .map_or("", |(_, after)| after)
            .trim_start();
    }
}

fn sql(script: &str) -> String {
    let all = statements(script);
    let Some((last, before)) = all.split_last() else {
        return "There is no statement.\nEnd with a SELECT of one column.".into();
    };
    if comment(last) {
        return "A comment follows the last semicolon.\nRemove it, so that the script ends with a SELECT.".into();
    }
    if before.len() > STATEMENTS {
        return format!("At most {STATEMENTS} statements may come before the last one.\nInsert several rows with one INSERT.");
    }
    let counted = format!("SELECT count(*) FROM (\n{last}\n)");
    let single = format!("SELECT count(*) FROM (SELECT 1 UNION ALL SELECT * FROM (\n{last}\n))");
    let with = |count: usize, last: &str| [&before[..count], &[last]].concat().join("\n;\n");
    if with(before.len(), &single).len() > PROGRAM {
        return UNSEEN.into();
    }
    let runs = |count, last| harness::run_code(Language::Sql, &with(count, last)).is_some();
    // Halving finds the first bad statement in a few runs.
    let counts: Vec<usize> = (1..=before.len()).collect();
    let good = counts.partition_point(|&count| runs(count, "SELECT 1"));
    if let Some(bad) = before.get(good) {
        return format!("This statement failed: {}\nBefore the last SELECT, only CREATE TABLE, CREATE VIEW, INSERT, UPDATE and DELETE work.", clip(bad));
    }
    if !runs(before.len(), &counted) {
        return format!("The last statement failed or took too long: {}\nIt must be a SELECT from tables made before it. There are no date, random, printf or JSON functions.", clip(last));
    }
    if !runs(before.len(), &single) {
        return "The last SELECT gives several columns, and only one comes back.\nJoin them, for example name || ': ' || total.".into();
    }
    format!("The result has more than 128 rows or {OUTPUT} bytes, or a line break in a text.\nAdd LIMIT, or count and sum instead.")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn talk(input: impl AsRef<[u8]>) -> Vec<String> {
        let mut out = Vec::new();
        serve(input.as_ref(), &mut out).unwrap();
        let text = String::from_utf8(out).unwrap();
        text.lines().map(str::to_owned).collect()
    }

    /// The first two lines of a client.
    fn hello(revision: &str) -> String {
        let params = json!({"protocolVersion": revision, "capabilities": {}, "clientInfo": {"name": "host", "version": "1"}});
        let first = json!({"method": "initialize", "params": params, "jsonrpc": "2.0", "id": 0});
        format!("{first}\n{{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}}\n")
    }

    /// What follows the handshake, as text.
    fn after(revision: &str, lines: &str) -> Vec<String> {
        let mut out = talk(hello(revision) + lines);
        assert!(out[0].contains(&format!("\"protocolVersion\":\"{revision}\"")));
        out.remove(0);
        out
    }

    fn call(revision: &str, tool: &str, argument: &str, text: &str) -> Value {
        let params = json!({"name": tool, "arguments": {argument: text}});
        let line = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": params});
        let out = after(revision, &format!("{line}\n"));
        assert_eq!(out.len(), 1);
        let mut reply: Value = serde_json::from_str(&out[0]).unwrap();
        assert_eq!(
            (&reply["jsonrpc"], &reply["id"]),
            (&json!("2.0"), &json!(1))
        );
        reply["result"].take()
    }

    fn run(tool: &str, code: &str) -> (bool, String) {
        let argument = TOOLS.iter().find(|t| t.name == tool).unwrap().argument;
        let result = call(NEWEST, tool, argument, code);
        let text = result["content"][0]["text"].as_str().unwrap().to_owned();
        assert_eq!(result["content"].as_array().unwrap().len(), 1);
        (result["isError"] == false, text)
    }

    #[test]
    fn the_handshake_follows_the_revision_the_client_asks_for() {
        for (revision, title) in [
            ("2024-11-05", ""),
            ("2025-03-26", ""),
            ("2025-06-18", r#","title":"SwitchBlade""#),
            ("2025-11-25", r#","title":"SwitchBlade""#),
        ] {
            let ping = r#"{"jsonrpc":"2.0","id":"p-1","method":"ping"}"#;
            let version = crate::VERSION;
            assert_eq!(
                talk(format!("{}{ping}\n", hello(revision))),
                [
                    format!(
                        r#"{{"jsonrpc":"2.0","id":0,"result":{{"protocolVersion":"{revision}","capabilities":{{"tools":{{"listChanged":false}}}},"serverInfo":{{"name":"switchblade","version":"{version}"{title}}},"instructions":"{INSTRUCTIONS}"}}}}"#
                    ),
                    r#"{"jsonrpc":"2.0","id":"p-1","result":{}}"#.into(),
                ]
            );
        }
        for unknown in ["2026-07-28", "1.0", ""] {
            let out = talk(hello(unknown));
            assert!(out[0].contains(r#""protocolVersion":"2025-11-25""#));
            assert_eq!(out.len(), 1);
        }
    }

    #[test]
    fn each_revision_lists_only_what_it_defines() {
        let list = r#"{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{"cursor":null}}"#;
        let tools = |revision| -> Vec<Value> {
            let reply: Value = serde_json::from_str(&after(revision, list)[0]).unwrap();
            assert_eq!(reply["result"].as_object().unwrap().len(), 1);
            reply["result"]["tools"].as_array().unwrap().clone()
        };
        let plain = json!({
            "name": "run_sql",
            "description": "Runs SQLite statements in an empty database and returns the one column of the last SELECT as a JSON list. Example: {\"query\": \"CREATE TABLE t(n); INSERT INTO t VALUES (3), (4); SELECT sum(n) FROM t\"}",
            "inputSchema": {
                "type": "object",
                "properties": {"query": {"type": "string", "description": TOOLS[3].holds}},
                "required": ["query"],
            },
        });
        assert_eq!(tools(OLDEST)[3].to_string(), plain.to_string());
        let mut hinted = plain;
        hinted["annotations"] = json!({"readOnlyHint": true, "openWorldHint": false});
        assert_eq!(tools(HINTS)[3].to_string(), hinted.to_string());
        hinted["title"] = json!("Run SQL");
        for revision in [STRUCTURE, NEWEST] {
            let tools = tools(revision);
            assert_eq!(tools[3].to_string(), hinted.to_string());
            let names: Vec<&Value> = tools.iter().map(|t| &t["name"]).collect();
            assert_eq!(names, ["solve", "run_python", "run_javascript", "run_sql"]);
            assert!(tools
                .iter()
                .all(|t| t["annotations"]["readOnlyHint"] == true));
            // Only what gives structured output says what it looks like.
            let shaped = |t: &Value| t.get("outputSchema").is_some();
            assert_eq!(tools.iter().filter(|t| shaped(t)).count(), 1);
            assert_eq!(tools[0]["outputSchema"]["required"], json!(["solved"]));
        }
        assert!(!tools(HINTS).iter().any(|t| t.get("outputSchema").is_some()));
    }

    #[test]
    fn a_description_is_two_sentences_with_an_example_that_works() {
        let answers = ["63", "385", "1 2 3", "[7]"];
        for (tool, answer) in TOOLS.iter().zip(answers) {
            assert_eq!(tool.about.matches(". ").count(), 0);
            assert!(tool.about.ends_with('.') && tool.about.len() < 200);
            let example: Value = serde_json::from_str(tool.example).unwrap();
            assert_eq!(example.as_object().unwrap().len(), 1);
            let result = call(
                OLDEST,
                tool.name,
                tool.argument,
                example[tool.argument].as_str().unwrap(),
            );
            assert_eq!(result["content"][0]["text"], answer);
            assert_eq!(result["isError"], false);
        }
    }

    #[test]
    fn a_solved_question_gives_its_answer_alone_and_then_its_route() {
        let line = r#"{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"solve","arguments":{"question":"What is 17.5% of 360?"}}}"#;
        let plain = r#""content":[{"type":"text","text":"63"},{"type":"text","text":"route: math"}],"isError":false"#;
        let structured = r#","structuredContent":{"solved":true,"answer":"63","route":"math"}"#;
        for (revision, structured) in [
            (OLDEST, ""),
            (HINTS, ""),
            (STRUCTURE, structured),
            (NEWEST, structured),
        ] {
            assert_eq!(
                after(revision, line),
                [format!(
                    r#"{{"jsonrpc":"2.0","id":7,"result":{{{plain}{structured}}}}}"#
                )]
            );
        }
    }

    #[test]
    fn a_question_no_tool_answers_is_declined_and_never_guessed() {
        for question in [
            "Who wrote Hamlet?",
            "About how many people live in Paris?",
            "I have some apples and get 3 more. How many do I have?",
            "What will 100 dollars be worth next year?",
            "/python\nprint(1/0)",
            "/python",
        ] {
            let result = call(STRUCTURE, "solve", "question", question);
            assert_eq!(
                result.to_string(),
                format!(
                    r#"{{"content":[{{"type":"text","text":{0}}}],"isError":false,"structuredContent":{{"solved":false,"note":{0}}}}}"#,
                    Value::from(DECLINED)
                ),
                "{question}"
            );
            let result = call(OLDEST, "solve", "question", question);
            assert_eq!(result["content"][0]["text"], DECLINED);
            assert!(result.get("structuredContent").is_none());
        }
    }

    #[test]
    fn a_question_that_is_too_long_is_told_so() {
        let sized = |size: usize| {
            let asked = "What does this Python program print? Reply with only the output.\n```python\nprint(2 + 1)\n#";
            format!("{asked}{}\n```", "x".repeat(size - asked.len() - 4))
        };
        let result = call(OLDEST, "solve", "question", &sized(QUESTION));
        assert_eq!(result["content"][0]["text"], "3");
        let result = call(NEWEST, "solve", "question", &sized(QUESTION + 1));
        assert_eq!(
            result["structuredContent"],
            json!({"solved": false, "note": TOO_LONG})
        );
        assert_eq!(result["content"][0]["text"], TOO_LONG);
        assert_eq!(result["isError"], false);
        assert!(TOO_LONG.contains(&QUESTION.to_string()));
    }

    /// Programs that the sandbox runs to the end without being sure of them.
    const DOUBTFUL: [(&str, &str); 2] = [
        ("words = {'pear', 'fig', 'apple'}\nprint(list(words)[0])", "pear"),
        (
            "try:\n    from collections import OrderedDict\n    print('yes')\nexcept ImportError:\n    print('no')",
            "no",
        ),
    ];

    #[test]
    fn an_output_that_real_python_may_not_give_says_so() {
        for (code, printed) in DOUBTFUL {
            let result = call(NEWEST, "run_python", "code", code);
            let texts: Vec<&Value> = result["content"]
                .as_array()
                .unwrap()
                .iter()
                .map(|content| &content["text"])
                .collect();
            assert_eq!(texts, [printed, UNSURE], "{code}");
            assert_eq!(result["isError"], false);
        }
        // Handling an error of its own or sorting a set leaves no doubt.
        let sure = "try:\n    raise ValueError('no')\nexcept ValueError as error:\n    print(error, sorted({3, 1, 2}))";
        assert_eq!(run("run_python", sure), (true, "no [1, 2, 3]".into()));
    }

    #[test]
    fn a_class_the_sandbox_reads_differently_gives_no_output() {
        for code in [
            "class A:\n    def __getattr__(self, name): return name\ntry:\n    print(A().foo)\nexcept AttributeError:\n    print('missing')",
            "class A:\n    def __add__(self, o): return 'add'\n    def __iadd__(self, o): return 'iadd'\na = A()\na += 1\nprint(a)",
            "class A:\n    def __ne__(self, o): return 'ne'\nprint(A() != 1)",
        ] {
            assert!(!run("run_python", code).0, "{code}");
            assert_eq!(exact(harness::plan, &format!("/python\n{code}")), None, "{code}");
        }
    }

    #[test]
    fn a_command_is_solved_only_when_real_python_gives_the_same() {
        let solve = |question: &str| exact(harness::plan, question);
        for (code, _) in DOUBTFUL {
            assert_eq!(solve(&format!("/python\n{code}")), None, "{code}");
        }
        assert_eq!(solve("/python literal\n[n for n in {'b', 'a'}]"), None);
        for (question, answer) in [
            ("/python\nprint('a')", "a"),
            (" /python literal \n'a' * 2", "'aa'"),
        ] {
            assert_eq!(solve(question), Some(("python", answer.into())));
        }
    }

    #[test]
    fn a_question_that_trips_the_engine_is_declined() {
        assert_eq!(exact(|_| panic!("a reader tripped"), "2 + 3"), None);
        assert_eq!(
            exact(harness::plan, "2 + 3"),
            Some(("math", "5".to_owned()))
        );
    }

    #[test]
    fn a_program_gives_what_it_printed() {
        for (tool, code, printed) in [
            ("run_python", "print('my task list')", "my task list"),
            (
                "run_python",
                "for n in (1, 2):\n    print(n, 'é')\n",
                "1 é\n2 é",
            ),
            ("run_python", "```python\nprint(5)\n```", "5"),
            (
                "run_javascript",
                "console.log(1, 'a');\nconsole.log(null)",
                "1 a\nnull",
            ),
            ("run_javascript", "```js\nconsole.log(6)\n```\n", "6"),
            (
                "run_sql",
                "SELECT 'a' UNION ALL SELECT NULL",
                r#"["a",null]"#,
            ),
            ("run_sql", "```sql\nSELECT 7;", "[7]"),
        ] {
            assert_eq!(run(tool, code), (true, printed.into()), "{code}");
        }
    }

    #[test]
    fn a_failed_python_program_is_told_what_to_change() {
        for (code, cause) in [
            ("x = 2 + 2\nx", "The program printed nothing.\nPrint the result with print()."),
            ("# later", "The program printed nothing.\nPrint the result with print()."),
            ("a = [1]\nprint(a[3])", "The program stopped with IndexError: list index out of range.\nCorrect that and run it again."),
            ("raise ValueError('one\\ntwo')", "The program stopped with ValueError: one.\nCorrect that and run it again."),
            ("for n in range(999): print(n)", "The program stopped with OverflowError: it printed more than 1024 characters.\nCorrect that and run it again."),
            ("print('\\x1b[1mbold')", "The program took too long, or its output is not plain text of at most 1024 bytes.\nDo less work, and print only the result."),
            ("import math, numpy as np\nprint(np.pi)", "The sandbox has no module numpy.\nWrite the program without it. math, re, json, itertools, collections, functools, decimal and statistics work."),
            ("from datetime import date\nprint(date(2024, 1, 1))", "The sandbox has no module datetime.\nWrite the program without it. math, re, json, itertools, collections, functools, decimal and statistics work."),
            // Only a name that stands for something is refused.
            ("name = 'id of os'\ntime = 3 # hash\nprint(name, time)", "The sandbox refuses any use of time.\nThere are no files, input, clock or random numbers, so write the values into the program. A variable needs another name."),
            ("print(open('Cargo.toml').read(), input())", "The sandbox refuses any use of input and open.\nThere are no files, input, clock or random numbers, so write the values into the program. A variable needs another name."),
            ("from __future__ import annotations\nprint(1 / 0)", "The program stopped with ZeroDivisionError: division by zero.\nCorrect that and run it again."),
            ("print((1 + 2)", "Python cannot read this program, so it has a syntax error.\nCheck its brackets, quotes, colons and indentation, and send only code."),
            ("time = (1", "Python cannot read this program, so it has a syntax error.\nCheck its brackets, quotes, colons and indentation, and send only code."),
            // The commonest slips are told apart from what ends without a word.
            ("\"\"\"\nimport the list\n\"\"\"\nprint(total)", "The name total is not defined.\nDefine or import it first, or correct its spelling."),
            ("def f(n):\n    return n + ofset\nfor n in range(3):\n    prnt(n)\nprint(f(n))", "The name prnt is not defined.\nDefine or import it first, or correct its spelling."),
            ("n = 2\nif n:\n    return n", "The program stopped with SyntaxError: return outside a function.\nCorrect that and run it again."),
            ("class A:\n    def __delitem__(self, key): print(key)\ndel A()[1]", "The program did not get to its end. It needs too much time or memory, or something that the sandbox lacks.\nDo less work in fewer loop steps, with simpler means."),
            ("class A:\n    pass\nprint([A()])", "The program stopped with TypeError: it printed a function or an object without __repr__.\nCorrect that and run it again."),
        ] {
            assert_eq!(run("run_python", code), (false, cause.into()), "{code}");
        }
    }

    #[test]
    fn a_failed_javascript_program_is_told_what_to_change() {
        let advice = "Correct that. There are no modules, files, timers, dates, random numbers or await outside a function.";
        for (code, error) in [
            ("let a = 1;\nconsole.log([a])", "TypeError: console.log takes only text and numbers, so use JSON.stringify on line 2"),
            ("console.log(\n  new Date())", "ReferenceError: 'Date' is not defined on line 2"),
            ("let a = ;", "SyntaxError: unexpected token in expression: ';' on line 1"),
            ("console.log(1); return 2", "SyntaxError: return not in a function on line 1"),
            ("throw 'just text'", "just text"),
        ] {
            let cause = format!("The program stopped with {error}.\n{advice}");
            assert_eq!(run("run_javascript", code), (false, cause), "{code}");
        }
        for (code, cause) in [
            ("let x = 5; x", "The program printed nothing.\nPrint the result with console.log()."),
            ("Promise.reject(1); console.log(2)", "The program did not get to its end. A loop or a recursion went on for too long, or a promise failed.\nDo less work, and catch every error."),
        ] {
            assert_eq!(run("run_javascript", code), (false, cause.into()), "{code}");
        }
    }

    #[test]
    fn a_failed_sql_script_is_told_what_to_change() {
        let table = "CREATE TABLE t(a, b); INSERT INTO t VALUES ('x; y', 1);";
        let only = "Before the last SELECT, only CREATE TABLE, CREATE VIEW, INSERT, UPDATE and DELETE work.";
        let last = "It must be a SELECT from tables made before it. There are no date, random, printf or JSON functions.";
        for (script, cause) in [
            (format!("{table} SELECT a, b FROM t"), "The last SELECT gives several columns, and only one comes back.\nJoin them, for example name || ': ' || total.".into()),
            // The first of two that fail.
            (format!("{table} INSERT INTO t VALUES (2); DELETE FROM t; DELETE FROM u;\nSELECT a FROM t"), format!("This statement failed: INSERT INTO t VALUES (2)\n{only}")),
            ("SELECT 1; SELECT 2".into(), format!("This statement failed: SELECT 1\n{only}")),
            ("SELECT name\n  FROM users".into(), format!("The last statement failed or took too long: SELECT name FROM users\n{last}")),
            ("SELECT date('now')".into(), format!("The last statement failed or took too long: SELECT date('now')\n{last}")),
            (table.into(), format!("The last statement failed or took too long: INSERT INTO t VALUES ('x; y', 1)\n{last}")),
            (format!("{table} -- it's filled; now count\nSELECT count(*) FROM t; -- done"), "A comment follows the last semicolon.\nRemove it, so that the script ends with a SELECT.".into()),
            ("SELECT 'a\nb'".into(), "The result has more than 128 rows or 1024 bytes, or a line break in a text.\nAdd LIMIT, or count and sum instead.".into()),
            // Comments and names may hold semicolons.
            ("/* a; b */ SELECT 1, 2".into(), "The last SELECT gives several columns, and only one comes back.\nJoin them, for example name || ': ' || total.".into()),
            ("CREATE TABLE [t;u](a); INSERT INTO [t;u] VALUES (1, 2); SELECT 1".into(), format!("This statement failed: INSERT INTO [t;u] VALUES (1, 2)\n{only}")),
            ("SELECT 1; /* done; */ -- really".into(), "A comment follows the last semicolon.\nRemove it, so that the script ends with a SELECT.".into()),
            ("SELECT 9e999".into(), INFINITE.into()),
            ("SELECT 1 UNION ALL SELECT -1e308 * 10".into(), INFINITE.into()),
            (";;".into(), "There is no statement.\nEnd with a SELECT of one column.".into()),
        ] {
            assert_eq!(run("run_sql", &script), (false, cause), "{script}");
        }
    }

    #[test]
    fn the_limits_named_to_a_model_are_those_of_the_sandbox() {
        let sized = |size: usize| format!("print(1){}", " ".repeat(size - 9)) + "#";
        assert_eq!(run("run_python", &sized(PROGRAM)), (true, "1".into()));
        assert_eq!(run("run_python", &sized(PROGRAM + 1)), (false, "The program has 4353 bytes, and the sandbox takes 4352.\nSend a shorter one, without comments.".into()));
        // Nothing is said about a program that the watching one cannot hold.
        let broken = |size: usize| format!("{}\n1/0", sized(size - 4));
        assert_eq!(run("run_python", &broken(PROGRAM)), (false, UNSEEN.into()));
        let long = format!("/*{}*/ x", "\n".repeat(2000));
        assert_eq!(run("run_javascript", &long), (false, UNSEEN.into()));
        let long = format!("SELECT x /*{}*/", " ".repeat(4300));
        assert_eq!(run("run_sql", &long), (false, UNSEEN.into()));

        let printed = |size: usize| run("run_python", &format!("print('x' * {size})"));
        assert_eq!(printed(OUTPUT - 1), (true, "x".repeat(OUTPUT - 1)));
        assert!(!printed(OUTPUT + 1).0);

        let rows = |count: usize| {
            run("run_sql", &format!("WITH RECURSIVE t(n) AS (SELECT 1 UNION ALL SELECT n + 1 FROM t WHERE n < {count}) SELECT 1 FROM t"))
        };
        assert!(rows(128).0 && !rows(129).0);
        let filled = |rows: usize| {
            let insert = "INSERT INTO t VALUES (1);".repeat(rows - 1);
            run(
                "run_sql",
                &format!("CREATE TABLE t(n);{insert}SELECT sum(n) FROM t"),
            )
        };
        assert_eq!(filled(STATEMENTS), (true, "[31]".into()));
        assert_eq!(filled(STATEMENTS + 1), (false, "At most 32 statements may come before the last one.\nInsert several rows with one INSERT.".into()));
    }

    #[test]
    fn programs_reach_nothing_on_the_host() {
        for (tool, code) in [
            ("run_python", "print(open('Cargo.toml').read())"),
            ("run_python", "import os\nprint(os.environ)"),
            (
                "run_python",
                "import subprocess\nprint(subprocess.run(['ls']))",
            ),
            (
                "run_python",
                "from pathlib import Path\nprint(Path('Cargo.toml').read_text())",
            ),
            (
                "run_javascript",
                "console.log(require('fs').readFileSync('Cargo.toml', 'utf8'))",
            ),
            (
                "run_javascript",
                "import('fs').then(fs => console.log(typeof fs))",
            ),
            ("run_javascript", "console.log(typeof process.env.PATH)"),
            ("run_sql", "ATTACH DATABASE 'Cargo.toml' AS x; SELECT 1"),
            ("run_sql", "SELECT readfile('Cargo.toml')"),
            ("run_sql", "SELECT load_extension('x')"),
        ] {
            assert!(!run(tool, code).0, "{code}");
        }
    }

    #[test]
    fn a_call_without_its_argument_shows_the_model_an_example() {
        for arguments in [
            "",
            r#","arguments":null"#,
            r#","arguments":{}"#,
            r#","arguments":{"code":5}"#,
            r#","arguments":{"code":" \n"}"#,
            r#","arguments":{"question":"x"}"#,
        ] {
            let line = format!(
                r#"{{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{{"name":"run_python"{arguments}}}}}"#
            );
            assert_eq!(
                after(NEWEST, &line),
                [
                    r#"{"jsonrpc":"2.0","id":3,"result":{"content":[{"type":"text","text":"run_python needs \"code\", a string that is not empty.\nExample: {\"code\": \"print(sum(n * n for n in range(1, 11)))\"}"}],"isError":true}}"#
                ],
                "{arguments}"
            );
        }
    }

    #[test]
    fn each_kind_of_bad_message_gets_its_error() {
        let named = |rest: &str| format!(r#"{{"jsonrpc":"2.0","id":4,"method":{rest}}}"#);
        for (line, id, code, message) in [
            // Not JSON.
            ("nonsense".to_owned(), "null", -32700, "Not JSON: expected ident at line 1 column 2."),
            (r#"{"jsonrpc":"2.0","id":4,"method":"ping""#.into(), "null", -32700, "Not JSON: EOF while parsing an object at line 1 column 39."),
            // Not JSON this program can hold, with an id that can still be told.
            (named(r#""ping","params":{"n":1e999}"#), "4", -32700, "Not JSON: number out of range at line 1 column 59."),
            // Not a request.
            ("5".into(), "null", -32600, "A message must be an object."),
            ("null".into(), "null", -32600, "A message must be an object."),
            ("{}".into(), "null", -32600, "\"jsonrpc\" must be \"2.0\"."),
            (r#"{"id":4,"method":"ping"}"#.into(), "4", -32600, "\"jsonrpc\" must be \"2.0\"."),
            (r#"{"jsonrpc":"1.0","id":"a","method":"ping"}"#.into(), "\"a\"", -32600, "\"jsonrpc\" must be \"2.0\"."),
            (r#"{"jsonrpc":"2.0","id":null,"method":"ping"}"#.into(), "null", -32600, "\"id\" must be a string or an integer."),
            (r#"{"jsonrpc":"2.0","id":1.5,"method":"ping"}"#.into(), "null", -32600, "\"id\" must be a string or an integer."),
            (r#"{"jsonrpc":"2.0","id":4}"#.into(), "4", -32600, "\"method\" must be a string."),
            (named("7"), "4", -32600, "\"method\" must be a string."),
            (named(r#""ping","params":[1]"#), "4", -32600, "\"params\" must be an object."),
            // Nothing this server has.
            (named(r#""resources/list""#), "4", -32601, "Method not found: resources/list"),
            (named(r#""server/discover""#), "4", -32601, "Method not found: server/discover"),
            (named(r#""notifications/initialized""#), "4", -32601, "Method not found: notifications/initialized"),
            // Something it has, asked for in a way that makes no sense.
            (named(r#""initialize""#), "4", -32602, "\"protocolVersion\" must be a string."),
            (named(r#""initialize","params":{"protocolVersion":20250618}"#), "4", -32602, "\"protocolVersion\" must be a string."),
            (named(r#""tools/list","params":{"cursor":"page 2"}"#), "4", -32602, "There is no such page."),
            (named(r#""tools/call""#), "4", -32602, "There is no tool \"\". The tools are solve, run_python, run_javascript, run_sql."),
            (named(r#""tools/call","params":{"name":"shell","arguments":{}}"#), "4", -32602, "There is no tool \"shell\". The tools are solve, run_python, run_javascript, run_sql."),
            (named(r#""tools/call","params":{"name":"solve","arguments":"2 + 3"}"#), "4", -32602, "\"arguments\" must be an object."),
        ] {
            let message = Value::from(message);
            let error = format!(r#""error":{{"code":{code},"message":{message}}}}}"#);
            let reply = format!(r#"{{"jsonrpc":"2.0","id":{id},{error}"#);
            for revision in [OLDEST, HINTS, STRUCTURE] {
                assert_eq!(after(revision, &line), [reply.as_str()], "{line}");
            }
            assert_eq!(talk(&line), [reply.as_str()], "{line} without a handshake");
            let newest = reply.replace(r#""id":null,"#, "");
            assert_eq!(after(NEWEST, &line), [newest], "{line}");
        }
    }

    #[test]
    fn notifications_and_replies_never_get_a_response() {
        let silent = r#"
{"jsonrpc":"2.0","method":"notifications/initialized","params":{}}
{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":0,"reason":"late"}}
{"jsonrpc":"2.0","method":"notifications/unheard/of"}
{"jsonrpc":"2.0","method":"ping"}
{"jsonrpc":"2.0","method":"tools/call","params":{"name":"solve","arguments":{"question":"2 + 3"}}}
{"jsonrpc":"2.0","id":9,"result":{"roots":[]}}
{"jsonrpc":"2.0","id":9,"error":{"code":-32601,"message":"no"}}

  
"#;
        for revision in REVISIONS {
            assert_eq!(after(revision, silent), [""; 0]);
            assert_eq!(after(revision, &silent.replace('\n', "\r\n")), [""; 0]);
        }
    }

    #[test]
    fn an_id_that_is_a_whole_number_is_echoed_however_it_is_written() {
        let ping = |id: &str| format!(r#"{{"jsonrpc":"2.0","id":{id},"method":"ping"}}"#);
        for id in ["7", "7.0", "-1.0", "0.0", "18446744073709551615"] {
            let reply = format!(r#"{{"jsonrpc":"2.0","id":{id},"result":{{}}}}"#);
            assert_eq!(after(NEWEST, &ping(id)), [reply]);
        }
        // An id that would come back as another number is refused.
        for id in ["7.5", "18446744073709551617", "true"] {
            let out = after(NEWEST, &ping(id));
            assert!(out[0].contains("-32600") && !out[0].contains("\"id\":"));
        }
    }

    #[test]
    fn a_batch_is_answered_only_where_the_revision_has_batches() {
        let batch = r#"[{"jsonrpc":"2.0","id":1,"method":"ping"},{"jsonrpc":"2.0","method":"notifications/initialized"},7,[],{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"solve","arguments":{"question":"2 + 3"}}},{"jsonrpc":"2.0","id":3,"method":"prompts/list"}]"#;
        let refused = |id: &str| {
            [format!(
                r#"{{"jsonrpc":"2.0",{id}"error":{{"code":-32600,"message":"Send one message per line, not a list of them."}}}}"#
            )]
        };
        assert_eq!(
            after(BATCHES, batch),
            [
                r#"[{"jsonrpc":"2.0","id":1,"result":{}},{"jsonrpc":"2.0","id":null,"error":{"code":-32600,"message":"A message must be an object."}},{"jsonrpc":"2.0","id":null,"error":{"code":-32600,"message":"A message must be an object."}},{"jsonrpc":"2.0","id":2,"result":{"content":[{"type":"text","text":"5"},{"type":"text","text":"route: math"}],"isError":false}},{"jsonrpc":"2.0","id":3,"error":{"code":-32601,"message":"Method not found: prompts/list"}}]"#
            ]
        );
        assert_eq!(after(BATCHES, "[]"), refused(r#""id":null,"#));
        assert_eq!(
            after(BATCHES, r#"[{"jsonrpc":"2.0","method":"notifications/x"}]"#),
            [""; 0]
        );
        for revision in [OLDEST, STRUCTURE] {
            assert_eq!(after(revision, batch), refused(r#""id":null,"#));
        }
        assert_eq!(after(NEWEST, batch), refused(""));
    }

    #[test]
    fn a_line_that_is_too_long_is_refused_by_its_id_and_the_next_is_read() {
        let limit = LINE as usize;
        let next = r#"{"jsonrpc":"2.0","id":"next","method":"ping"}"#;
        let answered = r#"{"jsonrpc":"2.0","id":"next","result":{}}"#;
        let refused = |id: &str| {
            format!(
                r#"{{"jsonrpc":"2.0",{id}"error":{{"code":-32600,"message":"The message is longer than 1048576 bytes. Send a shorter one."}}}}"#
            )
        };
        // Brackets, quotes and escapes in the long part are only text.
        let long = r#"]}\"\\"#.repeat(limit / 3);
        let params = format!(r#""params":{{"name":"solve","arguments":{{"question":"{long}"}}}}"#);
        for (line, id) in [
            (
                format!(r#"{{"method":"tools/call",{params},"jsonrpc":"2.0","id":5}}"#),
                r#""id":5,"#,
            ),
            (
                format!(r#"{{"jsonrpc":"2.0","id":"a}}b","method":"tools/call",{params}}}"#),
                r#""id":"a}b","#,
            ),
            (
                format!(
                    r#"{{"jsonrpc":"2.0","id":5,"method":"{}"}}"#,
                    "x".repeat(2 * limit)
                ),
                "",
            ),
            ("x".repeat(2 * limit), ""),
            ("[".repeat(2 * limit), ""),
        ] {
            assert_eq!(
                after(NEWEST, &format!("{line}\n{next}\n")),
                [refused(id), answered.into()]
            );
        }
        // Too long and still a notification.
        let line = format!(r#"{{"jsonrpc":"2.0","method":"notifications/x",{params}}}"#);
        assert_eq!(after(NEWEST, &format!("{line}\n{next}")), [answered]);
        // The longest line there may be, and one byte more.
        let line = |spaces: usize| format!("{next}{}\n", " ".repeat(spaces));
        assert_eq!(after(NEWEST, &line(limit - next.len())), [answered]);
        assert_eq!(
            after(NEWEST, &line(limit + 1 - next.len())),
            [refused(r#""id":"next","#)]
        );
    }

    #[test]
    fn the_last_line_needs_no_line_break() {
        assert_eq!(talk(""), [""; 0]);
        assert_eq!(
            talk(r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#),
            [r#"{"jsonrpc":"2.0","id":1,"result":{}}"#]
        );
    }

    /// Numbers that look random and are the same in every run.
    struct Dice(u32);

    impl Dice {
        fn roll(&mut self, sides: usize) -> usize {
            self.0 = self.0.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (self.0 >> 8) as usize % sides
        }
    }

    /// Every reply has the form of one, and the server is there at the end.
    fn survives(mut input: Vec<u8>) {
        input.extend(b"\n{\"jsonrpc\":\"2.0\",\"id\":\"end\",\"method\":\"ping\"}\n");
        let out = talk(input);
        for line in &out {
            let reply: Value = serde_json::from_str(line).unwrap();
            for reply in reply.as_array().unwrap_or(&vec![reply.clone()]) {
                assert_eq!(reply["jsonrpc"], "2.0", "{line}");
                let ends = ["result", "error"].map(|k| reply.get(k).is_some());
                assert_ne!(ends[0], ends[1], "{line}");
            }
        }
        assert_eq!(
            out.last().unwrap(),
            r#"{"jsonrpc":"2.0","id":"end","result":{}}"#
        );
    }

    #[test]
    fn no_line_of_bytes_ends_the_server() {
        let mut dice = Dice(1);
        let mut input = hello(BATCHES).into_bytes();
        let marks = br#"{}[]",:\0123456789.eE+-truefalsn "#;
        for _ in 0..4000 {
            for _ in 0..dice.roll(60) {
                input.push(match dice.roll(4) {
                    0 => dice.roll(256) as u8,
                    _ => marks[dice.roll(marks.len())],
                });
            }
            input.push(b'\n');
        }
        survives(input);
    }

    #[test]
    fn no_damaged_request_ends_the_server() {
        let mut dice = Dice(2);
        let mut input = hello(BATCHES).into_bytes();
        let requests = [
            r#"{"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":"2025-03-26","capabilities":{}}}"#,
            r#"{"jsonrpc":"2.0","id":12,"method":"tools/list","params":{"cursor":""}}"#,
            r#"{"method":"tools/call","params":{"name":"solve","arguments":{"question":"What is 17.5% of 360?"}},"jsonrpc":"2.0","id":"x"}"#,
            r#"[{"jsonrpc":"2.0","id":1,"method":"ping"},{"jsonrpc":"2.0","method":"notifications/x"}]"#,
        ];
        for round in 0..3000 {
            let mut line = requests[round % requests.len()].as_bytes().to_vec();
            for _ in 0..1 + dice.roll(3) {
                let at = dice.roll(line.len());
                match dice.roll(4) {
                    _ if line.len() < 2 => {}
                    0 => line[at] = dice.roll(256) as u8,
                    1 => drop(line.remove(at)),
                    2 => line.insert(at, line[dice.roll(line.len())]),
                    _ => line.truncate(at.max(1)),
                }
            }
            input.extend(line);
            input.push(b'\n');
        }
        survives(input);
    }

    #[test]
    fn no_value_in_a_wrong_place_ends_the_server() {
        let places = r#"@
[@]
{"jsonrpc":@,"id":1,"method":"ping"}
{"jsonrpc":"2.0","id":@,"method":"ping"}
{"jsonrpc":"2.0","id":1,"method":@}
{"jsonrpc":"2.0","id":1,"result":@}
{"jsonrpc":"2.0","id":1,"method":"tools/list","params":@}
{"jsonrpc":"2.0","id":1,"method":"tools/list","params":{"cursor":@}}
{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":@}}
{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"solve","arguments":@}}
{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"solve","arguments":{"question":@}}}
{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"run_sql","arguments":{"query":@}}}
{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":@}}
"#;
        let values = r#"null true -1 1.5 1e308 1e999 -0 18446744073709551616 "" "\u0000" "\ud800" "é漢🌍" [] [[1]] {} {"a":{}}"#;
        let input: String = values
            .split(' ')
            .map(|value| hello(BATCHES) + &places.replace('@', value))
            .collect();
        survives(input.into_bytes());
    }

    #[test]
    fn no_depth_and_no_size_ends_the_server() {
        let ask = |question: String| {
            let params = json!({"name": "solve", "arguments": {"question": question}});
            json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": params}).to_string()
        };
        let (deep, digits) = (100_000, "9".repeat(100_000));
        let lines = [
            "[".repeat(deep),
            "{\"a\":".repeat(deep),
            format!("{}1{}", "[".repeat(deep), "]".repeat(deep)),
            format!(
                r#"{{"jsonrpc":"2.0","id":1,"method":"ping","params":{{"a":{}1{}}}}}"#,
                "[".repeat(deep),
                "]".repeat(deep)
            ),
            digits.clone(),
            format!(r#"{{"jsonrpc":"2.0","id":{digits},"method":"ping"}}"#),
            ask("(".repeat(2000) + "1" + &")".repeat(2000)),
            ask("-".repeat(4000) + "1"),
            ask("What is ".to_owned() + &"2 ^ ".repeat(900) + "2?"),
            ask(digits),
            ask("a, ".repeat(300_000)),
            "a".repeat(2 << 20),
        ];
        survives(lines.join("\n").into_bytes());
    }
}
