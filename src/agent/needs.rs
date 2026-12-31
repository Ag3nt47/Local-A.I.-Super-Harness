//! What a test asks of the code that the code does not offer. A small model
//! often takes such a call for a slip of the test, so this says it in words.
//! A wrong word here is worse than none: in doubt nothing is said.
pub(super) mod code;

use self::code::{
    bare, calls, close, mentions, rebound, shallow, split, statement, Call, Def, Facts, Param,
    Tongue,
};
use super::{
    atlas::Atlas,
    pattern,
    place::Place,
    suite::{self, Taken},
    tools,
};
use regex::Regex;
use std::{
    collections::{BTreeSet, HashSet},
    ops::Range,
    sync::LazyLock,
};

/// One thing that is missing.
#[derive(Clone, Debug, PartialEq)]
pub struct Gap {
    pub name: String,
    /// The function it is missing from, where that is known.
    pub place: Option<Place>,
    /// The gap in words, for a model to read.
    pub line: String,
}

/// No more than a small model takes in.
const MOST: usize = 5;
/// The most characters of a line of the test that are repeated.
const WIDE: usize = 120;

/// What a test asks for in vain, in the order of the test.
pub fn gaps(atlas: &Atlas, source: &suite::Source, subject: &suite::Subject) -> Vec<Gap> {
    let Some(tongue) = Tongue::of(&source.path) else {
        return Vec::new();
    };
    // A test that names nothing of the project asks nothing of it.
    if subject.names.is_empty() {
        return Vec::new();
    }
    let test = Test::read(atlas, source, tongue);
    let mut found = test.absent();
    found.extend(test.changed());
    found.sort_by_key(|(at, _)| *at);
    let mut out: Vec<Gap> = Vec::new();
    for (_, gap) in found {
        if !out.iter().any(|g| g.line == gap.line) {
            out.push(gap);
        }
    }
    out.truncate(MOST);
    out
}

fn among(list: &str, name: &str) -> bool {
    list.contains(&format!(" {name} "))
}

struct Test<'a> {
    atlas: &'a Atlas,
    source: &'a suite::Source,
    tongue: Tongue,
    /// The test without comments and strings.
    code: String,
    calls: Vec<Call>,
    taken: Vec<Taken>,
    /// The whole test file.
    page: Facts,
    /// The files of the project that hold a name the test uses.
    files: Vec<Facts>,
}

impl<'a> Test<'a> {
    fn read(atlas: &'a Atlas, source: &'a suite::Source, tongue: Tongue) -> Self {
        let code = bare(&source.text, tongue, false);
        let calls = calls(&code, tongue);
        let used: BTreeSet<&str> = words(&code).collect();
        let mut taken = suite::taken(atlas, source);
        taken.retain(|t| used.contains(t.name.as_str()));
        let whole = atlas.page(&source.path).map_or("", |p| p.text.as_str());
        let holds = |text: &str| words(text).any(|w| used.contains(w));
        let files = atlas
            .pages
            .iter()
            .filter(|p| !tools::is_test(&p.path))
            .filter(|p| taken.iter().any(|t| t.path == p.path) || holds(&p.text))
            .filter_map(|p| Some(Facts::read(&p.path, &p.text, Tongue::of(&p.path)?)))
            .filter(|f| f.tongue == tongue)
            .collect();
        Self {
            page: Facts::read(&source.path, whole, tongue),
            atlas,
            source,
            tongue,
            code,
            calls,
            taken,
            files,
        }
    }

