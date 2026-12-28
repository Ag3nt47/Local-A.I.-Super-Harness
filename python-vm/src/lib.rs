//! Guest only. The host writes source to a fixed buffer and reads a short
//! result back from it. No WASI implementation, filesystem or callbacks.
use monty::MontyRun;
use monty_types::{CompileOptions, PrintWriter, ResourceTracker};
use std::cell::RefCell;

mod compat;
mod guard;

thread_local! {
    static BUFFER: RefCell<[u8; 4352]> = const { RefCell::new([0; 4352]) };
}

#[no_mangle]
pub extern "C" fn buffer() -> *mut u8 {
    BUFFER.with(|buf| buf.borrow_mut().as_mut_ptr())
}

fn evaluate(code: &str, mode: u32) -> Option<String> {
    let mut printed = String::new();
    let runner = MontyRun::new(
        compat::lower(&guard::prepare(code)?)?,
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
    if mode == 0 {
        printed.strip_suffix('\n').map(str::to_owned)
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
