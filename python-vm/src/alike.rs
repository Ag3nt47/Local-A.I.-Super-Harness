//! Rewrites for places where the interpreter finishes a program and gives
//! something else than CPython. They apply to every run. Each one either
//! reproduces Python or asks for a missing name, which ends the run.
//!
//! - `zip`, `enumerate`, `reversed` and `re.finditer` build whole lists
//!   there. A program that could notice gets lazy, one-shot versions.
//! - A generator left while a `finally` or a `with` waits is never closed.
//!   Such blocks are counted, and a run that ends inside one is refused.
//! - A failed `assert` gets a message with the text of the condition in it.
//! - A format specification is accepted for values that have none.
//! - Two NaN values inside containers compare as equal.
//! - The printed form of a class lacks its module.
use ruff_python_ast::{
    visitor::source_order::{SourceOrderVisitor, TraversalSignal},
    AnyNodeRef, CmpOp, Comprehension, ConversionFlag, ExceptHandler, Expr, ExprCall, ExprContext,
    Identifier, InterpolatedElement, Number, Stmt, StmtAssert, StmtTry,
};
use ruff_python_parser::parse_module;
use ruff_text_size::{Ranged, TextRange, TextSize};
use std::collections::{HashMap, HashSet};

/// Built-in functions whose result is an iterator in Python.
const ITERATORS: [&str; 3] = ["zip", "enumerate", "reversed"];

/// Calls that take all items of their first argument at once and keep nothing of it.
const WHOLE: [&str; 9] = [
    "list",
    "tuple",
    "dict",
    "set",
    "frozenset",
    "sorted",
    "sum",
    "min",
    "max",
];

/// Methods that change the object they are called on.
const CHANGES: [&str; 18] = [
    "append",
    "appendleft",
    "add",
    "clear",
    "discard",
    "extend",
    "extendleft",
    "insert",
    "pop",
    "popitem",
    "popleft",
    "remove",
    "reverse",
    "rotate",
    "send",
    "setdefault",
    "sort",
    "update",
];

/// Classes that Python prints without a module, unless the program defines
/// one of the same name.
const BARE: [&str; 40] = [
    "int",
    "float",
    "str",
    "bool",
    "list",
    "tuple",
    "dict",
    "set",
    "frozenset",
    "bytes",
    "complex",
    "object",
    "type",
    "range",
    "slice",
    "NoneType",
    "function",
    "generator",
    "builtin_function_or_method",
    "dict_keys",
    "dict_values",
    "dict_items",
    "BaseException",
    "Exception",
    "ArithmeticError",
    "AssertionError",
    "AttributeError",
    "ImportError",
    "IndexError",
    "KeyError",
    "KeyboardInterrupt",
    "LookupError",
    "NameError",
    "NotImplementedError",
    "OverflowError",
    "RuntimeError",
    "StopIteration",
    "TypeError",
    "ValueError",
    "ZeroDivisionError",
];

// What the helpers need is bound as a default, so that a program may use
// the names for something else.
const LAZY: &str = r#"def _sb_zipped(_sb_a, _sb_next=next, _sb_tuple=tuple):
    while _sb_a:
        _sb_r = []
        for _sb_i in _sb_a:
            try:
                _sb_r.append(_sb_next(_sb_i))
            except StopIteration:
                return
        yield _sb_tuple(_sb_r)
def _sb_zip(*_sb_a):
    return _sb_zipped([iter(_sb_i) for _sb_i in _sb_a])
def _sb_counted(_sb_a, start):
    for _sb_v in _sb_a:
        yield start, _sb_v
        start += 1
def _sb_enumerate(_sb_a, start=0):
    return _sb_counted(iter(_sb_a), start)
def _sb_back(_sb_a, _sb_len=len):
    _sb_i = _sb_len(_sb_a) - 1
    while 0 <= _sb_i < _sb_len(_sb_a):
        yield _sb_a[_sb_i]
        _sb_i -= 1
def _sb_reversed(_sb_a, _sb_whole=reversed, _sb_type=type):
    if _sb_type(_sb_a).__name__ in ('list', 'tuple', 'str', 'range'):
        return _sb_back(_sb_a)
    return iter(_sb_whole(_sb_a))
"#;

const OPEN: &str = r#"_sb_open = []
def _sb_shut(_sb_v):
    if _sb_open:
        return _sb_open_unavailable
    return _sb_v
"#;

const SHAPE: &str = r#"def _sb_shape(_sb_v, _sb_type=type):
    if _sb_type(_sb_v).__name__ in ('int', 'float', 'str', 'bool', 'complex', 'Decimal'):
        return _sb_v
    return _sb_shape_unavailable
def _sb_void(_sb_v):
    _sb_shape(_sb_v)
    return ''
def _sb_shapes(_sb_v, _sb_type=type):
    _sb_k = _sb_type(_sb_v).__name__
    if _sb_k not in ('list', 'tuple', 'dict'):
        return _sb_shape_unavailable
    for _sb_i in _sb_v:
        _sb_shape(_sb_v[_sb_i] if _sb_k == 'dict' else _sb_i)
    return _sb_v
"#;

const TEXT: &str = r#"def _sb_text(_sb_v, _sb_type=type, _sb_str=str):
    if _sb_type(_sb_v) is _sb_str:
        return _sb_v
    return _sb_text_unavailable
"#;

