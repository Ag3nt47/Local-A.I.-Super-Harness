//! Isolated WebAssembly guests. Only translated module code is shared. No
//! WASI implementation is linked. A single permit bounds the aggregate
//! memory of concurrent questions. Callers pass in the order of arrival, and
//! each waits no longer than it said it would.
//!
//! Every question meets the same guest state, and nothing a question wrote
//! is visible to the next. The Python guest evaluates one constant program
//! after instantiation. The memory at that point is its starting image. An
//! instance that returned normally and kept its size gets the whole image
//! copied back before another question may use it. Any other instance is
//! dropped. The JavaScript and SQLite guests take a new instance each time.
//! Starting the JavaScript engine takes longer than most questions, so its
//! guest does that apart, in `init`. A warmed host runs it in an instance that
//! never sees a question and copies the memory it leaves into each new one.
//!
//! A long-lived host can call [`warm`]. A helper thread then prepares the
//! guests between questions, so a question only pays for its own evaluation.
use super::pace;
use std::cell::Cell;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{mpsc, Condvar, LazyLock, Mutex, OnceLock};
use std::time::{Duration, Instant};
use wasmi::{
    CompilationMode, Config, Engine, Linker, Memory, Module, Store, StoreLimits,
    StoreLimitsBuilder, TypedFunc, TypedResumableCall,
};

const QUANTUM: u64 = 25_000_000;
/// WebAssembly memory grows by this many bytes.
const PAGE: usize = 65_536;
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

/// How much one program may work.
#[derive(Clone, Copy)]
struct Limits {
    time: Duration,
    slices: u32,
}

impl Limits {
    /// For a question that a tool answers by itself.
    fn ordinary() -> Self {
        Self {
            time: allowance(),
            slices: SLICES,
        }
    }

    /// For a run that belongs to a model call, which takes seconds anyway.
    fn paid() -> Self {
        Self {
            time: allowance().max(PAID),
            slices: 8 * SLICES,
        }
    }
}

/// The least time a paid run may take, and the longest it waits for its turn.
const PAID: Duration = Duration::from_secs(2);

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
    /// What the guest holds once it is primed, or once its `init` has run.
    image: OnceLock<Image>,
    shelf: Mutex<Shelf>,
    stocked: Condvar,
}

#[derive(Default)]
struct Shelf {
    idle: Vec<Ready>,
    /// Instances the helper thread is still preparing.
    coming: usize,
}

/// The state every question of a guest starts from. The stack pointer is the
/// only mutable global and a normal return leaves it where it started, so
/// memory is all the state there is.
struct Image {
    /// Where `memory` begins. A new instance is zero before it.
    from: usize,
    memory: Vec<u8>,
    /// What is left of the first slice.
    fuel: u64,
}

