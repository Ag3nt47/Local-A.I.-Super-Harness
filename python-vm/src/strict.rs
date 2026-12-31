//! Checks for an answer that must match CPython exactly.
//!
//! Two differences are known. A set here keeps insertion order, and CPython
//! orders a set by hash. A missing feature surfaces as an ordinary exception,
//! and the wording of built-in error messages changes between versions.
//!
//! A program may build and combine sets, test membership and take sizes,
//! sums, extremes and sorted copies. Every other use of a set could show
//! its order, so the run is refused. Sets are followed by variable name
//! through the whole program, which only ever refuses more.
//!
//! A handler may receive an exception the program raised itself. One the
//! interpreter raised is accepted only when the handler leaves it unnamed
//! and it is a kind that plain data errors produce. Anything else asks for
//! a missing name, which ends the run.
use ruff_python_ast::{
    visitor::source_order::{walk_comprehension, walk_expr, walk_stmt, SourceOrderVisitor},
    Comprehension, ExceptHandler, Expr, ExprCall, ExprContext, Identifier, Operator, Stmt, UnaryOp,
};
use ruff_python_parser::parse_module;
use ruff_text_size::{Ranged, TextSize};
use std::collections::HashMap;

/// Whether a program looks up a special method by name. Built-in values
/// here have few of them, so `hasattr((1,), "__len__")` would be false.
fn probes(source: &str) -> bool {
    source.contains("attr(")
        && ["\"__", "'__"].iter().any(|open| {
            source.match_indices(open).any(|(at, _)| {
                let name = &source[at + 1..];
                !["__iter__", "__next__"]
                    .iter()
                    .any(|known| name.starts_with(known))
            })
        })
}

fn may_hold_sets(source: &str) -> bool {
    ["{", "set", ".keys(", ".items("]
        .iter()
        .any(|word| source.contains(word))
}

fn may_hold_floats(source: &str) -> bool {
    let digits = |c: Option<char>| c.is_some_and(|c| c.is_ascii_digit());
    source.contains("float")
        || source.replace("//", "").contains('/')
        || source.match_indices('.').any(|(at, _)| {
            digits(source[..at].chars().next_back()) || digits(source[at + 1..].chars().next())
        })
}

/// Whether a program could show the order of a set. `None` for a program
/// that cannot be read.
pub fn shows_order(source: &str) -> Option<bool> {
    if !may_hold_sets(source) {
        return Some(false);
    }
    let module = parse_module(source).ok()?;
    Some(Order::shown(&module.syntax().body, may_hold_floats(source)))
}

pub fn apply(source: &str) -> Option<String> {
    if probes(source) {
        return None;
    }
    let sets = may_hold_sets(source);
    let handlers = source.contains("except") || source.contains("__exit__");
    if !sets && !handlers {
        return Some(source.into());
    }
    // The helpers below must not meet a name of the program. The host's own
    // helpers start with two underscores and are left alone.
    if source
        .match_indices("_sb_")
        .any(|(at, _)| !source[..at].ends_with('_'))
    {
        return None;
    }
    let module = parse_module(source).ok()?;
    let body = &module.syntax().body;
    let floats = may_hold_floats(source);
    if sets && Order::shown(body, floats) {
        return None;
    }
    if !handlers {
        return Some(source.into());
    }
    let mut pass = Origin {
        source,
        ..Origin::default()
    };
    pass.visit_body(body);
    if pass.refused {
        return None;
    }
    let mut text = source.to_owned();
    // Later edits first. At one place, the one recorded last goes in first,
    // so text recorded earlier ends up in front of it.
    let mut edits = pass.edits.into_iter().enumerate().collect::<Vec<_>>();
    edits.sort_by_key(|(order, (at, _))| (std::cmp::Reverse(*at), std::cmp::Reverse(*order)));
    for (_, (at, insert)) in edits {
        text.insert_str(at.to_usize(), &insert);
    }
    text.insert_str(0, OWN);
    Some(text)
}

// The last name is spelled in two parts so that the rewrite for closing a
// generator, which leaves alone any program naming it, still applies.
const OWN: &str = r#"_sb_raised = []
_sb_plain = ('KeyError', 'IndexError', 'ZeroDivisionError', 'StopIteration', 'ValueError',
             'AssertionError', 'OverflowError', 'Keyboard' + 'Interrupt')
def _sb_mine(_sb_e):
    _sb_raised.append((type(_sb_e).__name__, str(_sb_e)))
    return _sb_e
def _sb_own(_sb_e, _sb_named):
    _sb_k = (type(_sb_e).__name__, str(_sb_e))
    if _sb_k in _sb_raised:
        return None
    if _sb_named or _sb_k[0] not in _sb_plain:
        return _sb_unavailable
"#;

#[derive(Default)]
struct Origin<'a> {
    source: &'a str,
    edits: Vec<(TextSize, String)>,
    count: usize,
    refused: bool,
    /// Depth inside definitions of `__exit__`.
    exits: usize,
}

impl Origin<'_> {
    fn insert(&mut self, at: TextSize, text: impl Into<String>) {
        self.edits.push((at, text.into()));
    }
}

impl<'a> SourceOrderVisitor<'a> for Origin<'a> {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::Raise(raise) => match raise.exc.as_deref() {
                Some(exc @ Expr::Call(_)) => {
                    self.insert(exc.start(), "_sb_mine(");
                    self.insert(exc.end(), ")");
                }
                // A class named alone. A lower-case name is a caught
                // exception raised again, which keeps its origin.
                Some(Expr::Name(name)) if name.id.starts_with(|c: char| c.is_ascii_uppercase()) => {
                    self.insert(name.start(), "_sb_mine(");
                    self.insert(name.end(), "())");
                }
                _ => (),
            },
            Stmt::Try(block) if block.is_star => self.refused = true,
            // A context manager that swallows errors is a handler too, and
            // one this pass does not reach.
            Stmt::FunctionDef(def) if def.name.as_str() == "__exit__" => {
                self.exits += 1;
                walk_stmt(self, stmt);
                self.exits -= 1;
                return;
            }
            Stmt::Return(ret) if self.exits > 0 => {
                self.refused |= ret.value.as_deref().is_some_and(|value| {
                    !value.is_none_literal_expr()
                        && !matches!(value, Expr::BooleanLiteral(flag) if !flag.value)
                });
            }
            _ => (),
        }
        walk_stmt(self, stmt);
    }

    fn visit_except_handler(&mut self, handler: &'a ExceptHandler) {
        let ExceptHandler::ExceptHandler(handler) = handler;
        let Some(first) = handler.body.first() else {
            self.refused = true;
            return;
        };
        let name = match &handler.name {
            Some(name) => name.as_str().to_owned(),
            None => {
                self.count += 1;
                let name = format!("_sb_e{}", self.count);
                match &handler.type_ {
                    Some(kind) => {
                        // Before the colon, past any closing bracket.
                        let rest = &self.source[kind.end().to_usize()..];
                        let Some(colon) = rest.find(':') else {
                            self.refused = true;
                            return;
                        };
                        if !rest[..colon].chars().all(|c| c == ')' || c == ' ') {
                            self.refused = true;
                            return;
                        }
                        let at = kind.end() + TextSize::try_from(colon).unwrap_or_default();
                        self.insert(at, format!(" as {name}"));
                    }
                    None => {
                        let at = handler.start() + TextSize::from(6);
                        self.insert(at, format!(" BaseException as {name}"));
                    }
                }
                name
            }
        };
        let named = if handler.name.is_some() {
            "True"
        } else {
            "False"
        };
        let start = first.start().to_usize();
        let line = self.source[..start].rfind('\n').map_or(0, |i| i + 1);
        let indent = &self.source[line..start];
        if indent.chars().all(|c| c == ' ' || c == '\t') {
            let at = TextSize::try_from(line).unwrap_or_default();
            self.insert(at, format!("{indent}_sb_own({name}, {named})\n"));
        } else {
            self.insert(first.start(), format!("_sb_own({name}, {named}); "));
        }
        for stmt in &handler.body {
            self.visit_stmt(stmt);
        }
    }

    fn visit_identifier(&mut self, id: &'a Identifier) {
        // The helpers call these two. A program that rebinds either is refused.
        self.refused |= matches!(id.as_str(), "type" | "str");
    }

    fn visit_expr(&mut self, expr: &'a Expr) {
        if let Expr::Name(name) = expr {
            self.refused |=
                name.ctx != ExprContext::Load && matches!(name.id.as_str(), "type" | "str");
        }
        walk_expr(self, expr);
    }
}

/// What a value may hold: no set, a set, a dictionary with sets as values,
/// or any other container of sets.
#[derive(Clone, Copy, PartialEq, PartialOrd)]
enum Kind {
    Plain,
    Set,
    Map,
    Bag,
}
use Kind::{Bag, Map, Plain, Set};

