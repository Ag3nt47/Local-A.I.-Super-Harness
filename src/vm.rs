//! Isolated WebAssembly guests. Only translated module code is shared. No
//! WASI implementation is linked. A single permit bounds the aggregate
//! memory of concurrent questions without queuing model requests.
//!
//! Every question meets the same guest state, and nothing a question wrote
//! is visible to the next. The Python guest evaluates one constant program
//! after instantiation. The memory at that point is its starting image. An
//! instance that returned normally and kept its size gets the whole image
//! copied back before another question may use it. Any other instance is
//! dropped. The JavaScript and SQLite guests take a new instance each time.
//!
//! A long-lived host can call [`warm`]. A helper thread then prepares the
//! guests between questions, so a question only pays for its own evaluation.
use super::pace;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{mpsc, Condvar, LazyLock, Mutex, OnceLock};
use std::time::{Duration, Instant};
use wasmi::{
    CompilationMode, Config, Engine, Linker, Memory, Module, Store, StoreLimits,
    StoreLimitsBuilder, TypedFunc, TypedResumableCall,
};

const QUANTUM: u64 = 25_000_000;
/// The most slices of [`QUANTUM`] one program may receive. Elapsed time ends
/// most long programs first. Wasmi meters a loop by the size of its body, so
/// each step of the Python interpreter's dispatch loop is charged for every
/// handler in it, tens of thousands of units for well under a microsecond of
/// work. Fuel alone would therefore stop a loop of a few hundred steps.
const SLICES: u32 = 4096;
/// No new slice starts once a program has run this long. Debug builds
/// interpret every operation without compiler optimizations, and their
/// tests share a slow machine with each other, so they get far longer.
const ALLOWANCE: Duration = if cfg!(debug_assertions) {
    Duration::from_secs(10)
} else {
    pace::BASE
};
/// The allowance in use, in microseconds. [`warm`] replaces the default with
/// one fitted to this machine.
static FITTED: AtomicU64 = AtomicU64::new(ALLOWANCE.as_micros() as u64);

fn allowance() -> Duration {
    Duration::from_micros(FITTED.load(Ordering::Relaxed))
}

fn compile(bytes: &[u8], small: bool) -> Option<Module> {
    let mut config = Config::default();
    config.consume_fuel(true);
    // The modules are fixed at build time. Checking and translating each
    // function at its first call keeps a one-shot command from paying for
    // code it never reaches. Every function is still validated before it
    // runs. A warmed host has the time to translate a small module whole,
    // which spares its first questions the remaining pauses.
    config.compilation_mode(if small && POOLED.load(Ordering::Relaxed) {
        CompilationMode::Eager
    } else {
        CompilationMode::Lazy
    });
    let engine = Engine::new(&config);
    Module::new(&engine, bytes).ok()
}

struct Guest {
    module: LazyLock<Option<Module>>,
    /// A constant program evaluated once in each new instance, with the
    /// literal it must produce. The Python guest sizes its memory and fills
    /// its tables on first use. Doing that ahead of the question gives every
    /// question the same initialized state and makes that state restorable.
    prime: Option<(&'static str, i32, &'static str)>,
    /// Constant programs for [`warm`]. They reach the common parts of the
    /// guest so that their translation is finished before a question needs
    /// them. Their output is never used.
    samples: &'static [&'static str],
    /// The most instances to keep prepared, and the most that [`together`]
    /// runs at once. Python memory is several times larger than the others.
    /// [`warm`] fits it to the machine.
    keep: AtomicUsize,
    /// Memory of the first primed instance.
    image: OnceLock<Vec<u8>>,
    shelf: Mutex<Shelf>,
    stocked: Condvar,
}

#[derive(Default)]
struct Shelf {
    idle: Vec<Ready>,
    /// Instances the helper thread is still preparing.
    coming: usize,
}

/// An instance in the state every question starts from.
struct Ready {
    store: Store<StoreLimits>,
    memory: Memory,
    solve: TypedFunc<(i32, i32), i32>,
    ptr: usize,
    /// Its primed memory matched the image byte for byte.
    restorable: bool,
}

enum Chore {
    /// Translate the common code, then stock one instance.
    Warm,
    Build,
    Restore(Box<Ready>),
}

