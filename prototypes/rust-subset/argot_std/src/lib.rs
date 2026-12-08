//! `argot_std`: the small trusted std of the Argot rust-subset dialect.
//!
//! * capabilities with the `Sync` split (`Dir`/`DirRead`, `Net`, `Clock`, `Console`,
//!   `Table`/`TableRead`), minted only by [`root`], which the checker allows only in `main`;
//! * sealed labels: [`Secret<T, P>`], [`Declass<P>`], [`Untrusted<T>`];
//! * [`par_map`], the only concurrency, order-preserving, requiring `F: Sync`;
//! * the no-op contract attributes.
//!
//! `Root::dir` is the real working directory of the process, confined to it;
//! the console is the real stdin / stdout / stderr; the exit status is the
//! [`Status`] that `main` returns. `Net`, `Clock` and `Table` are in-memory
//! mocks, and [`Root::mem_dir`] mints an in-memory `Dir` for hermetic tests.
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
        par_map, root, Clock, Console, Declass, Dir, DirRead, Exit, IoError, Net, Root, Secret,
        Status, Table, TableRead, Untrusted,
    };
    pub use std::collections::{BTreeMap, BTreeSet, VecDeque};
}

/// Makes a type `!Sync` (but still `Send`) without `unsafe`.
type NotSync = PhantomData<Cell<()>>;

/// Error type of the capability operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IoError {
    NotFound(String),
    /// The name is not a path this capability reaches: absolute, containing
    /// `.` / `..` / an empty component / a backslash / NUL, or resolving
    /// (through a symbolic link) to something outside the directory.
    Denied(String),
    Other(String),
}

impl std::fmt::Display for IoError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            IoError::NotFound(n) => write!(f, "not found: {}", n),
            IoError::Denied(n) => write!(f, "outside the directory capability: {}", n),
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

/// What a directory capability is backed by. Private: a program cannot name,
/// inspect or choose it except through [`root`] (the real working directory)
/// and [`Root::mem_dir`] (in-memory). Both give the same type, `Dir`, so the
/// effect labels (`fs.read`, `fs.write`), the `Sync` split and the name rules
/// are the same whichever backend is behind it.
#[derive(Clone)]
enum Store {
    Mem(Files),
    /// The canonical (symlink-free, absolute) path of the root directory.
    Real(std::path::PathBuf),
    /// The working directory could not be resolved when the root was minted.
    Unavailable,
}

/// The lexical name rule, the same for every backend: a relative path of
/// plain components separated by `/`. No absolute path, no `.` or `..`, no
/// empty component (so no leading, trailing or doubled `/`), no backslash, no
/// NUL, nothing the platform reads as a drive or root prefix. The empty name
/// names no file (`NotFound`).
fn components(name: &str) -> Result<Vec<&str>, IoError> {
    if name.is_empty() {
        return Err(IoError::NotFound(String::new()));
    }
    let denied = || IoError::Denied(name.to_string());
    if name.contains('\0') || name.contains('\\') {
        return Err(denied());
    }
    let parts: Vec<&str> = name.split('/').collect();
    for part in &parts {
        if part.is_empty() || *part == "." || *part == ".." {
            return Err(denied());
        }
        let mut cs = std::path::Path::new(part).components();
        match (cs.next(), cs.next()) {
            (Some(std::path::Component::Normal(c)), None) if c.to_str() == Some(*part) => {}
            _ => return Err(denied()),
        }
    }
    Ok(parts)
}

fn io_err(name: &str, e: &std::io::Error) -> IoError {
    match e.kind() {
        std::io::ErrorKind::NotFound => IoError::NotFound(name.to_string()),
        k => IoError::Other(format!("{}: {}", name, k)),
    }
}

impl Store {
    fn real_at(dir: &std::path::Path) -> Store {
        match std::fs::canonicalize(dir) {
            Ok(p) if p.is_dir() => Store::Real(p),
            _ => Store::Unavailable,
        }
    }