/// Methods of a set that return another set.
const MAKE: [&str; 5] = [
    "union",
    "intersection",
    "difference",
    "symmetric_difference",
    "copy",
];
/// The other methods of a set that do not depend on its order.
const QUIET: [&str; 11] = [
    "add",
    "discard",
    "remove",
    "update",
    "clear",
    "intersection_update",
    "difference_update",
    "symmetric_difference_update",
    "issubset",
    "issuperset",
    "isdisjoint",
];
/// Methods that put their argument into the container they are called on.
const HOLD: [&str; 11] = [
    "append",
    "appendleft",
    "add",
    "insert",
    "setdefault",
    "remove",
    "index",
    "count",
    "discard",
    "get",
    "pop",
];
/// Calls whose result does not depend on the order of their one argument.
const WHOLE: [&str; 10] = [
    "len",
    "bool",
    "any",
    "all",
    "sum",
    "min",
    "max",
    "sorted",
    "set",
    "frozenset",
];
/// Calls that take a container and keep or reorder its items.
const KEEP: [&str; 7] = [
    "list",
    "tuple",
    "reversed",
    "enumerate",
    "zip",
    "dict",
    "iter",
];
/// Names the rules below rely on. A program that rebinds one is refused.
const RELIED: [&str; 21] = [
    "len",
    "bool",
    "any",
    "all",
    "sum",
    "min",
    "max",
    "sorted",
    "set",
    "frozenset",
    "list",
    "tuple",
    "reversed",
    "enumerate",
    "zip",
    "dict",
    "iter",
    "map",
    "isinstance",
    "type",
    "defaultdict",
];

fn set_name(expr: &Expr) -> bool {
    matches!(expr, Expr::Name(name) if matches!(name.id.as_str(), "set" | "frozenset"))
}

fn set_operator(op: Operator) -> bool {
    matches!(
        op,
        Operator::BitOr | Operator::BitAnd | Operator::BitXor | Operator::Sub
    )
}

/// The variable a subscripted target belongs to.
fn base(mut expr: &Expr) -> Option<&str> {
    while let Expr::Subscript(item) = expr {
        expr = &item.value;
    }
    match expr {
        Expr::Name(name) => Some(name.id.as_str()),
        _ => None,
    }
}

/// A view of a dictionary, which combines with a set into a set.
fn view(expr: &Expr) -> bool {
    matches!(expr, Expr::Call(call) if matches!(&*call.func,
        Expr::Attribute(attr) if matches!(attr.attr.as_str(), "keys" | "items")))
}

#[derive(Default)]
struct Order<'a> {
    names: HashMap<&'a str, Kind>,
    returns: HashMap<&'a str, Kind>,
    /// Positional parameters of each function defined once outside a class.
    params: HashMap<&'a str, Option<Vec<&'a str>>>,
    /// Variables only ever given a dictionary.
    tables: HashMap<&'a str, bool>,
    /// Variables given a view of a dictionary.
    views: Vec<&'a str>,
    /// Dictionaries indexed by a set. Their keys are sets, whatever their
    /// values are.
    keyed: Vec<&'a str>,
    /// Pairs of names where the first was assigned from, taken out of or
    /// passed for the second, so that a set stored under the first is
    /// held by the second as well. The flag marks a pair where the second
    /// was put into the first as an item.
    links: Vec<(&'a str, &'a str, bool)>,
    /// Parameters whose arguments are not followed: those of a lambda, a
    /// method, or a function with gathered arguments or used as a value.
    loose: Vec<&'a str>,
    changed: bool,
    shown: bool,
    /// The program may compute with floats, whose sums depend on order.
    floats: bool,
    /// Enclosing definitions: true for a class.
    scopes: Vec<bool>,
}

impl<'a> Order<'a> {
    fn shown(body: &'a [Stmt], floats: bool) -> bool {
        let mut order = Order {
            floats,
            ..Order::default()
        };
        let mut scan = Scan {
            order: &mut order,
            defs: Vec::new(),
            classes: 0,
            rebound: false,
            sets: false,
            views: false,
            joins: false,
            taken: Vec::new(),
            passed: HashMap::new(),
        };
        scan.visit_body(body);
        let (taken, passed) = (scan.taken, scan.passed);
        let (sets, views, joins, rebound) = (scan.sets, scan.views, scan.joins, scan.rebound);
        for (def, params) in taken {
            // A function handed on as a value is called in ways not followed.
            if passed.get(def).is_some_and(|n| *n > 0) {
                order.params.insert(def, None);
            }
            if def.is_empty() || order.params.get(def).is_none_or(Option::is_none) {
                order.loose.extend(params);
            }
        }
        // Without a set anywhere there is no order to show.
        if !sets && !(views && joins) {
            return false;
        }
        if rebound {
            return true;
        }
        // Each round can only raise a kind, so this settles quickly.
        for _ in 0..12 {
            order.changed = false;
            let mut flow = Flow {
                order: &mut order,
                defs: Vec::new(),
            };
            flow.visit_body(body);
            order.shared();
            if !order.changed {
                for stmt in body {
                    order.stmt(stmt);
                }
                // The value of the last statement can be the answer.
                let last = matches!(body.last(), Some(Stmt::Expr(last))
                    if order.kind(&last.value) != Plain);
                return order.shown || last;
            }
        }
        true
    }

    fn raise(&mut self, name: &'a str, kind: Kind) {
        let known = self.names.entry(name).or_insert(Plain);
        if kind > *known {
            *known = kind;
            self.changed = true;
        }
    }

    /// A set put into a container under one name is there under every
    /// name the container was reached from.
    fn shared(&mut self) {
        loop {
            let before = self.changed;
            self.changed = false;
            for (from, to, item) in self.links.clone() {
                // Set keys belong to the dictionary, not to its items.
                let holds = self.names.get(from).is_some_and(|k| *k >= Map)
                    || !item && self.keyed.contains(&from);
                if holds {
                    self.raise(to, Bag);
                }
            }
            if !self.changed {
                self.changed = before;
                return;
            }
        }
    }

    /// Note a dictionary that is indexed by a set.
    fn key(&mut self, name: &'a str) {
        if self.loose.contains(&name) {
            self.flag();
        }
        if !self.keyed.contains(&name) {
            self.keyed.push(name);
            self.changed = true;
        }
    }

    fn link(&mut self, from: &'a str, to: &'a str, item: bool) {
        // A type passed as a factory or a converter holds nothing.
        const TYPES: [&str; 12] = [
            "list",
            "dict",
            "set",
            "frozenset",
            "tuple",
            "int",
            "str",
            "float",
            "bool",
            "defaultdict",
            "Counter",
            "deque",
        ];
        if from != to && !TYPES.contains(&to) && !self.links.contains(&(from, to, item)) {
            self.links.push((from, to, item));
            self.changed = true;
        }
    }

    /// Whether `expr`, given to `dict`, has no set among its keys: a
    /// dictionary, or pairs written out with a plain first half.
    fn plain_keys(&self, expr: &Expr) -> bool {
        let pair = |item: &Expr| {
            matches!(item, Expr::Tuple(pair)
                if pair.elts.len() == 2 && self.kind(&pair.elts[0]) == Plain)
        };
        match expr {
            Expr::Name(_) | Expr::Dict(_) | Expr::DictComp(_) => self.kind(expr) <= Map,
            Expr::List(list) => list.elts.iter().all(pair),
            Expr::ListComp(comp) => pair(&comp.elt),
            Expr::Generator(comp) => pair(&comp.elt),
            Expr::Call(call) => match &*call.func {
                Expr::Name(name) if name.id.as_str() == "zip" => call
                    .arguments
                    .args
                    .first()
                    .is_some_and(|a| self.kind(a) == Plain),
                _ => self.kind(expr) == Plain,
            },
            _ => self.kind(expr) == Plain,
        }
    }

    /// Whether the items of `expr` are pairs with a plain first half: the
    /// key and value pairs of a dictionary with plain keys, possibly sorted
    /// or copied, or numbered items.
    fn plain_first(&self, mut expr: &Expr) -> bool {
        loop {
            let Expr::Call(call) = expr else {
                return false;
            };
            match &*call.func {
                Expr::Attribute(attr) => {
                    return attr.attr.as_str() == "items" && self.kind(&attr.value) <= Map
                }
                Expr::Name(name) if name.id.as_str() == "enumerate" => return true,
                Expr::Name(name)
                    if matches!(name.id.as_str(), "sorted" | "list" | "reversed" | "tuple") =>
                {
                    let Some(first) = call.arguments.args.first() else {
                        return false;
                    };
                    expr = first;
                }
                _ => return false,
            }
        }
    }