static PYTHON: Guest = Guest::new(
    || compile(include_bytes!("python.wasm"), false),
    Some(("0", Output::Literal as i32, "0")),
    &[
        include_str!("rehearse/values.py"),
        include_str!("rehearse/library.py"),
        include_str!("rehearse/calls.py"),
    ],
    2,
);
static JS: Guest = Guest::new(
    || compile(include_bytes!("js.wasm"), true),
    None,
    &[include_str!("rehearse/arrays.js")],
    4,
);
static SQL: Guest = Guest::new(
    || compile(include_bytes!("sql.wasm"), true),
    None,
    &[include_str!("rehearse/query.sql")],
    4,
);
static ACTIVE: Mutex<()> = Mutex::new(());
static POOLED: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy)]
pub(super) enum Output {
    Printed,
    Value,
    Literal,
}

#[derive(Clone, Copy)]
pub(super) enum Language {
    Python,
    JavaScript,
    Sqlite,
}

impl Language {
    fn guest(self) -> &'static Guest {
        match self {
            Self::Python => &PYTHON,
            Self::JavaScript => &JS,
            Self::Sqlite => &SQL,
        }
    }
}

/// Added to a Python mode, this asks the guest to refuse a program whose
/// result could differ from CPython: one that could show the order of a
/// set, or that handles an error the interpreter raised by itself.
pub(super) const EXACT: i32 = 4;

pub(super) fn evaluate(code: &str, mode: Output) -> Option<String> {
    python(code, mode as i32)
}

/// Evaluate a program for an answer that must match CPython.
pub(super) fn exact(code: &str, mode: Output) -> Option<String> {
    python(code, mode as i32 | EXACT)
}

fn python(code: &str, mode: i32) -> Option<String> {
    // The printed form of some objects holds a memory address, which
    // differs between interpreters and runs. It is never an answer.
    execute(&PYTHON, code, mode).filter(|output| {
        !output.split(" at 0x").skip(1).any(|rest| {
            rest.trim_start_matches(|c: char| c.is_ascii_hexdigit())
                .starts_with('>')
        })
    })
}

pub(super) fn javascript(code: &str, mode: i32) -> Option<String> {
    execute(&JS, code, mode)
}
pub(super) fn sqlite(code: &str) -> Option<String> {
    execute(&SQL, code, 0)
}

/// Prepare the guests on a helper thread and keep them prepared from now
/// on. Intended for servers and desktop hosts. A one-shot command gains
/// nothing from it.
pub(super) fn warm() {
    if POOLED.swap(true, Ordering::Relaxed) {
        return;
    }
    if pace::enabled() {
        let fit = pace::fit(&pace::machine());
        if !fit.prepare {
            // Too little memory to hold prepared instances. Each question
            // builds and drops its own, as a one-shot command does.
            POOLED.store(false, Ordering::Relaxed);
            return;
        }
        PYTHON.keep.store(fit.heavy, Ordering::Relaxed);
        JS.keep.store(fit.light, Ordering::Relaxed);
        SQL.keep.store(fit.light, Ordering::Relaxed);
        // Measuring takes a few loops. Questions meanwhile use the default.
        if !cfg!(debug_assertions) {
            let _ = std::thread::Builder::new()
                .name("lash-pace".into())
                .spawn(|| {
                    let fitted = pace::allowance(measure());
                    FITTED.store(fitted.as_micros() as u64, Ordering::Relaxed);
                });
        }
    }
    for guest in [&PYTHON, &JS, &SQL] {
        guest.order(Chore::Warm);
        // A restorable guest keeps its full set from the start. All of them
        // then come from the helper thread, and a group of programs never
        // has to build one in the middle of a question.
        if guest.prime.is_some() {
            for _ in 1..guest.keep() {
                guest.order(Chore::Build);
            }
        }
    }
}

/// The shortest of a few runs of the calibration loop in a private Python
/// instance, or `None` when no run finished inside the default allowance.
fn measure() -> Option<Duration> {
    let mut ready = PYTHON.build(false)?;
    let (code, expected) = pace::LOOP;
    (0..5)
        .filter_map(|_| {
            let start = Instant::now();
            let (answer, _) = ready.ask_before(code, Output::Value as i32, None);
            (answer.as_deref() == Some(expected)).then(|| start.elapsed())
        })
        .min()
}