    /// Walk `comps` from `start`, one component at a time, and return the path
    /// they name. `start` is the root or a real directory inside it.
    ///
    /// Nothing outside the root is ever looked at. Every step examines one
    /// entry of a real (link-free) directory inside the root. A symbolic link
    /// is read, not followed by the OS: its target is spliced into the
    /// remaining components. The walk stops with `Denied` at the first link
    /// whose target leaves the root, on the text of the link alone: an
    /// absolute target that does not spell a path under the root, or a `..`
    /// that would step above it. Whether anything exists behind such a link is
    /// never asked, so the error cannot depend on the file system outside the
    /// root. `NotFound` and `Other` are therefore always about an entry inside.
    ///
    /// The result is a link-free path inside the root: an existing entry, or
    /// (only for the last component) a regular file or a directory.
    fn walk(
        root: &std::path::Path,
        start: &std::path::Path,
        comps: &[&str],
        name: &str,
    ) -> Result<std::path::PathBuf, IoError> {
        use std::path::Component;
        let denied = || IoError::Denied(name.to_string());
        let mut todo: std::collections::VecDeque<std::ffi::OsString> =
            comps.iter().map(std::ffi::OsString::from).collect();
        let mut cur = start.to_path_buf();
        // Links followed so far. A cycle of links ends here, like ELOOP.
        let mut links = 0u32;
        while let Some(c) = todo.pop_front() {
            if c == "." {
                continue;
            }
            if c == ".." {
                // `cur` is link-free, so its parent is the lexical one.
                if cur == root || !cur.pop() || !cur.starts_with(root) {
                    return Err(denied());
                }
                continue;
            }
            let next = cur.join(&c);
            let meta = std::fs::symlink_metadata(&next).map_err(|e| io_err(name, &e))?;
            if meta.file_type().is_symlink() {
                links += 1;
                if links > 40 {
                    return Err(IoError::Other(format!("{}: too many symbolic links", name)));
                }
                let target = std::fs::read_link(&next).map_err(|e| io_err(name, &e))?;
                // An absolute target must spell a path under the (canonical)
                // root; the walk then continues from the root. One that gets
                // there through other links outside the root is refused: to
                // find out, something outside would have to be examined.
                let rel = if target.has_root() {
                    match target.strip_prefix(root) {
                        Ok(rel) => {
                            cur = root.to_path_buf();
                            rel.to_path_buf()
                        }
                        Err(_) => return Err(denied()),
                    }
                } else {
                    target
                };
                let mut spliced: Vec<std::ffi::OsString> = Vec::new();
                for part in rel.components() {
                    match part {
                        Component::Normal(p) => spliced.push(p.to_os_string()),
                        Component::CurDir => {}
                        Component::ParentDir => spliced.push(std::ffi::OsString::from("..")),
                        Component::RootDir | Component::Prefix(_) => return Err(denied()),
                    }
                }
                for part in spliced.into_iter().rev() {
                    todo.push_front(part);
                }
            } else if meta.is_dir() || todo.is_empty() {
                cur = next;
            } else {
                return Err(IoError::Other(format!("{}: not a directory", name)));
            }
        }
        Ok(cur)
    }

    /// The real directory that holds `name`'s last component, and that
    /// component. Links on the way are resolved inside the root (see `walk`).
    fn parent_of(root: &std::path::Path, name: &str) -> Result<(std::path::PathBuf, String), IoError> {
        let parts = components(name)?;
        let (leaf, dirs) = match parts.split_last() {
            Some(x) => x,
            None => return Err(IoError::NotFound(name.to_string())),
        };
        let dir = Store::walk(root, root, dirs, name)?;
        if !dir.is_dir() {
            return Err(IoError::Other(format!("{}: not a directory", name)));
        }
        Ok((dir, leaf.to_string()))
    }

    /// The link-free path of an existing entry inside the root.
    fn existing(root: &std::path::Path, name: &str) -> Result<std::path::PathBuf, IoError> {
        let parts = components(name)?;
        Store::walk(root, root, &parts, name)
    }