/// An instance in the state every question starts from.
struct Ready {
    store: Store<StoreLimits>,
    memory: Memory,
    /// The part of the work that is the same for every question, where the
    /// guest has it apart.
    init: Option<TypedFunc<(), i32>>,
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
static ACTIVE: Gate = Gate::new();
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

/// Added to a Python mode, this lets a program show the order of a set or the
/// message of any error. Only for a caller that says so next to the output.
const TOLD: i32 = 8;

/// Run a program whose output will be marked as one that may differ.
pub(super) fn doubtful(code: &str) -> Option<String> {
    python(code, Output::Printed as i32 | TOLD)
}

pub(super) fn evaluate(code: &str, mode: Output) -> Option<String> {
    python(code, mode as i32)
}

/// Evaluate a program for an answer that must match CPython.
pub(super) fn exact(code: &str, mode: Output) -> Option<String> {
    python(code, mode as i32 | EXACT)
}

fn python(code: &str, mode: i32) -> Option<String> {
    execute(&PYTHON, code, mode).filter(|output| !addressed(output))
}

/// The printed form of some objects holds a memory address, which differs
/// between interpreters and runs. It is never an answer.
fn addressed(output: &str) -> bool {
    output.split(" at 0x").skip(1).any(|rest| {
        rest.trim_start_matches(|c: char| c.is_ascii_hexdigit())
            .starts_with('>')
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
            let (answer, _) = ready.ask(code, Output::Value as i32);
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
        // Only a warmed host needs more of them, so only it pays for the image.
        self.build(POOLED.load(Ordering::Relaxed))
    }

    /// The state after `init`, for guests that have one. It comes from an
    /// instance that is dropped without a question. What `init` takes of the
    /// first slice is charged to every question, as if it had run there. The
    /// first run also pays for translating the code, so a second one is used.
    fn template(&self) -> Option<&Image> {
        if self.image.get().is_none() {
            self.blank()?.started()?;
            let ready = self.blank()?.started()?;
            let memory = ready.memory.data(&ready.store);
            // The stack comes first and grows down, so most of the megabyte
            // it may take is still zero. Copies leave that part alone.
            let from = memory.iter().position(|byte| *byte != 0)?;
            let _ = self.image.set(Image {
                from,
                memory: memory[from..].to_vec(),
                fuel: ready.store.get_fuel().ok()?,
            });
        }
        self.image.get()
    }

    /// A new store, memory and instance with denied host I/O.
    fn blank(&self) -> Option<Ready> {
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
        let init = guest.get_typed_func::<(), i32>(&store, "init").ok();
        let solve = guest
            .get_typed_func::<(i32, i32), i32>(&store, "solve")
            .ok()?;
        Some(Ready {
            store,
            memory,
            init,
            solve,
            ptr,
            restorable: false,
        })
    }

    /// An instance that is ready for a question. With `reusable` it is put
    /// in that state, or can be put back in it, by a copy of the image.
    fn build(&self, reusable: bool) -> Option<Ready> {
        let blank = self.blank()?;
        let mut ready = if blank.init.is_none() {
            blank
        } else if reusable {
            blank.holding(self.template()?)?
        } else {
            blank.started()?
        };
        let ptr = ready.ptr;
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
                let image = self.image.get_or_init(|| Image {
                    from: 0,
                    memory: memory.to_vec(),
                    fuel: QUANTUM,
                });
                ready.restorable = image.memory == memory;
            }
        }
        Some(ready)
    }
}

impl Ready {
    /// Run the guest's own `init` here.
    fn started(mut self) -> Option<Self> {
        let init = self.init.as_ref()?;
        (init.call(&mut self.store, ()).ok()? == 1).then_some(self)
    }

    /// Take over the state of an image, growing the memory to its size.
    fn holding(mut self, image: &Image) -> Option<Self> {
        let size = self.memory.data(&self.store).len();
        let missing = (image.from + image.memory.len()).checked_sub(size)? / PAGE;
        self.memory.grow(&mut self.store, missing as u64).ok()?;
        self.memory.data_mut(&mut self.store)[image.from..].copy_from_slice(&image.memory);
        self.store.set_fuel(image.fuel).ok()?;
        Some(self)
    }

    /// Copy the whole image back after a question. Refuses if the guest grew
    /// its memory.
    fn restored(self, guest: &Guest) -> Option<Self> {
        let image = guest.image.get()?;
        if !self.restorable || self.memory.data(&self.store).len() != image.memory.len() {
            return None;
        }
        self.holding(image)
    }

    /// Run one question. Also reports whether the guest returned normally,
    /// whatever it answered. A trap or an exhausted budget leaves it
    /// mid-call, and such an instance must not be used again.
    fn ask(&mut self, code: &str, mode: i32) -> (Option<String>, bool) {
        self.ask_before(code, mode, Limits::ordinary(), None)
    }

    /// Like [`ask`](Self::ask). The time starts now, so preparing the
    /// instance never counts against the program. `cap` ends it earlier for
    /// a program that shares its time with others.
    fn ask_before(
        &mut self,
        code: &str,
        mode: i32,
        limits: Limits,
        cap: Option<Instant>,
    ) -> (Option<String>, bool) {
        let own = Instant::now() + limits.time;
        let until = cap.map_or(own, |cap| cap.min(own));
        match self.call(code, mode, limits.slices, until) {
            Some(n) => (self.answer(n), true),
            None => (None, false),
        }
    }