/// What [`warm`] would choose here: processors, memory in MiB, prepared
/// Python and other instances, the calibration loop in microseconds and
/// the fitted allowance in milliseconds.
pub(super) fn paced() -> String {
    let machine = pace::machine();
    let measured = measure();
    let (fit, fitted) = if pace::enabled() {
        (pace::fit(&machine), pace::allowance(measured))
    } else {
        (pace::FIXED, pace::BASE)
    };
    format!(
        "{{\"adaptive\":{},\"processors\":{},\"memory_mib\":{},\"prepare\":{},\"python_instances\":{},\"other_instances\":{},\"loop_us\":{},\"reference_us\":{},\"allowance_ms\":{}}}",
        pace::enabled(),
        machine.cores,
        machine.memory.map_or("null".into(), |m| m.to_string()),
        fit.prepare,
        fit.heavy,
        fit.light,
        measured.map_or("null".into(), |m| m.as_micros().to_string()),
        pace::REFERENCE.as_micros(),
        fitted.as_millis(),
    )
}

/// Hand work to the helper thread. Never blocks the caller.
fn helper() -> Option<&'static mpsc::Sender<(&'static Guest, Chore)>> {
    static HELPER: LazyLock<Option<mpsc::Sender<(&'static Guest, Chore)>>> = LazyLock::new(|| {
        let (requests, queue) = mpsc::channel::<(&'static Guest, Chore)>();
        std::thread::Builder::new()
            .name("lash-guest".into())
            .spawn(move || {
                for (guest, chore) in queue {
                    guest.stock(chore);
                }
            })
            .ok()
            .map(|_| requests)
    });
    HELPER.as_ref()
}

