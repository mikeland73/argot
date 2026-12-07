//! `argot_std`: the small trusted std of the Argot rust-subset dialect.
//!
//! * capabilities with the `Sync` split (`Dir`/`DirRead`, `Net`, `Clock`, `Console`,
//!   `Table`/`TableRead`), minted only by [`root`], which the checker allows only in `main`;
//! * sealed labels: [`Secret<T, P>`], [`Declass<P>`], [`Untrusted<T>`];
//! * [`par_map`], the only concurrency, order-preserving, requiring `F: Sync`;
//! * the no-op contract attributes.
//!
//! All backends in this prototype are in-memory mocks, so programs run hermetically.
//! This crate is part of the trusted base: it is the only place allowed to use
//! `Arc`, `Mutex`, `Cell` and `std::thread`. It contains no `unsafe`.

#![forbid(unsafe_code)]

pub use argot_macros::{ensures, invariant, law, no_trap, parser, requires};

use std::cell::Cell;
use std::collections::BTreeMap;
use std::marker::PhantomData;
use std::sync::{Arc, Mutex};

/// Everything an Argot program normally imports.
pub mod prelude {
    pub use crate::{ensures, invariant, law, no_trap, parser, requires};
    pub use crate::{
        par_map, root, Clock, Console, Declass, Dir, DirRead, IoError, Net, Root, Secret, Table,
        TableRead, Untrusted,
    };
    pub use std::collections::{BTreeMap, BTreeSet, VecDeque};
}

/// Makes a type `!Sync` (but still `Send`) without `unsafe`.
type NotSync = PhantomData<Cell<()>>;

/// Error type of the capability operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IoError {
    NotFound(String),
    Other(String),
}

impl std::fmt::Display for IoError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            IoError::NotFound(n) => write!(f, "not found: {}", n),
            IoError::Other(n) => write!(f, "io error: {}", n),
        }
    }
}

type Files = Arc<Mutex<BTreeMap<String, String>>>;

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    match m.lock() {
        Ok(g) => g,
        Err(p) => p.into_inner(),
    }
}

// ---------------------------------------------------------------- capabilities

/// Read/write directory capability (in-memory mock). `!Sync`: a `par_map` task
/// cannot capture it. Effects: `fs.read`, `fs.write`.
pub struct Dir {
    files: Files,
    _not_sync: NotSync,
}

impl Dir {
    /// effect: `fs.read`
    pub fn read_to_string(&self, name: &str) -> Result<String, IoError> {
        lock(&self.files).get(name).cloned().ok_or_else(|| IoError::NotFound(name.to_string()))
    }
    /// effect: `fs.write`
    pub fn write(&self, name: &str, text: &str) -> Result<(), IoError> {
        lock(&self.files).insert(name.to_string(), text.to_string());
        Ok(())
    }
    /// effect: `fs.write`
    pub fn remove(&self, name: &str) -> Result<(), IoError> {
        match lock(&self.files).remove(name) {
            Some(_) => Ok(()),
            None => Err(IoError::NotFound(name.to_string())),
        }
    }
    /// Sorted file names. effect: `fs.read`
    pub fn list(&self) -> Vec<String> {
        lock(&self.files).keys().cloned().collect()
    }
    /// Attenuate to a read-only, `Sync` view of the same directory. No effect.
    pub fn read_only(&self) -> DirRead {
        DirRead { files: self.files.clone() }
    }
}

/// Read-only directory capability. `Sync`: `par_map` tasks may capture `&DirRead`.
/// Effect: `fs.read`.
pub struct DirRead {
    files: Files,
}

impl DirRead {
    /// effect: `fs.read`
    pub fn read_to_string(&self, name: &str) -> Result<String, IoError> {
        lock(&self.files).get(name).cloned().ok_or_else(|| IoError::NotFound(name.to_string()))
    }
    /// Sorted file names. effect: `fs.read`
    pub fn list(&self) -> Vec<String> {
        lock(&self.files).keys().cloned().collect()
    }
}

/// Network capability (in-memory mock: sends are appended to an outbox). `!Sync`.
pub struct Net {
    outbox: Arc<Mutex<Vec<(String, Vec<u8>)>>>,
    _not_sync: NotSync,
}