// The interpreter keeps a missing key as text, and some of its messages
// follow another version of Python.
const CAUGHT: &str = r#"def _sb_caught(_sb_e, _sb_mixed, _sb_type=type, _sb_str=str):
    _sb_k = _sb_type(_sb_e).__name__
    _sb_v = _sb_str(_sb_e)
    if _sb_k == 'KeyError':
        _sb_v = _sb_v[1:-1]
        if _sb_v in ('None', 'True', 'False', 'nan', 'inf') or _sb_v.startswith('popitem'):
            return _sb_caught_unavailable
        if _sb_v[:1] in '0123456789-([{<"' or _sb_v[:1] == "'" or _sb_v[:2] in ('b"', "b'", 'fr'):
            return _sb_caught_unavailable
    if _sb_mixed and _sb_k == 'ZeroDivisionError' and _sb_v == 'division by zero':
        return _sb_caught_unavailable
    if _sb_v.startswith(('list.index(x)', 'too many values', 'cannot use ')):
        return _sb_caught_unavailable
"#;

const NAN: &str = r#"def _sb_whole(_sb_v, _sb_inside=False, _sb_type=type):
    _sb_k = _sb_type(_sb_v).__name__
    if _sb_k == 'float':
        if _sb_inside and _sb_v != _sb_v:
            return _sb_nan_unavailable
    elif _sb_k in ('list', 'tuple', 'set', 'frozenset'):
        for _sb_i in _sb_v:
            _sb_whole(_sb_i, True)
    elif _sb_k == 'dict':
        for _sb_i in _sb_v:
            _sb_whole(_sb_i, True)
            _sb_whole(_sb_v[_sb_i], True)
    elif _sb_k not in ('int', 'str', 'bool', 'NoneType', 'type', 'range'):
        return _sb_nan_unavailable
    return _sb_v
"#;

/// `written` is the program before any pass added helpers to it. Some of
/// those look at types themselves, which says nothing about the program.
pub fn apply(source: String, written: &str, exact: bool) -> Option<String> {
    let module = parse_module(&source).ok()?;
    let body = &module.syntax().body;
    let mut names = Names::default();
    names.visit_body(body);
    names.arguments();
    let mut pass = Pass {
        source: &source,
        exact,
        lazy: ["iter", "next"].iter().any(|n| names.read.contains(n)) || names.yields,
        nan: names.nan,
        fields: names.fields,
        names,
        ..Pass::default()
    };
    pass.visit_body(body);
    // An iterator made by a helper is a generator to `type`.
    let typed = pass.loose && reads_type(written)?;
    if pass.refused || typed {
        return None;
    }
    if pass.open {
        // The value of the last statement can be the answer.
        if let Some(Stmt::Expr(last)) = body.last() {
            pass.before(last.start(), "_sb_shut((");
            pass.after(last.end(), "))");
        } else {
            pass.after(source.trim_end().text_end(), "\n_sb_shut(None)");
        }
    }
    let helpers = [
        (pass.caught, CAUGHT),
        (pass.loose, LAZY),
        (pass.open, OPEN),
        (pass.shape, SHAPE),
        (pass.text, TEXT),
        (pass.whole, NAN),
    ];
    let mut edits = std::mem::take(&mut pass.edits);
    drop(pass);
    // At one place, text that closes comes before text that opens, inner
    // closings before outer ones and outer openings before inner ones.
    edits.sort_by_key(|e| {
        let order = i64::from(e.order);
        (
            e.range.start(),
            !e.closes,
            if e.closes { -order } else { order },
        )
    });
    let mut text = String::with_capacity(source.len() + 1024);
    for (_, helper) in helpers.iter().filter(|(used, _)| *used) {
        text.push_str(helper);
    }
    let mut at = 0;
    for edit in edits {
        let start = edit.range.start().to_usize();
        text.push_str(source.get(at..start)?);
        text.push_str(&edit.text);
        at = edit.range.end().to_usize();
    }
    text.push_str(source.get(at..)?);
    Some(text)
}

fn reads_type(source: &str) -> Option<bool> {
    let module = parse_module(source).ok()?;
    let mut reads = Reads::default();
    reads.visit_body(&module.syntax().body);
    Some(reads.0.contains("type"))
}

trait TextEnd {
    fn text_end(&self) -> TextSize;
}
impl TextEnd for str {
    fn text_end(&self) -> TextSize {
        TextSize::of(self)
    }
}

/// Whether the text shows a class or a helper in another form than Python does.
pub fn shows_class(text: &str, source: &str) -> bool {
    text.contains("<function _sb_")
        || text.split("<class '").skip(1).any(|rest| {
            let name = rest.split('\'').next().unwrap_or("");
            !BARE.contains(&name)
                || source
                    .match_indices("class ")
                    .any(|(at, _)| source[at + 6..].trim_start().starts_with(name))
        })
}

/// What a first look over the program finds.
#[derive(Default)]
struct Names<'a> {
    /// Names called or read, and names given a value of their own.
    read: HashSet<&'a str>,
    bound: HashSet<&'a str>,
    /// Functions and classes of the program.
    defined: HashSet<&'a str>,
    classes: HashSet<&'a str>,
    yields: bool,
    /// Names that may stand for one object, or for one and a part of it.
    links: Vec<(&'a str, &'a str)>,
    /// Parameters by the name of the function or method.
    params: HashMap<&'a str, Vec<&'a str>>,
    /// What the bodies of the program's functions change.
    inside: Changing<'a>,
    calls: Vec<&'a ExprCall>,
    nan: bool,
    /// A string holds a replacement field with a format specification.
    fields: bool,
    /// Inside a helper that another pass added, which looks at types itself.
    helper: bool,
}