    fn file<'b>(&'b self, path: &str) -> Option<&'b Facts> {
        self.files.iter().find(|f| f.path == path)
    }

    /// Whether a file that nobody can read for certain speaks of a name.
    fn unclear(&self, name: &str) -> bool {
        let bad = |f: &&Facts| !f.clear;
        self.files
            .iter()
            .filter(bad)
            .any(|f| words(&f.code).any(|w| w == name))
    }

    /// Whether the test file gives a name a meaning of its own, or replaces
    /// what stands behind it.
    fn own(&self, name: &str) -> bool {
        let word = regex::escape(name);
        let bound = pattern(&format!(
            r"(?m)(?:^|[;{{])[ \t]*(?:const |let |var )?(?:[\w$]+,[ ]*)*{word}(?:,[ ]*[\w$]+)*[ \t]*=\s*((?:await\s+)?\w*)"
        ));
        // `const load = require(…)` is an import.
        let bound = |code: &str| {
            let mut all = bound.captures_iter(code);
            all.any(|c| &c[1] != "require" && !c[1].ends_with("import"))
        };
        let outside = |d: &&Def| d.owner.is_none() && d.name == name;
        bound(&self.code)
            || bound(&shallow(&self.page.code, 0..self.page.code.len()))
            || rebound(&self.code, name, self.tongue)
            || self.page.defs.iter().filter(outside).any(|d| {
                !d.inner
                    || self
                        .code
                        .contains(self.page.code[d.body.clone()].trim_end())
            })
            || self.replaced(name)
    }

    /// Whether a line of the test file that replaces something names this.
    fn replaced(&self, name: &str) -> bool {
        static STAND_IN: LazyLock<Regex> =
            LazyLock::new(|| pattern(r"(?i)mock|patch|\bspy|stub|setattr"));
        let text = self.atlas.page(&self.source.path);
        let text = text.map_or("", |p| p.text.as_str());
        text.lines()
            .filter(|l| STAND_IN.is_match(l))
            .any(|l| words(l).any(|w| w == name))
    }

    /// The text of a call as the test writes it, in one line.
    fn shown(&self, call: &Call) -> String {
        let text = &self.source.text[call.span.clone()];
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if text.chars().count() <= WIDE {
            return text;
        }
        text.chars().take(WIDE).chain(" …".chars()).collect()
    }

    /// The file that a module name of the test stands for.
    fn module<'b>(&'b self, name: &str) -> Option<&'b Facts> {
        if self.own(name) {
            return None;
        }
        for taken in &self.taken {
            if taken.through.as_deref() == Some(name) || taken.whole && taken.name == name {
                return self.file(&taken.path);
            }
            if taken.name == name && taken.through.is_none() {
                return self.file(&below(taken)?);
            }
        }
        None
    }

    /// Names that the test takes from a file which does not have them, and
    /// methods that a class of the project does not have.
    fn absent(&self) -> Vec<(usize, Gap)> {
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        for taken in &self.taken {
            // Two imports of one name leave open which of them counts here.
            let twice = |t: &&Taken| t.name == taken.name && t.path != taken.path;
            let plain = taken.through.is_none();
            if !seen.insert((&taken.name, &taken.path))
                || self.taken.iter().any(|t| twice(&t))
                || plain && self.own(&taken.name)
                || !self.lacks(taken)
            {
                continue;
            }
            let call = self.calls.iter().find(|c| {
                c.name == taken.name
                    && c.via.as_ref().map(|v| &self.code[v.clone()]) == taken.through.as_deref()
            });
            // `from app import store` may mean a file still to be written.
            let package = taken.path.ends_with("/__init__.py");
            if package && plain && call.is_none() {
                continue;
            }
            let Some((at, use_)) = call
                .map(|c| (c.span.start, format!("calls {}", self.shown(c))))
                .or_else(|| self.mention(taken))
            else {
                continue;
            };
            let Taken { name, path, .. } = taken;
            let line = if taken.whole {
                format!("{path} does not exist yet. The test loads it as {name} and {use_}.")
            } else {
                let verb = match self.tongue {
                    Tongue::Python => "define",
                    Tongue::Script => "export",
                };
                format!("{path} must {verb} {name}. The test {use_}.")
            };
            let (name, place) = (name.clone(), None);
            out.push((at, Gap { name, place, line }));
        }
        for call in self.calls.iter().filter(|c| c.via.is_some()) {
            if let Some((class, file)) = self.without(call) {
                let name = format!("{class}.{}", call.name);
                if seen_line(&out, &name) {
                    continue;
                }
                let line = format!(
                    "{} must define {name}. The test calls {}.",
                    file.path,
                    self.shown(call)
                );
                let place = None;
                out.push((call.span.start, Gap { name, place, line }));
            }
        }
        out
    }

    /// The first line of the test that uses a name without calling it.
    fn mention(&self, taken: &Taken) -> Option<(usize, String)> {
        let full = match &taken.through {
            Some(module) => format!("{module}.{}", taken.name),
            None => taken.name.clone(),
        };
        let mut at = 0;
        for line in self.code.split_inclusive('\n') {
            let text = line.trim_start();
            let import = ["import ", "from ", "const {", "} = require"];
            if !import.iter().any(|w| text.starts_with(w))
                && line.match_indices(&full).any(|(n, _)| {
                    let word = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
                    !line[..n].ends_with(|c| word(c) || c == '.')
                        && !line[n + full.len()..].starts_with(word)
                })
            {
                let shown = self.source.text[at..at + line.len()].trim();
                let shown: String = shown.chars().take(WIDE).collect();
                let shown = shown.trim_end_matches([':', ';', '{', ' ']);
                return Some((at, format!("uses it: {shown}")));
            }
            at += line.len();
        }
        None
    }

    /// Whether it is certain that a file does not have what is taken from it.
    fn lacks(&self, taken: &Taken) -> bool {
        let path = taken.path.as_str();
        if taken.name.is_empty() || tools::is_test(path) {
            return false;
        }
        let Some(file) = self.file(path) else {
            return self.atlas.page(path).is_none() && self.unwritten(path);
        };
        if !file.clear || taken.whole {
            return false;
        }
        match self.tongue {
            Tongue::Python => {
                let module = below(taken).is_some_and(|p| self.atlas.page(&p).is_some());
                let folder = format!("{}/{}/", folder(path), taken.name);
                !module
                    && !self.atlas.pages.iter().any(|p| p.path.starts_with(&folder))
                    && !binds(file, &taken.name)
            }
            Tongue::Script => exports(file).is_some_and(|all| !all.contains(taken.name.as_str())),
        }
    }

    /// Whether a file that is not there can only be one of the project's own.
    fn unwritten(&self, path: &str) -> bool {
        let stem = path.rsplit_once('.').map_or(path, |(stem, _)| stem);
        // The same module elsewhere, or under another ending, is no gap.
        let other = |p: &str| {
            p.starts_with(&format!("{stem}."))
                || p.starts_with(&format!("{stem}/"))
                || p.ends_with(&format!("/{path}"))
        };
        if self.atlas.pages.iter().any(|p| other(&p.path)) {
            return false;
        }
        match self.tongue {
            // A module without a folder may be a package of someone else.
            Tongue::Python => {
                let home = folder(path);
                let ours = |p: &str| !tools::is_test(p) && p.starts_with(&format!("{home}/"));
                !home.is_empty()
                    && self
                        .atlas
                        .pages
                        .iter()
                        .any(|p| ours(&p.path) && p.path.ends_with(".py"))
            }
            // What a build writes is often kept out of sight.
            Tongue::Script => {
                let built = |part: &str| ["build", "dist", "out"].contains(&part);
                Tongue::of(path) == Some(Tongue::Script) && !path.split('/').any(built)
            }
        }
    }

    /// The class of the project that an object was certainly made from, when
    /// it certainly lacks the method called.
    fn without(&self, call: &Call) -> Option<(String, &Facts)> {
        let via = &self.code[call.via.clone()?];
        let name = match self.made(via, 0) {
            Some(name) => name,
            None if self.is_class(via) => via.to_owned(),
            None => return None,
        };
        if self.refused(call, "AttributeError") {
            return None;
        }
        let (file, class) = self.class(&name)?;
        let code = &file.code[class.body.clone()];
        let word = regex::escape(&call.name);
        let member = match self.tongue {
            Tongue::Python => {
                r"\b__getattr(?:ibute)?__\b|\bsetattr\b|\b__dict__\b|\b__slots__\b|\bmetaclass\b|(?:\bself\.|^\s*|\bcls\.)WORD\s*(?:,[^=\n]*)?(?::[^=\n]+)?=[^=]"
            }
            Tongue::Script => {
                r"\bthis\s*\[|\bObject\.(?:assign|definePropert)|\bProxy\b|^\s*\[|\bthis\.WORD\s*=[^=]|(?:^|[;{])\s*(?:static\s+)?WORD\s*="
            }
        };
        let member = pattern(&format!("(?m){}", member.replace("WORD", &word)));
        // Methods may also be hung on a class from outside.
        let hung = pattern(&format!(
            r"\b{0}\.(?:prototype\b|{word}\s*=[^=])|\b(?:setattr|assign|definePropert\w*)\s*\(\s*{0}\b",
            regex::escape(&name)
        ));
        let whole = self.files.iter().chain([&self.page]);
        let has = self
            .defs(&call.name)
            .any(|(_, d)| d.owner.as_deref() == Some(&name));
        (!class.more
            && !has
            && !member.is_match(code)
            && !whole.clone().any(|f| hung.is_match(&f.code))
            && !among(INHERITED, &call.name)
            && !self.replaced(&call.name)
            && !self.replaced(&name))
        .then_some((name, file))
    }

    /// Definitions of a name that others can reach.
    fn defs<'b>(&'b self, name: &str) -> std::vec::IntoIter<(&'b Facts, &'b Def)> {
        let all = self.files.iter();
        let all = all.flat_map(|f| f.defs.iter().map(move |d| (f, d)));
        let all: Vec<_> = all.filter(|(_, d)| d.name == name && !d.inner).collect();
        all.into_iter()
    }

    /// The one class of that name.
    fn class<'b>(&'b self, name: &str) -> Option<(&'b Facts, &'b Def)> {
        let mut all = self.defs(name).filter(|(_, d)| d.owner.is_none());
        let one = all.next().filter(|(f, d)| d.class && f.clear)?;
        (all.next().is_none() && !self.unclear(name)).then_some(one)
    }

    /// Whether a name in the test is a class of the project itself.
    fn is_class(&self, name: &str) -> bool {
        self.taken
            .iter()
            .any(|t| t.name == name && !t.path.is_empty())
            && self.class(name).is_some()
            && !self.own(name)
    }

    /// The class of the project that an expression of the test is made from,
    /// where the test shows that beyond doubt.
    fn made(&self, text: &str, depth: usize) -> Option<String> {
        static ROOT: LazyLock<Regex> =
            LazyLock::new(|| pattern(r"^(new\s+)?((?:(?:self|this)\.)?[A-Za-z_$][\w$]*)\s*(\()"));
        let text = text.trim();
        let text = text.strip_prefix("await ").unwrap_or(text).trim();
        if depth > 3 {
            return None;
        }
        let Some(c) = ROOT.captures(text) else {
            return self.assigned(text, depth);
        };
        let name = &c[2];
        let end = close(text, c.get(3)?.start())?;
        let new = c.get(1).is_some() || self.tongue == Tongue::Python;
        let class = if new && self.is_class(name) {
            name.to_owned()
        } else {
            self.returned(name, depth)?
        };
        self.chained(class, &text[end + 1..])
    }

    /// What is left of an object after calls such as `.add(1).add(2)`: itself,
    /// when each of them gives it back.
    fn chained(&self, class: String, rest: &str) -> Option<String> {
        static NEXT: LazyLock<Regex> =
            LazyLock::new(|| pattern(r"^\s*\.\s*([A-Za-z_$][\w$]*)\s*(\()"));
        let mut rest = rest;
        while !rest.trim().is_empty() {
            let c = NEXT.captures(rest)?;
            let end = close(rest, c.get(2)?.start())?;
            let mut own = self
                .defs(&c[1])
                .filter(|(_, d)| d.owner.as_deref() == Some(&class));
            let back = own.next().is_some_and(|(f, d)| {
                let all = returns(&f.code[d.body.clone()]);
                !all.is_empty() && all.iter().all(|r| ["self", "this"].contains(r))
            });
            if !back {
                return None;
            }
            rest = &rest[end + 1..];
        }
        Some(class)
    }

    /// What a variable of the test holds, by all that is ever put into it. One
    /// that also gets its value in another way may hold anything.
    fn assigned(&self, name: &str, depth: usize) -> Option<String> {
        static PATH: LazyLock<Regex> = LazyLock::new(|| pattern(r"^[\w$]+(?:\.[\w$]+)*$"));
        if !PATH.is_match(name) || rebound(&self.code, name, self.tongue) {
            return None;
        }
        let word = regex::escape(name);
        let put = pattern(&format!(
            r"(?m)(?:^|[;{{])[ \t]*(?:const |let |var )?{word}[ \t]*(?::[^=\n]+)?=([^=>])"
        ));
        let values = |code: &str| -> Vec<Option<String>> {
            let all = put.captures_iter(code).filter_map(|c| c.get(1));
            all.map(|m| self.made(&code[m.start()..statement(code, m.start())], depth + 1))
                .collect()
        };
        let mut all = values(&self.code);
        if all.is_empty() {
            return None;
        }
        // The helper that gives a name its value may not be where it is used.
        let outside = match self.tongue {
            Tongue::Python => pattern(&format!(r"(?m)^{word}[ \t]*(?::[^=\n]+)?=[^=]")),
            Tongue::Script => put.clone(),
        };
        let page = match self.tongue {
            Tongue::Python => self.page.code.clone(),
            Tongue::Script => shallow(&self.page.code, 0..self.page.code.len()),
        };
        for found in outside.find_iter(&page) {
            let end = statement(&self.page.code, found.end() - 1);
            all.extend(values(&self.page.code[found.start()..end]));
        }
        only(all)
    }

    /// What a helper of the test file gives back.
    fn returned(&self, name: &str, depth: usize) -> Option<String> {
        let plain = name.rsplit('.').next().unwrap_or(name);
        let method = plain != name;
        let mut helpers = self
            .page
            .defs
            .iter()
            .filter(|d| d.name == plain && !d.class && d.owner.is_some() == method);
        let one = helpers.next().filter(|d| !d.more)?;
        if helpers.next().is_some() {
            return None;
        }
        let all = returns(&self.page.code[one.body.clone()]).into_iter();
        only(all.map(|value| self.made(value, depth + 1)).collect())
    }

    /// The one function that a call reaches.
    fn target<'b>(&'b self, call: &Call) -> Option<(&'b Facts, &'b Def)> {
        let name = call.name.as_str();
        if self.unclear(name) || self.replaced(name) {
            return None;
        }
        let Some(via) = &call.via else {
            let mut from = self
                .taken
                .iter()
                .filter(|t| t.name == name && t.through.is_none());
            let taken = from.next()?;
            if from.any(|t| t.path != taken.path) || self.own(name) {
                return None;
            }
            let mut all = self.defs(name).filter(|(_, d)| d.owner.is_none());
            let (file, def) = all.next()?;
            if all.next().is_some() || assigned(file, name) {
                return None;
            }
            if !def.class {
                return (!call.new).then_some((file, def));
            }
            // A class is called with what its constructor takes.
            let maker = match self.tongue {
                Tongue::Python => "__init__",
                Tongue::Script => "constructor",
            };
            let more = pattern(r"\b(?:__new__|metaclass)\b").is_match(&file.code[def.body.clone()]);
            let mut makers = file
                .defs
                .iter()
                .filter(|d| d.name == maker && !d.inner && d.owner.as_deref() == Some(name));
            let one = makers.next()?;
            let sure = makers.next().is_none() && !more;
            return (sure && !def.marked).then_some((file, one));
        };
        let via = &self.code[via.clone()];
        if via.is_empty() || ["self", "cls", "this"].contains(&via) {
            return None;
        }
        let mut all = self.defs(name);
        let (file, def) = all.next()?;
        if all.next().is_some() || def.class || assigned(file, name) {
            return None;
        }
        let Some(owner) = def.owner.as_deref() else {
            return (self.module(via)?.path == file.path).then_some((file, def));
        };
        self.class(owner)?;
        let fits = match self.made(via, 0) {
            Some(class) => class == owner && !def.fixed,
            // Whatever else has a method of that name, it is not this one.
            None => via == owner && def.fixed && self.is_class(via),
        };
        fits.then_some((file, def))
    }

    /// Whether the test may be content with the error that a call of what is
    /// not there gives. Such a call is no wish for more.
    fn refused(&self, call: &Call, error: &str) -> bool {
        if self.tongue == Tongue::Python {
            return words(&self.code).any(|w| [error, "Exception", "BaseException"].contains(&w));
        }
        self.calls.iter().any(|outer| {
            let within = |v: &&Range<usize>| v.start <= call.span.start && call.span.end <= v.end;
            if !outer.values.iter().any(|v| within(&v)) {
                return false;
            }
            // `throws(f, /cycle/)` and `expect(f).toThrow(CycleError)` tell the
            // error they mean from others.
            let kind = match outer.name.as_str() {
                "throws" | "rejects" => outer.values.get(1).cloned(),
                "expect" => {
                    let by = |c: &&Call| {
                        c.name.starts_with("toThrow")
                            && c.via.as_ref().is_some_and(|v| v.start == outer.span.start)
                    };
                    let Some(end) = self.calls.iter().find(by) else {
                        return false;
                    };
                    end.values.first().cloned()
                }
                _ => return false,
            };
            kind.is_none_or(|kind| {
                let kind = &self.source.text[kind];
                kind.starts_with(['\'', '"', '`']) || ["Error", "TypeError"].contains(&kind)
            })
        })
    }

    /// Calls that a function of the project does not take the way they are.
    fn changed(&self) -> Vec<(usize, Gap)> {
        let mut out: Vec<(usize, Gap)> = Vec::new();
        // By function: the call that came first, and all names it lacks.
        let mut unknown: Vec<(usize, &Facts, &Def, BTreeSet<String>)> = Vec::new();
        for call in &self.calls {
            if self.refused(call, "TypeError") {
                continue;
            }
            let Some((file, def)) = self.target(call) else {
                continue;
            };
            let Some(params) = def.params.as_ref().filter(|_| !def.more) else {
                continue;
            };
            let (names, count) = match self.tongue {
                Tongue::Python => match misfit(&self.code, call, params) {
                    Some(Misfit::Names(names)) => (names, None),
                    Some(Misfit::Count(n)) => (BTreeSet::new(), Some(n)),
                    None => continue,
                },
                Tongue::Script => (self.unread(call, file, def, params), None),
            };
            if let Some(count) = count {
                let (name, place) = place(file, def);
                let said = |g: &Gap| g.place.as_ref() == Some(&place) && g.line.contains(" value");
                if out.iter().any(|(_, g)| said(g)) {
                    continue;
                }
                let values = match count {
                    0 => "no values".to_owned(),
                    1 => "1 value".to_owned(),
                    n => format!("{n} values"),
                };
                let mut line = format!(
                    "{name} is called with {values}: {}. It takes ({}) now.",
                    self.shown(call),
                    list(params)
                );
                if count > params.iter().filter(|p| !p.named).count() {
                    line += self.keep(call, params);
                }
                let place = Some(place);
                out.push((call.span.start, Gap { name, place, line }));
            } else if !names.is_empty() {
                match unknown
                    .iter_mut()
                    .find(|(_, f, d, _)| f.path == file.path && d.body == def.body)
                {
                    Some((_, _, _, all)) => all.extend(names),
                    None => unknown.push((call.span.start, file, def, names)),
                }
            }
        }
        for (at, file, def, names) in unknown {
            let (name, place) = place(file, def);
            let params = def.params.as_deref().unwrap_or_default();
            let line = match self.tongue {
                Tongue::Python => {
                    let names: Vec<String> = names.iter().map(|n| format!("{n}=")).collect();
                    let call = self.calls.iter().find(|c| c.span.start == at);
                    format!(
                        "{name} is called with {}. It takes ({}) now.{}",
                        names.join(", "),
                        list(params),
                        call.map_or("", |call| self.keep(call, params))
                    )
                }
                Tongue::Script => {
                    let names: Vec<String> = names.iter().map(|n| format!("{n}:")).collect();
                    format!(
                        "{name} is called with {} in its options. No file of the project reads {} yet.",
                        names.join(", "),
                        if names.len() == 1 { "it" } else { "them" }
                    )
                }
            };
            let place = Some(place);
            out.push((at, Gap { name, place, line }));
        }
        out
    }

    /// A word for a function that others call the way it is now.
    fn keep(&self, call: &Call, params: &[Param]) -> &'static str {
        let fits = |code: &str| {
            let all = calls(code, self.tongue).into_iter();
            all.filter(|c| c.name == call.name && c.via.is_some() == call.via.is_some())
                .filter(|c| misfit(code, c, params).is_none())
                .count()
        };
        // Methods of one name are told apart by their class.
        let owner = self
            .target(call)
            .and_then(|(_, d)| d.owner.clone())
            .unwrap_or_else(|| call.name.clone());
        let others = self.atlas.pages.iter().filter(|p| {
            tools::is_test(&p.path)
                && Tongue::of(&p.path) == Some(self.tongue)
                && words(&p.text).any(|w| w == owner)
        });
        let tests: usize = others
            .map(|p| fits(&bare(&p.text, self.tongue, false)))
            .sum();
        if tests > fits(&self.code) {
            " Other tests call it without: keep that working."
        } else if !self.atlas.uses(&call.name, 1).is_empty()
            && self
                .files
                .iter()
                .any(|f| words(&f.code).any(|w| w == owner) && fits(&f.code) > 0)
        {
            " Other code calls it without: keep that working."
        } else {
            ""
        }
    }

    /// Keys of an options object that nothing in the project reads.
    fn unread(&self, call: &Call, file: &Facts, def: &Def, params: &[Param]) -> BTreeSet<String> {
        const OPTIONS: [&str; 4] = ["options", "opts", "settings", "config"];
        let mut out = BTreeSet::new();
        let body = &file.code[def.body.clone()];
        // Such a function may take an object for what it holds, whatever that is.
        let any = pattern(
            r"\barguments\b|\bJSON\.|\bObject\.(?:keys|entries|values|assign|fromEntries)\b|\bfor\s*\([^)]*\sin\s|\b(?:options|opts|settings|config)\s*\[",
        );
        let spread = |v: &Range<usize>| self.code[v.clone()].starts_with("...");
        if any.is_match(body) || call.values.iter().any(spread) {
            return out;
        }
        for (at, value) in call.values.iter().enumerate() {
            let options = params
                .get(at)
                .is_none_or(|p| !p.parts.is_empty() || OPTIONS.contains(&p.name.as_str()));
            let object = self.code[value.clone()].starts_with('{')
                && close(&self.code, value.start) == Some(value.end - 1);
            if !options || !object {
                continue;
            }
            // What is handed on may be read by code that is not of the project.
            let name = params.get(at).map_or("", |p| p.name.as_str());
            let list = file.code[..def.body.start].ends_with('(');
            let list = list
                .then(|| close(&file.code, def.body.start - 1))
                .flatten();
            let from = list.unwrap_or(def.body.start + name.len());
            if !name.is_empty() && handed_on(&file.code, from..def.body.end, name, 0) {
                return BTreeSet::new();
            }
            for key in split(&self.code, value.start + 1..value.end - 1, self.tongue) {
                // The text, since a key may stand in quotes.
                let key = self.source.text[key].trim_start_matches(['"', '\'']);
                let word = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
                let name = &key[..key.find(|c| !word(c)).unwrap_or(key.len())];
                if name.is_empty() {
                    if key.starts_with("...") {
                        return BTreeSet::new();
                    }
                } else if !self.read_anywhere(name) {
                    out.insert(name.to_owned());
                }
            }
        }
        out
    }

    /// Whether a file of the project uses a name, in quotes or not. That a
    /// comment speaks of it does not count.
    fn read_anywhere(&self, name: &str) -> bool {
        let ours = |p: &&super::atlas::Page| !tools::is_test(&p.path);
        self.atlas.pages.iter().filter(ours).any(|p| {
            p.text.contains(name)
                && match Tongue::of(&p.path) {
                    Some(tongue) => words(&bare(&p.text, tongue, true)).any(|w| w == name),
                    None => words(&p.text).any(|w| w == name),
                }
        })
    }
}