impl Net {
    /// effect: `net.send`
    pub fn send(&self, host: &str, bytes: &[u8]) -> Result<(), IoError> {
        lock(&self.outbox).push((host.to_string(), bytes.to_vec()));
        Ok(())
    }
    /// Everything sent so far, in order (mock inspection). effect: `net.recv`
    pub fn sent(&self) -> Vec<(String, Vec<u8>)> {
        lock(&self.outbox).clone()
    }
}

/// Clock capability (mock: a counter that advances by one per reading). `!Sync`.
pub struct Clock {
    ticks: Cell<u64>,
}

impl Clock {
    /// effect: `clock.now`
    pub fn now(&self) -> u64 {
        let t = self.ticks.get();
        self.ticks.set(t.wrapping_add(1));
        t
    }
}

/// Standard-output capability. `!Sync`.
pub struct Console {
    _not_sync: NotSync,
}

impl Console {
    /// effect: `console.write`
    pub fn println(&self, line: &str) {
        println!("{}", line);
    }
    /// Read one line from standard input, without its line ending; `None` at
    /// end of input or on a read error. effect: `console.read`
    pub fn read_line(&self) -> Option<String> {
        let mut line = String::new();
        match std::io::stdin().read_line(&mut line) {
            Ok(0) | Err(_) => None,
            Ok(_) => {
                while line.ends_with('\n') || line.ends_with('\r') {
                    line.pop();
                }
                Some(line)
            }
        }
    }
}

/// Mutable key-value table capability (in-memory). `!Sync`.
pub struct Table<K, V> {
    rows: BTreeMap<K, V>,
    _not_sync: NotSync,
}

impl<K: Ord, V> Table<K, V> {
    /// effect: `table.read`
    pub fn get(&self, key: &K) -> Option<&V> {
        self.rows.get(key)
    }
    /// effect: `table.write`
    pub fn insert(&mut self, key: K, value: V) -> Option<V> {
        self.rows.insert(key, value)
    }
    /// effect: `table.write`
    pub fn remove(&mut self, key: &K) -> Option<V> {
        self.rows.remove(key)
    }
    /// effect: `table.read`
    pub fn len(&self) -> usize {
        self.rows.len()
    }
    /// Freeze into a read-only, `Sync` table. No effect.
    pub fn into_read(self) -> TableRead<K, V> {
        TableRead { rows: self.rows }
    }
}

/// Read-only table capability. `Sync` when its contents are.
pub struct TableRead<K, V> {
    rows: BTreeMap<K, V>,
}

impl<K: Ord, V> TableRead<K, V> {
    /// effect: `table.read`
    pub fn get(&self, key: &K) -> Option<&V> {
        self.rows.get(key)
    }
    /// effect: `table.read`
    pub fn len(&self) -> usize {
        self.rows.len()
    }
}

/// The root of all authority. Constructed only by [`root`].
pub struct Root {
    pub dir: Dir,
    pub net: Net,
    pub clock: Clock,
    pub console: Console,
    _sealed: (),
}

impl Root {
    /// Mint an empty table. effect: `root`
    pub fn table<K: Ord, V>(&self) -> Table<K, V> {
        Table { rows: BTreeMap::new(), _not_sync: PhantomData }
    }
    /// Mint the declassification token for policy `P`. effect: `root`
    pub fn declass<P>(&self) -> Declass<P> {
        Declass { _policy: PhantomData, _not_sync: PhantomData }
    }
}

/// Mint the root capability set. The checker allows this call only in the body
/// of `fn main` (CAP001 elsewhere, closures in `main` included) and, when
/// `argot-rs test` checks the test configuration, in the body of a `#[test]`
/// function. `check` and `run` never see `#[cfg(test)]` code; `test` checks it
/// with the same rules before building it.
pub fn root() -> Root {
    Root {
        dir: Dir { files: Arc::new(Mutex::new(BTreeMap::new())), _not_sync: PhantomData },
        net: Net { outbox: Arc::new(Mutex::new(Vec::new())), _not_sync: PhantomData },
        clock: Clock { ticks: Cell::new(0) },
        console: Console { _not_sync: PhantomData },
        _sealed: (),
    }
}

// ---------------------------------------------------------------------- labels

/// A secret of type `T` under policy `P`. No `Display`, `Debug`, `Eq` or accessor.
/// Eliminators: [`Secret::map`] and [`Secret::declassify`].
pub struct Secret<T, P> {
    value: T,
    _policy: PhantomData<fn() -> P>,
}