fn specified(text: &str) -> bool {
    text.split('{')
        .skip(1)
        .any(|field| field.split('}').next().is_some_and(|f| f.contains(':')))
}

impl<'a> Names<'a> {
    fn link(&mut self, target: &'a Expr, value: &'a Expr) {
        if fresh(value) {
            return;
        }
        let (mut left, mut right) = (Reads::default(), Reads::default());
        left.visit_expr(target);
        right.visit_expr(value);
        for a in &left.0 {
            self.links.extend(right.0.iter().map(|b| (*a, *b)));
        }
    }

    /// Follow the arguments of the program's own functions into their
    /// parameters, once every function is known.
    fn arguments(&mut self) {
        for call in std::mem::take(&mut self.calls) {
            let (name, object) = match &*call.func {
                Expr::Name(name) => (name.id.as_str(), None),
                Expr::Attribute(attr) => (attr.attr.as_str(), Some(&*attr.value)),
                _ => continue,
            };
            // A class called by name passes its arguments to `__init__`.
            let name = if self.classes.contains(name) {
                "__init__"
            } else {
                name
            };
            let Some(params) = self.params.get(name) else {
                continue;
            };
            let mut reads = Reads::default();
            for value in call
                .arguments
                .args
                .iter()
                .chain(call.arguments.keywords.iter().map(|k| &k.value))
                .chain(object)
                .filter(|value| !fresh(value))
            {
                reads.visit_expr(value);
            }
            for param in params {
                self.links
                    .extend(reads.0.iter().map(|name| (*param, *name)));
            }
        }
    }

    /// Every name that may stand for something one of these names holds.
    /// The built-in functions among them connect nothing.
    fn alike(&self, names: &HashSet<&'a str>) -> HashSet<&'a str> {
        let mut all = names.clone();
        loop {
            let size = all.len();
            for (a, b) in &self.links {
                if self.bound.contains(a) && self.bound.contains(b) {
                    if all.contains(a) {
                        all.insert(b);
                    } else if all.contains(b) {
                        all.insert(a);
                    }
                }
            }
            if all.len() == size {
                return all;
            }
        }
    }
}

impl<'a> SourceOrderVisitor<'a> for Names<'a> {
    fn enter_node(&mut self, node: AnyNodeRef<'a>) -> TraversalSignal {
        match node {
            AnyNodeRef::ExprName(name) => {
                let id = name.id.as_str();
                if name.ctx == ExprContext::Load {
                    if !self.helper {
                        self.read.insert(id);
                    }
                } else {
                    self.bound.insert(id);
                }
            }
            AnyNodeRef::StmtFunctionDef(def) => {
                self.helper |= def.name.starts_with("_sb_");
                self.defined.insert(def.name.as_str());
                self.params.entry(def.name.as_str()).or_default().extend(
                    def.parameters
                        .iter_source_order()
                        .map(|parameter| parameter.name().as_str()),
                );
                self.inside.visit_body(&def.body);
            }
            AnyNodeRef::ExprLambda(lambda) => self.inside.visit_expr(&lambda.body),
            AnyNodeRef::StmtClassDef(def) => {
                self.defined.insert(def.name.as_str());
                self.classes.insert(def.name.as_str());
            }
            AnyNodeRef::ExprYield(_) | AnyNodeRef::ExprYieldFrom(_) => self.yields = true,
            AnyNodeRef::StmtAssign(assign) => {
                for target in &assign.targets {
                    self.link(target, &assign.value);
                }
            }
            AnyNodeRef::StmtAnnAssign(assign) => {
                if let Some(value) = &assign.value {
                    self.link(&assign.target, value);
                }
            }
            AnyNodeRef::ExprNamed(named) => self.link(&named.target, &named.value),
            AnyNodeRef::StmtFor(each) => self.link(&each.target, &each.iter),
            AnyNodeRef::Comprehension(each) => self.link(&each.target, &each.iter),
            AnyNodeRef::ExprCall(call) => self.calls.push(call),
            AnyNodeRef::ExprStringLiteral(text) => {
                let text = text.value.to_str();
                self.nan |= text
                    .trim()
                    .trim_start_matches(['+', '-'])
                    .eq_ignore_ascii_case("nan");
                self.fields |= specified(text);
            }
            AnyNodeRef::ExprAttribute(attr) => self.nan |= attr.attr.as_str() == "nan",
            AnyNodeRef::Alias(alias) => self.nan |= alias.name.as_str() == "nan",
            _ => (),
        }
        TraversalSignal::Traverse
    }

    fn leave_node(&mut self, node: AnyNodeRef<'a>) {
        if matches!(node, AnyNodeRef::StmtFunctionDef(def) if def.name.starts_with("_sb_")) {
            self.helper = false;
        }
    }

    fn visit_identifier(&mut self, id: &'a Identifier) {
        self.bound.insert(id.as_str());
    }
}

struct Edit {
    range: TextRange,
    text: String,
    closes: bool,
    order: u32,
}

#[derive(Default)]
struct Pass<'a> {
    source: &'a str,
    names: Names<'a>,
    /// The checks for an exact answer have already seen the handlers.
    exact: bool,
    /// The program can see how far an iterator has got.
    lazy: bool,
    nan: bool,
    fields: bool,
    /// Starts of the calls whose result is taken whole at once.
    taken: HashSet<TextSize>,
    /// Starts of names that are called.
    called: HashSet<TextSize>,
    loose: bool,
    open: bool,
    shape: bool,
    text: bool,
    whole: bool,
    caught: bool,
    refused: bool,
    edits: Vec<Edit>,
}