    fn read_to_string(&self, name: &str) -> Result<String, IoError> {
        match self {
            Store::Mem(files) => {
                components(name)?;
                lock(files).get(name).cloned().ok_or_else(|| IoError::NotFound(name.to_string()))
            }
            Store::Real(root) => {
                let full = Store::existing(root, name)?;
                std::fs::read_to_string(full).map_err(|e| io_err(name, &e))
            }
            Store::Unavailable => Err(IoError::Other("no working directory".to_string())),
        }
    }

    fn write(&self, name: &str, text: &str) -> Result<(), IoError> {
        match self {
            Store::Mem(files) => {
                components(name)?;
                lock(files).insert(name.to_string(), text.to_string());
                Ok(())
            }
            Store::Real(root) => {
                let (dir, leaf) = Store::parent_of(root, name)?;
                let mut full = dir.join(&leaf);
                // An existing last component that is a symbolic link is
                // followed only if it resolves, inside the root, to an
                // existing entry; a dangling link is refused (writing would
                // create its target), and so is one that leaves the root.
                if let Ok(meta) = std::fs::symlink_metadata(&full) {
                    if meta.file_type().is_symlink() {
                        full = match Store::walk(root, &dir, &[leaf.as_str()], name) {
                            Ok(p) => p,
                            Err(_) => return Err(IoError::Denied(name.to_string())),
                        };
                    }
                }
                std::fs::write(full, text).map_err(|e| io_err(name, &e))
            }
            Store::Unavailable => Err(IoError::Other("no working directory".to_string())),
        }
    }

    fn remove(&self, name: &str) -> Result<(), IoError> {
        match self {
            Store::Mem(files) => {
                components(name)?;
                match lock(files).remove(name) {
                    Some(_) => Ok(()),
                    None => Err(IoError::NotFound(name.to_string())),
                }
            }
            Store::Real(root) => {
                // `remove_file` never follows a link in the last component: it
                // removes the entry itself, which is inside the root.
                let (dir, leaf) = Store::parent_of(root, name)?;
                std::fs::remove_file(dir.join(leaf)).map_err(|e| io_err(name, &e))
            }
            Store::Unavailable => Err(IoError::Other("no working directory".to_string())),
        }
    }

    /// Names of the files directly in the directory, sorted by bytes. For the
    /// real backend: entries that are regular files (through links only if
    /// they stay inside the root) and whose names are UTF-8; sub-directories
    /// are not listed. The order does not depend on the file system.
    fn list(&self) -> Vec<String> {
        match self {
            Store::Mem(files) => lock(files).keys().cloned().collect(),
            Store::Real(root) => {
                let mut names: Vec<String> = Vec::new();
                if let Ok(entries) = std::fs::read_dir(root) {
                    for entry in entries.flatten() {
                        let Ok(name) = entry.file_name().into_string() else { continue };
                        match Store::existing(root, &name) {
                            Ok(full) if full.is_file() => names.push(name),
                            _ => {}
                        }
                    }
                }
                names.sort();
                names
            }
            Store::Unavailable => Vec::new(),
        }
    }
}

/// Read/write directory capability. `!Sync`: a `par_map` task cannot capture
/// it. Effects: `fs.read`, `fs.write`.
///
/// `root().dir` is the working directory of the process at the time `root()`
/// was called, and nothing outside it: names are relative paths of plain
/// components (see [`IoError::Denied`]), and a name that goes through a
/// symbolic link whose target leaves the directory is refused with `Denied`
/// at that link, whatever is or is not behind it: no operation reads, writes
/// or reveals the existence of anything outside. [`Root::mem_dir`] gives an
/// in-memory directory with the same interface and the same effects.
pub struct Dir {
    store: Store,
    _not_sync: NotSync,
}