    /// A dictionary indexed by a set, whose values hold no set.
    fn keyed_only(&self, expr: &Expr) -> bool {
        matches!(expr, Expr::Name(name)
            if self.keyed.contains(&name.id.as_str())
                && self.names.get(name.id.as_str()).is_none_or(|k| *k == Plain))
    }

    /// What `expr` may hold. Once some dictionary has sets for keys, the
    /// keys of every dictionary that holds sets are taken to be sets.
    fn kind(&self, expr: &Expr) -> Kind {
        match self.shape(expr) {
            Map if !self.keyed.is_empty() => Bag,
            kind => kind,
        }
    }

    fn shape(&self, expr: &Expr) -> Kind {
        let most = |items: &mut dyn Iterator<Item = &Expr>| {
            items.fold(Plain, |a, e| {
                let b = self.kind(e);
                if b > a {
                    b
                } else {
                    a
                }
            })
        };
        let held = |inner: Kind, outer: Kind| if inner == Plain { Plain } else { outer };
        match expr {
            Expr::Set(_) | Expr::SetComp(_) => Set,
            Expr::Name(name) if self.keyed.contains(&name.id.as_str()) => Bag,
            Expr::Name(name) => self.names.get(name.id.as_str()).copied().unwrap_or(Plain),
            Expr::Call(call) => self.result(call),
            Expr::BinOp(op) => {
                let (left, right) = (self.kind(&op.left), self.kind(&op.right));
                let both = if left > right { left } else { right };
                if both >= Map {
                    both
                } else if set_operator(op.op)
                    && (both == Set || self.view(&op.left) || self.view(&op.right))
                {
                    Set
                } else {
                    Plain
                }
            }
            Expr::BoolOp(op) => most(&mut op.values.iter()),
            Expr::If(choice) => most(&mut [&*choice.body, &*choice.orelse].into_iter()),
            Expr::Named(named) => self.kind(&named.value),
            Expr::Starred(star) => self.kind(&star.value),
            // Looking a set up in a dictionary gives a value, which is a
            // set only if sets were stored there as well.
            Expr::Subscript(item) if self.keyed_only(&item.value) => Plain,
            Expr::Subscript(item) => match self.kind(&item.value) {
                Plain => Plain,
                _ if item.slice.is_slice_expr() => Bag,
                _ => Set,
            },
            Expr::List(list) => held(most(&mut list.elts.iter()), Bag),
            Expr::Tuple(tuple) => held(most(&mut tuple.elts.iter()), Bag),
            // A dictionary spread into the display brings its keys along.
            Expr::Dict(dict)
                if dict
                    .items
                    .iter()
                    .any(|i| i.key.is_none() && self.kind(&i.value) == Bag) =>
            {
                Bag
            }
            Expr::Dict(dict) => held(most(&mut dict.items.iter().map(|i| &i.value)), Map),
            Expr::ListComp(comp) => held(self.kind(&comp.elt), Bag),
            Expr::Generator(comp) => held(self.kind(&comp.elt), Bag),
            Expr::DictComp(comp) => held(self.kind(&comp.value), Map),
            _ => Plain,
        }
    }

    /// A view of a dictionary, written out or held in a variable.
    fn view(&self, expr: &Expr) -> bool {
        view(expr) || matches!(expr, Expr::Name(name) if self.views.contains(&name.id.as_str()))
    }

    fn result(&self, call: &ExprCall) -> Kind {
        let args = &call.arguments.args;
        let first = args.first().map_or(Plain, |a| self.kind(a));
        match &*call.func {
            Expr::Name(name) => match name.id.as_str() {
                "set" | "frozenset" => Set,
                "defaultdict" => match args.first() {
                    Some(factory) if set_name(factory) => Map,
                    Some(Expr::Lambda(lambda)) if self.kind(&lambda.body) != Plain => Map,
                    _ => Plain,
                },
                "map" if args.first().is_some_and(set_name) => Bag,
                // Pairs whose first halves could be sets give set keys.
                "dict" if args.iter().any(|a| self.kind(a) >= Map) => {
                    if args.iter().all(|a| self.plain_keys(a)) {
                        Map
                    } else {
                        Bag
                    }
                }
                // Going through a dictionary gives its keys.
                "sorted" | "list" | "tuple" | "reversed" | "enumerate" | "zip" | "iter"
                    if args.iter().any(|a| self.kind(a) == Bag) =>
                {
                    Bag
                }
                "min" | "max" if first == Bag => Set,
                name => self.returns.get(name).copied().unwrap_or(Plain),
            },
            Expr::Attribute(attr) => {
                let method = attr.attr.as_str();
                if set_name(&attr.value) {
                    return Set;
                }
                if self.keyed_only(&attr.value)
                    && matches!(method, "get" | "pop" | "setdefault" | "values")
                {
                    return Plain;
                }
                match self.kind(&attr.value) {
                    Set if MAKE.contains(&method) => Set,
                    Plain | Set => Plain,
                    Map if method == "keys" => Plain,
                    Map | Bag => match method {
                        "items" | "values" => Bag,
                        "copy" => self.kind(&attr.value),
                        "count" | "index" | "append" | "appendleft" | "add" | "insert"
                        | "extend" | "update" | "remove" | "discard" | "clear" | "sort"
                        | "reverse" => Plain,
                        _ => Set,
                    },
                }
            }
            _ => Plain,
        }
    }

    fn flag(&mut self) {
        self.shown = true;
    }

    fn body(&mut self, body: &'a [Stmt]) {
        for stmt in body {
            self.stmt(stmt);
        }
    }

    /// An assignment of `value` to `target`.
    fn assign(&mut self, target: &'a Expr, value: &'a Expr) {
        match (target, value) {
            (Expr::Tuple(names), Expr::Tuple(values))
                if names.elts.len() == values.elts.len()
                    && !names
                        .elts
                        .iter()
                        .chain(&values.elts)
                        .any(Expr::is_starred_expr) =>
            {
                for (name, value) in names.elts.iter().zip(&values.elts) {
                    self.assign(name, value);
                }
            }
            (Expr::Name(_), _) => {
                // A class attribute is reached in ways that are not followed.
                let attribute = self.scopes.last() == Some(&true);
                self.expr(value, !attribute, !attribute);
            }
            // Unpacking a container of sets names sets. Unpacking a set
            // shows its order.
            (Expr::Tuple(_) | Expr::List(_), _) => {
                self.expr(value, false, true);
                self.targets(target);
            }
            (Expr::Subscript(_), _) => {
                let named = base(target).is_some();
                self.expr(value, named, named);
                self.expr(target, true, true);
            }
            _ => {
                self.expr(value, false, false);
                self.expr(target, false, false);
            }
        }
    }

    /// Parts of a loop or unpacking target that are evaluated.
    fn targets(&mut self, target: &'a Expr) {
        match target {
            Expr::Name(_) => (),
            Expr::Tuple(tuple) => tuple.elts.iter().for_each(|e| self.targets(e)),
            Expr::List(list) => list.elts.iter().for_each(|e| self.targets(e)),
            Expr::Starred(star) => self.targets(&star.value),
            Expr::Subscript(_) => self.expr(target, true, true),
            _ => self.expr(target, false, false),
        }
    }