impl Guest {
    const fn new(
        module: fn() -> Option<Module>,
        prime: Option<(&'static str, i32, &'static str)>,
        samples: &'static [&'static str],
        keep: usize,
    ) -> Self {
        Self {
            module: LazyLock::new(module),
            prime,
            samples,
            keep: AtomicUsize::new(keep),
            image: OnceLock::new(),
            shelf: Mutex::new(Shelf {
                idle: Vec::new(),
                coming: 0,
            }),
            stocked: Condvar::new(),
        }
    }

    fn keep(&self) -> usize {
        self.keep.load(Ordering::Relaxed)
    }

    /// Count one more instance as coming and ask the helper for it.
    fn order(&'static self, chore: Chore) {
        let Ok(mut shelf) = self.shelf.lock() else {
            return;
        };
        if shelf.idle.len() + shelf.coming >= self.keep() {
            return;
        }
        if helper().is_some_and(|h| h.send((self, chore)).is_ok()) {
            shelf.coming += 1;
        }
    }

    /// Runs on the helper thread. Always settles the count from `order`.
    fn stock(&self, chore: Chore) {
        let ready = match chore {
            Chore::Restore(ready) => ready.restored(self).or_else(|| self.instance()),
            Chore::Build => self.instance(),
            Chore::Warm => self.samples.iter().fold(self.instance(), |ready, sample| {
                ready
                    .and_then(|mut ready| {
                        let finished = ready.ask(sample, 0).1;
                        finished.then_some(ready)
                    })
                    .and_then(|ready| ready.restored(self))
                    .or_else(|| self.instance())
            }),
        };
        if let Ok(mut shelf) = self.shelf.lock() {
            shelf.coming -= 1;
            shelf.idle.extend(ready);
        }
        self.stocked.notify_all();
    }

    /// A prepared instance if one is idle or about to be. Waiting for the
    /// helper to finish is shorter than preparing a second instance here.
    fn take(&self) -> Option<Ready> {
        let mut shelf = self.shelf.lock().ok()?;
        let patience = Instant::now() + Duration::from_millis(5);
        loop {
            if let Some(ready) = shelf.idle.pop() {
                return Some(ready);
            }
            let left = patience.checked_duration_since(Instant::now())?;
            if shelf.coming == 0 {
                return None;
            }
            shelf = self.stocked.wait_timeout(shelf, left).ok()?.0;
        }
    }

    /// Keep, replace or drop an instance after its question.
    fn give_back(&'static self, ready: Ready, finished: bool) {
        if !POOLED.load(Ordering::Relaxed) {
            return;
        }
        if finished && ready.restorable {
            self.order(Chore::Restore(Box::new(ready)));
            return;
        }
        // Free its memory first so that the replacement can take it over.
        drop(ready);
        if self
            .shelf
            .lock()
            .is_ok_and(|shelf| shelf.idle.len() + shelf.coming == 0)
        {
            self.order(Chore::Build);
        }
    }

    fn instance(&self) -> Option<Ready> {
        // Only a warmed host reuses instances, so only it pays for the image.
        self.build(POOLED.load(Ordering::Relaxed))
    }

    /// A new store, memory and instance with denied host I/O.
    fn build(&self, reusable: bool) -> Option<Ready> {
        let module = self.module.as_ref()?;
        let engine = module.engine();
        let limits = StoreLimitsBuilder::new()
            .memory_size(24 * 1024 * 1024)
            .instances(1)
            .memories(1)
            .tables(1)
            .build();
        let mut store = Store::new(engine, limits);
        store.limiter(|limits| limits);
        store.set_fuel(QUANTUM).ok()?;
        let mut linker = Linker::<StoreLimits>::new(engine);
        for import in module.imports() {
            if import.module() != "wasi_snapshot_preview1" {
                return None;
            }
            let ty = import.ty().func()?.clone();
            // Fixed guest clock and deterministic seed bytes. Rust's WASI startup
            // needs these, but neither can observe anything on the host.
            match import.name() {
                "random_get" => {
                    linker
                        .func_wrap(
                            import.module(),
                            import.name(),
                            |mut caller: wasmi::Caller<'_, StoreLimits>,
                             start: i32,
                             n: i32|
                             -> i32 {
                                let Some(mem) =
                                    caller.get_export("memory").and_then(|e| e.into_memory())
                                else {
                                    return 1;
                                };
                                if !(0..=256).contains(&n) {
                                    return 1;
                                }
                                if mem
                                    .write(&mut caller, start as usize, &[42u8; 256][..n as usize])
                                    .is_err()
                                {
                                    return 1;
                                }
                                0
                            },
                        )
                        .ok()?;
                }
                "clock_time_get" => {
                    linker
                        .func_wrap(
                            import.module(),
                            import.name(),
                            |mut caller: wasmi::Caller<'_, StoreLimits>,
                             _: i32,
                             _: i64,
                             dst: i32|
                             -> i32 {
                                let Some(mem) =
                                    caller.get_export("memory").and_then(|e| e.into_memory())
                                else {
                                    return 1;
                                };
                                i32::from(mem.write(&mut caller, dst as usize, &[0; 8]).is_err())
                            },
                        )
                        .ok()?;
                }
                _ => {
                    linker
                        .func_new(import.module(), import.name(), ty, |_, _, _| {
                            Err(wasmi::Error::new("guest I/O denied"))
                        })
                        .ok()?;
                }
            }
        }
        let guest = linker.instantiate_and_start(&mut store, module).ok()?;
        if let Some(init) = guest.get_func(&store, "_initialize") {
            init.typed::<(), ()>(&store)
                .ok()?
                .call(&mut store, ())
                .ok()?;
        }
        let memory = guest.get_memory(&store, "memory")?;
        let ptr = guest
            .get_typed_func::<(), i32>(&store, "buffer")
            .ok()?
            .call(&mut store, ())
            .ok()? as usize;
        let solve = guest
            .get_typed_func::<(i32, i32), i32>(&store, "solve")
            .ok()?;
        let mut ready = Ready {
            store,
            memory,
            solve,
            ptr,
            restorable: false,
        };
        if let Some((code, mode, expected)) = self.prime {
            // One slice is ample for a constant. Anything else means the
            // module is unusable, and no question is attempted.
            ready
                .memory
                .write(&mut ready.store, ptr, code.as_bytes())
                .ok()?;
            let n = ready
                .solve
                .call(&mut ready.store, (code.len() as i32, mode))
                .ok()? as usize;
            let mut raw = vec![0; n.min(1024)];
            ready.memory.read(&ready.store, ptr, &mut raw).ok()?;
            if raw != expected.as_bytes() {
                return None;
            }
            // The question gets the full budget.
            ready.store.set_fuel(QUANTUM).ok()?;
            // Priming is deterministic, so every instance should reach the
            // image exactly. One that does not is still valid. It is just
            // never reused.
            if reusable {
                let memory = ready.memory.data(&ready.store);
                ready.restorable = self.image.get_or_init(|| memory.to_vec()) == memory;
            }
        }
        Some(ready)
    }
}

