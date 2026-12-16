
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

#[derive(Clone, Debug, PartialEq)]
pub struct Record {
    pub time: i64,
    pub level: Level,
    pub source: String,
    pub message: String,
}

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

pub struct FlushGuard(());

impl Drop for FlushGuard {
    fn drop(&mut self) {
        flush();
    }
}

pub fn flush_on_drop() -> FlushGuard {
    FlushGuard(())
}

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