/// Methods that every object has.
const INHERITED: &str = " hasOwnProperty isPrototypeOf propertyIsEnumerable toLocaleString \
toString valueOf mro ";

fn seen_line(all: &[(usize, Gap)], name: &str) -> bool {
    all.iter().any(|(_, g)| g.name == name)
}

fn words(text: &str) -> impl DoubleEndedIterator<Item = &str> {
    text.split(|c: char| !c.is_alphanumeric() && c != '_' && c != '$')
        .filter(|w| !w.is_empty())
}

fn folder(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(folder, _)| folder)
}

/// The module that `from app import store` means when `app` is a package.
fn below(taken: &Taken) -> Option<String> {
    let folder = taken
        .path
        .strip_suffix("/__init__.py")
        .or(taken.path.strip_suffix(".py"))?;
    Some(format!("{folder}/{}.py", taken.name))
}

/// A function as a reader names it, and as the map does.
fn place(file: &Facts, def: &Def) -> (String, Place) {
    let full = match &def.owner {
        Some(owner) => format!("{owner}.{}", def.name),
        None => def.name.clone(),
    };
    let made = ["__init__", "constructor"].contains(&def.name.as_str());
    let name = def.owner.clone().filter(|_| made);
    let place = Place {
        path: file.path.clone(),
        name: full.clone(),
    };
    (name.unwrap_or(full), place)
}

