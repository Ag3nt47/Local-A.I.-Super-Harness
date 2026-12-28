//! Guest only. The host writes source to a fixed buffer and reads a short
//! result back from it. No WASI implementation, filesystem or callbacks.
use monty::MontyRun;
use monty_types::{CompileOptions, PrintWriter, ResourceTracker};
use std::cell::RefCell;

mod compat;

thread_local! {
    static BUFFER: RefCell<[u8; 4352]> = const { RefCell::new([0; 4352]) };
}

#[no_mangle]
pub extern "C" fn buffer() -> *mut u8 {
    BUFFER.with(|buf| buf.borrow_mut().as_mut_ptr())
}

fn evaluate(code: &str, mode: u32) -> Option<String> {
    let mut printed = String::new();
    let mut runner = MontyRun::new(
        compat::lower(code)?,
        "trace.py",
        vec![],
        CompileOptions::default(),
    )
    .ok()?;
    let result = runner
        .run(
            vec![],
            ResourceTracker::default(),
            PrintWriter::CollectString(&mut printed, Some(1024)),
        )
        .ok()?;
    if mode == 0 {
        printed.strip_suffix('\n').map(str::to_owned)
    } else if mode == 1 && result.type_name() == "str" {
        Some(result.as_ref().as_str()?.to_owned())
    } else {
        match result.type_name() {
            "int" | "float" | "bool" | "list" | "tuple" | "dict" | "str" | "NoneType" => {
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