impl Ready {
    /// Copy the whole image back. The stack pointer is the only mutable
    /// global and a normal return leaves it where it started, so memory is
    /// all the state there is. Refuses if the guest grew its memory.
    fn restored(mut self, guest: &Guest) -> Option<Self> {
        let image = guest.image.get()?;
        let memory = self.memory.data_mut(&mut self.store);
        if !self.restorable || memory.len() != image.len() {
            return None;
        }
        memory.copy_from_slice(image);
        self.store.set_fuel(QUANTUM).ok()?;
        Some(self)
    }

    /// Run one question. Also reports whether the guest returned normally,
    /// whatever it answered. A trap or an exhausted budget leaves it
    /// mid-call, and such an instance must not be used again.
    fn ask(&mut self, code: &str, mode: i32) -> (Option<String>, bool) {
        self.ask_before(code, mode, None)
    }

    /// Like [`ask`](Self::ask). The allowance starts now, so preparing the
    /// instance never counts against the program. `cap` ends it earlier for
    /// a program that shares its time with others.
    fn ask_before(
        &mut self,
        code: &str,
        mode: i32,
        cap: Option<Instant>,
    ) -> (Option<String>, bool) {
        let own = Instant::now() + allowance();
        let until = cap.map_or(own, |cap| cap.min(own));
        match self.call(code, mode, until) {
            Some(n) => (self.answer(n), true),
            None => (None, false),
        }
    }

    fn call(&mut self, code: &str, mode: i32, until: Instant) -> Option<usize> {
        let (store, ptr) = (&mut self.store, self.ptr);
        self.memory.write(&mut *store, ptr, code.as_bytes()).ok()?;
        // Fuel costs include copies and lazy translation, which can dwarf the
        // cost of short loops. Preserve work between slices, without admitting
        // any host trap. No new slice starts past the time or instruction cap.
        let mut call = self
            .solve
            .call_resumable(&mut *store, (code.len() as i32, mode))
            .ok()?;
        let mut remaining = SLICES - 1;
        loop {
            match call {
                TypedResumableCall::Finished(n) => return Some(n as usize),
                TypedResumableCall::OutOfFuel(paused)
                    if remaining > 0 && Instant::now() < until =>
                {
                    remaining -= 1;
                    store.set_fuel(QUANTUM).ok()?;
                    call = paused.resume(&mut *store).ok()?;
                }
                _ => return None,
            }
        }
    }

    fn answer(&self, n: usize) -> Option<String> {
        if !(1..=1024).contains(&n) {
            return None;
        }
        let mut raw = vec![0; n];
        self.memory.read(&self.store, self.ptr, &mut raw).ok()?;
        let answer = String::from_utf8(raw).ok()?;
        (!answer
            .chars()
            .any(|c| c.is_control() && c != '\n' && c != '\t'))
        .then_some(answer)
    }
}

fn admissible(code: &str) -> bool {
    code.len() <= 4352 && !code.is_empty() && !code.contains('\0')
}

fn permit() -> Option<std::sync::MutexGuard<'static, ()>> {
    // Rust tests exercise several routes concurrently. Serialize those
    // calls for deterministic assertions. Live requests never queue here.
    #[cfg(test)]
    let permit = ACTIVE.lock().ok();
    #[cfg(not(test))]
    let permit = ACTIVE.try_lock().ok();
    permit
}

fn run(guest: &'static Guest, code: &str, mode: i32, cap: Option<Instant>) -> Option<String> {
    let mut ready = match guest.take() {
        Some(ready) => ready,
        None => guest.instance()?,
    };
    let (answer, finished) = ready.ask_before(code, mode, cap);
    guest.give_back(ready, finished);
    answer
}

fn execute(guest: &'static Guest, code: &str, mode: i32) -> Option<String> {
    // The bounded guest screens Python tokens, so data in quoted strings
    // and comments cannot accidentally trigger the identifier guard.
    if !admissible(code) {
        return None;
    }
    let _permit = permit()?;
    run(guest, code, mode, None)
}

