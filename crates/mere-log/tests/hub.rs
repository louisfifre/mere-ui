use mere_log::{Hub, Level, Record};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};

fn collect(hub: &Hub) -> Arc<Mutex<Vec<Record>>> {
    let got = Arc::new(Mutex::new(Vec::new()));
    let g = got.clone();
    hub.add_sink(move |r| g.lock().unwrap().push(r.clone()));
    got
}

fn messages(hub: &Hub, home: Option<&str>, text: &str) -> String {
    let _ = hub;
    let h = Hub::with_clock_and_home(|| 0, home);
    let got = collect(&h);
    h.emit(Level::Info, "t", format_args!("{text}"));
    h.flush();
    let first = got.lock().unwrap().remove(0);
    first.message
}

#[test]
fn a_record_carries_time_level_source_message() {
    let h = Hub::with_clock_and_home(|| 1234, None);
    let got = collect(&h);
    h.emit(Level::Warn, "a::b", format_args!("x={}", 5));
    h.flush();
    let want = Record { time: 1234, level: Level::Warn, source: "a::b".into(), message: "x=5".into() };
    assert_eq!(*got.lock().unwrap(), vec![want]);
}

#[test]
fn the_home_folder_is_masked() {
    let h = Hub::with_clock(|| 0);
    let home = r"C:\Code\home";
    assert_eq!(messages(&h, Some(home), r"open C:\Code\home\x and C:/Code/home/y"), r"open ~\x and ~/y");
    assert_eq!(messages(&h, Some(home), r"C:\Code\HOME\z"), r"~\z");
    assert_eq!(messages(&h, None, r"C:\Code\home"), r"C:\Code\home");
    assert_eq!(messages(&h, Some(""), "plain"), "plain");
}

#[test]
fn records_arrive_in_order() {
    let step = AtomicI64::new(0);
    let h = Hub::with_clock_and_home(move || step.fetch_add(1, Ordering::Relaxed), None);
    let got = collect(&h);
    for i in 0..10_000 {
        h.emit(Level::Info, "t", format_args!("{i}"));
        // The queue holds 4096: pace the producer so that this test measures order, not loss.
        if i % 1000 == 999 {
            h.flush();
        }
    }
    h.flush();
    assert_eq!(h.lost(), 0);
    let got = got.lock().unwrap();
    assert_eq!(got.len(), 10_000);
    assert!(got.iter().enumerate().all(|(i, r)| r.message == i.to_string() && r.time == i as i64));
}

#[test]
fn a_full_queue_loses_and_says_so() {
    let h = Hub::with_clock_and_home(|| 0, None);
    let (release, held) = channel::<()>();
    let held = Mutex::new(held);
    let got = Arc::new(Mutex::new(Vec::new()));
    let g = got.clone();
    h.add_sink(move |r| {
        if r.message == "first" {
            let _ = held.lock().unwrap().recv();
        }
        g.lock().unwrap().push(r.clone());
    });
    h.emit(Level::Info, "t", format_args!("first"));
    for i in 0..5000 {
        h.emit(Level::Info, "t", format_args!("{i}"));
    }
    let lost = h.lost();
    assert!(lost > 0);
    release.send(()).unwrap();
    h.flush();
    let got = got.lock().unwrap();
    let warn = got.iter().find(|r| r.source == "mere_log").expect("a warning");
    assert_eq!(warn.level, Level::Warn);
    assert_eq!(warn.message, format!("{lost} records lost: the queue was full"));
}

#[test]
fn flush_inside_a_sink_returns() {
    let h = Arc::new(Hub::with_clock_and_home(|| 0, None));
    let (tx, rx) = channel();
    let tx = Mutex::new(tx);
    let inner = h.clone();
    h.add_sink(move |_| {
        inner.flush();
        tx.lock().unwrap().send(()).unwrap();
    });
    h.emit(Level::Info, "t", format_args!("x"));
    rx.recv_timeout(std::time::Duration::from_secs(5)).expect("the sink got past its flush");
}