    fn stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::FunctionDef(def) => {
                for decorator in &def.decorator_list {
                    self.expr(&decorator.expression, false, false);
                }
                for param in def.parameters.iter_non_variadic_params() {
                    if let Some(default) = &param.default {
                        self.expr(default, true, true);
                    }
                }
                self.scopes.push(false);
                self.body(&def.body);
                self.scopes.pop();
            }
            Stmt::ClassDef(class) => {
                if let Some(arguments) = &class.arguments {
                    for base in &arguments.args {
                        self.expr(base, false, false);
                    }
                }
                self.scopes.push(true);
                self.body(&class.body);
                self.scopes.pop();
            }
            Stmt::Return(ret) => {
                // A method is called in ways that are not followed.
                let plain = self.scopes.last() == Some(&false) && !self.scopes.contains(&true);
                if let Some(value) = &ret.value {
                    self.expr(value, plain, plain);
                }
            }
            Stmt::Assign(assign) => {
                for target in &assign.targets {
                    self.assign(target, &assign.value);
                }
            }
            Stmt::AnnAssign(assign) => {
                if let Some(value) = &assign.value {
                    self.assign(&assign.target, value);
                }
            }
            Stmt::AugAssign(assign) => {
                let named = base(&assign.target).is_some();
                let sets = named && set_operator(assign.op);
                let joins = named && (sets || assign.op == Operator::Add);
                self.expr(&assign.value, sets, joins);
                self.targets(&assign.target);
            }
            Stmt::For(each) => {
                self.expr(&each.iter, false, true);
                self.targets(&each.target);
                self.body(&each.body);
                self.body(&each.orelse);
            }
            Stmt::While(each) => {
                self.expr(&each.test, true, true);
                self.body(&each.body);
                self.body(&each.orelse);
            }
            Stmt::If(choice) => {
                self.expr(&choice.test, true, true);
                self.body(&choice.body);
                for clause in &choice.elif_else_clauses {
                    if let Some(test) = &clause.test {
                        self.expr(test, true, true);
                    }
                    self.body(&clause.body);
                }
            }
            Stmt::With(with) => {
                for item in &with.items {
                    self.expr(&item.context_expr, false, false);
                }
                self.body(&with.body);
            }
            Stmt::Try(block) => {
                self.body(&block.body);
                for ExceptHandler::ExceptHandler(handler) in &block.handlers {
                    self.body(&handler.body);
                }
                self.body(&block.orelse);
                self.body(&block.finalbody);
            }
            Stmt::Assert(assert) => {
                self.expr(&assert.test, true, true);
                if let Some(message) = &assert.msg {
                    self.expr(message, false, false);
                }
            }
            Stmt::Delete(delete) => delete.targets.iter().for_each(|t| self.targets(t)),
            // A value that is dropped shows nothing.
            Stmt::Expr(value) => self.expr(&value.value, true, true),
            Stmt::Raise(raise) => {
                for part in [&raise.exc, &raise.cause].into_iter().flatten() {
                    self.expr(part, false, false);
                }
            }
            Stmt::Import(_)
            | Stmt::ImportFrom(_)
            | Stmt::Global(_)
            | Stmt::Nonlocal(_)
            | Stmt::Pass(_)
            | Stmt::Break(_)
            | Stmt::Continue(_) => (),
            _ => self.flag(),
        }
    }

    /// The loops of a comprehension. `whole` says that the result does not
    /// depend on the order the loops run in.
    fn loops(&mut self, loops: &'a [Comprehension], whole: bool) {
        let whole = whole && loops.iter().flat_map(|each| &each.ifs).all(pure);
        for each in loops {
            self.expr(&each.iter, whole, true);
            self.targets(&each.target);
            for test in &each.ifs {
                self.expr(test, true, true);
            }
        }
    }

    /// The one argument of a call that ignores order.
    fn whole(&mut self, arg: &'a Expr) {
        match arg {
            Expr::Generator(comp) => {
                self.loops(&comp.generators, pure(&comp.elt));
                self.expr(&comp.elt, true, true);
            }
            Expr::ListComp(comp) => {
                self.loops(&comp.generators, pure(&comp.elt));
                self.expr(&comp.elt, true, true);
            }
            _ => self.expr(arg, true, true),
        }
    }

    /// Visit an expression. `set` and `held` say whether a set, or a
    /// container of sets, may appear here without showing an order.
    fn expr(&mut self, expr: &'a Expr, set: bool, held: bool) {
        match self.kind(expr) {
            Set if !set => self.flag(),
            Map | Bag if !held => self.flag(),
            _ => (),
        }
        match expr {
            Expr::Name(name) => {
                // The type itself, or a function that returns sets, passed
                // around as a value.
                let id = name.id.as_str();
                if name.ctx == ExprContext::Load
                    && (set_name(expr) || self.returns.get(id).is_some_and(|k| *k != Plain))
                {
                    self.flag();
                }
            }
            Expr::Call(call) => self.call(call),
            Expr::Attribute(attr) => {
                let method = attr.attr.as_str();
                if set_name(&attr.value) {
                    if !MAKE.contains(&method) {
                        self.flag();
                    }
                } else {
                    if self.kind(&attr.value) == Set
                        && !MAKE.contains(&method)
                        && !QUIET.contains(&method)
                    {
                        self.flag();
                    }
                    self.expr(&attr.value, true, true);
                }
            }
            Expr::BinOp(op) => {
                let sets = set_operator(op.op);
                self.expr(&op.left, sets, true);
                self.expr(&op.right, sets, true);
            }
            Expr::Compare(compare) => {
                for operand in &compare.operands {
                    if !set_name(operand) {
                        self.expr(operand, true, true);
                    }
                }
            }
            Expr::BoolOp(op) => op.values.iter().for_each(|v| self.expr(v, true, true)),
            Expr::UnaryOp(op) => {
                let truth = op.op == UnaryOp::Not;
                self.expr(&op.operand, truth, truth);
            }
            Expr::If(choice) => {
                for part in [&choice.test, &choice.body, &choice.orelse] {
                    self.expr(part, true, true);
                }
            }
            Expr::Named(named) => {
                let simple = named.target.is_name_expr();
                self.expr(&named.value, simple, simple);
            }
            // Unpacking goes through the value in order.
            Expr::Starred(star) => self.expr(&star.value, false, true),
            Expr::Subscript(item) => {
                self.expr(&item.value, true, true);
                // A set may be the key into a dictionary held in a
                // variable, which is then followed as holding sets.
                let key = item.value.is_name_expr() && !item.slice.is_slice_expr();
                self.expr(&item.slice, key, false);
            }
            Expr::List(list) => list.elts.iter().for_each(|e| self.expr(e, true, true)),
            Expr::Tuple(tuple) => tuple.elts.iter().for_each(|e| self.expr(e, true, true)),
            Expr::Dict(dict) => {
                for item in &dict.items {
                    match &item.key {
                        Some(key) => {
                            self.expr(key, false, false);
                            self.expr(&item.value, true, true);
                        }
                        None => self.expr(&item.value, false, true),
                    }
                }
            }
            Expr::Set(set) => {
                for item in &set.elts {
                    match item {
                        Expr::Starred(star) => self.expr(&star.value, true, false),
                        _ => self.expr(item, true, false),
                    }
                }
            }
            Expr::SetComp(comp) => {
                self.loops(&comp.generators, pure(&comp.elt));
                self.expr(&comp.elt, true, false);
            }
            Expr::ListComp(comp) => {
                self.loops(&comp.generators, false);
                self.expr(&comp.elt, true, true);
            }
            Expr::Generator(comp) => {
                self.loops(&comp.generators, false);
                self.expr(&comp.elt, true, true);
            }
            Expr::DictComp(comp) => {
                self.loops(&comp.generators, false);
                if let Some(key) = &comp.key {
                    self.expr(key, false, false);
                }
                self.expr(&comp.value, true, true);
            }
            _ => {
                let mut inner = Inner(Vec::new());
                walk_expr(&mut inner, expr);
                for part in inner.0 {
                    self.expr(part, false, false);
                }
            }
        }
    }

    fn call(&mut self, call: &'a ExprCall) {
        let args = &call.arguments.args;
        let keywords = &call.arguments.keywords;
        let keyed = keywords
            .iter()
            .any(|k| k.arg.as_ref().is_some_and(|a| a.as_str() == "key"));
        let rest = |order: &mut Self, from: usize| {
            for arg in args.iter().skip(from) {
                order.expr(arg, false, false);
            }
            for keyword in keywords {
                order.expr(&keyword.value, false, false);
            }
        };
        match &*call.func {
            Expr::Name(name) => match name.id.as_str() {
                // Equal keys keep the order they arrived in.
                "sum" if self.floats => {
                    if let Some(first) = args.first() {
                        self.expr(first, false, true);
                    }
                    rest(self, 1);
                }
                "min" | "max" | "sorted" if keyed => {
                    if let Some(first) = args.first() {
                        self.expr(first, false, true);
                    }
                    rest(self, 1);
                }
                id if WHOLE.contains(&id) => {
                    if let Some(first) = args.first() {
                        self.whole(first);
                    }
                    rest(self, 1);
                }
                "isinstance" | "type" => {
                    for (i, arg) in args.iter().enumerate() {
                        if i == 0 {
                            self.expr(arg, true, true);
                        } else if !set_name(arg) {
                            self.expr(arg, false, false);
                        }
                    }
                }
                id if KEEP.contains(&id) => {
                    args.iter().for_each(|a| self.expr(a, false, true));
                    rest(self, args.len());
                }
                "defaultdict" => {
                    match args.first() {
                        Some(factory) if set_name(factory) => (),
                        Some(Expr::Lambda(lambda)) if self.kind(&lambda.body) == Set => {
                            self.expr(&lambda.body, true, false);
                        }
                        Some(other) => self.expr(other, false, false),
                        None => (),
                    }
                    rest(self, 1);
                }
                "map" if args.first().is_some_and(set_name) => rest(self, 1),
                id => {
                    let known = self.params.get(id).cloned().flatten();
                    let Some(params) = known else {
                        return rest(self, 0);
                    };
                    for (i, arg) in args.iter().enumerate() {
                        let passed = i < params.len() && !arg.is_starred_expr();
                        self.expr(arg, passed, passed);
                    }
                    for keyword in keywords {
                        let passed = keyword.arg.is_some();
                        self.expr(&keyword.value, passed, passed);
                    }
                }
            },
            Expr::Attribute(attr) => {
                let method = attr.attr.as_str();
                if set_name(&attr.value) {
                    // `set.union(a, b)` and `set.intersection(*sets)`.
                    if !MAKE.contains(&method) {
                        self.flag();
                    }
                    for arg in args {
                        match arg {
                            Expr::Starred(star) => self.expr(&star.value, false, true),
                            _ => self.whole(arg),
                        }
                    }
                    return rest(self, args.len());
                }
                let receiver = self.kind(&attr.value);
                if receiver == Set && !MAKE.contains(&method) && !QUIET.contains(&method) {
                    self.flag();
                }
                self.expr(&attr.value, true, true);
                let holds = HOLD.contains(&method);
                // A set looked up as a key of a dictionary in a variable.
                let probe = matches!(method, "get" | "pop" | "setdefault")
                    && attr.value.is_name_expr()
                    && receiver != Set;
                for (i, arg) in args.iter().enumerate() {
                    if probe && i == 0 && self.kind(arg) == Set {
                        self.expr(arg, true, false);
                        continue;
                    }
                    match receiver {
                        // Another set, or an item of this one.
                        Set => self.whole(arg),
                        Map | Bag => {
                            self.expr(arg, holds, holds || matches!(method, "extend" | "update"))
                        }
                        Plain => self.expr(arg, false, false),
                    }
                }
                rest(self, args.len());
            }
            func => {
                self.expr(func, false, false);
                rest(self, 0);
            }
        }
    }
}