/// Parameters as they are written, without defaults.
fn list(params: &[Param]) -> String {
    let mut out: Vec<&str> = Vec::new();
    for (at, param) in params.iter().enumerate() {
        if param.named && !params[..at].iter().any(|p| p.named) {
            out.push("*");
        }
        out.push(&param.name);
    }
    out.join(", ")
}

/// The values that a function gives back, as they are written.
fn returns(body: &str) -> Vec<&str> {
    static BACK: LazyLock<Regex> = LazyLock::new(|| pattern(r"\breturn\b"));
    BACK.find_iter(body)
        .map(|m| body[m.end()..statement(body, m.end())].trim())
        .collect()
}

/// The one thing that all of these are.
fn only(mut all: Vec<Option<String>>) -> Option<String> {
    all.dedup();
    all.pop().filter(|_| all.is_empty()).flatten()
}

/// Whether a JavaScript function does more with an object than to read members
/// of it by name, so that others may read the rest.
fn handed_on(code: &str, within: Range<usize>, name: &str, depth: usize) -> bool {
    static MEMBER: LazyLock<Regex> = LazyLock::new(|| pattern(r"^(?:\?\.|\.)\s*[A-Za-z_$#]"));
    static ASKED: LazyLock<Regex> =
        LazyLock::new(|| pattern(r"^(?:=(?:[^=>]|$)|&&|[!=]==?|\?\s*[^?.\s]|instanceof\b)"));
    static ASKING: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?:!|\btypeof|\bif\s*\()$"));
    static PARTS: LazyLock<Regex> = LazyLock::new(|| pattern(r"\{([^{}]*)\}\s*=$"));
    static KEPT: LazyLock<Regex> =
        LazyLock::new(|| pattern(r"(?:^|[^\w$.])((?:this\.)?#?[A-Za-z_$][\w$]*)\s*=$"));
    let text = &code[within.clone()];
    mentions(text, name).any(|at| {
        let before = text[..at].trim_end();
        let after = text[at + name.len()..].trim_start();
        if MEMBER.is_match(after) || ASKED.is_match(after) || ASKING.is_match(before) {
            return false;
        }
        if let Some(c) = PARTS.captures(before) {
            return c[1].contains("...");
        }
        // Under another name it is the same object.
        let Some(c) = KEPT.captures(before).filter(|_| depth < 3) else {
            return true;
        };
        let (other, own) = (&c[1], c[1].starts_with("this."));
        let within = if own { 0..code.len() } else { within.clone() };
        other != name && handed_on(code, within, other, depth + 1)
    })
}