/// The names that statements change, by a method, an augmented assignment or
/// an assignment into a container, and whether they call code of the program.
#[derive(Default)]
struct Changing<'a> {
    names: HashSet<&'a str>,
    /// Something without a name was changed.
    unnamed: bool,
    /// Functions, methods and variables that were called.
    called: HashSet<&'a str>,
}

impl<'a> Changing<'a> {
    fn change(&mut self, expr: &'a Expr) {
        match root(expr) {
            Some(name) => {
                self.names.insert(name);
            }
            None => self.unnamed = true,
        }
    }
}

fn root<'a>(mut expr: &'a Expr) -> Option<&'a str> {
    loop {
        expr = match expr {
            Expr::Name(name) => return Some(name.id.as_str()),
            Expr::Attribute(attr) => &attr.value,
            Expr::Subscript(item) => &item.value,
            _ => return None,
        }
    }
}

impl<'a> SourceOrderVisitor<'a> for Changing<'a> {
    fn enter_node(&mut self, node: AnyNodeRef<'a>) -> TraversalSignal {
        match node {
            AnyNodeRef::ExprCall(call) => match &*call.func {
                Expr::Name(name) => {
                    self.called.insert(name.id.as_str());
                }
                Expr::Attribute(attr) => {
                    self.called.insert(attr.attr.as_str());
                    if CHANGES.contains(&attr.attr.as_str()) {
                        self.change(&attr.value);
                    }
                }
                _ => self.unnamed = true,
            },
            AnyNodeRef::ExprSubscript(item) if item.ctx != ExprContext::Load => {
                self.change(&item.value);
            }
            AnyNodeRef::StmtAugAssign(assign) => self.change(&assign.target),
            _ => (),
        }
        TraversalSignal::Traverse
    }
}

/// Whether an expression makes a new object, so that what its parts name
/// cannot be changed through it.
fn fresh(expr: &Expr) -> bool {
    match expr {
        Expr::Call(call) => {
            matches!(&*call.func, Expr::Name(name) if WHOLE.contains(&name.id.as_str())
                || matches!(name.id.as_str(), "len" | "range" | "int" | "str" | "abs"))
        }
        Expr::BinOp(_)
        | Expr::UnaryOp(_)
        | Expr::Compare(_)
        | Expr::NumberLiteral(_)
        | Expr::StringLiteral(_)
        | Expr::FString(_)
        | Expr::BooleanLiteral(_)
        | Expr::NoneLiteral(_) => true,
        Expr::Subscript(item) => matches!(&*item.slice, Expr::Slice(_)),
        _ => false,
    }
}

/// The names an expression reads.
#[derive(Default)]
struct Reads<'a>(HashSet<&'a str>);
impl<'a> SourceOrderVisitor<'a> for Reads<'a> {
    fn enter_node(&mut self, node: AnyNodeRef<'a>) -> TraversalSignal {
        if let AnyNodeRef::ExprName(name) = node {
            self.0.insert(name.id.as_str());
        }
        TraversalSignal::Traverse
    }
}

/// Whether an expression holds an iterator that calls something per item.
#[derive(Default)]
struct Computed(bool);
impl<'a> SourceOrderVisitor<'a> for Computed {
    fn enter_node(&mut self, node: AnyNodeRef<'a>) -> TraversalSignal {
        self.0 |= match node {
            AnyNodeRef::ExprGenerator(_) => true,
            AnyNodeRef::ExprName(name) => matches!(name.id.as_str(), "map" | "filter"),
            _ => false,
        };
        TraversalSignal::Traverse
    }
}

/// Whether statements hold a `yield` of the function they stand in.
#[derive(Default)]
struct Yields(bool);
impl<'a> SourceOrderVisitor<'a> for Yields {
    fn enter_node(&mut self, node: AnyNodeRef<'a>) -> TraversalSignal {
        match node {
            AnyNodeRef::ExprYield(_) | AnyNodeRef::ExprYieldFrom(_) => self.0 = true,
            AnyNodeRef::StmtFunctionDef(_)
            | AnyNodeRef::StmtClassDef(_)
            | AnyNodeRef::ExprLambda(_) => return TraversalSignal::Skip,
            _ => (),
        }
        TraversalSignal::Traverse
    }
}

fn yields(body: &[Stmt]) -> bool {
    let mut look = Yields::default();
    look.visit_body(body);
    look.0
}

/// Whether a handler would also catch the closing of a generator.
fn catches_closing(handler: &ExceptHandler) -> bool {
    let ExceptHandler::ExceptHandler(handler) = handler;
    let Some(kind) = handler.type_.as_deref() else {
        return true;
    };
    let mut reads = Reads::default();
    reads.visit_expr(kind);
    !reads
        .0
        .iter()
        .all(|name| name.ends_with("Error") || matches!(*name, "Exception" | "StopIteration"))
}

impl<'a> Pass<'a> {
    fn edit(&mut self, range: TextRange, text: impl Into<String>, closes: bool) {
        let order = self.edits.len() as u32;
        self.edits.push(Edit {
            range,
            text: text.into(),
            closes,
            order,
        });
    }
    fn before(&mut self, at: TextSize, text: impl Into<String>) {
        self.edit(TextRange::empty(at), text, false);
    }
    fn after(&mut self, at: TextSize, text: impl Into<String>) {
        self.edit(TextRange::empty(at), text, true);
    }
    fn wrap(&mut self, expr: &Expr, helper: &str) {
        self.before(expr.start(), format!("{helper}(("));
        self.after(expr.end(), "))");
    }