/// Whether evaluating an expression can leave no trace: it calls only
/// functions and methods known to change nothing. Work done once for each
/// item of a set would otherwise happen in the order of the set.
fn pure(expr: &Expr) -> bool {
    const FUNCTIONS: [&str; 27] = [
        "len",
        "abs",
        "int",
        "str",
        "float",
        "bool",
        "ord",
        "chr",
        "min",
        "max",
        "sum",
        "sorted",
        "round",
        "tuple",
        "list",
        "set",
        "frozenset",
        "divmod",
        "pow",
        "repr",
        "isinstance",
        "range",
        "reversed",
        "enumerate",
        "zip",
        "any",
        "all",
    ];
    const METHODS: [&str; 36] = [
        "upper",
        "lower",
        "strip",
        "lstrip",
        "rstrip",
        "startswith",
        "endswith",
        "count",
        "index",
        "find",
        "rfind",
        "get",
        "keys",
        "values",
        "items",
        "isdigit",
        "isalpha",
        "isalnum",
        "isupper",
        "islower",
        "split",
        "join",
        "replace",
        "title",
        "capitalize",
        "zfill",
        "bit_length",
        "union",
        "intersection",
        "difference",
        "symmetric_difference",
        "issubset",
        "issuperset",
        "isdisjoint",
        "copy",
        "casefold",
    ];
    struct Traces(bool);
    impl<'a> SourceOrderVisitor<'a> for Traces {
        fn visit_expr(&mut self, expr: &'a Expr) {
            self.0 |= match expr {
                Expr::Call(call) => match &*call.func {
                    Expr::Name(name) => !FUNCTIONS.contains(&name.id.as_str()),
                    Expr::Attribute(attr) => {
                        !METHODS.contains(&attr.attr.as_str())
                            && !matches!(&*attr.value, Expr::Name(module) if module.id.as_str() == "math")
                    }
                    _ => true,
                },
                Expr::Named(_) | Expr::Await(_) | Expr::Yield(_) | Expr::YieldFrom(_) => true,
                _ => false,
            };
            walk_expr(self, expr);
        }
    }
    let mut traces = Traces(false);
    traces.visit_expr(expr);
    !traces.0
}

/// The expressions directly inside another one.
struct Inner<'a>(Vec<&'a Expr>);

impl<'a> SourceOrderVisitor<'a> for Inner<'a> {
    fn visit_expr(&mut self, expr: &'a Expr) {
        self.0.push(expr);
    }
}

/// Collect the functions a call can be matched to, and notice a program
/// that gives its own meaning to a name the rules rely on.
struct Scan<'o, 'a> {
    order: &'o mut Order<'a>,
    defs: Vec<&'a str>,
    classes: usize,
    rebound: bool,
    /// The program writes a set or names the type.
    sets: bool,
    /// It takes a view of a dictionary, and it uses an operator that
    /// would combine two views into a set.
    views: bool,
    joins: bool,
    /// Every parameter of each function, under the function's name.
    taken: Vec<(&'a str, Vec<&'a str>)>,
    /// How often a name is read other than to call it at once.
    passed: HashMap<&'a str, isize>,
}

impl<'a> SourceOrderVisitor<'a> for Scan<'_, 'a> {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::FunctionDef(def) => {
                let params = &def.parameters;
                let simple = params.vararg.is_none() && params.kwarg.is_none() && self.classes == 0;
                let names = params
                    .posonlyargs
                    .iter()
                    .chain(&params.args)
                    .map(|p| p.parameter.name.as_str())
                    .collect::<Vec<_>>();
                let fresh = !self.order.params.contains_key(def.name.as_str());
                self.order
                    .params
                    .insert(def.name.as_str(), (simple && fresh).then_some(names));
                let all = params.iter().map(|p| p.name().as_str()).collect();
                self.taken.push((def.name.as_str(), all));
                self.defs.push(def.name.as_str());
                walk_stmt(self, stmt);
                self.defs.pop();
            }
            Stmt::ClassDef(_) => {
                self.classes += 1;
                walk_stmt(self, stmt);
                self.classes -= 1;
            }
            Stmt::Assign(assign) => {
                // A name that is only ever given a dictionary goes through
                // its keys, which are no sets.
                let table = matches!(&*assign.value, Expr::Dict(_) | Expr::DictComp(_))
                    || matches!(&*assign.value, Expr::Call(call) if matches!(&*call.func,
                        Expr::Name(name) if matches!(name.id.as_str(), "dict" | "defaultdict")));
                for target in &assign.targets {
                    if let Expr::Name(name) = target {
                        *self.order.tables.entry(name.id.as_str()).or_insert(true) &= table;
                        if view(&assign.value) {
                            self.order.views.push(name.id.as_str());
                            self.joins = true;
                        }
                    }
                }
                walk_stmt(self, stmt);
            }
            Stmt::AugAssign(assign) => {
                self.joins |= set_operator(assign.op) && assign.op != Operator::Sub;
                walk_stmt(self, stmt);
            }
            _ => walk_stmt(self, stmt),
        }
    }

    fn visit_expr(&mut self, expr: &'a Expr) {
        self.sets |= set_name(expr) || expr.is_set_expr() || expr.is_set_comp_expr();
        self.views |= view(expr);
        match expr {
            Expr::BinOp(op) => {
                self.joins |= set_operator(op.op)
                    && (op.op != Operator::Sub || view(&op.left) || view(&op.right));
            }
            Expr::Name(name) => {
                self.rebound |= name.ctx != ExprContext::Load && RELIED.contains(&name.id.as_str());
                if name.ctx == ExprContext::Load {
                    *self.passed.entry(name.id.as_str()).or_default() += 1;
                }
            }
            Expr::Call(call) => {
                if let Expr::Name(name) = &*call.func {
                    *self.passed.entry(name.id.as_str()).or_default() -= 1;
                }
            }
            Expr::Lambda(lambda) => {
                if let Some(params) = &lambda.parameters {
                    let all = params.iter().map(|p| p.name().as_str()).collect();
                    self.taken.push(("", all));
                }
            }
            // The name of an attribute rebinds nothing.
            Expr::Attribute(attr) => return self.visit_expr(&attr.value),
            _ => (),
        }
        walk_expr(self, expr);
    }

    fn visit_identifier(&mut self, id: &'a Identifier) {
        // Function names, parameters and import aliases. An attribute or a
        // keyword of the same spelling is refused too, which is harmless.
        self.rebound |= RELIED.contains(&id.as_str()) && id.as_str() != "defaultdict";
    }
}

