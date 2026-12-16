
use crate::lhm;
use crate::{Reading, Source};
use mere_json::Value;
use std::path::Path;

pub struct Snapshot {
    pub time: String,
    pub readings: Vec<Reading>,
}

pub fn parse_line(line: &str) -> Result<Snapshot, String> {
    let object = mere_json::parse(line)?;
    let time = object.get("t").and_then(Value::as_str).ok_or("no \"t\" string")?;
    let data = object.get("data").ok_or("no \"data\"")?;
    Ok(Snapshot { time: time.to_string(), readings: lhm::readings(data) })
}

pub fn snapshots(text: &str) -> Result<Vec<Snapshot>, String> {
    let mut out = Vec::new();
    let complete = match text.rfind('\n') {
        Some(end) => &text[..end],
        None => return Ok(out),
    };
    for (index, line) in complete.split('\n').enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        out.push(parse_line(line).map_err(|e| format!("line {}: {e}", index + 1))?);
    }
    Ok(out)
}

pub struct Replay {
    snapshots: std::vec::IntoIter<Snapshot>,
}

impl Replay {
    pub fn new(snapshots: Vec<Snapshot>) -> Replay {
        Replay { snapshots: snapshots.into_iter() }
    }
}

impl Source for Replay {
    fn read(&mut self) -> Result<Vec<Reading>, String> {
        self.snapshots.next().map(|s| s.readings).ok_or_else(|| "end of trace".to_string())
    }
}

pub fn read(path: &Path) -> Result<Vec<Snapshot>, String> {
    let mut bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    bytes.truncate(bytes.iter().rposition(|&b| b == b'\n').map_or(0, |end| end + 1));
    let text = String::from_utf8(bytes).map_err(|_| format!("{}: not UTF-8", path.display()))?;
    snapshots(&text)
}

pub fn open(path: &Path) -> Result<Replay, String> {
    read(path).map(Replay::new)
}