    /// The white space before a statement that begins its line.
    fn indent(&self, at: TextSize) -> Option<&'a str> {
        let head = &self.source[..at.to_usize()];
        let line = &head[head.rfind('\n').map_or(0, |i| i + 1)..];
        line.chars().all(|c| c == ' ' || c == '\t').then_some(line)
    }

    fn builtin(&self, name: &str) -> bool {
        !self.names.bound.contains(name)
    }

    /// One of the calls that build a list where Python has an iterator.
    fn iterator(&self, expr: &Expr) -> bool {
        matches!(expr, Expr::Call(call) if matches!(&*call.func, Expr::Name(name)
            if ITERATORS.contains(&name.id.as_str())))
    }

    /// A loop over such a call may use the list if nothing that runs in the
    /// loop can change what the call reads.
    fn quiet(&self, iter: &'a Expr, look: impl FnOnce(&mut Changing<'a>)) -> bool {
        let mut reads = Reads::default();
        reads.visit_expr(iter);
        let over = self.names.alike(&reads.0);
        let mut body = Changing::default();
        look(&mut body);
        let own = body
            .called
            .iter()
            .any(|name| self.names.bound.contains(name));
        let touched = |changing: &Changing<'a>| {
            changing.unnamed || changing.names.iter().any(|name| over.contains(name))
        };
        !touched(&body) && !(own && touched(&self.names.inside))
    }

    /// Whether the items are worked out by code of the program, whose
    /// effects would come at another moment if they were all taken at once.
    fn computed(&self, call: &'a ExprCall) -> bool {
        let mut look = Computed::default();
        for arg in &call.arguments.args {
            look.visit_expr(arg);
        }
        look.0 && !self.names.defined.is_empty()
    }

    fn comprehension(&mut self, generators: &'a [Comprehension], values: &[&'a Expr]) {
        for one in generators {
            if self.iterator(&one.iter)
                && self.quiet(&one.iter, |look| {
                    for value in values {
                        look.visit_expr(value);
                    }
                    for other in generators {
                        look.visit_comprehension(other);
                    }
                })
            {
                self.taken.insert(one.iter.start());
            }
        }
    }

    fn call(&mut self, call: &'a ExprCall) {
        let args = &call.arguments.args;
        match &*call.func {
            Expr::Name(name) => {
                let id = name.id.as_str();
                self.called.insert(name.start());
                if WHOLE.contains(&id) && self.builtin(id) {
                    self.taken.extend(args.first().map(Ranged::start));
                }
                if ITERATORS.contains(&id) && self.builtin(id) {
                    if self.lazy || self.computed(call) || !self.taken.contains(&call.start()) {
                        let extra =
                            call.arguments.keywords.iter().any(|k| {
                                id == "zip" || k.arg.as_ref().is_none_or(|a| a != "start")
                            });
                        self.refused |= extra;
                        self.before(name.start(), "_sb_");
                        self.loose = true;
                    }
                }
                if id == "format" && args.len() > 1 && self.builtin(id) {
                    self.wrap(&args[0], "_sb_shape");
                    self.shape = true;
                }
                // The text of a class may be taken apart, out of sight of
                // the check on what the program shows.
                if matches!(id, "str" | "repr") {
                    self.refused |= args.first().is_some_and(|arg| self.class(arg));
                }
            }
            Expr::Attribute(attr) => match attr.attr.as_str() {
                "join" | "extend" | "update" => {
                    self.taken.extend(args.first().map(Ranged::start));
                }
                "finditer" => {
                    self.before(call.start(), "iter(");
                    self.after(call.end(), ")");
                }
                "format" => {
                    let specified = match &*attr.value {
                        Expr::StringLiteral(text) => specified(text.value.to_str()),
                        _ => self.fields,
                    };
                    if specified {
                        self.shape = true;
                        for value in args {
                            match value {
                                Expr::Starred(star) => self.wrap(&star.value, "_sb_shapes"),
                                _ => self.wrap(value, "_sb_shape"),
                            }
                        }
                        for keyword in &call.arguments.keywords {
                            let helper = match keyword.arg {
                                Some(_) => "_sb_shape",
                                None => "_sb_shapes",
                            };
                            self.wrap(&keyword.value, helper);
                        }
                    }
                }
                "index" | "count" | "remove" if self.nan => self.refused = true,
                _ => (),
            },
            _ => (),
        }
    }

    /// Whether an expression gives a class, in a program that defines one.
    fn class(&self, expr: &Expr) -> bool {
        !self.names.classes.is_empty()
            && match expr {
                Expr::Name(name) => self.names.classes.contains(name.id.as_str()),
                Expr::Call(call) => matches!(&*call.func, Expr::Name(name) if name.id == "type"),
                Expr::Attribute(attr) => attr.attr.as_str() == "__class__",
                _ => false,
            }
    }

    fn formatted(&mut self, element: &'a InterpolatedElement) {
        self.refused |= self.class(&element.expression);
        let Some(spec) = &element.format_spec else {
            return;
        };
        let plain = matches!(
            &*element.expression,
            Expr::StringLiteral(_) | Expr::NumberLiteral(_) | Expr::FString(_)
        );
        if element.conversion != ConversionFlag::None || spec.elements.is_empty() || plain {
            return;
        }
        // The text of `{x=:.2f}` is shown, so the check goes elsewhere.
        if element.debug_text.is_some() {
            let Expr::Name(name) = &*element.expression else {
                self.refused = true;
                return;
            };
            self.before(spec.range().start(), format!("{{_sb_void({})}}", name.id));
        } else {
            self.wrap(&element.expression, "_sb_shape");
        }
        self.shape = true;
    }

    /// `assert test, message` as the `if` and `raise` it stands for.
    fn assertion(&mut self, assert: &StmtAssert) {
        let source = self.source;
        let rest = source[assert.end().to_usize()..].trim_start_matches([' ', '\t']);
        if self.indent(assert.start()).is_none() || rest.starts_with(';') {
            self.refused = true;
            return;
        }
        let word = TextRange::at(assert.start(), TextSize::of("assert"));
        self.edit(word, "if not (", false);
        let Some(message) = &assert.msg else {
            self.after(assert.end(), "): raise AssertionError");
            return;
        };
        let between = TextRange::new(assert.test.end(), message.start());
        let gap = &source[between.to_std_range()];
        let Some(comma) = gap
            .find(',')
            .filter(|_| gap.chars().all(|c| "(), \t".contains(c)))
        else {
            self.refused = true;
            return;
        };
        let comma = TextRange::at(
            between.start() + TextSize::of(&gap[..comma]),
            TextSize::of(","),
        );
        self.edit(comma, "): raise AssertionError(", true);
        if !matches!(&**message, Expr::StringLiteral(_) | Expr::FString(_)) {
            self.wrap(message, "_sb_text");
            self.text = true;
        }
        self.after(assert.end(), ")");
    }

    /// Count a block of a generator in which something waits for the end.
    fn enter(&mut self, at: TextSize) -> Option<&'a str> {
        let indent = self.indent(at);
        match indent {
            Some(indent) => self.before(at, format!("_sb_open.append(0)\n{indent}")),
            None => self.refused = true,
        }
        self.open = true;
        indent
    }

    /// Look at a caught exception before the program can read it.
    fn handler(&mut self, handler: &ExceptHandler) {
        let ExceptHandler::ExceptHandler(handler) = handler;
        let (Some(name), Some(first)) = (&handler.name, handler.body.first()) else {
            return;
        };
        // Only a division of whole numbers by `/` has one message everywhere.
        let mixed = ["//", "%", "divmod", ".", "float"]
            .iter()
            .any(|word| self.source.contains(word));
        let mixed = if mixed { "True" } else { "False" };
        let check = format!("_sb_caught({name}, {mixed})");
        match self.indent(first.start()) {
            Some(indent) => self.before(first.start(), format!("{check}\n{indent}")),
            None => self.before(first.start(), format!("{check}; ")),
        }
        self.caught = true;
    }

    fn waiting(&mut self, block: &'a StmtTry) {
        let held = yields(&block.body)
            || yields(&block.orelse)
            || block.handlers.iter().any(|handler| {
                let ExceptHandler::ExceptHandler(handler) = handler;
                yields(&handler.body)
            });
        if let (true, Some(first)) = (held, block.finalbody.first()) {
            self.enter(block.start());
            match self.indent(first.start()) {
                Some(indent) => self.before(first.start(), format!("_sb_open.pop()\n{indent}")),
                None => self.before(first.start(), "_sb_open.pop(); "),
            }
        } else if yields(&block.body) && block.handlers.iter().any(catches_closing) {
            if let Some(indent) = self.enter(block.start()) {
                self.after(block.end(), format!("\n{indent}_sb_open.pop()"));
            }
        }
    }
}

