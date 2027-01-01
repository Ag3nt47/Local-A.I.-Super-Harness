//! Guest only. The host writes source to a fixed buffer and reads a short
//! result back from it. No WASI implementation, filesystem or callbacks.
use monty::MontyRun;
use monty_types::{CompileOptions, PrintWriter, ResourceTracker};
use std::cell::RefCell;

mod alike;
mod compat;
mod guard;
mod shims;
mod strict;

thread_local! {
    static BUFFER: RefCell<[u8; 4352]> = const { RefCell::new([0; 4352]) };
}

#[no_mangle]
pub extern "C" fn buffer() -> *mut u8 {
    BUFFER.with(|buf| buf.borrow_mut().as_mut_ptr())
}

fn evaluate(code: &str, mode: u32) -> Option<String> {
    // The third bit asks for the checks of an answer that must be exact.
    // With the fourth the host says itself that the output may differ from
    // Python's, so two checks that would refuse such a program are left out.
    let (exact, told, mode) = (mode & 4 != 0, mode & 8 != 0, mode & 3);
    let written = code;
    let worded = shims::messages(code.to_owned());
    let code = worded.as_str();
    let checked;
    let code = if exact {
        checked = strict::apply(code)?;
        checked.as_str()
    } else {
        // The order in which a set is shown or gone through is never Python's.
        if !told && strict::shows_order(code)? {
            return None;
        }
        code
    };
    let mut printed = String::new();
    let runner = MontyRun::new(
        alike::apply(
            shims::apply(shims::wraps(compat::lower(&guard::prepare(code)?)?)),
            written,
            exact || told,
        )?,
        "trace.py",
        vec![],
        CompileOptions::default(),
    )
    .ok()?;
    // Only accept a completed execution. In particular, never resolve an
    // unknown name or an external/OS request. A missing operation cannot
    // become a catchable Python exception and yield a spurious result.
    let result = runner
        .start(
            vec![],
            ResourceTracker::default(),
            PrintWriter::CollectString(&mut printed, Some(1024)),
        )
        .ok()?
        .into_complete()?;
    // A container that holds itself is written one level deeper than by CPython.
    let nested = |text: &str| {
        ["[...]", "{...}", "(...)"]
            .iter()
            .any(|own| text.contains(own))
    };
    if alike::shows_class(&printed, code)
        || mode != 0 && alike::shows_class(&result.py_repr(), code)
    {
        return None;
    }
    if exact && (nested(&printed) || mode != 0 && nested(&result.py_repr())) {
        return None;
    }
    if mode == 0 {
        // Without a closing line break the output is complete all the same.
        let text = printed.strip_suffix('\n').unwrap_or(&printed);
        (!printed.is_empty()).then(|| text.to_owned())
    } else if mode == 1 && result.type_name() == "str" {
        Some(result.as_ref().as_str()?.to_owned())
    } else {
        match result.type_name() {
            "int" | "float" | "bool" | "list" | "tuple" | "dict" | "str" | "bytes" | "NoneType" => {
                Some(result.py_repr())
            }
            _ => None,
        }
    }
}

#[no_mangle]
pub extern "C" fn solve(len: usize, mode: u32) -> usize {
    BUFFER.with(|b| {
        let mut data = b.borrow_mut();
        let Some(answer) = data
            .get(..len)
            .and_then(|v| std::str::from_utf8(v).ok())
            .and_then(|s| evaluate(s, mode))
        else {
            return 0;
        };
        if answer.len() > 1024 {
            return 0;
        }
        data[..answer.len()].copy_from_slice(answer.as_bytes());
        answer.len()
    })
}
