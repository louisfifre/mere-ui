//! The hub: records are formatted, masked and stamped by the caller's thread, then handed through a bounded
//! queue to one worker thread that calls every sink in order. `emit` never waits.

use crate::{Level, Record, mask};
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Sender, SyncSender, sync_channel};
use std::sync::{Arc, Mutex};
use std::thread::ThreadId;

const QUEUE: usize = 4096;

type Sink = Box<dyn Fn(&Record) + Send + Sync>;
type Sinks = Arc<Mutex<Vec<Sink>>>;
type Clock = Arc<dyn Fn() -> i64 + Send + Sync>;

enum Msg {
    Record(Record),
    Flush(Sender<()>),
}

pub struct Hub {
    tx: SyncSender<Msg>,
    sinks: Sinks,
    lost: Arc<AtomicU64>,
    clock: Clock,
    home: Option<String>,
    worker: ThreadId,
}

fn system_clock() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(d) => d.as_millis() as i64,
        Err(e) => -(e.duration().as_millis() as i64),
    }
}

impl Hub {
    /// A hub on the system clock, masking the profile folder.
    pub fn new() -> Hub {
        Hub::with_clock(system_clock)
    }

    /// The same with a given clock, for tests.
    pub fn with_clock(clock: impl Fn() -> i64 + Send + Sync + 'static) -> Hub {
        Hub::with_clock_and_home(clock, mask::home_from_env().as_deref())
    }

    /// A given clock and a given profile folder (`None` masks nothing).
    pub fn with_clock_and_home(clock: impl Fn() -> i64 + Send + Sync + 'static, home: Option<&str>) -> Hub {
        let (tx, rx) = sync_channel::<Msg>(QUEUE);
        let sinks: Sinks = Arc::new(Mutex::new(Vec::new()));
        let lost = Arc::new(AtomicU64::new(0));
        let clock: Clock = Arc::new(clock);
        let (s, l, c) = (sinks.clone(), lost.clone(), clock.clone());
        let handle = std::thread::Builder::new()
            .name("mere-log".into())
            .spawn(move || {
                let mut said = 0;
                let deliver = |r: &Record| {
                    for sink in s.lock().unwrap_or_else(|e| e.into_inner()).iter() {
                        sink(r);
                    }
                };
                // The loop ends when the hub, and with it the only sender, is dropped.
                while let Ok(msg) = rx.recv() {
                    let now = l.load(Ordering::Relaxed);
                    if now > said {
                        let message = format!("{} records lost: the queue was full", now - said);
                        said = now;
                        deliver(&Record { time: c(), level: Level::Warn, source: "mere_log".into(), message });
                    }
                    match msg {
                        Msg::Record(r) => deliver(&r),
                        Msg::Flush(done) => {
                            let _ = done.send(());
                        }
                    }
                }
            })
            .expect("the log worker thread");
        Hub { tx, sinks, lost, clock, home: home.map(str::to_string), worker: handle.thread().id() }
    }

    /// A sink added after a record was emitted may or may not see it.
    pub fn add_sink(&self, sink: impl Fn(&Record) + Send + Sync + 'static) {
        self.sinks.lock().unwrap_or_else(|e| e.into_inner()).push(Box::new(sink));
    }

    pub fn emit(&self, level: Level, source: &str, message: fmt::Arguments) {
        let mut message = message.to_string();
        if let Some(home) = &self.home {
            message = mask::mask(&message, home);
        }
        let record = Record { time: (self.clock)(), level, source: source.to_string(), message };
        if self.tx.try_send(Msg::Record(record)).is_err() {
            self.lost.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Waits until every record emitted before the call has reached every sink. From a sink (the worker
    /// itself) it returns at once, since waiting would never end.
    pub fn flush(&self) {
        if std::thread::current().id() == self.worker {
            return;
        }
        let (done, wait) = std::sync::mpsc::channel();
        if self.tx.send(Msg::Flush(done)).is_ok() {
            let _ = wait.recv();
        }
    }

    /// How many records the full queue refused since the hub started.
    pub fn lost(&self) -> u64 {
        self.lost.load(Ordering::Relaxed)
    }
}

impl Default for Hub {
    fn default() -> Hub {
        Hub::new()
    }
}