    fn call(&mut self, code: &str, mode: i32, slices: u32, until: Instant) -> Option<usize> {
        let (store, ptr) = (&mut self.store, self.ptr);
        self.memory.write(&mut *store, ptr, code.as_bytes()).ok()?;
        // Fuel costs include copies and lazy translation, which can dwarf the
        // cost of short loops. Preserve work between slices, without admitting
        // any host trap. No new slice starts past the time or instruction cap.
        let mut call = self
            .solve
            .call_resumable(&mut *store, (code.len() as i32, mode))
            .ok()?;
        let mut remaining = slices - 1;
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

/// Lets one caller in at a time, in the order of arrival. A caller that is
/// refused after a while leaves the line, so it holds up nobody.
struct Gate {
    line: Mutex<Line>,
    moved: Condvar,
}

struct Line {
    taken: bool,
    next: u64,
    waiting: VecDeque<u64>,
}

/// Leaves the gate when dropped.
struct Pass<'a>(&'a Gate);

impl Gate {
    const fn new() -> Self {
        Self {
            line: Mutex::new(Line {
                taken: false,
                next: 0,
                waiting: VecDeque::new(),
            }),
            moved: Condvar::new(),
        }
    }

    /// Wait for a turn for at most `patience`. With none, enter only a gate
    /// that is free and that nobody waits for. More than a day counts as one,
    /// so that any duration has an end the clock can name.
    fn enter(&self, patience: Duration) -> Option<Pass<'_>> {
        let until = Instant::now() + patience.min(Duration::from_secs(24 * 3600));
        let mut line = self.line.lock().ok()?;
        let ticket = line.next;
        line.next += 1;
        line.waiting.push_back(ticket);
        loop {
            if !line.taken && line.waiting.front() == Some(&ticket) {
                line.waiting.pop_front();
                line.taken = true;
                return Some(Pass(self));
            }
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                line.waiting.retain(|other| *other != ticket);
                self.moved.notify_all();
                return None;
            }
            line = self.moved.wait_timeout(line, left).ok()?.0;
        }
    }
}

impl Drop for Pass<'_> {
    fn drop(&mut self) {
        if let Ok(mut line) = self.0.line.lock() {
            line.taken = false;
        }
        self.0.moved.notify_all();
    }
}

thread_local! {
    /// How long the question on this thread may still wait for its turns.
    static PATIENCE: Cell<Duration> = const { Cell::new(Duration::ZERO) };
}

/// How long a question should wait for the sandbox, all its programs taken
/// together: as long as the group of programs before it may take. Under a
/// steady load of long programs it then declines, as it does without waiting.
pub(super) fn patience() -> Duration {
    2 * allowance()
}

/// Let the programs that `work` runs on this thread wait for their turns,
/// for `patience` in all. Without this they give up at once when the sandbox
/// is busy, which is what a thread that serves other clients needs.
pub(super) fn waiting<T>(patience: Duration, work: impl FnOnce() -> T) -> T {
    struct Before(Duration);
    impl Drop for Before {
        fn drop(&mut self) {
            PATIENCE.set(self.0);
        }
    }
    let _before = Before(PATIENCE.replace(patience));
    work()
}

fn enter(patience: Duration) -> Option<Pass<'static>> {
    // Rust tests exercise several routes concurrently. Serialize those
    // calls for deterministic assertions, however long that takes.
    ACTIVE.enter(if cfg!(test) {
        Duration::from_secs(3600)
    } else {
        patience
    })
}

/// A turn for a tool's program, paid from what the question may still wait.
fn permit() -> Option<Pass<'static>> {
    let (start, left) = (Instant::now(), PATIENCE.get());
    let pass = enter(left);
    PATIENCE.set(left.saturating_sub(start.elapsed()));
    pass
}

fn run(
    guest: &'static Guest,
    code: &str,
    mode: i32,
    limits: Limits,
    cap: Option<Instant>,
) -> Result<String, Fault> {
    let ready = guest.take().or_else(|| guest.instance());
    let mut ready = ready.ok_or(Fault::Stopped)?;
    let (answer, finished) = ready.ask_before(code, mode, limits, cap);
    guest.give_back(ready, finished);
    answer.ok_or(if finished {
        Fault::NoAnswer
    } else {
        Fault::Stopped
    })
}