impl<'a> SourceOrderVisitor<'a> for Pass<'a> {
    fn enter_node(&mut self, node: AnyNodeRef<'a>) -> TraversalSignal {
        match node {
            // The helpers of the other passes are taken as they are.
            AnyNodeRef::StmtFunctionDef(def) if def.name.starts_with("_sb_") => {
                return TraversalSignal::Skip;
            }
            AnyNodeRef::ExprCall(call) => self.call(call),
            AnyNodeRef::ExprName(name)
                if ITERATORS.contains(&name.id.as_str())
                    && name.ctx == ExprContext::Load
                    && self.builtin(&name.id)
                    && !self.called.contains(&name.start()) =>
            {
                // Handed on as a value, as in `map(reversed, rows)`.
                self.before(name.start(), "_sb_");
                self.loose = true;
            }
            AnyNodeRef::StmtFor(each) if self.iterator(&each.iter) => {
                if self.quiet(&each.iter, |look| look.visit_body(&each.body)) {
                    self.taken.insert(each.iter.start());
                }
            }
            AnyNodeRef::ExprListComp(c) => self.comprehension(&c.generators, &[&c.elt]),
            AnyNodeRef::ExprSetComp(c) => self.comprehension(&c.generators, &[&c.elt]),
            AnyNodeRef::ExprDictComp(c) => {
                let mut values = vec![&*c.value];
                values.extend(c.key.as_deref());
                self.comprehension(&c.generators, &values);
            }
            AnyNodeRef::ExprStarred(star) if star.ctx == ExprContext::Load => {
                self.taken.insert(star.value.start());
            }
            AnyNodeRef::StmtTry(block) => {
                self.waiting(block);
                if !self.exact {
                    block.handlers.iter().for_each(|h| self.handler(h));
                }
            }
            AnyNodeRef::StmtWith(with) if yields(&with.body) => {
                if let Some(indent) = self.enter(with.start()) {
                    self.after(with.end(), format!("\n{indent}_sb_open.pop()"));
                }
            }
            AnyNodeRef::StmtAssert(assert) => self.assertion(assert),
            AnyNodeRef::InterpolatedElement(element) => self.formatted(element),
            AnyNodeRef::ExprCompare(compare)
                if self.nan
                    && compare.ops.iter().any(|op| {
                        matches!(op, CmpOp::Eq | CmpOp::NotEq | CmpOp::In | CmpOp::NotIn)
                    }) =>
            {
                for side in &compare.operands {
                    let number = matches!(side, Expr::NumberLiteral(n)
                        if !matches!(n.value, Number::Complex { .. }));
                    if !number && !side.is_string_literal_expr() {
                        self.wrap(side, "_sb_whole");
                        self.whole = true;
                    }
                }
            }
            _ => (),
        }
        TraversalSignal::Traverse
    }
}