/// The variables a value may be, be part of or be taken from: a name, an
/// item or a copy of it, a list of such, or the result of a call on it.
fn reached<'a>(expr: &'a Expr, names: &mut Vec<&'a str>) {
    match expr {
        Expr::Name(name) => names.push(name.id.as_str()),
        Expr::Subscript(item) => reached(&item.value, names),
        Expr::Starred(star) => reached(&star.value, names),
        Expr::Named(named) => reached(&named.value, names),
        Expr::BoolOp(op) => op.values.iter().for_each(|v| reached(v, names)),
        Expr::If(choice) => {
            reached(&choice.body, names);
            reached(&choice.orelse, names);
        }
        Expr::BinOp(op) if matches!(op.op, Operator::Add | Operator::BitOr | Operator::Mult) => {
            reached(&op.left, names);
            reached(&op.right, names);
        }
        Expr::List(list) => list.elts.iter().for_each(|e| reached(e, names)),
        Expr::Tuple(tuple) => tuple.elts.iter().for_each(|e| reached(e, names)),
        Expr::Dict(dict) => dict.items.iter().for_each(|i| reached(&i.value, names)),
        Expr::ListComp(comp) => {
            reached(&comp.elt, names);
            comp.generators.iter().for_each(|g| reached(&g.iter, names));
        }
        Expr::Generator(comp) => {
            reached(&comp.elt, names);
            comp.generators.iter().for_each(|g| reached(&g.iter, names));
        }
        Expr::DictComp(comp) => {
            reached(&comp.value, names);
            comp.generators.iter().for_each(|g| reached(&g.iter, names));
        }
        Expr::Call(call) => {
            // Calls that only measure their argument return nothing of it.
            let measures = matches!(&*call.func, Expr::Name(name)
                if matches!(name.id.as_str(), "len" | "sum" | "any" | "all" | "bool" | "int" | "str"
                    | "float" | "abs" | "round" | "range" | "isinstance" | "ord" | "chr" | "repr"));
            if measures {
                return;
            }
            // A function stands for whatever it returns.
            if let Expr::Name(name) = &*call.func {
                names.push(name.id.as_str());
            }
            if let Expr::Attribute(attr) = &*call.func {
                let measures = matches!(
                    attr.attr.as_str(),
                    "count" | "index" | "join" | "keys" | "startswith" | "endswith" | "find"
                );
                if measures {
                    return;
                }
                reached(&attr.value, names);
                // The key of a lookup is not part of what comes back.
                if matches!(attr.attr.as_str(), "get" | "pop" | "setdefault") {
                    call.arguments
                        .args
                        .iter()
                        .skip(1)
                        .for_each(|a| reached(a, names));
                    return;
                }
            }
            call.arguments.args.iter().for_each(|a| reached(a, names));
            call.arguments
                .keywords
                .iter()
                .for_each(|k| reached(&k.value, names));
        }
        _ => (),
    }
}

/// The names an assignment or loop target binds.
fn bound<'a>(target: &'a Expr, names: &mut Vec<&'a str>) {
    match target {
        Expr::Name(name) => names.push(name.id.as_str()),
        Expr::Tuple(tuple) => tuple.elts.iter().for_each(|e| bound(e, names)),
        Expr::List(list) => list.elts.iter().for_each(|e| bound(e, names)),
        Expr::Starred(star) => bound(&star.value, names),
        _ => (),
    }
}

/// Follow sets from where they are made to the names that receive them.
struct Flow<'o, 'a> {
    order: &'o mut Order<'a>,
    defs: Vec<&'a str>,
}

impl<'a> Flow<'_, 'a> {
    fn all(&mut self, target: &'a Expr, kind: Kind) {
        match target {
            Expr::Name(name) => self.order.raise(name.id.as_str(), kind),
            Expr::Tuple(tuple) => tuple.elts.iter().for_each(|e| self.all(e, kind)),
            Expr::List(list) => list.elts.iter().for_each(|e| self.all(e, kind)),
            Expr::Starred(star) => self.all(&star.value, kind),
            _ => (),
        }
    }

    /// The container a set is stored into.
    fn store(&mut self, target: &'a Expr) {
        if let Some(name) = base(target) {
            // The caller's container cannot be found from here.
            if self.order.loose.contains(&name) {
                self.order.flag();
            }
            let table = self.order.tables.get(name) == Some(&true);
            self.order.raise(name, if table { Map } else { Bag });
        }
    }

    fn bind(&mut self, target: &'a Expr, value: &'a Expr) {
        let kind = self.order.kind(value);
        match (target, value) {
            (Expr::Tuple(names), Expr::Tuple(values))
                if names.elts.len() == values.elts.len()
                    && !names
                        .elts
                        .iter()
                        .chain(&values.elts)
                        .any(Expr::is_starred_expr) =>
            {
                for (name, value) in names.elts.iter().zip(&values.elts) {
                    self.bind(name, value);
                }
            }
            (Expr::Name(name), _) => self.order.raise(name.id.as_str(), kind),
            (Expr::Tuple(_) | Expr::List(_), _) if kind != Plain => self.all(target, Set),
            (Expr::Subscript(_), _) if kind != Plain => self.store(target),
            _ => (),
        }
        self.reach(target, value);
    }

    /// Record that the names in `target` may reach what `value` holds.
    fn reach(&mut self, target: &'a Expr, value: &'a Expr) {
        let mut sources = Vec::new();
        reached(value, &mut sources);
        let mut names = Vec::new();
        let item = target.is_subscript_expr();
        match target {
            Expr::Subscript(_) => names.extend(base(target)),
            _ => bound(target, &mut names),
        }
        for name in names {
            for source in &sources {
                self.order.link(name, source, item);
            }
        }
    }

    /// The names a loop gives to the items of `iter`.
    fn each(&mut self, target: &'a Expr, iter: &'a Expr) {
        self.reach(target, iter);
        if self.order.kind(iter) != Bag {
            return;
        }
        match target {
            // The keys of a dictionary are plain, unless some dictionary
            // of the program is indexed by sets.
            Expr::Tuple(pair) if pair.elts.len() == 2 && self.order.plain_first(iter) => {
                self.all(&pair.elts[1], Set);
            }
            _ => self.all(target, Set),
        }
    }

    /// Parameters of a function handed over to be called with the items.
    fn callback(&mut self, function: &'a Expr) {
        match function {
            Expr::Lambda(lambda) => {
                if let Some(params) = &lambda.parameters {
                    for param in params.iter_non_variadic_params() {
                        self.order.raise(param.parameter.name.as_str(), Set);
                    }
                }
            }
            Expr::Name(name) => {
                let known = self.order.params.get(name.id.as_str()).cloned().flatten();
                for param in known.unwrap_or_default() {
                    self.order.raise(param, Set);
                }
            }
            _ => (),
        }
    }
}

