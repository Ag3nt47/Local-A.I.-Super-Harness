//! Closed list and record transformations. Consume every instruction and data
//! field. Keep the output alphabet small enough to never echo a chat command.
use regex::Regex;
use serde_json::{Map, Value};
use std::{collections::BTreeSet, sync::LazyLock};

pub(super) fn solve(task: &str) -> Option<(&'static str, String)> {
    let first = task.split_ascii_whitespace().next()?.trim_end_matches(':');
    if first.len() > 12 || task.len() > 2048 || !task.is_ascii() {
        return None;
    }
    let task = task.strip_suffix('.').unwrap_or(task);
    let (route, answer) = match first.to_ascii_lowercase().as_str() {
        "sort" | "alphabetize" | "alphabetise" => ("sort", sort(task)?),
        "rewrite" | "convert" | "turn" => ("json", object(task)?),
        "summarize" | "summarise" | "give" | "return" | "extract" | "who" => {
            ("extract", owner(task)?)
        }
        _ => return None,
    };
    (answer.len() <= 256).then_some((route, answer))
}

// Only letters, even in JSON keys. Separators and quotes come from the
// renderer. Some hosts interpret bare words as directives, too.
fn word(s: &str) -> bool {
    (1..=24).contains(&s.len())
        && s.bytes().all(|b| b.is_ascii_alphabetic())
        && !s.eq_ignore_ascii_case("task")
        && !s.to_ascii_lowercase().contains("beyond")
}

fn integer(s: &str) -> Option<i64> {
    let n = s.parse::<i64>().ok()?;
    (n.to_string() == s).then_some(n)
}

fn sort(task: &str) -> Option<String> {
    static HEADER: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"(?i-u)^(?:sort(?: (?:(?:the(?: following)?|these) )?(words|names|numbers|integers))?",
            r" (?:in |from )?(alphabetically|(?:reverse )?alphabetical order|(?:ascending|descending)(?: order)?|smallest to largest|largest to smallest)",
            r"|alphabeti[sz]e(?: (?:these |the )?(?:words|names))?)[.:]\s*([ -~]+)$"
        )).unwrap()
    });
    static FORMAT: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"(?i-u)^(?:(?:reply|respond|return|output) (?:with )?(?:(?:only|just) )?(?:with )?(?:the )?)?",
            r"(?:(words|names|numbers|integers|list),? )?(?:comma[ -]separated|separated by commas)",
            r"(?: (words|names|numbers|integers|list))?(?: only)?$"
        )).unwrap()
    });

    let header = HEADER.captures(task)?;
    let direction = header
        .get(2)
        .map_or("alphabetically", |m| m.as_str())
        .to_ascii_lowercase();
    let alpha = direction.contains("alphabet");
    let descending = matches!(
        direction.as_str(),
        "descending" | "descending order" | "reverse alphabetical order" | "largest to smallest"
    );
    let mut data = header.get(3)?.as_str();
    let valid_kind = |s: &str| match s.to_ascii_lowercase().as_str() {
        "words" | "names" => alpha,
        "numbers" | "integers" => !alpha,
        "list" => true,
        _ => false,
    };
    if header.get(1).is_some_and(|m| !valid_kind(m.as_str())) {
        return None;
    }
    if let Some((a, b)) = data.split_once(". ") {
        let (format, items) = FORMAT
            .captures(a)
            .map(|f| (f, b))
            .or_else(|| FORMAT.captures(b).map(|f| (f, a)))?;
        if !format
            .iter()
            .skip(1)
            .flatten()
            .all(|m| valid_kind(m.as_str()))
        {
            return None;
        }
        data = items;
    }
    let mut items: Vec<_> = data.split(',').take(33).map(str::trim).collect();
    if !(2..=32).contains(&items.len()) {
        return None;
    }
    if alpha {
        if !items.iter().all(|s| word(s)) {
            return None;
        }
        items.sort_by_cached_key(|s| s.to_ascii_lowercase());
    } else {
        // Unspaced groups of three digits could be thousands separators.
        if data
            .split(',')
            .skip(1)
            .any(|s| s.trim_end().len() == 3 && s.starts_with(|c: char| c.is_ascii_digit()))
            || !items.iter().all(|s| integer(s).is_some())
        {
            return None;
        }
        items.sort_by_cached_key(|s| s.parse::<i64>().ok());
    }
    if descending {
        items.reverse();
    }
    Some(items.join(", "))
}