#[cfg(test)]
mod tests {
    use super::super::evaluate;

    fn check(cases: &[(&str, Option<&str>)]) {
        for (body, expected) in cases {
            assert_eq!(evaluate(body, 0).as_deref(), *expected, "{body}");
        }
    }

    #[test]
    fn an_iterator_gives_its_items_once() {
        check(&[
            ("z = zip([1, 2], [3, 4])\nprint(list(z), list(z))", Some("[(1, 3), (2, 4)] []")),
            ("pairs = zip('ab', [7, 8])\nprint(dict(pairs), dict(pairs))", Some("{'a': 7, 'b': 8} {}")),
            ("e = enumerate(['x', 'y', 'z'])\nfor i, v in e:\n    if v == 'x':\n        break\nprint(list(e))", Some("[(1, 'y'), (2, 'z')]")),
            ("e = enumerate('ab', start=5)\nprint(len(list(e)), sum(1 for _ in e))", Some("2 0")),
            ("r = reversed([1, 2, 3])\nfor x in r:\n    break\nprint(list(r))", Some("[2, 1]")),
            ("r = reversed('abc')\nprint(next(r), ''.join(r), list(r))", Some("c ba []")),
            ("r = reversed({'a': 1, 'b': 2})\nprint(list(r), list(r))", Some("['b', 'a'] []")),
            ("import re\nm = re.finditer('a', 'aba')\nprint(len(list(m)), len(list(m)))", Some("2 0")),
            ("print(bool(zip([], [])))", Some("True")),
        ]);
    }

    #[test]
    fn a_loop_over_an_iterator_sees_changes_made_inside_it() {
        check(&[
            ("a = [1, 2]\nb = a\nfor i, x in enumerate(b):\n    if len(a) < 4:\n        a.append(x)\nprint(i, a)", Some("3 [1, 2, 1, 2]")),
            ("def grow(q):\n    q.append(0)\na = [1, 2]\nn = 0\nfor i, x in enumerate(a):\n    n += 1\n    if len(a) < 5:\n        grow(a)\nprint(n)", Some("5")),
            ("s = [1, 2, 3]\nfor x in reversed(s):\n    if len(s) < 9:\n        s.insert(0, x)\nprint(s)", Some("[1, 1, 3, 1, 2, 3]")),
            ("def show(x):\n    print('s', x)\n    return x\nfor i, x in enumerate(map(show, [1, 2])):\n    print('use', x)", Some("s 1\nuse 1\ns 2\nuse 2")),
            ("a = [4, 5]\nprint([i * v for i, v in enumerate(a)], list(zip(a, a[1:])), *reversed(a))", Some("[0, 5] [(4, 5)] 5 4")),
        ]);
    }

    #[test]
    fn only_the_program_itself_can_notice_the_type_of_an_iterator() {
        check(&[
            ("d = {1: 3, 2: 3}\nfor i, k in enumerate(d.copy(), 1):\n    if d[k] == d[i]:\n        del d[i]\nprint(d)", Some("{}")),
            ("a = [1, 2, 3]\nfor i, x in enumerate(a):\n    del a[0]\nprint(a)", Some("[3]")),
            ("a = [1, 2]\nz = zip(a, a)\ndel a[0]\nprint(a, list(z))", Some("[2] [(2, 2)]")),
            ("z = zip([1], [2])\nprint(type(z).__name__)", None),
            ("z = zip([1], [2])\nkind = type\nprint(kind(z) is list)", None),
        ]);
    }

    #[test]
    fn a_generator_left_before_its_cleanup_is_refused() {
        let reader = "def g(n):\n    try:\n        for i in range(n):\n            yield i\n    finally:\n        print('fin')\n";
        for (rest, expected) in [
            (
                "for v in g(3):\n    print(v)\n    break\nprint('end')",
                None,
            ),
            ("it = g(2)\nnext(it)\nit = None\nprint('x')", None),
            ("print(next(g(1)))", None),
            (
                "for v in g(2):\n    print(v)\nprint('end')",
                Some("0\n1\nfin\nend"),
            ),
            (
                "it = g(2)\nnext(it)\nit.close()\nprint('done')",
                Some("fin\ndone"),
            ),
        ] {
            check(&[(&format!("{reader}{rest}"), expected)]);
        }
        check(&[
            ("def g():\n    try:\n        yield 1\n    except GeneratorExit:\n        print('left')\nfor x in g():\n    break\nprint('end')", None),
            ("def g():\n    yield 1\n    yield 2\nfor x in g():\n    break\nprint(x)", Some("1")),
        ]);
    }