impl<'a> SourceOrderVisitor<'a> for Flow<'_, 'a> {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::FunctionDef(def) => {
                for param in def.parameters.iter_non_variadic_params() {
                    if let Some(default) = &param.default {
                        let kind = self.order.kind(default);
                        self.order.raise(param.parameter.name.as_str(), kind);
                    }
                }
                self.defs.push(def.name.as_str());
                walk_stmt(self, stmt);
                self.defs.pop();
                return;
            }
            Stmt::Return(ret) => {
                if let (Some(value), Some(def)) = (&ret.value, self.defs.last().copied()) {
                    // What the caller gets may be something the function holds.
                    let mut sources = Vec::new();
                    reached(value, &mut sources);
                    for source in sources {
                        self.order.link(def, source, false);
                    }
                    let kind = self.order.kind(value);
                    let known = self.order.returns.entry(def).or_insert(Plain);
                    if kind > *known {
                        *known = kind;
                        self.order.changed = true;
                    }
                }
            }
            Stmt::Assign(assign) => {
                for target in &assign.targets {
                    self.bind(target, &assign.value);
                }
            }
            Stmt::AnnAssign(assign) => {
                if let Some(value) = &assign.value {
                    self.bind(&assign.target, value);
                }
            }
            Stmt::AugAssign(assign) => {
                self.bind(&assign.target, &assign.value);
                // A view combined in place becomes a set.
                if let Expr::Name(name) = &*assign.target {
                    // Adding in place changes the caller's list too.
                    if self.order.loose.contains(&name.id.as_str())
                        && self.order.kind(&assign.value) != Plain
                    {
                        self.order.flag();
                    }
                    if set_operator(assign.op)
                        && (self.order.view(&assign.target) || self.order.view(&assign.value))
                    {
                        self.order.raise(name.id.as_str(), Set);
                    }
                }
            }
            Stmt::For(each) => self.each(&each.target, &each.iter),
            _ => (),
        }
        walk_stmt(self, stmt);
    }

    fn visit_expr(&mut self, expr: &'a Expr) {
        match expr {
            Expr::Named(named) => self.bind(&named.target, &named.value),
            Expr::Yield(_) | Expr::YieldFrom(_) => {
                let value = match expr {
                    Expr::Yield(item) => item.value.as_deref(),
                    Expr::YieldFrom(item) => Some(&*item.value),
                    _ => None,
                };
                if let (Some(def), Some(value)) = (self.defs.last().copied(), value) {
                    let mut sources = Vec::new();
                    reached(value, &mut sources);
                    for source in sources {
                        self.order.link(def, source, false);
                    }
                }
            }
            Expr::Subscript(item) => {
                if let Expr::Name(name) = &*item.value {
                    let id = name.id.as_str();
                    if self.order.kind(&item.slice) != Plain {
                        self.order.key(id);
                    }
                }
            }
            Expr::Call(call) => {
                let args = &call.arguments.args;
                let keywords = &call.arguments.keywords;
                let mut items = args.iter().any(|a| self.order.kind(a) == Bag);
                match &*call.func {
                    Expr::Name(name) => {
                        let known = self.order.params.get(name.id.as_str()).cloned().flatten();
                        if let Some(params) = known {
                            for (param, arg) in params.iter().zip(args.iter()) {
                                let kind = self.order.kind(arg);
                                self.order.raise(param, kind);
                                let mut sources = Vec::new();
                                reached(arg, &mut sources);
                                for source in sources {
                                    self.order.link(param, source, false);
                                }
                            }
                            for keyword in keywords {
                                if let Some(param) = &keyword.arg {
                                    let kind = self.order.kind(&keyword.value);
                                    self.order.raise(param.as_str(), kind);
                                    let mut sources = Vec::new();
                                    reached(&keyword.value, &mut sources);
                                    for source in sources {
                                        self.order.link(param.as_str(), source, false);
                                    }
                                }
                            }
                        }
                    }
                    Expr::Attribute(attr) => {
                        let method = attr.attr.as_str();
                        let receiver = self.order.kind(&attr.value);
                        items |= receiver == Bag;
                        let held = args.iter().fold(Plain, |a, e| {
                            let b = self.order.kind(e);
                            if b > a {
                                b
                            } else {
                                a
                            }
                        });
                        // A set handed to `get`, `pop` or `setdefault` of a
                        // dictionary in a variable is a key, not a value.
                        let probe = matches!(method, "get" | "pop" | "setdefault")
                            && attr.value.is_name_expr();
                        let held = if probe {
                            if let (Some(key), Expr::Name(name)) = (args.first(), &*attr.value) {
                                let id = name.id.as_str();
                                if self.order.kind(key) != Plain {
                                    self.order.key(id);
                                }
                            }
                            args.iter().skip(1).fold(Plain, |a, e| {
                                let b = self.order.kind(e);
                                if b > a {
                                    b
                                } else {
                                    a
                                }
                            })
                        } else {
                            held
                        };
                        let stores = receiver != Set
                            && (HOLD.contains(&method) && held != Plain
                                || matches!(method, "extend" | "update") && held >= Map);
                        if stores {
                            self.store(&attr.value);
                            // Pairs merged in may bring set keys.
                            let keys = method == "update"
                                && !args.iter().all(|a| self.order.plain_keys(a));
                            if let Some(name) = base(&attr.value).filter(|_| keys) {
                                self.order.key(name);
                            }
                        }
                        // What is put into a container is reached through it.
                        let puts = HOLD.contains(&method) || matches!(method, "extend" | "update");
                        if let Some(name) = base(&attr.value).filter(|_| puts && receiver != Set) {
                            let mut sources = Vec::new();
                            let skip = usize::from(probe);
                            for arg in args.iter().skip(skip) {
                                reached(arg, &mut sources);
                            }
                            for source in sources {
                                self.order.link(name, source, true);
                            }
                        }
                    }
                    _ => (),
                }
                if items {
                    for arg in args.iter().chain(keywords.iter().map(|k| &k.value)) {
                        self.callback(arg);
                    }
                }
            }
            _ => (),
        }
        walk_expr(self, expr);
    }

    fn visit_comprehension(&mut self, comprehension: &'a Comprehension) {
        self.each(&comprehension.target, &comprehension.iter);
        walk_comprehension(self, comprehension);
    }
}

#[cfg(test)]
mod tests {
    use super::super::evaluate;

    fn exact(body: &str) -> Option<String> {
        evaluate(body, 4)
    }

    #[test]
    fn sets_are_used_without_showing_their_order() {
        for (body, expected) in [
            (
                "a = {i * i for i in range(1, 30)}\nb = set(range(0, 400, 3))\nboth = sorted(a & b)\nonly = a - b\nprint(len(a | b), both[2], max(only), sum(only) % 97, 9 in a, a <= b)",
                "157 81 841 73 True False",
            ),
            (
                "seen = set()\nout = []\nfor w in 'to be or not to be'.split():\n    if w not in seen:\n        seen.add(w)\n        out.append(w)\nprint(out, len(seen))",
                "['to', 'be', 'or', 'not'] 4",
            ),
            (
                "from collections import defaultdict\nlinks = defaultdict(set)\nfor a, b in [(1, 2), (2, 3), (1, 3), (4, 1)]:\n    links[a].add(b)\n    links[b].add(a)\nprint(sorted(links), max(links, key=lambda n: (len(links[n]), n)), [len(links[n]) for n in sorted(links)], sorted(links[1] & links[2]))",
                "[1, 2, 3, 4] 1 [3, 2, 2, 1] [3]",
            ),
            (
                "def reach(start, edges, seen=None):\n    seen = seen or set()\n    seen.add(start)\n    for a, b in edges:\n        if a == start and b not in seen:\n            reach(b, edges, seen)\n    return seen\nprint(sorted(reach(1, [(1, 2), (2, 5), (3, 4)])), len(reach(3, [(3, 4)])))",
                "[1, 2, 5] 2",
            ),
            (
                "words = ['apple', 'pear', 'plum']\nletters = [set(w) for w in words]\ncommon = set.intersection(*letters)\nprint(sorted(common), sum(len(s) for s in letters), [len(s - common) for s in letters])",
                "['p'] 12 [3, 3, 3]",
            ),
            (
                "def f(dict):\n    list = [k for k in dict.keys() if k % 2 == 0]\n    return sorted(list), dict.items() is None\nprint(f({4: 'a', 7: 'b', 2: 'c'}))",
                "([2, 4], False)",
            ),
            (
                "groups = {}\nfor n in range(12):\n    groups.setdefault(n % 3, set()).add(n * n % 10)\nfor key, members in sorted(groups.items()):\n    print(key, len(members), sorted(members))",
                "0 4 [0, 1, 6, 9]\n1 4 [0, 1, 6, 9]\n2 3 [1, 4, 5]",
            ),
        ] {
            assert_eq!(exact(body).as_deref(), Some(expected), "{body}");
        }
    }

    #[test]
    fn sets_as_dictionary_keys_stay_hidden() {
        for (body, expected) in [
            (
                "from collections import defaultdict\nline = 'on no noon one eon neon none nee net ten tent teen tenet tee nun no ten'\nclans = defaultdict(list)\nfor w in line.split():\n    clans[frozenset(w)].append(w)\ntable = {max(v): len(v) + 10 * len(k) for k, v in clans.items() if len(v) >= 3}\nprint(table)",
                "{'on': 24, 'one': 34, 'tent': 36}",
            ),
            (
                "from collections import defaultdict\ngroups = defaultdict(list)\nfor w in 'tea eat ate tan nat bat tab'.split():\n    groups[frozenset(w)].append(w)\nprint(sorted(len(v) for v in groups.values()), [max(v) for k, v in groups.items() if len(k) == 3][:2], len(groups))",
                "[2, 2, 3] ['tea', 'tan'] 3",
            ),
            (
                "seen = {}\nfor word in ['ab', 'ba', 'abc', 'cab', 'b']:\n    key = frozenset(word)\n    seen[key] = seen.get(key, 0) + 1\nprint(sorted(seen.values()), seen[frozenset('ba')], frozenset('x') in seen)",
                "[1, 2, 2] 2 False",
            ),
            (
                "memo = {}\ndef best(left):\n    key = frozenset(left)\n    if key in memo:\n        return memo[key]\n    if not left:\n        return 0\n    memo[key] = max(v + best([w for w in left if abs(w - v) > 2]) for v in left)\n    return memo[key]\nprint(best([1, 3, 4, 8, 9, 12]), len(memo))",
                "26 15",
            ),
        ] {
            assert_eq!(exact(body).as_deref(), Some(expected), "{body}");
        }
        for body in [
            "d = {}\nd[frozenset([30, 10, 20])] = 1\nfor k in d:\n    print(sorted(k), list(k))",
            "d = {}\nd[frozenset([30, 10, 20])] = 1\nprint(d)",
            "d = {}\nd[frozenset([30, 10, 20])] = 1\nfor k, v in d.items():\n    print(k)",
            "def show(m):\n    for k, v in m.items():\n        print(k)\nd = {}\nd[frozenset([30, 10, 20])] = 1\nshow(d)",
            "d = {}\nd[frozenset([30, 10, 20])] = 1\nks = list(d)\nprint(ks[0])",
            "d = {}\nd[frozenset([30, 10, 20])] = 1\nprint(next(iter(d)))",
            "d = {}\nd[frozenset([30, 10, 20])] = 1\nk = max(d, key=len)\nprint(k)",
            "d = {}\nd[frozenset([30, 10, 20])] = 1\ne = {**d}\nfor k in e:\n    print(k)",
            "d = {}\nd[frozenset([30, 10, 20])] = 1\ne = dict(d)\nfor k in e:\n    print(tuple(k))",
            "e = {}\nd = e\nd[frozenset([30, 10, 20])] = 1\nfor k in e:\n    print(list(k))",
            "d = {}\nd.setdefault(frozenset([30, 10, 20]), []).append(1)\nprint(list(d.keys())[0])",
        ] {
            assert_eq!(exact(body), None, "{body}");
        }
    }