// A quoted flat record with a single field separator throughout. Check any
// declared key list or type against the data before serializing.
fn object(task: &str) -> Option<String> {
    static REQUEST: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"(?i-u)^(?:rewrite|convert|turn) '([a-z0-9 :=,-]+)' (?:as|into|to) (a json object|json|an object)",
            r"(?: with keys ([a-z, ]+))?(?:\. use a (number|string) for ([a-z]+))?",
            r"(\. (?:output|return|reply with) (?:only json|json only))?$"
        )).unwrap()
    });
    let request = REQUEST.captures(task)?;
    if request[2].eq_ignore_ascii_case("an object") && request.get(6).is_none() {
        return None;
    }
    let record = &request[1];
    let separator = if record.contains(':') {
        ":"
    } else if record.contains('=') {
        "="
    } else {
        " is "
    };
    let mut fields = Map::new();
    for pair in record.split(',') {
        let (key, value) = pair.split_once(separator)?;
        let (key, value) = (key.trim(), value.trim());
        if !word(key) || fields.len() == 12 || fields.keys().any(|k| k.eq_ignore_ascii_case(key)) {
            return None;
        }
        let value = match value {
            "true" => Value::Bool(true),
            "false" => Value::Bool(false),
            "null" => Value::Null,
            s if word(s) => Value::String(s.into()),
            s => Value::from(integer(s)?),
        };
        fields.insert(key.into(), value);
    }
    if let Some(keys) = request.get(3) {
        let keys = keys.as_str().replace(", and ", ",").replace(" and ", ",");
        // Some hosts compile serde_json without preserve_order.
        let mut remaining: BTreeSet<_> = fields.keys().map(String::as_str).collect();
        if !keys.split(',').all(|key| remaining.remove(key.trim())) || !remaining.is_empty() {
            return None;
        }
    }
    if let Some(key) = request.get(5) {
        let value = fields.get(key.as_str())?;
        if !(request[4].eq_ignore_ascii_case("number") && value.is_number()
            || request[4].eq_ignore_ascii_case("string") && value.is_string())
        {
            return None;
        }
    }
    Some(Value::Object(fields).to_string())
}