impl<T, P> Secret<T, P> {
    /// Wrap a value. Anyone may create a secret.
    pub fn new(value: T) -> Secret<T, P> {
        Secret { value, _policy: PhantomData }
    }
    /// Compute on the secret; the result stays secret. `f` is a function pointer,
    /// so it cannot capture; the checker additionally requires it to be a named,
    /// effect-free, trap-free function (SEC001).
    pub fn map<U>(&self, f: fn(&T) -> U) -> Secret<U, P> {
        Secret { value: f(&self.value), _policy: PhantomData }
    }
    /// Release the value. Requires the declassification token for *this* policy.
    pub fn declassify(self, _token: &Declass<P>) -> T {
        self.value
    }
}

/// Only plain-data secrets can be duplicated, and by a bitwise copy: this impl
/// never calls `T::clone`, which would be unvetted user code running on the
/// plaintext. To duplicate a non-`Copy` secret use `s.map(dup)` with a named
/// function, which the checker vets like any other `map` target (SEC001).
impl<T: Copy, P> Clone for Secret<T, P> {
    fn clone(&self) -> Self {
        Secret { value: self.value, _policy: PhantomData }
    }
}

/// Declassification token for policy `P`. Minted only by [`Root::declass`]. `!Sync`.
pub struct Declass<P> {
    _policy: PhantomData<fn() -> P>,
    _not_sync: NotSync,
}

/// Raw external input. Its only eliminator is [`Untrusted::parse`].
pub struct Untrusted<T> {
    value: T,
}

impl<T> Untrusted<T> {
    pub fn new(value: T) -> Untrusted<T> {
        Untrusted { value }
    }
}

impl<T: AsRef<[u8]>> Untrusted<T> {
    /// Consume raw input at a named `#[parser]` function (checked: SEC004), which
    /// must be `no_trap`.
    pub fn parse<U>(&self, f: fn(&[u8]) -> U) -> U {
        f(self.value.as_ref())
    }
}

// ----------------------------------------------------------------- parallelism

/// State of one `par_map` call, shared by the parent and its workers.
struct ParState {
    /// Per chunk: finished without a trap.
    done: Vec<bool>,
    /// Per chunk: the first trap of the chunk (message, location). A worker
    /// that traps stops inside the panic hook until it is released.
    trap: Vec<Option<(String, String)>>,
    /// The one chunk whose trap is the trap of the whole call.
    released: Option<usize>,
    /// Set once the released chunk's thread has ended (only reachable when
    /// panics unwind): every other trapped worker may now end, silently.
    released_all: bool,
}

struct ParShared {
    state: std::sync::Mutex<ParState>,
    changed: std::sync::Condvar,
}

impl ParShared {
    fn lock(&self) -> std::sync::MutexGuard<'_, ParState> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Called on a worker thread that trapped: record the trap and wait until
    /// the parent releases this chunk. Nothing is printed here.
    fn trap_and_wait(&self, me: usize, msg: String, at: String) {
        let mut st = self.lock();
        if st.trap[me].is_none() {
            st.trap[me] = Some((msg, at));
        }
        self.changed.notify_all();
        while !(st.released_all || st.released == Some(me)) {
            st = self.changed.wait(st).unwrap_or_else(|e| e.into_inner());
        }
    }
}

thread_local! {
    /// On a `par_map` worker thread: the call it works for and its chunk index.
    static PAR_WORKER: std::cell::RefCell<Option<(std::sync::Arc<ParShared>, usize)>> =
        const { std::cell::RefCell::new(None) };
}

fn par_worker() -> Option<(std::sync::Arc<ParShared>, usize)> {
    PAR_WORKER.try_with(|w| w.borrow().clone()).ok().flatten()
}

/// A trap on a `par_map` worker thread must not be reported by that thread:
/// several workers can trap, in any order, and with `panic=abort` the first to
/// return from the panic hook ends the process. The hook therefore parks a
/// trapping worker; the parent picks the trap of the lowest item index, which
/// is the one a sequential `map` would have hit, and reports only that one.
fn install_par_hook() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let prev = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| match par_worker() {
            Some((shared, me)) => {
                let msg = match info.payload_as_str() {
                    Some(s) => s.to_string(),
                    None => "Box<dyn Any>".to_string(),
                };
                let at = match info.location() {
                    Some(l) => format!("{}:{}:{}", l.file(), l.line(), l.column()),
                    None => "<unknown>".to_string(),
                };
                shared.trap_and_wait(me, msg, at);
            }
            None => prev(info),
        }));
    });
}