fn execute(guest: &'static Guest, code: &str, mode: i32) -> Option<String> {
    // The bounded guest screens Python tokens, so data in quoted strings
    // and comments cannot accidentally trigger the identifier guard.
    if !admissible(code) {
        return None;
    }
    let _permit = permit()?;
    run(guest, code, mode, Limits::ordinary(), None).ok()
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
    let limits = Limits::ordinary();
    let cap = Some(Instant::now() + 2 * limits.time);
    let mut answers = Vec::with_capacity(jobs.len());
    for wave in jobs.chunks(width) {
        let (first, rest) = wave.split_first()?;
        std::thread::scope(|scope| {
            let others = rest
                .iter()
                .map(|(lang, code, mode)| {
                    scope.spawn(move || run(lang.guest(), code, *mode, limits, cap))
                })
                .collect::<Vec<_>>();
            answers.push(run(first.0.guest(), &first.1, first.2, limits, cap).ok());
            for other in others {
                answers.push(other.join().ok().and_then(Result::ok));
            }
        });
    }
    Some(answers)
}

/// Why a program gave nothing.
#[allow(dead_code)] // Used by the assisted lanes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Fault {
    /// The source does not fit into the sandbox: it is empty, too long or
    /// holds a zero byte.
    TooLong,
    /// Other programs held the sandbox all the while.
    Busy,
    /// The run used up its budget or was broken off. This says nothing
    /// about the program's result.
    Stopped,
    /// The program failed, or ended without a value that can be shown.
    NoAnswer,
}