impl Dir {
    /// The whole file as text. effect: `fs.read`
    pub fn read_to_string(&self, name: &str) -> Result<String, IoError> {
        self.store.read_to_string(name)
    }
    /// Create or replace the file. Does not create directories. effect: `fs.write`
    pub fn write(&self, name: &str, text: &str) -> Result<(), IoError> {
        self.store.write(name, text)
    }
    /// effect: `fs.write`
    pub fn remove(&self, name: &str) -> Result<(), IoError> {
        self.store.remove(name)
    }
    /// Sorted names of the files directly in the directory. effect: `fs.read`
    pub fn list(&self) -> Vec<String> {
        self.store.list()
    }
    /// Attenuate to a read-only, `Sync` view of the same directory. No effect.
    pub fn read_only(&self) -> DirRead {
        DirRead { store: self.store.clone() }
    }
}

/// Read-only directory capability. `Sync`: `par_map` tasks may capture `&DirRead`.
/// Effect: `fs.read`. Same confinement as the [`Dir`] it was made from.
pub struct DirRead {
    store: Store,
}

impl DirRead {
    /// effect: `fs.read`
    pub fn read_to_string(&self, name: &str) -> Result<String, IoError> {
        self.store.read_to_string(name)
    }
    /// Sorted names of the files directly in the directory. effect: `fs.read`
    pub fn list(&self) -> Vec<String> {
        self.store.list()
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

/// Console capability: standard input, standard output and standard error of
/// the process. `!Sync`.
pub struct Console {
    _not_sync: NotSync,
}

impl Console {
    /// Write the line and a newline to standard output. effect: `console.write`
    pub fn println(&self, line: &str) {
        println!("{}", line);
    }
    /// Write the text to standard output as it is, with no newline added.
    /// The text is on standard output when the call returns: std keeps what
    /// follows the last newline in a buffer, and a trap (an abort) would end
    /// the process without writing it, so the buffer is flushed here.
    /// effect: `console.write`
    pub fn print(&self, text: &str) {
        use std::io::Write;
        print!("{}", text);
        // Same outcome as a failed `print!`: a trap, not silently lost output.
        if let Err(e) = std::io::stdout().flush() {
            panic!("failed printing to stdout: {}", e);
        }
    }
    /// Write the line and a newline to standard error. A failed write is
    /// ignored (it is not a trap). effect: `console.err`
    pub fn eprintln(&self, line: &str) {
        use std::io::Write;
        let mut err = std::io::stderr().lock();
        let _ = err.write_all(line.as_bytes());
        let _ = err.write_all(b"\n");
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
    /// Read one line from standard input exactly as it is, line terminator
    /// included (the last line of the input may have none); `None` at end of
    /// input, on a read error, or if the line is not UTF-8.
    /// effect: `console.read`
    pub fn read_line_raw(&self) -> Option<String> {
        let mut line = String::new();
        match std::io::stdin().read_line(&mut line) {
            Ok(0) | Err(_) => None,
            Ok(_) => Some(line),
        }
    }
    /// Read the rest of standard input as bytes, unchanged. On a read error,
    /// the bytes read before it. effect: `console.read`
    pub fn read_bytes(&self) -> Vec<u8> {
        use std::io::Read;
        let mut bytes = Vec::new();
        let _ = std::io::stdin().lock().read_to_end(&mut bytes);
        bytes
    }
}

/// Exit-status capability. `!Sync`. It never ends the process: it mints the
/// [`Status`] value that `fn main() -> Status` returns.
pub struct Exit {
    _not_sync: NotSync,
}

impl Exit {
    /// Status 0. effect: `proc.exit`
    pub fn ok(&self) -> Status {
        Status { code: 0, _local: PhantomData }
    }
    /// Status 1. effect: `proc.exit`
    pub fn fail(&self) -> Status {
        Status { code: 1, _local: PhantomData }
    }
    /// A chosen status, or `None` for a reserved one (see
    /// [`Exit::is_reserved`]). effect: `proc.exit`
    pub fn code(&self, code: u8) -> Option<Status> {
        if Exit::is_reserved(code) { None } else { Some(Status { code, _local: PhantomData }) }
    }
    /// Statuses a program may not choose, because they already mean something:
    /// 3 (`argot-rs run` refused the program), 101 (a trap in a build that
    /// unwinds), 126 and 127 (a shell could not run the command), and 128 to
    /// 255 (ended by a signal; 134 is a trap). No effect.
    pub fn is_reserved(code: u8) -> bool {
        code == 3 || code == 101 || code >= 126
    }
}

/// The exit status of the program: the value `fn main() -> Status` returns.
/// Minted only by [`Exit`]. It is inert data: making one does nothing, and it
/// takes effect only as the return value of `main`, after `main`'s body has
/// finished and its locals have been dropped. No constructor, no accessor, not
/// `Clone`, not `Send`, not `Sync`.
pub struct Status {
    code: u8,
    _local: PhantomData<*const ()>,
}

impl std::process::Termination for Status {
    fn report(self) -> std::process::ExitCode {
        std::process::ExitCode::from(self.code)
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
    pub exit: Exit,
    _sealed: (),
}

impl Root {
    /// Mint an empty table. effect: `root`
    pub fn table<K: Ord, V>(&self) -> Table<K, V> {
        Table { rows: BTreeMap::new(), _not_sync: PhantomData }
    }
    /// Mint an empty in-memory directory, not connected to any file system and
    /// to no other `Dir`. For tests and scratch space. It is a `Dir` like any
    /// other: same methods, same effects, `!Sync`. effect: `root`
    pub fn mem_dir(&self) -> Dir {
        Dir { store: Store::Mem(Arc::new(Mutex::new(BTreeMap::new()))), _not_sync: PhantomData }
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
///
/// `dir` is the working directory of the process as it is at this call.
pub fn root() -> Root {
    let store = match std::env::current_dir() {
        Ok(cwd) => Store::real_at(&cwd),
        Err(_) => Store::Unavailable,
    };
    Root {
        dir: Dir { store, _not_sync: PhantomData },
        net: Net { outbox: Arc::new(Mutex::new(Vec::new())), _not_sync: PhantomData },
        clock: Clock { ticks: Cell::new(0) },
        console: Console { _not_sync: PhantomData },
        exit: Exit { _not_sync: PhantomData },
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
        let dir = r.mem_dir();
        dir.write("a", "hello").unwrap();
        let ro = dir.read_only();
        assert_eq!(ro.read_to_string("a").unwrap(), "hello");
        assert_eq!(ro.read_to_string("b"), Err(IoError::NotFound("b".to_string())));
        assert_eq!(dir.list(), vec!["a".to_string()]);
        // a second in-memory directory shares nothing with the first
        assert_eq!(r.mem_dir().list(), Vec::<String>::new());
    }

    /// A fresh directory under the system temp dir, removed on drop.
    struct Scratch(std::path::PathBuf);
    impl Scratch {
        fn new(tag: &str) -> Scratch {
            let p = std::env::temp_dir().join(format!("argot-std-test-{}-{}", std::process::id(), tag));
            let _ = std::fs::remove_dir_all(&p);
            std::fs::create_dir_all(p.join("root/sub")).unwrap();
            std::fs::write(p.join("outside.txt"), "outside").unwrap();
            Scratch(p)
        }
        fn dir(&self) -> Dir {
            Dir { store: Store::real_at(&self.0.join("root")), _not_sync: PhantomData }
        }
    }
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn denied(name: &str) -> IoError {
        IoError::Denied(name.to_string())
    }

    #[test]
    fn real_dir_reads_writes_lists_removes() {
        let s = Scratch::new("rw");
        let dir = s.dir();
        assert_eq!(dir.list(), Vec::<String>::new());
        dir.write("b.txt", "two").unwrap();
        dir.write("a.txt", "one").unwrap();
        dir.write("sub/c.txt", "three").unwrap();
        dir.write("a.txt", "uno").unwrap();
        assert_eq!(std::fs::read_to_string(s.0.join("root/a.txt")).unwrap(), "uno");
        assert_eq!(dir.read_to_string("a.txt").unwrap(), "uno");
        assert_eq!(dir.read_to_string("sub/c.txt").unwrap(), "three");
        // sorted, files of the directory itself only
        assert_eq!(dir.list(), vec!["a.txt".to_string(), "b.txt".to_string()]);
        let ro = dir.read_only();
        assert_eq!(ro.list(), dir.list());
        assert_eq!(ro.read_to_string("b.txt").unwrap(), "two");
        dir.remove("b.txt").unwrap();
        assert_eq!(dir.remove("b.txt"), Err(IoError::NotFound("b.txt".to_string())));
        assert_eq!(ro.read_to_string("b.txt"), Err(IoError::NotFound("b.txt".to_string())));
        assert_eq!(dir.read_to_string(""), Err(IoError::NotFound(String::new())));
        // no directories are created, and a directory is not a file
        assert_eq!(dir.write("nope/x.txt", "x"), Err(IoError::NotFound("nope/x.txt".to_string())));
        assert!(matches!(dir.read_to_string("sub"), Err(IoError::Other(_))));
        assert!(matches!(dir.write("sub", "x"), Err(IoError::Other(_))));
        std::fs::write(s.0.join("root/bin"), [0xff, 0xfe]).unwrap();
        assert!(matches!(dir.read_to_string("bin"), Err(IoError::Other(_))));
    }

    #[test]
    fn real_dir_refuses_names_that_leave_it() {
        let s = Scratch::new("names");
        let dir = s.dir();
        let ro = dir.read_only();
        let abs = s.0.join("outside.txt").to_string_lossy().to_string();
        for name in [
            "../outside.txt", "..", ".", "./a", "a/./b", "sub/../../outside.txt", "sub/..", "/etc/passwd", abs.as_str(),
            "a//b", "a/", "/", "sub\\..\\x", "a\0b", "sub/../a",
        ] {
            assert_eq!(dir.read_to_string(name), Err(denied(name)), "read {:?}", name);
            assert_eq!(ro.read_to_string(name), Err(denied(name)), "read-only read {:?}", name);
            assert_eq!(dir.write(name, "pwned"), Err(denied(name)), "write {:?}", name);
            assert_eq!(dir.remove(name), Err(denied(name)), "remove {:?}", name);
            // the in-memory backend has the same name rule
            let mem = root().mem_dir();
            assert_eq!(mem.write(name, "x"), Err(denied(name)), "mem write {:?}", name);
            assert_eq!(mem.read_to_string(name), Err(denied(name)), "mem read {:?}", name);
        }
        assert_eq!(std::fs::read_to_string(s.0.join("outside.txt")).unwrap(), "outside");
        assert_eq!(dir.list(), Vec::<String>::new());
    }

    #[cfg(unix)]
    #[test]
    fn real_dir_refuses_symlink_escapes() {
        use std::os::unix::fs::symlink;
        let s = Scratch::new("links");
        let root_dir = s.0.join("root");
        std::fs::write(root_dir.join("inside.txt"), "inside").unwrap();
        symlink(s.0.join("outside.txt"), root_dir.join("file_out")).unwrap();
        symlink("../outside.txt", root_dir.join("rel_out")).unwrap();
        symlink(&s.0, root_dir.join("dir_out")).unwrap();
        symlink(s.0.join("not-yet"), root_dir.join("dangling")).unwrap();
        symlink("inside.txt", root_dir.join("alias")).unwrap();
        symlink("sub", root_dir.join("sub_alias")).unwrap();
        let dir = s.dir();
        let ro = dir.read_only();
        for name in ["file_out", "rel_out", "dir_out/outside.txt"] {
            assert_eq!(dir.read_to_string(name), Err(denied(name)), "read {:?}", name);
            assert_eq!(ro.read_to_string(name), Err(denied(name)), "read-only read {:?}", name);
            assert_eq!(dir.write(name, "pwned"), Err(denied(name)), "write {:?}", name);
        }
        assert_eq!(dir.write("dir_out/new.txt", "pwned"), Err(denied("dir_out/new.txt")));
        assert_eq!(dir.remove("dir_out/outside.txt"), Err(denied("dir_out/outside.txt")));
        assert_eq!(dir.write("dangling", "pwned"), Err(denied("dangling")));
        // a link that leaves the root is Denied whether or not its target
        // exists: the error must not tell (it used to be NotFound here)
        assert_eq!(dir.read_to_string("dangling"), Err(denied("dangling")));
        assert_eq!(std::fs::read_to_string(s.0.join("outside.txt")).unwrap(), "outside");
        assert!(!s.0.join("not-yet").exists());
        assert!(!s.0.join("new.txt").exists());
        // links that stay inside are followed
        assert_eq!(dir.read_to_string("alias").unwrap(), "inside");
        dir.write("alias", "changed").unwrap();
        assert_eq!(dir.read_to_string("inside.txt").unwrap(), "changed");
        dir.write("sub_alias/x.txt", "x").unwrap();
        assert_eq!(ro.read_to_string("sub/x.txt").unwrap(), "x");
        // listing shows only what can be read; removing a link removes the link
        assert_eq!(dir.list(), vec!["alias".to_string(), "inside.txt".to_string()]);
        assert_eq!(ro.list(), dir.list());
        dir.remove("file_out").unwrap();
        assert_eq!(std::fs::read_to_string(s.0.join("outside.txt")).unwrap(), "outside");
        // a root that is itself reached through a link is still confined
        symlink(&root_dir, s.0.join("root_link")).unwrap();
        let via = Dir { store: Store::real_at(&s.0.join("root_link")), _not_sync: PhantomData };
        assert_eq!(via.read_to_string("inside.txt").unwrap(), "changed");
        assert_eq!(via.read_to_string("rel_out"), Err(denied("rel_out")));
    }

    /// What a program can observe of an operation: the error variant and its
    /// text, or success.
    fn seen<T>(r: Result<T, IoError>) -> String {
        match r {
            Ok(_) => "ok".to_string(),
            Err(e) => format!("{:?}", e),
        }
    }

    /// Every operation, through every kind of link that leaves the root, on a
    /// target that exists, one that does not, a directory, a file used as a
    /// directory: the outcome is `Denied` each time, so it carries no
    /// information about what is outside.
    #[cfg(unix)]
    #[test]
    fn real_dir_is_no_existence_oracle() {
        use std::os::unix::fs::symlink;
        let s = Scratch::new("oracle");
        let root_dir = s.0.join("root");
        std::fs::create_dir_all(s.0.join("secretdir/inner")).unwrap();
        std::fs::write(s.0.join("secretdir/file.txt"), "s").unwrap();
        symlink("..", root_dir.join("up")).unwrap();
        symlink("/", root_dir.join("rootlink")).unwrap();
        symlink(&s.0, root_dir.join("abs_up")).unwrap();
        symlink("../..", root_dir.join("sub/up2")).unwrap();
        symlink("../outside.txt", root_dir.join("to_present")).unwrap();
        symlink("../absent.txt", root_dir.join("to_absent")).unwrap();
        symlink(s.0.join("outside.txt"), root_dir.join("abs_present")).unwrap();
        symlink(s.0.join("absent.txt"), root_dir.join("abs_absent")).unwrap();
        // a chain: inside link -> inside link -> outside
        symlink("to_present", root_dir.join("chain_present")).unwrap();
        symlink("to_absent", root_dir.join("chain_absent")).unwrap();
        let dir = s.dir();
        let ro = dir.read_only();
        let names = [
            "up/secretdir/x", "up/secretdir/inner/x", "up/secretdir/file.txt/x", "up/secretdir/nope/x", "up/nope/x",
            "up/outside.txt", "up/absent.txt", "up/secretdir", "up/nope",
            "rootlink/etc/passwd", "rootlink/etc/passwd/x", "rootlink/etc/no_such_file/x", "rootlink/no_such_dir",
            "abs_up/outside.txt", "abs_up/absent.txt", "abs_up/secretdir/x", "abs_up/nope/x",
            "sub/up2/outside.txt", "sub/up2/absent.txt", "sub/up2/nope/x",
            "to_present", "to_absent", "abs_present", "abs_absent", "chain_present", "chain_absent",
            "to_present/x", "to_absent/x",
        ];
        for name in names {
            let want = format!("{:?}", denied(name));
            assert_eq!(seen(dir.read_to_string(name)), want, "read {:?}", name);
            assert_eq!(seen(ro.read_to_string(name)), want, "read-only read {:?}", name);
            assert_eq!(seen(dir.write(name, "pwned")), want, "write {:?}", name);
        }
        // `remove` acts on the entry itself, so only the directory part counts
        for name in names.iter().filter(|n| n.contains('/')) {
            assert_eq!(seen(dir.remove(name)), format!("{:?}", denied(name)), "remove {:?}", name);
        }
        assert_eq!(dir.list(), Vec::<String>::new());
        assert_eq!(std::fs::read_to_string(s.0.join("outside.txt")).unwrap(), "outside");
        assert_eq!(std::fs::read_to_string(s.0.join("secretdir/file.txt")).unwrap(), "s");
        assert!(!s.0.join("absent.txt").exists());
        assert!(!s.0.join("nope").exists());
        // inside the root the errors still tell what is there
        assert_eq!(dir.read_to_string("sub/none"), Err(IoError::NotFound("sub/none".to_string())));
        assert_eq!(dir.read_to_string("none/x"), Err(IoError::NotFound("none/x".to_string())));
        // links that come back, or stay, inside the root are followed: `..`
        // from a sub-directory, an absolute target spelled under the root, a
        // loop ends with an error
        std::fs::write(root_dir.join("inside.txt"), "inside").unwrap();
        symlink("../inside.txt", root_dir.join("sub/back")).unwrap();
        symlink("..", root_dir.join("sub/parent")).unwrap();
        let canon = std::fs::canonicalize(&root_dir).unwrap();
        symlink(canon.join("inside.txt"), root_dir.join("abs_in")).unwrap();
        symlink(canon.join("sub/../inside.txt"), root_dir.join("abs_in_dots")).unwrap();
        symlink(canon.join("sub/../../outside.txt"), root_dir.join("abs_dots_out")).unwrap();
        symlink("loop_b", root_dir.join("loop_a")).unwrap();
        symlink("loop_a", root_dir.join("loop_b")).unwrap();
        assert_eq!(dir.read_to_string("sub/back").unwrap(), "inside");
        assert_eq!(dir.read_to_string("sub/parent/inside.txt").unwrap(), "inside");
        assert_eq!(dir.read_to_string("sub/parent/sub/parent/sub/back").unwrap(), "inside");
        assert_eq!(dir.read_to_string("abs_in").unwrap(), "inside");
        assert_eq!(dir.read_to_string("abs_in_dots").unwrap(), "inside");
        assert_eq!(dir.read_to_string("abs_dots_out"), Err(denied("abs_dots_out")));
        assert_eq!(dir.read_to_string("sub/parent/sub/parent/up/outside.txt"), Err(denied("sub/parent/sub/parent/up/outside.txt")));
        assert!(matches!(dir.read_to_string("loop_a"), Err(IoError::Other(_))));
        assert_eq!(dir.write("loop_a", "x"), Err(denied("loop_a")));
        dir.write("sub/back", "changed").unwrap();
        assert_eq!(std::fs::read_to_string(root_dir.join("inside.txt")).unwrap(), "changed");
    }

    #[test]
    fn exit_status_reserved_codes() {
        use std::process::Termination;
        let r = root();
        for code in 0..=255u8 {
            let reserved = code == 3 || code == 101 || code >= 126;
            assert_eq!(Exit::is_reserved(code), reserved);
            match r.exit.code(code) {
                Some(s) => {
                    assert!(!reserved);
                    assert_eq!(s.report(), std::process::ExitCode::from(code));
                }
                None => assert!(reserved, "{}", code),
            }
        }
        assert_eq!(r.exit.ok().report(), std::process::ExitCode::SUCCESS);
        assert_eq!(r.exit.fail().report(), std::process::ExitCode::from(1));
    }

    #[test]
    fn par_map_can_capture_dir_read() {
        let r = root();
        let dir = r.mem_dir();
        dir.write("a", "1").unwrap();
        dir.write("b", "22").unwrap();
        let ro = dir.read_only();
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