/// Marks a chunk as trapped if its thread ends without finishing and without
/// having gone through the hook, so the parent never waits for it forever.
struct ChunkGuard {
    shared: std::sync::Arc<ParShared>,
    me: usize,
}

impl Drop for ChunkGuard {
    fn drop(&mut self) {
        let mut st = self.shared.lock();
        if !st.done[self.me] && st.trap[self.me].is_none() {
            st.trap[self.me] = Some(("a par_map task ended abnormally".to_string(), "<unknown>".to_string()));
        }
        drop(st);
        self.shared.changed.notify_all();
    }
}

/// Apply `f` to every item in parallel and return the results **in input order**.
/// The only concurrency in Argot. `F: Sync` means a task can capture only data and
/// `Sync` (read-only) capabilities; `rustc` rejects anything else.
///
/// Traps are schedule-independent too: if tasks trap, the call traps with the
/// trap of the lowest-index failing item, after every item before it has
/// finished, exactly as a sequential `map` would. One record is printed, by the
/// outermost `par_map`, with no thread id in it.
pub fn par_map<T, R, F>(items: &[T], f: F) -> Vec<R>
where
    T: Sync,
    R: Send,
    F: Fn(&T) -> R + Sync,
{
    const WORKERS: usize = 4;
    if items.len() <= 1 {
        return items.iter().map(|x| f(x)).collect();
    }
    install_par_hook();
    let chunk = items.len().div_ceil(WORKERS);
    let n = items.len().div_ceil(chunk);
    let f = &f;
    let shared = std::sync::Arc::new(ParShared {
        state: std::sync::Mutex::new(ParState {
            done: vec![false; n],
            trap: vec![None; n],
            released: None,
            released_all: false,
        }),
        changed: std::sync::Condvar::new(),
    });
    let mut out: Vec<R> = Vec::with_capacity(items.len());
    std::thread::scope(|s| {
        let mut handles: Vec<Option<std::thread::ScopedJoinHandle<'_, Vec<R>>>> = items
            .chunks(chunk)
            .enumerate()
            .map(|(me, part)| {
                let shared = shared.clone();
                Some(s.spawn(move || {
                    PAR_WORKER.with(|w| *w.borrow_mut() = Some((shared.clone(), me)));
                    let guard = ChunkGuard { shared, me };
                    let part: Vec<R> = part.iter().map(|x| f(x)).collect();
                    guard.shared.lock().done[me] = true;
                    drop(guard);
                    part
                }))
            })
            .collect();

        // The first chunk, in input order, that trapped. Chunks before it have
        // finished; a chunk runs its items in order, so its first trap is the
        // trap of the lowest failing index.
        let mut first: Option<(usize, String, String)> = None;
        {
            let mut st = shared.lock();
            'chunks: for i in 0..n {
                loop {
                    if st.done[i] {
                        break;
                    }
                    if let Some((msg, at)) = st.trap[i].clone() {
                        first = Some((i, msg, at));
                        break 'chunks;
                    }
                    st = shared.changed.wait(st).unwrap_or_else(|e| e.into_inner());
                }
            }
        }
        let Some((i, msg, at)) = first else {
            for h in handles.iter_mut() {
                match h.take().map(|h| h.join()) {
                    Some(Ok(part)) => out.extend(part),
                    Some(Err(payload)) => std::panic::resume_unwind(payload),
                    None => {}
                }
            }
            return;
        };
        match par_worker() {
            // Nested: this call's trap is a trap of the enclosing call's task.
            // Whether it is *the* trap is the enclosing call's decision.
            Some((outer, me)) => outer.trap_and_wait(me, msg.clone(), at),
            // Outermost: this is the trap of the program. One canonical record.
            None => {
                eprintln!("\nthread 'par_map' panicked at {}:\n{}", at, msg);
            }
        }
        // Let the chosen worker out of the hook. With `panic=abort` the process
        // ends there. Otherwise it unwinds; then the others may go, unreported.
        shared.lock().released = Some(i);
        shared.changed.notify_all();
        let payload = handles[i].take().and_then(|h| h.join().err());
        shared.lock().released_all = true;
        shared.changed.notify_all();
        for h in handles.iter_mut() {
            if let Some(h) = h.take() {
                let _ = h.join();
            }
        }
        std::panic::resume_unwind(payload.unwrap_or_else(|| Box::new(msg)));
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn par_map_preserves_order() {
        let xs: Vec<u64> = (0..1000).collect();
        let ys = par_map(&xs, |x| x * 2);
        assert_eq!(ys, xs.iter().map(|x| x * 2).collect::<Vec<_>>());
        assert_eq!(par_map(&[] as &[u64], |x| *x), Vec::<u64>::new());
        assert_eq!(par_map(&[7u64], |x| *x + 1), vec![8]);
    }

    fn trap_message(xs: &[u64], f: impl Fn(&u64) -> u64 + Sync) -> String {
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| par_map(xs, f)));
        let payload = r.expect_err("par_map should trap");
        match payload.downcast_ref::<String>() {
            Some(s) => s.clone(),
            None => payload.downcast_ref::<&str>().map(|s| s.to_string()).unwrap_or_default(),
        }
    }

    #[test]
    fn par_map_trap_is_the_lowest_failing_index() {
        let xs: Vec<u64> = (0..64).collect();
        for _ in 0..50 {
            let m = trap_message(&xs, |x| if *x >= 16 { panic!("task {} failed", x) } else { *x });
            assert_eq!(m, "task 16 failed");
            // the first chunk is slow, later chunks trap at once
            let m = trap_message(&xs, |x| {
                if *x == 3 {
                    std::thread::sleep(std::time::Duration::from_millis(2));
                }
                if *x == 9 || *x >= 20 { panic!("task {} failed", x) } else { *x }
            });
            assert_eq!(m, "task 9 failed");
        }
    }

    #[test]
    fn nested_par_map_trap_is_the_lowest_failing_index() {
        let xs: Vec<u64> = (0..16).collect();
        for _ in 0..50 {
            let m = trap_message(&xs, |x| {
                let ys: Vec<u64> = (0..8).collect();
                let inner = par_map(&ys, |y| if *x >= 4 && *y >= 2 { panic!("task {}.{} failed", x, y) } else { *y });
                inner.len() as u64
            });
            assert_eq!(m, "task 4.2 failed");
        }
    }

    #[test]
    fn dir_and_read_only_view_share_state() {
        let r = root();
        r.dir.write("a", "hello").unwrap();
        let ro = r.dir.read_only();
        assert_eq!(ro.read_to_string("a").unwrap(), "hello");
        assert_eq!(ro.read_to_string("b"), Err(IoError::NotFound("b".to_string())));
        assert_eq!(r.dir.list(), vec!["a".to_string()]);
    }

    #[test]
    fn par_map_can_capture_dir_read() {
        let r = root();
        r.dir.write("a", "1").unwrap();
        r.dir.write("b", "22").unwrap();
        let ro = r.dir.read_only();
        let names = vec!["a".to_string(), "b".to_string()];
        let lens = par_map(&names, |n| ro.read_to_string(n).map(|t| t.len()));
        assert_eq!(lens, vec![Ok(1), Ok(2)]);
    }

    struct Auth;
    fn length(s: &String) -> usize {
        s.len()
    }

    #[test]
    fn secret_map_and_declassify() {
        let r = root();
        let s: Secret<String, Auth> = Secret::new("hunter2".to_string());
        let n = s.map(length);
        assert_eq!(n.declassify(&r.declass::<Auth>()), 7);
    }

    #[test]
    fn table_and_clock_and_net() {
        let r = root();
        let mut t: Table<u64, String> = r.table();
        t.insert(1, "x".to_string());
        assert_eq!(t.len(), 1);
        let ro = t.into_read();
        assert_eq!(ro.get(&1), Some(&"x".to_string()));
        assert_eq!((r.clock.now(), r.clock.now()), (0, 1));
        r.net.send("h", b"abc").unwrap();
        assert_eq!(r.net.sent(), vec![("h".to_string(), b"abc".to_vec())]);
    }

    #[test]
    fn untrusted_parse() {
        fn p(b: &[u8]) -> Option<u8> {
            b.first().copied()
        }
        assert_eq!(Untrusted::new(vec![9u8]).parse(p), Some(9));
    }
}
