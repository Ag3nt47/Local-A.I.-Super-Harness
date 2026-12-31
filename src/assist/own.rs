//! The lane `own`: the question holds a program, so the sandbox runs it and
//! the model is shown the result. The model says whether that is what was
//! asked or names the text to change. Its word decides either way: a result
//! that it neither accepted nor changed is never the answer.
use super::{form::Form, Ask, Outcome, Reply, Text};
use crate::harness::{
    programs::{held, Held, Show},
    vm::Fault,
};
use serde_json::Value;

macro_rules! re {
    ($pattern:literal) => {{
        static PATTERN: std::sync::LazyLock<crate::harness::pattern::Regex> =
            std::sync::LazyLock::new(|| crate::harness::pattern::Regex::new($pattern).unwrap());
        warmable!(PATTERN);
        &*PATTERN
    }};
}

#[path = "own/edit.rs"]
mod edit;
#[path = "own/gap.rs"]
mod gap;
#[path = "own/lines.rs"]
mod lines;

/// The longest result that is put into the message.
const LONGEST: usize = 300;

/// The fewest tokens in which a model can write a change with nothing to
/// accept.
const ROOM: u32 = 128;

pub(super) fn offer(task: &str, form: &Form, room: Option<u32>) -> Option<Ask> {
    let held = held(task)?;
    if wants_code(&held.prose) {
        return None;
    }
    match form {
        Form::Letter(letters) => gap::offer(task, &held, letters, form),
        // A gap that no listed option fills.
        _ if held.code.contains("___") => None,
        _ => plain(task, held, form, room),
    }
}

/// Offer a program that has no gap.
fn plain(task: &str, held: Held, form: &Form, room: Option<u32>) -> Option<Ask> {
    let own = Own::run(held, form)?;
    if own.given.is_none() && room.is_some_and(|room| room < ROOM) {
        return None;
    }
    Some(Ask {
        lane: "own",
        text: Text::Whole(format!("{task}{}", own.suffix())),
        stop: &[],
        tokens: None,
        finish: Box::new(move |reply| own.finish(reply)),
    })
}