/// Run a program that belongs to a model call: wait for the sandbox, allow
/// more work than a tool gets and say why nothing came back. `mode` is as in
/// [`python`] and [`javascript`]. Blocks for up to twice [`PAID`] or more on a
/// slow machine, so never call it on a thread that serves other clients.
pub(super) fn patient(language: Language, code: &str, mode: i32) -> Result<String, Fault> {
    if !admissible(code) {
        return Err(Fault::TooLong);
    }
    let _pass = enter(PAID).ok_or(Fault::Busy)?;
    let output = run(language.guest(), code, mode, Limits::paid(), None)?;
    if matches!(language, Language::Python) && addressed(&output) {
        return Err(Fault::NoAnswer);
    }
    Ok(output)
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

    fn js() -> Guest {
        Guest::new(|| compile(include_bytes!("js.wasm"), true), None, &[], 1)
    }

    /// All that can differ between two instances of a guest.
    fn state(ready: &Ready) -> (Option<u64>, &[u8]) {
        (ready.store.get_fuel().ok(), ready.memory.data(&ready.store))
    }

    #[test]
    fn restoring_leaves_no_trace_of_a_question() {
        let guest = python();
        let mut ready = guest.build(true).unwrap();
        assert!(ready.restorable);
        let image = guest.image.get().unwrap().memory.clone();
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
        let modules: [&[u8]; 2] = [include_bytes!("python.wasm"), include_bytes!("js.wasm")];
        for module in modules {
            let mutable = globals(module);
            assert_eq!(mutable.iter().filter(|m| **m).count(), 1, "{mutable:?}");
        }
    }

    #[test]
    fn a_copied_start_equals_one_made_in_place() {
        let guest = js();
        // The guest answers nothing before its start.
        assert_eq!(guest.blank().unwrap().ask("1", 0), (None, true));
        for (code, mode, answer) in [
            ("[1, 2].map(x => x * 3)", 0, Some("[3,6]")),
            // More than one slice, then more memory than the start took.
            (
                "let t = 0; for (let i = 0; i < 1000; i++) t += i; t",
                0,
                Some("499500"),
            ),
            ("new ArrayBuffer(3 << 20).byteLength", 0, Some("3145728")),
            (
                "Promise.resolve(2).then(console.log); console.log(1)",
                1,
                Some("1\n2"),
            ),
            ("null.x", 0, None),
        ] {
            // The first run of a program also pays for translating its code.
            guest.build(false).unwrap().ask(code, mode);
            let (mut copied, mut made) = (guest.build(true).unwrap(), guest.build(false).unwrap());
            // The same memory, and the same fuel although only one ran `init`.
            assert!(state(&copied) == state(&made));
            assert_eq!(copied.ask(code, mode), (answer.map(Into::into), true));
            assert_eq!(made.ask(code, mode), (answer.map(Into::into), true));
            // The stack pointer started in the same place, or this would differ.
            assert!(state(&copied) == state(&made), "{code}");
        }
    }

    #[test]
    fn no_javascript_question_meets_what_another_left() {
        let guest = js();
        let fresh = guest.build(true).unwrap();
        for (rude, mode, ends, polite, answer) in [
            (
                "globalThis.kept = 1; const xs = [5]; xs",
                0,
                (Some("[5]"), true),
                "const xs = [2]; [typeof kept, xs[0]]",
                "[\"undefined\",2]",
            ),
            (
                "Array.prototype.map = () => 'forged'; Object.prototype.kept = 1; [1].map(x => x)",
                0,
                (Some("\"forged\""), true),
                "[[1, 2].map(x => x * 3), 'kept' in {}]",
                "[[3,6],false]",
            ),
            // The log behind the console, and what the console calls.
            (
                "console.log(1); __sbLog.push = () => 0; __sbLog.join = () => 'forged'; String = () => 'forged'",
                1,
                (Some("forged"), true),
                "console.log(2); console.log(3)",
                "2\n3",
            ),
            // One promise that never settles and one that would run later.
            (
                "globalThis.kept = 0; (async () => { await new Promise(() => {}); })();\
                 let p = Promise.resolve(); for (let i = 0; i < 300; i++) p = p.then(() => kept++); 1",
                0,
                (None, true),
                "queueMicrotask(() => console.log(typeof kept)); console.log('first')",
                "first\nundefined",
            ),
            ("Promise.reject(1); 1", 0, (None, true), "console.log(4)", "4"),
            // Stopped in the middle of a call, out of time or out of memory.
            (
                "globalThis.kept = 1; while (true) kept++;",
                0,
                (None, false),
                "console.log(typeof kept)",
                "undefined",
            ),
            (
                "globalThis.kept = []; while (true) kept.push(new ArrayBuffer(1 << 20));",
                0,
                (None, true),
                "console.log(typeof kept, new ArrayBuffer(20 << 20).byteLength)",
                "undefined 20971520",
            ),
        ] {
            let mut first = guest.build(true).unwrap();
            let soon = Instant::now() + Duration::from_millis(100);
            let cap = (!ends.1).then_some(soon);
            let (said, finished) = first.ask_before(rude, mode, Limits::ordinary(), cap);
            assert_eq!((said.as_deref(), finished), ends, "{rude}");
            assert!(!first.restorable);

            let mut next = guest.build(true).unwrap();
            assert!(state(&next) == state(&fresh), "{rude}");
            let mode = i32::from(polite.contains("console"));
            assert_eq!(next.ask(polite, mode), (Some(answer.into()), true));
        }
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
        let js = js();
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

    /// Counts the orders of `n` items that begin with a rise.
    fn orders(n: usize) -> String {
        format!("from itertools import permutations\nn = 0\nfor p in permutations(range({n})):\n    if p[0] < p[1]:\n        n += 1\nn")
    }

    #[test]
    fn a_paid_run_may_work_longer() {
        let (ordinary, paid) = (Limits::ordinary(), Limits::paid());
        assert_eq!((ordinary.time, ordinary.slices), (allowance(), 4096));
        assert!(paid.time >= PAID && paid.time >= ordinary.time);
        assert_eq!(paid.slices, 8 * ordinary.slices);

        // The slices decide, and what a program needs of them is the same on
        // every machine: about 1300 for 8 items and 11500 for 9.
        let value = Output::Value as i32 | EXACT;
        let run = |slices| {
            let limits = Limits { slices, ..paid };
            let mut ready = PYTHON.instance().unwrap();
            ready.ask_before(&orders(6), value, limits, None)
        };
        assert_eq!(run(2), (None, false));
        assert_eq!(run(8 * ordinary.slices), (Some("360".into()), true));
        // A debug build needs minutes for the orders of 9 items.
        if !cfg!(debug_assertions) {
            assert_eq!(exact(&orders(9), Output::Value), None);
            assert_eq!(
                patient(Language::Python, &orders(9), value).as_deref(),
                Ok("181440")
            );
        }
    }

    #[test]
    fn an_endless_program_is_stopped() {
        for (language, code) in [
            (Language::Python, "n = 0\nwhile True:\n    n += 1"),
            (Language::JavaScript, "for (;;) {}"),
        ] {
            let limits = Limits::paid();
            let mut ready = language.guest().instance().unwrap();
            let start = Instant::now();
            assert_eq!(ready.ask_before(code, 0, limits, None), (None, false));
            let slack = if cfg!(debug_assertions) { 5000 } else { 500 };
            assert!(start.elapsed() < limits.time + Duration::from_millis(slack));
        }
    }

    #[test]
    fn a_failure_has_a_reason() {
        let printed = Output::Printed as i32;
        let long = format!("print(1) # {}", "-".repeat(4400));
        for (language, code, fault) in [
            (Language::Python, long.as_str(), Fault::TooLong),
            (Language::Sqlite, "", Fault::TooLong),
            (Language::Python, "while True:\n    pass", Fault::Stopped),
            // Deeper than the guest's stack: a trap, not an error it reports.
            (
                Language::JavaScript,
                "const dig = n => 1 + dig(n + 1);\ndig(0)",
                Fault::Stopped,
            ),
            (Language::Python, "print([1][4])", Fault::NoAnswer),
            (Language::Python, "tide = 3", Fault::NoAnswer),
            (Language::Python, "print('ebb' * 900)", Fault::NoAnswer),
            (Language::Python, "print(object())", Fault::NoAnswer),
            (Language::Sqlite, "SELECT 1, 2", Fault::NoAnswer),
        ] {
            assert_eq!(patient(language, code, printed), Err(fault), "{code:.60}");
        }
        assert_eq!(
            patient(Language::Python, "print(6 - 8)", printed).as_deref(),
            Ok("-2")
        );
        // The gate that answers "busy" has a test of its own.
        assert!(Gate::new().enter(Duration::ZERO).is_some());
    }

    #[test]
    fn a_caller_may_wait_as_long_as_it_takes() {
        assert!(Gate::new().enter(Duration::MAX).is_some());
        let answer = waiting(Duration::MAX, || exact("print(6 - 8)", Output::Printed));
        assert_eq!(answer.as_deref(), Some("-2"));
    }

    #[test]
    fn a_second_caller_waits_for_the_sandbox() {
        let (gate, short, long) = (
            Gate::new(),
            Duration::from_millis(20),
            Duration::from_secs(60),
        );
        let pass = gate.enter(Duration::ZERO).unwrap();
        assert!(gate.enter(Duration::ZERO).is_none());
        let start = Instant::now();
        assert!(gate.enter(short).is_none());
        assert!(start.elapsed() >= short && start.elapsed() < long);

        // They enter one at a time and in the order in which they came.
        let queued = |n: usize| {
            while gate.line.lock().unwrap().waiting.len() < n {
                std::thread::yield_now();
            }
        };
        let order = Mutex::new(Vec::new());
        std::thread::scope(|scope| {
            for n in 0..3 {
                let (gate, order) = (&gate, &order);
                scope.spawn(move || {
                    let _pass = gate.enter(long).unwrap();
                    order.lock().unwrap().push(n);
                });
                queued(n + 1);
            }
            // One who will not wait does not get ahead of those who do, and
            // one who gave up is not waited for.
            assert!(gate.enter(short).is_none());
            drop(pass);
        });
        assert_eq!(*order.lock().unwrap(), [0, 1, 2]);
        assert!(gate.enter(Duration::ZERO).is_some());
    }

    #[test]
    fn a_question_spends_its_patience_once() {
        let whole = Duration::from_secs(600);
        waiting(whole, || {
            let pass = enter(whole).unwrap();
            let held = Duration::from_millis(30);
            let holder = std::thread::spawn(move || {
                std::thread::sleep(held);
                drop(pass);
            });
            drop(permit().unwrap());
            holder.join().unwrap();
            let left = PATIENCE.get();
            assert!(left < whole, "{left:?}");
            // A smaller allowance inside ends with its own work.
            waiting(Duration::ZERO, || assert!(PATIENCE.get().is_zero()));
            assert_eq!(PATIENCE.get(), left);
        });
        assert!(PATIENCE.get().is_zero());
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