enum Misfit {
    /// Arguments given by a name that the function does not know.
    Names(BTreeSet<String>),
    /// More values than it takes, or fewer than it needs.
    Count(usize),
}

/// How a Python call does not fit a function. None when it fits or when that
/// cannot be said.
fn misfit(code: &str, call: &Call, params: &[Param]) -> Option<Misfit> {
    static NAMED: LazyLock<Regex> = LazyLock::new(|| pattern(r"^([A-Za-z_]\w*)\s*=(?:[^=]|$)"));
    let mut plain = 0;
    let mut names = BTreeSet::new();
    for value in &call.values {
        let text = &code[value.clone()];
        if text.starts_with('*') {
            return None;
        }
        match NAMED.captures(text) {
            Some(c) => drop(names.insert(c[1].to_owned())),
            None => plain += 1,
        }
    }
    let extra: BTreeSet<String> = names
        .iter()
        .filter(|n| !params.iter().any(|p| p.name == **n))
        .cloned()
        .collect();
    if !extra.is_empty() {
        return Some(Misfit::Names(extra));
    }
    let places = params.iter().filter(|p| !p.named);
    let short = params
        .iter()
        .filter(|p| !p.optional && !names.contains(&p.name))
        .count();
    let filled = places.clone().take(plain);
    let filled = filled
        .filter(|p| !p.optional && !names.contains(&p.name))
        .count();
    (plain > places.count() || short > filled).then_some(Misfit::Count(call.values.len()))
}

/// Whether a file also gives a name its value by assignment, so that the
/// definition is not all there is to it.
fn assigned(file: &Facts, name: &str) -> bool {
    pattern(&format!(
        r"(?m)^[ \t]*(?:(?:self|cls|this|[A-Z]\w*)\.)?{}[ \t]*(?::[^=\n]+)?=[^=>]",
        regex::escape(name)
    ))
    .is_match(&file.code)
}

/// Whether a Python file may have a name for others to import.
fn binds(file: &Facts, name: &str) -> bool {
    let word = regex::escape(name);
    let defined = |d: &Def| d.name == name && d.owner.is_none() && !d.inner;
    file.defs.iter().any(defined)
        || pattern(&format!(
            r"(?m)\bimport\s*\*|\b__getattr__\b|\bglobals\s*\(|\bimport\b[^\n(]*\b{word}\b|\bimport\s*\([^)]*\b{word}\b|\b(?:as|for|global)\s+{word}\b|^[^=\n(]*\b{word}\b[^=\n(]*=(?:[^=]|$)|^[ \t]*\([^)\n]*\b{word}\b[^)\n]*\)\s*="
        ))
        .is_match(&file.code)
}

