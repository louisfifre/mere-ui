//! The rotating JSON Lines file sink.

use crate::{Level, Record};
use mere_json::Value;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

struct State {
    file: Option<File>,
    size: u64,
}

fn old(dir: &Path, name: &str, n: u32) -> PathBuf {
    dir.join(format!("{name}.{n}.jsonl"))
}

fn open(path: &Path) -> std::io::Result<(File, u64)> {
    let file = OpenOptions::new().create(true).append(true).open(path)?;
    let size = file.metadata()?.len();
    Ok((file, size))
}

/// A sink appending one JSON object a record to `DIR/NAME.jsonl`, rotated when the next line would pass
/// `max_bytes`: NAME.jsonl becomes NAME.1.jsonl, NAME.1 becomes NAME.2 ... up to `keep` old files, the oldest
/// dropped. The time is written in UTC: the hub cannot know the local offset without asking the system.
pub fn jsonl_sink(
    dir: &Path,
    name: &str,
    min: Level,
    max_bytes: u64,
    keep: u32,
) -> std::io::Result<impl Fn(&Record) + Send + Sync + use<>> {
    fs::create_dir_all(dir)?;
    let (dir, name) = (dir.to_path_buf(), name.to_string());
    let current = dir.join(format!("{name}.jsonl"));
    let (file, size) = open(&current)?;
    let state = Mutex::new(State { file: Some(file), size });
    Ok(move |r: &Record| {
        if r.level < min {
            return;
        }
        let text = |s: &str| Value::String(s.to_string());
        let level = match r.level {
            Level::Debug => "debug",
            Level::Info => "info",
            Level::Warn => "warn",
            Level::Error => "error",
        };
        let object = Value::Object(vec![
            ("time".into(), Value::String(mere_time::iso(mere_time::Utc(r.time), mere_time::Offset::UTC))),
            ("level".into(), text(level)),
            ("source".into(), text(&r.source)),
            ("message".into(), text(&r.message)),
        ]);
        let mut line = String::new();
        mere_json::write_into(&mut line, &object);
        line.push('\n');
        let len = line.len() as u64;
        let mut st = state.lock().unwrap_or_else(|e| e.into_inner());
        if st.size > 0 && st.size + len > max_bytes {
            st.file = None;
            if keep == 0 {
                let _ = fs::remove_file(&current);
            } else {
                let _ = fs::remove_file(old(&dir, &name, keep));
                for n in (1..keep).rev() {
                    let _ = fs::rename(old(&dir, &name, n), old(&dir, &name, n + 1));
                }
                let _ = fs::rename(&current, old(&dir, &name, 1));
            }
            st.size = 0;
        }
        if st.file.is_none() {
            match open(&current) {
                Ok((f, s)) => {
                    st.file = Some(f);
                    st.size = s;
                }
                Err(_) => return,
            }
        }
        // An error is not reported through the hub, which would write it again: the record is dropped.
        let ok = st.file.as_mut().is_some_and(|f| f.write_all(line.as_bytes()).is_ok());
        if ok {
            st.size += len;
        } else {
            st.file = None;
        }
    })
}