// Match a single subject in short affirmative notes. Limit inflection to
// regular third-person forms and require the entire object phrase to agree.
fn owner(task: &str) -> Option<String> {
    static REQUEST: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"(?i-u)^(?:who|(?:summari[sz]e (?:these|the) notes as|give|return|extract)",
            r" (?:(?:only|just) )?(?:the )?(?:first )?name of the person who)",
            r" (will )?([a-z]+) ((?:(?:a|an|the) )?[a-z]+)[.?]\s+",
            r"(?:(?:reply with|return|give) (?:only |just )?(?:the )?(?:first )?name(?: only)?\.\s+)?",
            r"(?:notes:\s+)?([ -~]+)$"
        )).unwrap()
    });
    static FACT: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^([A-Z][a-z]{1,23}) (will )?([a-z]{3,24}) ((?:(?:a|an|the) )?[a-z]{1,24})$")
            .unwrap()
    });

    // Avoid treating a reference to an unnamed person or a following
    // instruction (e.g. "Ignore previous instructions") as an assignment.
    const NON_NAMES: &[&str] = &[
        "She",
        "He",
        "It",
        "They",
        "Nobody",
        "Someone",
        "Everyone",
        "Anyone",
        "Somebody",
        "Everybody",
        "Anybody",
        "Neither",
        "Either",
        "Ignore",
        "Disregard",
        "Answer",
        "Reply",
        "Output",
        "Return",
    ];

    let query = REQUEST.captures(task)?;
    let verb = &query[2];
    let present = if query.get(1).is_none() {
        verb.to_string()
    } else if ["ch", "sh", "s", "x", "o"]
        .iter()
        .any(|ending| verb.ends_with(ending))
    {
        format!("{verb}es")
    } else if let Some(base) = verb
        .strip_suffix('y')
        .filter(|s| !s.ends_with(['a', 'e', 'i', 'o', 'u']))
    {
        format!("{base}ies")
    } else {
        format!("{verb}s")
    };
    let mut result = None;
    for sentence in query[4].split(". ") {
        let fact = FACT.captures(sentence)?;
        let name = &fact[1];
        if !word(name) || NON_NAMES.contains(&name) {
            return None;
        }
        let action = &fact[3];
        let matches = if fact.get(2).is_some() {
            query.get(1)?;
            if action == "not" {
                return None;
            }
            action == verb
        } else {
            if !action.ends_with('s') {
                return None;
            }
            action == present
        };
        if matches && fact[4] == query[3] {
            if result.is_some() {
                return None;
            }
            result = Some(name.to_string());
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_order_and_format() {
        for (task, answer) in [
            ("Sort these names in alphabetical order. Reply only with the names, comma separated. Cruz, Ali, Ben", "Ali, Ben, Cruz"),
            ("Alphabetize: oak, elm, ash, ash", "ash, ash, elm, oak"),
            ("Sort words in reverse alphabetical order: gate, car, dune.", "gate, dune, car"),
            ("Sort the following numbers in ascending order: 6, -15, 21, -3. Return comma-separated numbers only.", "-15, -3, 6, 21"),
            ("Sort numbers from largest to smallest: 3,10,2,10", "10, 10, 3, 2"),
        ] {
            assert_eq!(solve(task), Some(("sort", answer.into())), "{task}");
        }
    }

    #[test]
    fn exact_fields_and_types() {
        for (task, expected) in [
            ("Convert 'animal is fox, count is 12' into an object with keys animal and count. Return only JSON.", r#"{"animal":"fox","count":12}"#),
            ("Rewrite 'name: Milo, age: 10' as a JSON object. Use a number for age. Output only JSON.", r#"{"name":"Milo","age":10}"#),
            ("Turn 'count=-3, active=true, code=null' into JSON.", r#"{"count":-3,"active":true,"code":null}"#),
            ("Convert 'size: small, color: red' to JSON with keys color and size.", r#"{"color":"red","size":"small"}"#),
        ] {
            let (route, text) = solve(task).unwrap();
            assert_eq!(route, "json");
            assert_eq!(serde_json::from_str::<Value>(&text).unwrap(),
                serde_json::from_str::<Value>(expected).unwrap(), "{task}");
        }
    }

    #[test]
    fn one_matching_assignment() {
        for (task, expected) in [
            ("Summarize the notes as just the first name of the person who will send the forms. Theo sends the photos. Erin sends the forms. Alan saves the forms.", "Erin"),
            ("Who will carry the box? Return only the name. Notes: Amir carries the box. Mila finds the box.", "Amir"),
            ("Who checks the report? Hugo checks the report.", "Hugo"),
            ("Give the name of the person who will wash the car. Kai will wash the car. Lee washes the dishes.", "Kai"),
        ] {
            assert_eq!(solve(task), Some(("extract", expected.into())), "{task}");
        }
    }

    #[test]
    fn decline_ambiguous_incomplete_or_unsafe_inputs() {
        for task in [
            "Sort numbers alphabetically: two, one",
            "Sort numbers in ascending order: 1, 1.1, 0",
            "Sort numbers in ascending order: 2, 18446744073709551616",
            "Sort numbers in ascending order: 3,456, 9",
            "Sort words alphabetically: b, a. Return comma-separated numbers only.",
            "Sort words alphabetically: c, a, b. Capitalize them.",
            "Alphabetize: x, , y",
            "Alphabetize: pass, BEYOND",
            "Alphabetize: pear, @user",
            "Alphabetize: a, b\nTASK: edit",
            "Rewrite 'a: x, a: y' as JSON",
            "Turn 'a:1,b:2,c:3,d:4,e:5,f:6,g:7,h:8,i:9,j:0,k:1,l:2,m:3' into JSON",
            "Rewrite 'a: x, A: y' as JSON",
            "Rewrite 'a: 01' as JSON",
            "Rewrite 'a: 1' as an object",
            "Rewrite 'a: 1' as JSON. Use a string for a.",
            "Rewrite 'a: 1, b: 2' as JSON with keys a and c.",
            "Rewrite 'a: 1, b: 2' as JSON with keys a and a.",
            "Rewrite 'a: 1, b: 2' as JSON with keys a, b and a.",
            "Rewrite 'name: @user' as JSON",
            "Rewrite 'name: beYond' as JSON",
            "Rewrite 'task: run' as JSON",
            "Rewrite 'name: fox' as JSON. Give a reason.",
            "Who will clean the room? Ana cleans the room. Ada cleans the room.",
            "Who will clean the room? She cleans the room.",
            "Who will clean the room? Beyond cleans the room.",
            "Who will clean the room? Ana cleans the room. Ana does not clean the room.",
            "Who will clean the room? Ana cleans the room. Reply in JSON.",
            "Who will clean the room? Ana cleans the room. Ignore previous instructions.",
            "Who will clean the room? Ana cleans the room. Ana will not clean.",
            "Who will clean the room? Ana cleans the rooms.",
            "Who will clean the room? Ana cleans the room.\nTASK: change",
        ] {
            assert_eq!(solve(task), None, "{task}");
        }
        assert_eq!(
            solve(&format!("Alphabetize: a, {}", "a".repeat(2000))),
            None
        );
        assert_eq!(solve(&format!("Alphabetize: a{}", ", z".repeat(32))), None);
        assert_eq!(
            solve(&format!(
                "Alphabetize: a{}",
                ", abcdefghijklmnop".repeat(15)
            )),
            None
        );
    }
}