    #[test]
    fn a_set_stored_under_another_name_is_followed() {
        for body in [
            "e = []\nd = e\nd.append({30, 10, 20})\nprint(e[0])",
            "e = []\nd = e\nd.append({30, 10, 20})\nprint(e)",
            "e = {}\nd = e\nd['k'] = {30, 10, 20}\nprint(list(e['k']))",
            "def put(box):\n    box.append({30, 10, 20})\ne = []\nput(e)\nprint(e[0])",
            "grid = [[], []]\nfor row in grid:\n    row.append({30, 10, 20})\nprint(grid[0][0])",
            "row = []\ngrid = [row]\nrow.append({30, 10, 20})\nprint(grid[0][0])",
            "a = {'x': []}\nb = a['x']\nb.append({30, 10, 20})\nprint(a)",
            "def pick(m):\n    return m[0]\ngrid = [[]]\nx = pick(grid)\nx.append({30, 10, 20})\nprint(grid)",
        ] {
            assert_eq!(exact(body), None, "{body}");
        }
        // Names that only share plain data are not held back.
        assert_eq!(
            exact("from collections import defaultdict\nlinks = defaultdict(set)\nfor a, b in [(1, 2), (2, 3), (1, 3), (4, 1)]:\n    links[a].add(b)\n    links[b].add(a)\norder = sorted(links, key=lambda n: (-len(links[n]), n))\nn = len(links)\nprint(order, n, [len(links[k]) for k in order])").as_deref(),
            Some("[1, 2, 3, 4] 4 [3, 2, 2, 1]")
        );
    }

    #[test]
    fn a_use_that_could_show_set_order_is_refused() {
        for body in [
            "print({3, 1, 2})",
            "s = {10, 5, 100}\nprint(list(s))",
            "s = set([4, 9, 1])\nfor x in s:\n    print(x)",
            "s = {4, 9, 1}\nprint([x * 2 for x in s])",
            "s = {4, 9, 1}\nprint(s.pop())",
            "s = {4, 9, 1}\nprint(next(iter(s)))",
            "s = {4, 9, 1}\na, b, c = s\nprint(a)",
            "s = {4, 9, 1}\nprint(*s)",
            "s = {4, 9, 1}\nprint(', '.join(str(x) for x in s))",
            "s = {4, 9, 1}\nprint(f'{s}')",
            "s = {'bb', 'a', 'cc'}\nprint(sorted(s, key=len))",
            "s = {'bb', 'a', 'cc'}\nprint(max(s, key=len))",
            "s = {4, 9, 1}\nprint({x: x * x for x in s})",
            "s = {4, 9, 1}\nt = s\nprint(tuple(t))",
            "def make():\n    return {4, 9, 1}\nprint(list(make()))",
            "def show(items):\n    return [i for i in items]\nprint(show({4, 9, 1}))",
            "d = {'a': {4, 9, 1}}\nprint(d)",
            "d = {'a': {4, 9, 1}}\nfor x in d['a']:\n    print(x)",
            "from collections import defaultdict\nd = defaultdict(set)\nd[1].add(5)\nd[1].add(2)\nprint(list(d[1]))",
            "rows = [{4, 9}, {1}]\nprint([list(r) for r in rows])",
            "rows = [{4, 9}, {1}]\nprint(sorted(rows, key=lambda r: list(r)[0]))",
            "a = {1: 2, 3: 4}\nb = {3: 0, 5: 1}\nprint(list(a.keys() & b.keys()))",
            "s = {4, 9, 1}\nout = []\nout.extend(s)\nprint(out)",
            "s = frozenset([4, 9, 1])\nprint(list(map(str, s)))",
            "class Bag:\n    def __init__(self):\n        self.items = {4, 9, 1}\nprint(list(Bag().items))",
            "make = set\nprint(list(make([4, 9, 1])))",
            "def set(x):\n    return x\nprint(set([3, 1]))",
            "s = {4, 9, 1}\nprint([*s])",
            "s = {4, 9, 1}\nprint(dict.fromkeys(s))",
            "s = {4, 9, 1}\ns",
            // Work done once for each item happens in the order of the set.
            "s = {4, 9, 1}\nout = []\nprint(any(out.append(x) for x in s), out)",
            "s = {4, 9, 1}\ndef note(x):\n    print(x)\n    return x\nprint(sum(note(x) for x in s))",
            // A sum of floats depends on the order of its terms.
            "s = {0.1, 0.2, 0.3, 1e16}\nprint(sum(s))",
            "s = {1, 2, 3}\nprint(sum(x / 7 for x in s))",
            "f = lambda: {4, 9, 1}\nprint(list(f()))",
            "a = {'x': 1, 'y': 2, 'z': 3}\nka = a.keys()\nprint(list(ka & {'z': 0, 'x': 0}.keys()))",
            "a = {'x': 1, 'y': 2, 'z': 3}\nka = a.keys()\nka &= {'z': 0, 'x': 0}.keys()\nprint(list(ka))",
        ] {
            assert_eq!(exact(body), None, "{body}");
        }
        // An explicit command is refused as well.
        assert_eq!(evaluate("print({3, 1, 2})", 0), None);
    }

    #[test]
    fn a_special_method_looked_up_by_name_is_refused() {
        assert!(exact("print(hasattr((1,), '__len__'))").is_none());
        assert!(exact("print(getattr(3, \"__add__\", None) is None)").is_none());
        assert!(exact("print(hasattr([1], '__iter__'), hasattr('a', 'upper'))").is_some());
    }

    #[test]
    fn handlers_accept_what_the_program_raised() {
        for (body, expected) in [
            (
                "def check(n):\n    if n < 0:\n        raise ValueError(f'negative: {n}')\n    return n\nlog = []\nfor v in (3, -2):\n    try:\n        log.append(check(v))\n    except ValueError as err:\n        log.append(str(err))\n    finally:\n        log.append('done')\nprint(log)",
                Some("[3, 'done', 'negative: -2', 'done']"),
            ),
            (
                "d = {'a': 1}\ntotal = 0\nfor k in 'abc':\n    try:\n        total += d[k]\n    except KeyError:\n        total += 10\ntry:\n    total //= 0\nexcept ZeroDivisionError:\n    total = -total\nprint(total)",
                Some("-21"),
            ),
            (
                "def parse(s):\n    try:\n        return int(s)\n    except ValueError: return None\nprint([parse(x) for x in ['4', 'x', '-7']])",
                Some("[4, None, -7]"),
            ),
            (
                "it = iter([1, 2])\nout = []\nwhile True:\n    try:\n        out.append(next(it))\n    except StopIteration:\n        break\ntry:\n    raise KeyError\nexcept (KeyError, IndexError) as e:\n    out.append(type(e).__name__)\nprint(out)",
                Some("[1, 2, 'KeyError']"),
            ),
            // A message the interpreter wrote.
            ("try:\n    int('x')\nexcept ValueError as e:\n    print(e)", None),
            ("try:\n    assert 1 == 2, 'no'\nexcept AssertionError as e:\n    print(e)", None),
            ("try:\n    [].pop()\nexcept Exception as e:\n    print(type(e).__name__)", None),
            // A missing feature must not look like a caught error.
            ("try:\n    from functools import cmp_to_key\n    print('ok')\nexcept Exception:\n    print('no')", None),
            ("try:\n    print(len(5))\nexcept TypeError:\n    print('no')", None),
            ("try:\n    print(None.x)\nexcept:\n    print('no')", None),
            // A context manager that swallows errors hides them the same way.
            (
                "class Quiet:\n    def __enter__(self):\n        return self\n    def __exit__(self, *args):\n        return True\nwith Quiet():\n    print(len(5))\nprint('after')",
                None,
            ),
            (
                "class Timer:\n    def __enter__(self):\n        print('in')\n        return self\n    def __exit__(self, kind, value, trace):\n        print('out')\n        return False\nwith Timer():\n    print('work')",
                Some("in\nwork\nout"),
            ),
        ] {
            assert_eq!(exact(body).as_deref(), expected, "{body}");
        }
    }
}
