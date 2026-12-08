//! The one hub every runtime observation goes through. Sinks plug onto it and run on its worker thread; the
//! hub keeps nothing back and a sink decides what it shows. Wire the sinks first thing in `main`, before
//! anything that can observe, and hold `flush_on_drop` so that what is still queued at exit is written.

mod file;
mod hub;
mod mask;

pub use file::jsonl_sink;
pub use hub::Hub;
use std::fmt;
use std::sync::OnceLock;

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Debug,
    Info,
    Warn,
    Error,
}

/// One observation, owned: the hub hands it to every sink on its worker thread.
#[derive(Clone, Debug, PartialEq)]
pub struct Record {
    /// Unix milliseconds, from the hub's clock.
    pub time: i64,
    pub level: Level,
    /// Which part of the program speaks, as `crate::module`.
    pub source: String,
    /// Already formatted, the profile folder masked.
    pub message: String,
}

/// The process's hub, made at first use.
pub fn hub() -> &'static Hub {
    static HUB: OnceLock<Hub> = OnceLock::new();
    HUB.get_or_init(Hub::new)
}

pub fn add_sink(sink: impl Fn(&Record) + Send + Sync + 'static) {
    hub().add_sink(sink)
}

pub fn emit(level: Level, source: &str, message: fmt::Arguments) {
    hub().emit(level, source, message)
}

pub fn flush() {
    hub().flush()
}

/// Flushes the process's hub when dropped.
pub struct FlushGuard(());

impl Drop for FlushGuard {
    fn drop(&mut self) {
        flush();
    }
}

/// `let _log = mere_log::flush_on_drop();` first in `main`.
pub fn flush_on_drop() -> FlushGuard {
    FlushGuard(())
}

/// Sends a panic to the hub as an `Error` record, flushes, then runs the hook that was there before.
pub fn install_panic_hook() {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let (file, line) = info.location().map_or(("?", 0), |l| (l.file(), l.line()));
        let text = match info.payload().downcast_ref::<&str>() {
            Some(s) => s.to_string(),
            None => info.payload().downcast_ref::<String>().cloned().unwrap_or_default(),
        };
        emit(Level::Error, "panic", format_args!("panic at {file}:{line}: {text}"));
        flush();
        before(info);
    }));
}

/// A sink writing one line a record to standard error. A program without a console loses them, so a
/// windowed program plugs a file sink instead.
pub fn stderr_sink(min: Level) -> impl Fn(&Record) + Send + Sync {
    move |r: &Record| {
        if r.level >= min {
            eprintln!("{:?} {}: {}", r.level, r.source, r.message);
        }
    }
}

#[macro_export]
macro_rules! observe {
    ($level:ident, $($arg:tt)+) => {
        $crate::emit($crate::Level::$level, module_path!(), format_args!($($arg)+))
    };
}