/// The names that a JavaScript file gives away. None when that is not plain
/// to see.
fn exports(file: &Facts) -> Option<HashSet<&str>> {
    static ANY: LazyLock<Regex> =
        LazyLock::new(|| pattern(r"(?:^|[^\w$.])(?:module\.)?exports?\b|\bmodule\s*\["));
    static KNOWN: LazyLock<Regex> = LazyLock::new(|| {
        pattern(
            r"(?:\bmodule\.exports\s*=\s*|\bexport\s*)(\{)|\bexports\.([\w$]+)\s*=[^=]|\bexport\s+(?:async\s+)?(?:function\b\s*\*?|class)\s*([\w$]+)|\bexport\s+(default)\b|\bexport\s+(?:const|let|var)\s",
        )
    });
    // `async load() {}`, `get size() {}` and `*all() {}` give away the name.
    static FIRST: LazyLock<Regex> =
        LazyLock::new(|| pattern(r"^(?:(?:async|get|set)\s+|async\s*\*)?\*?\s*([\w$]+)"));
    let code = file.code.as_str();
    let first = |part: Range<usize>| Some(FIRST.captures(&code[part])?.get(1)?.as_str());
    let mut out = HashSet::new();
    let mut plain = 0;
    for c in KNOWN.captures_iter(code) {
        plain += 1;
        let whole = c.get(0)?;
        if let Some(open) = c.get(1) {
            let module = c[0].starts_with("module");
            // `const api = module.exports = {}` may grow under its other name.
            if module && code[..whole.start()].trim_end().ends_with(['=', '(', ',']) {
                return None;
            }
            let end = close(code, open.start())?;
            for part in split(code, open.end()..end, Tongue::Script) {
                // `load: read` gives away the first name, `read as load` the last.
                out.insert(if module {
                    first(part)?
                } else {
                    words(&code[part]).next_back()?
                });
            }
        } else if let Some(name) = c.get(2).or(c.get(3)).or(c.get(4)) {
            out.insert(name.as_str());
        } else {
            let end = statement(code, whole.end());
            // A list may go on in the next line.
            if code[whole.end()..end].trim_end().ends_with([',', '='])
                || code[end..].trim_start().starts_with([',', '='])
            {
                return None;
            }
            for part in split(code, whole.end()..end, Tongue::Script) {
                out.insert(first(part)?);
            }
        }
    }
    (ANY.find_iter(code).count() == plain).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::atlas::{symbols, Page};

    /// What is said of the test `name` in a project of these files.
    fn found(files: &[(&str, &str)], name: &str) -> Vec<Gap> {
        let page = |(path, text): &(&str, &str)| Page {
            path: (*path).into(),
            text: (*text).into(),
            symbols: symbols(text),
        };
        let atlas = Atlas {
            pages: files.iter().map(page).collect(),
        };
        let case = suite::Case {
            id: name.into(),
            name: name.into(),
            text: String::new(),
            whole: false,
        };
        let source = suite::source(&atlas, &case).expect("the test is written somewhere");
        let subject = suite::subject(&atlas, &source);
        gaps(&atlas, &source, &subject)
    }

    /// The lines for a test of `mill/grain.py` or `lib/grain.js`.
    fn python(code: &str, body: &str) -> Vec<String> {
        let test = format!(
            "import unittest\nfrom unittest import mock\nfrom mill.grain import Mill, grind, sift\n\nclass T(unittest.TestCase):\n    def test_it(self):\n        {}\n",
            body.replace('\n', "\n        ")
        );
        let files = [("mill/grain.py", code), ("tests/test_mill.py", &test)];
        let all = found(&files, "test_it").into_iter();
        all.map(|g| g.line).collect()
    }

    fn script(code: &str, body: &str) -> Vec<String> {
        let test = format!(
            "const {{ test }} = require('node:test');\nconst {{ Mill, grind }} = require('../lib/grain');\n\ntest('it', () => {{\n  {body}\n}});\n"
        );
        let files = [("lib/grain.js", code), ("test/mill.test.js", &test)];
        found(&files, "it").into_iter().map(|g| g.line).collect()
    }

    const PY: &str = "class Mill:\n    def __init__(self, stones, speed=1):\n        self.stones = stones\n\n    def feed(self, sack, *, dry=False):\n        return sack\n\ndef grind(corn):\n    return corn\n\ndef sift(\n    flour,\n    mesh=(1, 2),\n    label=\"a, b)\",\n):\n    return flour\n";
    const JS: &str = "class Mill {\n  constructor(stones) {\n    this.stones = stones;\n  }\n  feed(sack, options = {}) {\n    return options.dry ? sack : null;\n  }\n}\nfunction grind(corn) {\n  return corn;\n}\nmodule.exports = { Mill, grind };\n";

    #[test]
    fn what_a_test_needs_is_said_once() {
        let cases = [
            // More values than it takes.
            (
                "grind('rye', 3)\ngrind('oat', 4)",
                "grind is called with 2 values: grind('rye', 3). It takes (corn) now.",
            ),
            // An argument it does not know, and the class by its own name.
            (
                "Mill(2, wind=3)\nMill(4, wind=5)",
                "Mill is called with wind=. It takes (stones, speed) now.",
            ),
            (
                "m = Mill(2)\nm.feed('rye', wet=True)",
                "Mill.feed is called with wet=. It takes (sack, *, dry) now.",
            ),
            // One that must be given by name.
            (
                "m = Mill(2)\nm.feed('rye', True)",
                "Mill.feed is called with 2 values: m.feed('rye', True). It takes (sack, *, dry) now.",
            ),
            (
                "m = Mill(2)\nm.stop_wheel(1)\nm.stop_wheel(2)",
                "mill/grain.py must define Mill.stop_wheel. The test calls m.stop_wheel(1).",
            ),
            // Too few: the function must learn to do without.
            (
                "Mill()",
                "Mill is called with no values: Mill(). It takes (stones, speed) now.",
            ),
        ];
        for (body, line) in cases {
            assert_eq!(python(PY, body), [line], "{body}");
        }
        let without = PY.replace("def grind", "def crush");
        assert_eq!(
            python(&without, "self.assertEqual(grind('rye'), 'x')"),
            ["mill/grain.py must define grind. The test calls grind('rye')."]
        );
        // A comment that speaks of it defines nothing.
        assert_eq!(
            python(&(without + "# grind comes later\n"), "grind('rye')").len(),
            1
        );
    }

    #[test]
    fn what_a_javascript_test_needs_is_said_once() {
        let cases = [
            (
                "new Mill(2).stopWheel();\n  new Mill(3).stopWheel();",
                "lib/grain.js must define Mill.stopWheel. The test calls new Mill(2).stopWheel().",
            ),
            (
                "const m = new Mill(2);\n  m.feed('rye', { wet: true });",
                "Mill.feed is called with wet: in its options. No file of the project reads it yet.",
            ),
        ];
        for (body, line) in cases {
            assert_eq!(script(JS, body), [line], "{body}");
        }
        let without = JS.replace("Mill, grind }", "Mill }");
        assert_eq!(
            script(&without, "grind('rye');"),
            ["lib/grain.js must export grind. The test calls grind('rye')."]
        );
    }

    #[test]
    fn a_gap_names_the_function_that_lacks_something() {
        let test = "from mill.grain import grind\n\ndef test_new():\n    grind('rye', fine=True)\n\ndef test_old():\n    grind('rye')\n";
        let files = [("mill/grain.py", PY), ("tests/test_mill.py", test)];
        let place = |name: &str| Place {
            path: "mill/grain.py".into(),
            name: name.into(),
        };
        let gap = found(&files, "test_new").remove(0);
        assert_eq!(
            (gap.name.as_str(), gap.place),
            ("grind", Some(place("grind")))
        );
        assert!(gap
            .line
            .ends_with("now. Other tests call it without: keep that working."));
        assert!(found(&files, "test_old").is_empty());
        // A constructor is called by its class and changed by its own name.
        let test = "from mill.grain import Mill\n\ndef test_new():\n    Mill(1, wind=2)\n";
        let files = [("mill/grain.py", PY), ("tests/test_mill.py", test)];
        let gap = found(&files, "test_new").remove(0);
        assert_eq!(
            (gap.name.as_str(), gap.place),
            ("Mill", Some(place("Mill.__init__")))
        );
        // What does not exist has no place yet.
        let test = "from mill.sacks import tie\n\ndef test_new():\n    tie(1)\n";
        let files = [("mill/grain.py", PY), ("tests/test_mill.py", test)];
        let gap = found(&files, "test_new").remove(0);
        assert_eq!(gap.place, None);
        assert_eq!(
            gap.line,
            "mill/sacks.py must define tie. The test calls tie(1)."
        );
    }

    #[test]
    fn no_more_than_five_gaps_are_told() {
        let body: Vec<String> = (0..8).map(|n| format!("m.turn_{n}()")).collect();
        let all = python(PY, &format!("m = Mill(1)\n{}", body.join("\n")));
        assert_eq!(all.len(), 5);
        assert!(all[0].contains("Mill.turn_0") && all[4].contains("Mill.turn_4"));
    }

    #[test]
    fn a_gap_is_not_claimed_when_unsure() {
        let cases = [
            // The call fits: defaults, names, several lines, brackets in strings.
            (PY, "Mill(1)\nMill(1, 2)\nMill(stones=1, speed=2)"),
            (PY, "m = Mill(1)\nm.feed('a')\nm.feed('a', dry=True)"),
            (PY, "sift('a')\nsift('a', (3, 4), 'c, d)')\nsift('(', label=',')"),
            (PY, "sift(\n    'a',  # one, two)\n    mesh=[1, 2],\n)"),
            (PY, "grind(lambda a, b: a)"),
            // The call spreads its arguments.
            (PY, "grind(*[1, 2, 3])"),
            (PY, "grind(**{'a': 1})"),
            // Any number is taken.
            ("def grind(*corn):\n    return corn\n", "grind(1, 2, 3)"),
            ("def grind(corn, **more):\n    return corn\n", "grind(1, wet=2)"),
            // Two definitions of one name.
            (
                "def grind(corn):\n    return corn\n\ndef grind(corn, wet):\n    return corn\n",
                "grind(1, 2, 3)",
            ),
            // A decorator may change what it takes.
            (
                "import tools\n\n@tools.widen\ndef grind(corn):\n    return corn\n",
                "grind(1, 2, 3)",
            ),
            // Brackets that do not balance.
            ("def grind(corn):\n    return (corn\n", "grind(1, 2, 3)"),
            // The name is another thing in the test, or a stand-in for it.
            (PY, "grind = lambda a, b: a\ngrind(1, 2)"),
            (PY, "with mock.patch('mill.grain.grind') as g:\n    grind(1, 2, 3)"),
            (PY, "m = mock.Mock()\nm.feed(1, 2, 3)\nm.turn()"),
            // The test is about the refusal of a wrong call.
            (PY, "with self.assertRaises(TypeError):\n    grind(1, 2)"),
            // Names that the built-in types have too.
            (
                "class Mill:\n    def get(self, sack):\n        return sack\n",
                "box = {}\nbox.get(1, 2)\nother = make()\nother.get(1, 2)",
            ),
            // It may come from the class above, or be made on demand.
            (
                "from base import Base\n\nclass Mill(Base):\n    def feed(self, sack):\n        return sack\n",
                "Mill().turn(1)",
            ),
            (
                "class Mill:\n    def __getattr__(self, name):\n        return print\n",
                "Mill().turn(1)",
            ),
            (
                "class Mill:\n    def __init__(self):\n        self.turn = print\n",
                "Mill().turn(1)",
            ),
            // The file takes the name from elsewhere.
            ("from mill.stone import grind\n", "grind(1)"),
            ("from mill.stone import *\n", "grind(1)"),
            ("grind = print\n", "grind(1, 2)"),
        ];
        for (code, body) in cases {
            assert_eq!(python(code, body), Vec::<String>::new(), "{code}\n{body}");
        }
    }

    #[test]
    fn a_variable_that_is_bound_again_may_hold_anything() {
        for body in [
            "for m in make():\n    m.spin()",
            "for n, (m, o) in make():\n    m.spin()",
            "m, n = make()\nm.spin()",
            "(n, *m) = make()\nm.spin()",
            "n = m = make()\nm.spin()",
            "if n: m = make()\nm.spin()",
            "n = 1; o, m = make()\nm.spin()",
            "def check(m):\n    m.spin()",
            "def check(n, *, m: Mill = None):\n    m.spin()",
            "check(lambda m: m.spin())",
            "if (m := make()):\n    m.spin()",
            "with make() as (n, m):\n    m.spin()",
            "m |= make()\nm.spin()",
        ] {
            let body = format!("m = Mill(1)\n{body}");
            assert_eq!(python(PY, &body), Vec::<String>::new(), "{body}");
        }
        for body in [
            "for (const m of grind(1)) m.spin();",
            "for (const [n, m] of grind(1)) m.spin();",
            "grind(1).forEach((m) => m.spin());",
            "grind(1).forEach(m => m.spin());",
            "grind(1).forEach(function (m) { m.spin(); });",
            "{ const { m } = grind(1); m.spin(); }",
            "{ const [n, m] = await grind(1); m.spin(); }",
            "{ let n = 1, m = grind(1); m.spin(); }",
            "if (n) m = grind(1);\n  m.spin();",
            "m ??= grind(1);\n  m.spin();",
        ] {
            let body = format!("let m = new Mill(1);\n  {body}");
            assert_eq!(script(JS, &body), Vec::<String>::new(), "{body}");
        }
        // What only looks like it leaves the variable alone.
        for body in [
            "n = m\nm.stones = 2\nif m == n: pass\nn, m.speed = 1, 2\nm.spin()",
            "m: Mill = Mill(2)\nfeed(m=m, n=1)\nm.spin()",
        ] {
            let body = format!("m = Mill(1)\n{body}");
            assert_eq!(python(PY, &body).len(), 1, "{body}");
        }
        let body = "const m = new Mill(1);\n  const n = [1];\n  n[m.stones] = 2;\n  if (m) { n.push({ m }); }\n  m.spin();";
        assert_eq!(script(JS, body).len(), 1);
    }

    #[test]
    fn a_variable_of_a_helper_is_not_that_of_the_test() {
        let test = |body: &str| {
            format!("from mill.grain import Mill\n\nm = other()\n\ndef make():\n    m = Mill(1)\n    return m\n\ndef test_it():\n    make()\n    {body}\n")
        };
        for body in ["for m in open('x'):\n        m.spin()", "m.spin()"] {
            let files = [("mill/grain.py", PY), ("tests/test_mill.py", &test(body))];
            assert!(found(&files, "test_it").is_empty(), "{body}");
        }
    }

    #[test]
    fn an_object_that_a_helper_makes_is_known() {
        let test = "from mill.grain import Mill\n\ndef make():\n    return Mill(1)\n\nclass T:\n    def ready(self):\n        return Mill(1)\n\n    def test_one(self):\n        make().spin()\n\n    def test_two(self):\n        m = self.ready()\n        m.spin()\n";
        let files = [("mill/grain.py", PY), ("tests/test_mill.py", test)];
        for name in ["test_one", "test_two"] {
            assert_eq!(found(&files, name).len(), 1, "{name}");
        }
    }

    #[test]
    fn a_method_of_an_unknown_object_is_nobodys() {
        for body in [
            "class Fake:\n    def feed(self, a, b, c):\n        return a\nf = Fake()\nf.feed(1, 2, 3)",
            "db = make()\ndb.feed(1, 2, 3)",
            "db = grind(1)\ndb.feed(1, wet=3)",
        ] {
            assert_eq!(python(PY, body), Vec::<String>::new(), "{body}");
        }
        let body = "grind(1).feed('a', { wet: 1 });";
        assert_eq!(script(JS, body), Vec::<String>::new());
    }

    #[test]
    fn a_call_that_is_to_be_refused_is_no_gap() {
        for body in [
            "with self.assertRaises(Exception):\n    grind()",
            "with self.assertRaises(Exception):\n    Mill(1).spin()",
            "with self.assertRaises(AttributeError):\n    Mill(1).spin()",
        ] {
            assert_eq!(python(PY, body), Vec::<String>::new(), "{body}");
        }
        // Another error can only come from the code itself.
        let body = "with self.assertRaises(ValueError):\n    grind(1, wet=2)";
        assert_eq!(python(PY, body).len(), 1);
        for (body, many) in [
            ("assert.throws(() => new Mill(1).spin());", 0),
            ("assert.throws(() => new Mill(1).spin(), TypeError);", 0),
            ("expect(() => new Mill(1).spin()).toThrow();", 0),
            ("assert.throws(() => new Mill(1).spin(), /stuck/);", 1),
            ("expect(() => new Mill(1).spin()).toThrow(/stuck/);", 1),
            ("expect(new Mill(1).spin()).toBe(1);", 1),
        ] {
            assert_eq!(script(JS, body).len(), many, "{body}");
        }
    }

    #[test]
    fn every_way_to_export_a_name_is_read() {
        let test = |import: &str| {
            format!("import test from 'node:test';\nimport {import} from '../lib/grain.js';\n\ntest('it', () => {{\n  grind(1);\n}});\n")
        };
        let gaps = |code: &str, import: &str| {
            let files = [("lib/grain.js", code), ("test/mill.test.js", &test(import))];
            found(&files, "it").len()
        };
        for (code, import) in [
            (
                "export default function grind(a) {\n  return a;\n}\n",
                "grind",
            ),
            ("export default class Mill {}\n", "grind"),
            ("export const mill = 1, grind = (a) => a;\n", "{ grind }"),
            ("export const mill = 1,\n  grind = (a) => a;\n", "{ grind }"),
            ("export function* grind() {}\n", "{ grind }"),
            (
                "module.exports = { Mill, async grind(a) {} };\n",
                "{ grind }",
            ),
            (
                "module.exports = { Mill, async *grind(a) {} };\n",
                "{ grind }",
            ),
            ("module.exports = { Mill, get grind() {} };\n", "{ grind }"),
            ("module.exports = { Mill, *grind() {} };\n", "{ grind }"),
            (
                "const api = module.exports = {};\napi.grind = 1;\n",
                "{ grind }",
            ),
            ("module['exports'] = { grind };\n", "{ grind }"),
        ] {
            assert_eq!(gaps(code, import), 0, "{code}");
        }
        for code in [
            "export const mill = 1, stone = (a, grind) => a;\n",
            "module.exports = { get: 1, async, set() {} };\n",
            "function grind() {}\n",
        ] {
            assert_eq!(gaps(code, "{ grind }"), 1, "{code}");
        }
    }

    #[test]
    fn a_package_is_loaded_by_its_folder() {
        let index = "module.exports = function (a) {\n  return a;\n};\n";
        let said = |files: &[(&str, &str)], spot: &str| {
            let test = format!(
                "const parse = require('{spot}');\n\ntest('it', () => {{\n  parse(1);\n}});\n"
            );
            let all = [files, &[("test/a.test.js", test.as_str())]].concat();
            let lines = found(&all, "it").into_iter().map(|g| g.line);
            lines.collect::<Vec<_>>()
        };
        let main = r#"{ "main": "./lib/parse" }"#;
        for spot in ["../", ".."] {
            assert!(said(&[("index.js", index)], spot).is_empty());
            let files = [("package.json", main), ("lib/parse.js", index)];
            assert!(said(&files, spot).is_empty());
            // It is told what is not there by the name it is to have.
            assert_eq!(
                said(&[("package.json", "{}")], spot),
                ["index.js does not exist yet. The test loads it as parse and calls parse(1)."]
            );
            assert_eq!(
                said(&[("package.json", main)], spot),
                ["lib/parse.js does not exist yet. The test loads it as parse and calls parse(1)."]
            );
            let built = [("package.json", r#"{ "main": "dist/parse.js" }"#)];
            assert!(said(&built, spot).is_empty());
        }
    }

    #[test]
    fn options_that_are_handed_on_are_no_gap() {
        let code = |body: &str| {
            format!("const {{ spawnSync }} = require('child_process');\nfunction grind(cmd, options = {{}}) {{\n  {body}\n}}\nmodule.exports = {{ grind }};\n")
        };
        for (body, many) in [
            ("return spawnSync(cmd, options);", 0),
            ("return spawnSync(cmd, { shell: true, ...options });", 0),
            ("const all = options || {};\n  return spawnSync(cmd, all);", 0),
            ("const { shell, ...rest } = options;\n  return spawnSync(cmd, rest);", 0),
            ("return options;", 0),
            // Only members with other names are read.
            ("options = options || {};\n  if (!options) return 1;\n  return options.shell ? cmd : options?.env;", 1),
            ("const { shell } = options;\n  return shell;", 1),
            ("const all = options;\n  return options && all.shell;", 1),
        ] {
            let got = script(&code(body), "grind('ls', { cwd: '/' });");
            assert_eq!(got.len(), many, "{body}: {got:?}");
        }
        let class = |body: &str| {
            format!("class Mill {{\n  constructor(options) {{\n    this.options = options;\n  }}\n  run() {{\n    return {body};\n  }}\n}}\nmodule.exports = {{ Mill }};\n")
        };
        let call = "new Mill({ wet: 1 });";
        assert_eq!(script(&class("this.options.dry"), call).len(), 1);
        assert_eq!(script(&class("run(this.options)"), call).len(), 0);
    }

    #[test]
    fn a_gap_in_javascript_is_not_claimed_when_unsure() {
        let cases = [
            // More arguments than named are legal there.
            (JS, "grind(1, 2, 3);\n  new Mill(1, 2, 3).feed('a');"),
            (JS, "new Mill(1).feed('a', { dry: true });"),
            (JS, "const more = {};\n  new Mill(1).feed('a', { ...more, wet: 1 });"),
            // It may take any key.
            (
                "class Mill {\n  feed(sack, options) {\n    return Object.keys(options);\n  }\n}\nmodule.exports = { Mill };\n",
                "new Mill().feed('a', { wet: 1 });",
            ),
            (
                "class Mill {\n  feed(sack, { dry, ...rest }) {\n    return rest;\n  }\n}\nmodule.exports = { Mill };\n",
                "new Mill().feed('a', { wet: 1 });",
            ),
            // An object of which nobody knows what it is.
            (JS, "const m = make();\n  m.turn(1);"),
            (JS, "[3, 1].reverse();\n  'a'.repeat(2);"),
            (
                "class Mill extends Base {\n  feed(sack) {\n    return sack;\n  }\n}\nmodule.exports = { Mill };\n",
                "new Mill().turn(1);",
            ),
            (
                "class Mill {}\nMill.prototype.turn = function () {};\nmodule.exports = { Mill };\n",
                "new Mill().turn(1);",
            ),
            // What is given away is not plain to see.
            ("module.exports = require('./stone');\n", "grind(1);"),
            ("module.exports = { ...require('./stone') };\n", "grind(1);"),
        ];
        for (code, body) in cases {
            assert_eq!(script(code, body), Vec::<String>::new(), "{code}\n{body}");
        }
    }

    #[test]
    fn a_language_that_is_not_known_gives_no_gaps() {
        let files = [
            ("mill/grain.rb", "def grind(corn)\n  corn\nend\n"),
            (
                "test/test_mill.rb",
                "require_relative '../mill/grain'\n\ndef test_it\n  grind(1, 2)\nend\n",
            ),
        ];
        assert!(found(&files, "test_it").is_empty());
    }
}