/// Evaluate independent programs for one question at the same time. They
/// share the single permit, so at most four instances run at once, or two
/// for Python. Results keep the order of `jobs`. The whole group gets twice
/// the time of one program, so a question cannot multiply its allowance by
/// the number of candidates.
pub(super) fn together(jobs: &[(Language, String, i32)]) -> Option<Vec<Option<String>>> {
    if jobs.is_empty() || jobs.len() > 8 || !jobs.iter().all(|(_, code, _)| admissible(code)) {
        return None;
    }
    let _permit = permit()?;
    let keep = jobs.iter().map(|(lang, ..)| lang.guest().keep()).min()?;
    let width = std::thread::available_parallelism().map_or(1, |n| n.get().min(keep));
    let cap = Some(Instant::now() + 2 * allowance());
    let mut answers = Vec::with_capacity(jobs.len());
    for wave in jobs.chunks(width) {
        let (first, rest) = wave.split_first()?;
        std::thread::scope(|scope| {
            let others = rest
                .iter()
                .map(|(lang, code, mode)| scope.spawn(move || run(lang.guest(), code, *mode, cap)))
                .collect::<Vec<_>>();
            answers.push(run(first.0.guest(), &first.1, first.2, cap));
            for other in others {
                answers.push(other.join().ok().flatten());
            }
        });
    }
    Some(answers)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn python() -> Guest {
        Guest::new(
            || compile(include_bytes!("python.wasm"), false),
            PYTHON.prime,
            &[],
            1,
        )
    }

    #[test]
    fn restoring_leaves_no_trace_of_a_question() {
        let guest = python();
        let mut ready = guest.build(true).unwrap();
        assert!(ready.restorable);
        let image = guest.image.get().unwrap().clone();
        assert_eq!(ready.memory.data(&ready.store), image);
        // The first build defined the image. A second one must reach it too.
        assert!(guest.build(true).unwrap().restorable);

        let value = Output::Value as i32;
        assert_eq!(
            ready.ask("secret = 'a1b2'\nsecret * 2", value),
            (Some("a1b2a1b2".into()), true)
        );
        assert_ne!(ready.memory.data(&ready.store), image);
        let mut ready = ready.restored(&guest).unwrap();
        assert_eq!(ready.memory.data(&ready.store), image);
        assert_eq!(ready.store.get_fuel().ok(), Some(QUANTUM));
        // A normal return with no result, such as a Python exception.
        assert_eq!(ready.ask("secret", value), (None, true));
        let mut ready = ready.restored(&guest).unwrap();
        for _ in 0..3 {
            assert_eq!(ready.ask("6 * 7", value), (Some("42".into()), true));
            ready = ready.restored(&guest).unwrap();
        }
    }

    /// Mutability flags from the global section of a module that defines
    /// every global with a constant.
    fn globals(module: &[u8]) -> Vec<bool> {
        fn number(bytes: &[u8], at: &mut usize) -> usize {
            let (mut value, mut shift) = (0, 0);
            loop {
                let byte = bytes[*at];
                *at += 1;
                value |= usize::from(byte & 0x7f) << shift;
                shift += 7;
                if byte < 0x80 {
                    return value;
                }
            }
        }
        let mut at = 8;
        while at < module.len() {
            let id = module[at];
            at += 1;
            let size = number(module, &mut at);
            if id != 6 {
                at += size;
                continue;
            }
            return (0..number(module, &mut at))
                .map(|_| {
                    let mutable = module[at + 1] == 1;
                    // Value type, flag and an `i32.const` or `i64.const`.
                    assert!(matches!(module[at + 2], 0x41 | 0x42));
                    at += 3;
                    number(module, &mut at);
                    assert_eq!(module[at], 0x0b);
                    at += 1;
                    mutable
                })
                .collect();
        }
        Vec::new()
    }

    #[test]
    fn memory_is_the_only_state_a_question_can_change() {
        // Restoring the image is sound only while the stack pointer is the
        // one mutable global. Rebuilding the guest must not change that.
        let mutable = globals(include_bytes!("python.wasm"));
        assert_eq!(mutable.iter().filter(|m| **m).count(), 1, "{mutable:?}");
    }

    #[test]
    fn only_a_clean_instance_of_the_same_size_is_restored() {
        let guest = python();
        let size = |ready: &Ready| ready.memory.data(&ready.store).len();
        let mut ready = guest.build(true).unwrap();
        let primed = size(&ready);
        // Enough data to make the guest ask for more memory.
        let (answer, finished) = ready.ask("len('ab' * 600000)", Output::Value as i32);
        assert_eq!((answer.as_deref(), finished), (Some("1200000"), true));
        assert!(size(&ready) > primed);
        assert!(ready.restored(&guest).is_none());

        // Out of budget in the middle of a call.
        let mut ready = guest.build(true).unwrap();
        assert_eq!(ready.ask("while True: pass", 0), (None, false));

        // Built without an image, or by a guest that is never primed.
        let plain = guest.build(false).unwrap();
        assert!(!plain.restorable && plain.restored(&guest).is_none());
        let js = Guest::new(|| compile(include_bytes!("js.wasm"), true), None, &[], 1);
        let mut ready = js.build(true).unwrap();
        assert_eq!(
            ready.ask("[1,2].map(x=>x*3)", 0).0.as_deref(),
            Some("[3,6]")
        );
        assert!(!ready.restorable && ready.restored(&js).is_none());
    }

    #[test]
    fn programs_evaluated_together_keep_their_order() {
        let jobs = [
            (Language::Python, "1 + 1".to_owned(), Output::Value as i32),
            (
                Language::Python,
                "undefined".to_owned(),
                Output::Value as i32,
            ),
            (Language::JavaScript, "[7].map(x=>x+1)".to_owned(), 0),
            (Language::Sqlite, "SELECT 9".to_owned(), 0),
            (Language::Python, "'a' * 3".to_owned(), Output::Value as i32),
        ];
        let expected = [Some("2"), None, Some("[8]"), Some("[9]"), Some("aaa")];
        let answers = together(&jobs).unwrap();
        assert_eq!(
            answers.iter().map(Option::as_deref).collect::<Vec<_>>(),
            expected
        );
        assert!(together(&[]).is_none());
        assert!(together(&[(Language::Python, String::new(), 0)]).is_none());
    }
    #[test]
    fn isolated_code_tools() {
        assert_eq!(javascript("[1,2].map(x=>x*3)", 0).as_deref(), Some("[3,6]"));
        assert_eq!(
            javascript(
                "queueMicrotask(()=>console.log('one'));console.log('two');",
                1
            )
            .as_deref(),
            Some("two\none")
        );
        assert_eq!(
            sqlite("WITH t(x) AS (VALUES (5),(8)) SELECT sum(x) FROM t;").as_deref(),
            Some("[13]")
        );
        assert_eq!(
            sqlite("SELECT 'abc' UNION ALL SELECT NULL").as_deref(),
            Some(r#"["abc",null]"#)
        );
        for s in [
            "SELECT random()",
            "ATTACH DATABASE 'file' AS x",
            "SELECT 3; SELECT 5",
            "CREATE TABLE a(x)",
            "PRAGMA database_list",
        ] {
            assert_eq!(sqlite(s), None);
        }
        for s in [
            "fetch('https://example.invalid')",
            "new Date()",
            "throw Error()",
            "while(true) {}",
        ] {
            assert!(javascript(s, 0).is_none());
        }
    }
    #[test]
    fn isolated() {
        let run = |code, mode| evaluate(code, mode);
        assert!(PYTHON.module.is_some());
        assert_eq!(
            run("print(sum(i*i for i in range(8)))", Output::Printed).as_deref(),
            Some("140")
        );
        assert_eq!(
            run("x = 'ok'\nx.upper()", Output::Literal).as_deref(),
            Some("'OK'")
        );
        assert_eq!(run("x", Output::Value), None);
        assert_eq!(run("1/0", Output::Value), None);
        assert_eq!(run("open('Cargo.toml').read()", Output::Value), None);
        assert_eq!(run("while True: pass", Output::Printed), None);
        // Far more steps than six slices of fuel pay for. Time decides.
        assert_eq!(
            run(
                "t = 0\nfor i in range(2000):\n    t += i\nprint(t)",
                Output::Printed
            )
            .as_deref(),
            Some("1999000")
        );
        assert_eq!(run("print('X'*4096)", Output::Printed), None);
        assert_eq!(run("6*7", Output::Value).as_deref(), Some("42"));
    }
}