    #[test]
    fn a_class_is_shown_with_its_module_or_not_at_all() {
        check(&[
            ("class A: pass\nprint(A)", None),
            ("class Shape: pass\nprint([type(Shape())])", None),
            ("class A: pass\nprint(f'{type(A())}'.count('.'))", None),
            ("class A: pass\nprint(len(str(A)))", None),
            ("from collections import Counter\nprint(Counter)", None),
            ("print(enumerate)", None),
            ("class int: pass\nprint(int)", None),
            (
                "class A: pass\nprint(A.__name__, type(A()).__name__, int, [str])",
                Some("A A <class 'int'> [<class 'str'>]"),
            ),
        ]);
    }

    #[test]
    fn a_format_specification_needs_a_value_that_has_one() {
        check(&[
            ("print(f'{None:5}|')", None),
            ("row = [1]\nprint(f'{row:>8}|')", None),
            ("print('{:>6}'.format((1, 2)))", None),
            ("shape = '{:4}'\nprint(shape.format({}))", None),
            ("print(format(b'a', '5'))", None),
            ("x = None\nprint(f'{x=:5}')", None),
            ("d = {'a': 1, 'b': None}\nprint('{a:>3}{b:>3}'.format(**d))", None),
            ("print('{:>3}'.format(*[[1]]))", None),
            ("d = {'a': 1, 'b': 'x'}\nprint('{a:>3}{b:>3}'.format(**d), '{:03}{:>2}'.format(*(7, 'y')))", Some("  1  x 007 y")),
            ("w = '3'\nprint('{0:{fill}>{width}}'.format('2', **{'fill': '0', 'width': w}))", Some("002")),
            ("class A:\n    def __str__(self): return 'q'\nprint(f'{A():5}|')", None),
            ("w = 1.5\nn = None\nprint(f'{w:6.2f}|{n!s:6}|{n}|{w=:.1f}', '{:>3}'.format('a'), format(True, '2'))", Some("  1.50|None  |None|w=1.5   a  1")),
        ]);
    }

    #[test]
    fn values_that_are_not_numbers_are_compared_only_outside_containers() {
        check(&[
            ("nan = float('nan')\nprint([nan] == [float('nan')])", None),
            ("a = float('NaN')\nprint(float('nan') in [a])", None),
            ("import math\nprint((1, math.nan) != (1, math.nan))", None),
            ("a = float('nan')\nprint([1, a].index(float('nan')))", None),
            (
                "a = float('nan')\nprint(a == a, a != a, a in [1, 2], [1] == [1])",
                Some("False True False True"),
            ),
        ]);
    }

    #[test]
    fn a_caught_error_holds_what_python_puts_there() {
        check(&[
            ("x = {'a': 1}\ntry:\n    assert 'b' in x, 'missing b'\nexcept AssertionError as e:\n    print(e)", Some("missing b")),
            ("def f(n):\n    assert n > 0\n    return n\ntry:\n    f(-1)\nexcept AssertionError as e:\n    print(repr(str(e)))", Some("''")),
            ("try:\n    assert (2 > 3), f'{2} is less'\nexcept AssertionError as e: print(e)", Some("2 is less")),
            ("try:\n    assert 1 == 2, 5\nexcept AssertionError as e:\n    print(e.args)", None),
            ("try:\n    {1: 2}[3]\nexcept KeyError as e:\n    print('missing', e)", None),
            ("try:\n    {}[(1, 2)]\nexcept KeyError as e:\n    print(e.args)", None),
            ("try:\n    {'k': 2}.pop(None)\nexcept KeyError as e:\n    print(e)", None),
            ("try:\n    {'k': 2}['zed']\nexcept KeyError as e:\n    print(e, e.args[0])", Some("'zed' zed")),
            ("try:\n    7 // 0\nexcept ZeroDivisionError as e:\n    print(e)", None),
            ("try:\n    7 / 0\nexcept ZeroDivisionError as e:\n    print(e)", Some("division by zero")),
        ]);
    }

    #[test]
    fn a_checked_program_may_catch_errors_and_loop_over_an_iterator() {
        let body = "n = [0]\ndef tick():\n    n[0] += 1\n    if n[0] > 9:\n        raise OverflowError('loop')\ndef last(a):\n    out = []\n    for i, x in enumerate(a):\n        tick()\n        out.append(x)\n    return out[-1]\ndef run(a):\n    try:\n        return last(a)\n    except (IndexError, OverflowError):\n        return 'none'\n";
        for (rest, expected) in [
            ("print(run([4, 6]), run([]))", Some("6 none")),
            ("print(run(list(range(20))))", Some("none")),
            ("print(run([4]), type(enumerate([])))", None),
        ] {
            assert_eq!(
                evaluate(&format!("{body}{rest}"), 4).as_deref(),
                expected,
                "{rest}"
            );
        }
    }

    #[test]
    fn a_plain_run_never_shows_the_order_of_a_set() {
        check(&[
            ("print({10, 5, 1}, list({3, 1, 2}))", None),
            ("for w in {'b', 'a'}:\n    print(w)", None),
            ("s = set('hello')\nprint(''.join(s))", None),
            (
                "s = {4, 2}\nprint(sorted(s), len(s), 4 in s)",
                Some("[2, 4] 2 True"),
            ),
        ]);
    }
}