/// Whether the reply wanted is code or words about it, not a result.
fn wants_code(prose: &str) -> bool {
    let told = re!(
        r"(?i)\b(?:do\s+not|don't|never|without|not|no\s+need\s+to)\s+(?:\w+\s+)?(?:explain|describ)\w*"
    )
    .replace_all(prose, " ");
    re!(r"(?ix)\b(?:explain|describe)\b
        | \b(?:write|rewrite|implement|refactor|fix|improve|optimi[sz]e|translate|convert|port|complete|debug|review)
          \s+(?:me\s+)?(?:(?:a|an|the|this|that|my|some)\s+)?(?:\w+\s+)?
          (?:functions?|code|program|script|class|method|query|snippet|loop|tests?|bug)\b")
    .is_match(&told)
}

/// A program that has run as the question writes it.
struct Own {
    held: Held,
    form: Form,
    /// What the question asks to see, when that is clear.
    show: Option<Show>,
    /// The result in the form of the reply.
    given: Option<String>,
}

impl Own {
    /// `None` when nothing true can be told about the program.
    fn run(held: Held, form: &Form) -> Option<Self> {
        // The model would mean the result, and the program its own variable.
        if re!(r"\bgiven\b").is_match(&held.code) {
            return None;
        }
        let show = held.subject();
        let mut own = Self {
            held,
            form: form.clone(),
            show,
            given: None,
        };
        if let Some(show) = &own.show {
            own.given = match own.held.run(&own.held.code, show) {
                Ok(value) => own.fitted(&value, show),
                Err(Fault::Busy | Fault::TooLong) => return None,
                Err(Fault::Stopped | Fault::NoAnswer) => None,
            };
        }
        let long = |given: &String| given.chars().count() > LONGEST;
        (!own.given.as_ref().is_some_and(long)).then_some(own)
    }

    /// What goes below the question.
    fn suffix(&self) -> String {
        let (fence, change) = match self.held.lang {
            "python" => ("python", "program"),
            "javascript" => ("js", "program"),
            _ => ("sql", "query"),
        };
        let (opening, reply) = match &self.given {
            Some(given) => (
                format!("Run exactly as written, the program gives:\n{given}\nIf that is what is asked for, reply only: answer = given"),
                "Otherwise reply only",
            ),
            None => (
                "The program is loaded. It shows nothing by itself.".to_owned(),
                "Reply only",
            ),
        };
        // The host shows the edited query. It cannot run anything after it.
        let last = if fence == "sql" {
            "."
        } else {
            ", then set answer."
        };
        format!("\n\n\n{opening}\n{reply} with a ```{fence} block. Change the {change} with edit(\"old text\", \"new text\"){last}")
    }

    /// A value from the sandbox in the form of the reply.
    fn fitted(&self, value: &str, show: &Show) -> Option<String> {
        if self.held.lang != "sqlite" {
            return self.form.show(value, matches!(show, Show::Value(_)));
        }
        // A query gives a list of rows, also when there is only one.
        let one = !matches!(self.form, Form::Array | Form::Object | Form::Json)
            && serde_json::from_str::<Vec<Value>>(value).is_ok_and(|rows| rows.len() == 1);
        let value = match value.strip_prefix('[').and_then(|v| v.strip_suffix(']')) {
            Some(row) if one => row,
            _ => value,
        };
        self.form.show(value, true)
    }

    fn finish(&self, reply: &Reply<'_>) -> Outcome {
        let text = match reply.text.rsplit_once("</think>") {
            Some((_, said)) => said.trim(),
            None => reply.text.trim(),
        };
        // What was cut could have gone on to say something else.
        if reply.cut || text.starts_with("<think>") {
            return Outcome::Kept;
        }
        if let Some(given) = self.given.as_ref().filter(|g| self.accepts(text, g)) {
            return Outcome::Computed(given.clone());
        }
        self.changed(text).unwrap_or_else(|| {
            self.form
                .bare(reply.text)
                .map_or(Outcome::Kept, Outcome::Shaped)
        })
    }

    /// Whether the reply takes the result as it is.
    fn accepts(&self, text: &str, given: &str) -> bool {
        let mut said = text;
        loop {
            if said == given || said.eq_ignore_ascii_case("given") || same_json(said, given) {
                return true;
            }
            let inner = peeled(said);
            if inner == said {
                break;
            }
            said = inner;
        }
        let shown = match &self.show {
            Some(Show::Value(name)) => name,
            _ => "",
        };
        let bare = || self.form.bare(text).as_deref() == Some(given);
        states(text, given, shown) || bare() && neutral(&text.replacen(given, " ", 1), shown)
    }

    /// Run what a fenced block asks for. `None` when it asks for nothing
    /// that can be run, or when that gives no value in the right form.
    fn changed(&self, text: &str) -> Option<Outcome> {
        let lang = self.held.lang;
        let body = edit::block(lang, text)?;
        let (edits, rest) = edit::read(lang, body)?;
        let rest = rest.trim();
        if edits.is_empty() && rest.is_empty() {
            return None;
        }
        let code = edit::apply(&self.held.code, &edits)?;
        // Such names are the host's own.
        if code.contains("__sb") || rest.contains("__sb") {
            return None;
        }
        // A change may touch the very line that shows the result.
        let show = match edits.is_empty() {
            true => self.show.clone(),
            false => Held {
                code: code.clone(),
                ..self.held.clone()
            }
            .subject(),
        };
        let result = assigned(rest).filter(|_| !rest.contains('\n'));
        if rest.is_empty() || result == Some("given") {
            let show = show.as_ref()?;
            let value = self.held.run(&code, show).ok()?;
            // A change can put a value where the program worked one out.
            let own = !edits.is_empty()
                && written(lang, &code, show)
                && !self
                    .show
                    .as_ref()
                    .is_some_and(|show| written(lang, &self.held.code, show));
            return self.fitted(&value, show).map(labelled(own));
        }
        if lang == "sqlite" {
            return None;
        }
        // A value written out is the model's own, whatever stands above it.
        if let Some(value) = result.and_then(|r| edit::constant(lang, r)) {
            return self.form.show(&value, true).map(Outcome::Shaped);
        }
        let code = if re!(r"\bgiven\b").is_match(rest) {
            let show = show.as_ref()?;
            let value = self.held.run(&code, show).ok()?;
            let value = self.fitted(&value, show).unwrap_or(value);
            let value = Value::from(value);
            match lang {
                "python" => format!("{code}\ngiven = {value}"),
                _ => format!("{code}\n;var given = {value};"),
            }
        } else {
            code
        };
        self.after(&code, rest, show.as_ref())
            .or_else(|| self.after(&code, &edit::repaired(lang, &code, rest)?, show.as_ref()))
    }

    /// Run the model's own lines below the program. They set `answer`, or
    /// `show` says what to look at once they have run. `None` when that is
    /// still what the program shows without them: nobody asked for it.
    fn after(&self, code: &str, rest: &str, show: Option<&Show>) -> Option<Outcome> {
        let lang = self.held.lang;
        let lines = lines::read(lang, rest);
        let show = if assigns(rest) {
            Show::Value("answer".to_owned())
        } else {
            // An expression could take effect a second time.
            let writes = lines::writes(&lines);
            let fits = |show: &&Show| match show {
                Show::Output => writes,
                Show::Value(shown) => {
                    !writes && re!(r"^[\w$]+$").is_match(shown) && lines::ends_on(&lines, shown)
                }
            };
            show.filter(fits)?.clone()
        };
        let join = if lang == "python" { "\n" } else { "\n;\n" };
        let after = self.held.run(&format!("{code}{join}{rest}"), &show).ok()?;
        let value = match &show {
            // Only what the lines add to the output is theirs.
            Show::Output => {
                let added = after.strip_prefix(&self.before(code, &show)?)?;
                added.strip_prefix('\n').unwrap_or(added)
            }
            Show::Value(name) => {
                let set = lines::sets(&lines, name)
                    || name == "answer" && !re!(r"\banswer\b").is_match(code);
                if !set && after == self.before(code, &show)? {
                    return None;
                }
                &after
            }
        };
        let own = written(lang, rest, &show);
        self.fitted(value, &show)
            .or_else(|| {
                // A list or an object that the program holds as text.
                let text = serde_json::from_str::<String>(value).ok()?;
                self.form.show(&text, false)
            })
            .map(labelled(own))
    }

    /// What the program shows without the model's lines: nothing when it
    /// fails, and `None` when it cannot be known.
    fn before(&self, code: &str, show: &Show) -> Option<String> {
        match self.held.run(code, show) {
            Ok(value) => Some(value),
            Err(Fault::NoAnswer) => Some(String::new()),
            Err(Fault::Busy | Fault::TooLong | Fault::Stopped) => None,
        }
    }
}

/// The label of a value from the sandbox. One that the model wrote down is
/// its `own`, although it went through a program.
fn labelled(own: bool) -> fn(String) -> Outcome {
    if own {
        Outcome::Shaped
    } else {
        Outcome::Computed
    }
}

/// Whether a program shows a value that is written down in it.
fn written(lang: &str, code: &str, show: &Show) -> bool {
    let shown = match show {
        Show::Output => None,
        Show::Value(name) => Some(name.as_str()),
    };
    lines::written(&lines::read(lang, code), shown)
}

/// Whether any line sets `answer`.
fn assigns(code: &str) -> bool {
    re!(r"(?m)^\s*(?:(?:const|let|var)\s+)?answer\s*[-+*/|&]?=(?:[^=]|$)").is_match(code)
}

/// What a line that only sets `answer` sets it to.
fn assigned(line: &str) -> Option<&str> {
    let set = re!(r"^(?:(?:const|let|var)\s+)?answer\s*=\s*([^=\s].*?)\s*;?$");
    set.captures(line)?.get(1).map(|m| m.as_str())
}

/// The same text with one layer of wrapping less.
fn peeled(text: &str) -> &str {
    if let Some(inner) = text.strip_prefix("```").and_then(|t| t.strip_suffix("```")) {
        let label = re!(r"^\w*\s*\n").find(inner).map_or(0, |m| m.end());
        return inner[label..].trim();
    }
    for mark in ["**", "`", "\"", "'"] {
        if let Some(inner) = text.strip_prefix(mark).and_then(|t| t.strip_suffix(mark)) {
            return inner.trim();
        }
    }
    let start = re!(r"(?i)^answer\s*=\s*").find(text);
    text[start.map_or(0, |m| m.end())..]
        .trim_end_matches(['.', ';'])
        .trim()
}

/// Whether two texts are the same list or object, however it is spaced.
fn same_json(said: &str, given: &str) -> bool {
    given.starts_with(['[', '{'])
        && serde_json::from_str::<Value>(said)
            .is_ok_and(|said| serde_json::from_str::<Value>(given).is_ok_and(|g| said == g))
}

/// Whether one plain sentence states the result. `shown` is the name of the
/// variable that holds it, or empty.
fn states(text: &str, given: &str, shown: &str) -> bool {
    let text = text.replace("**", " ").replace('`', " ");
    let text = text.trim();
    let Some(at) = text.find(given).filter(|_| !given.is_empty()) else {
        return false;
    };
    let (before, after) = (&text[..at], &text[at + given.len()..]);
    let open = |c: char| c.is_whitespace() || "\"'(=".contains(c);
    let whole = before.is_empty() || before.ends_with(open);
    if !whole || !re!(r#"^["')]*[.,;:!]?["')]*(?:\s|$)"#).is_match(after) {
        return false;
    }
    // A short word such as "no" also stands in sentences that say something
    // else, so a result without a digit has to end the sentence.
    let closing = after
        .trim_matches(['"', '\'', ')', '.', '!', ' '])
        .is_empty();
    if !given.contains(|c: char| c.is_ascii_digit()) && !closing {
        return false;
    }
    let around = format!("{before} {after}");
    !around.contains(['\n', '?'])
        && !re!(r"[.!]\s+\S").is_match(before)
        && !re!(r"[.!]\s+\S").is_match(after)
        && neutral(&around, shown)
}

/// Whether the words around a result only present it. Any other word could
/// reject it, change it or speak of something else.
fn neutral(around: &str, shown: &str) -> bool {
    // A sign may belong to a sum that the result is only a part of.
    let signs = ['-', '+', '*', '/', '%', '<', '>', '~', '\u{2212}'];
    !around.contains(signs)
        && around
        .split(|c: char| !c.is_alphanumeric() && !matches!(c, '_' | '$' | '\''))
        .map(|word| word.trim_matches('\''))
        .filter(|word| !word.is_empty() && *word != shown)
        .all(|word| {
            re!(r"(?ix)^(?:the|a|an|this|that|it|its|which|what|i|you|is|was|be|to|of|for|by|as|in|so|and|here
                |answers?|results?|values?|outputs?|solution|number|list|array|object|json|string|text|line
                |program|code|script|snippet|query|variable|run|running|exactly|written|shown|asked|requested|wanted
                |final|correct|right|expected|therefore|thus|hence|indeed|simply|just|only
                |prints?|printed|gives?|returns?|returned|outputs|shows?|displays?|produces?|equals?|evaluates)$")
            .is_match(word)
        })
}

#[cfg(test)]
#[path = "own/tests.rs"]
mod tests;
