use mere_log::{Hub, Level, jsonl_sink};
use std::path::PathBuf;

fn fresh(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mere-log-test-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn lines(path: &std::path::Path) -> Vec<mere_json::Value> {
    std::fs::read_to_string(path).unwrap().lines().map(|l| mere_json::parse(l).unwrap()).collect()
}

#[test]
fn lines_parse_and_filter() {
    let dir = fresh("lines");
    let h = Hub::with_clock_and_home(|| 1_796_745_272_123, None);
    h.add_sink(jsonl_sink(&dir, "app", Level::Info, 1 << 20, 3).unwrap());
    h.emit(Level::Debug, "s", format_args!("hidden"));
    h.emit(Level::Error, "s", format_args!("say \"hi\"\n"));
    h.flush();
    let v = lines(&dir.join("app.jsonl"));
    assert_eq!(v.len(), 1);
    assert_eq!(v[0].get("level").unwrap().as_str(), Some("error"));
    assert_eq!(v[0].get("source").unwrap().as_str(), Some("s"));
    assert_eq!(v[0].get("message").unwrap().as_str(), Some("say \"hi\"\n"));
    let (t, _) = mere_time::parse_iso(v[0].get("time").unwrap().as_str().unwrap()).unwrap();
    assert_eq!(t.0, 1_796_745_272_123);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn rotation_keeps_a_few_files() {
    let dir = fresh("rotate");
    let h = Hub::with_clock_and_home(|| 0, None);
    h.add_sink(jsonl_sink(&dir, "app", Level::Debug, 200, 2).unwrap());
    for i in 0..40 {
        h.emit(Level::Info, "s", format_args!("record number {i}"));
    }
    h.flush();
    for f in ["app.jsonl", "app.1.jsonl", "app.2.jsonl"] {
        assert!(dir.join(f).exists(), "{f}");
        assert!(std::fs::metadata(dir.join(f)).unwrap().len() <= 200);
    }
    assert!(!dir.join("app.3.jsonl").exists());
    assert_eq!(lines(&dir.join("app.jsonl")).last().unwrap().get("message").unwrap().as_str(), Some("record number 39"));
    let _ = std::fs::remove_dir_all(&dir);
}
