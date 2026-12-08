//! LibreHardwareMonitor's web server: its `data.json` tree read into readings.

use crate::{Kind, Reading, Source};
use mere_json::Value;
use mere_log::observe;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

pub fn readings(tree: &Value) -> Vec<Reading> {
    let mut out = Vec::new();
    walk(tree, "", &mut out);
    out
}

fn walk(node: &Value, hardware: &str, out: &mut Vec<Reading>) {
    let text = node.get("Text").and_then(Value::as_str).unwrap_or("");
    if let Some(id) = node.get("SensorId").and_then(Value::as_str) {
        out.push(reading(node, id, text, hardware));
        return;
    }
    // A group (Voltages, Temperatures...) has no HardwareId: its sensors keep the hardware above it.
    let hardware = if node.get("HardwareId").is_some() { text } else { hardware };
    if let Some(children) = node.get("Children").and_then(Value::as_array) {
        for child in children {
            walk(child, hardware, out);
        }
    }
}

fn reading(node: &Value, id: &str, name: &str, hardware: &str) -> Reading {
    let type_name = node.get("Type").and_then(Value::as_str).unwrap_or("");
    let (kind, scale) = match type_name {
        "Voltage" => (Kind::Voltage, 1.0),
        "Temperature" => (Kind::Temperature, 1.0),
        "Fan" => (Kind::Fan, 1.0),
        "Control" => (Kind::Control, 1.0),
        "Power" => (Kind::Power, 1.0),
        "Clock" => (Kind::Clock, 1.0),
        "Load" => (Kind::Load, 1.0),
        "Factor" => (Kind::Factor, 1.0),
        "Data" => (Kind::Data, 1.0),
        "Timing" => (Kind::Timing, 1.0),
        // LHM's units are binary: 1 GB is 1024 MB.
        "SmallData" => (Kind::Data, 1.0 / 1024.0),
        "Level" => (Kind::Level, 1.0),
        "Throughput" => (Kind::Throughput, 1.0),
        other => {
            observe!(Debug, "unknown sensor type {other:?} for {id}");
            (Kind::Other, 1.0)
        }
    };
    // RawValue, never Value: Value changes its unit with the magnitude (KB/s, MB/s).
    let value = node.get("RawValue").and_then(Value::as_str).and_then(number).map(|v| v * scale);
    Reading { id: id.to_string(), name: name.to_string(), hardware: hardware.to_string(), kind, value }
}

fn number(raw: &str) -> Option<f64> {
    let first = raw.trim().split(' ').next()?;
    // Some setups follow the system's culture and write a decimal comma.
    first.replace(',', ".").parse::<f64>().ok()
}

pub fn parse(text: &str) -> Result<Vec<Reading>, String> {
    mere_json::parse(text).map(|tree| readings(&tree)).map_err(String::from)
}

pub struct Server {
    pub addr: String,
}

impl Server {
    pub fn new(addr: impl Into<String>) -> Server {
        Server { addr: addr.into() }
    }

    fn fetch(&self) -> Result<Vec<Reading>, String> {
        let timeout = Duration::from_secs(2);
        let target = self
            .addr
            .to_socket_addrs()
            .map_err(|e| format!("{}: {e}", self.addr))?
            .next()
            .ok_or_else(|| format!("{}: no address", self.addr))?;
        let mut stream = TcpStream::connect_timeout(&target, timeout).map_err(|e| format!("connect {}: {e}", self.addr))?;
        stream.set_read_timeout(Some(timeout)).map_err(|e| e.to_string())?;
        stream.set_write_timeout(Some(timeout)).map_err(|e| e.to_string())?;
        // HTTP/1.0 so that the server never answers with a chunked body.
        let request = format!("GET /data.json HTTP/1.0\r\nHost: {}\r\nConnection: close\r\n\r\n", self.addr);
        stream.write_all(request.as_bytes()).map_err(|e| format!("send: {e}"))?;
        let mut bytes = Vec::new();
        stream.read_to_end(&mut bytes).map_err(|e| format!("read: {e}"))?;
        let text = String::from_utf8(bytes).map_err(|_| "response is not UTF-8".to_string())?;
        let status = text.lines().next().unwrap_or("");
        if status.split(' ').nth(1) != Some("200") {
            return Err(format!("unexpected status line {status:?}"));
        }
        let body = text.split_once("\r\n\r\n").ok_or("no end of headers")?.1;
        parse(body)
    }
}

impl Source for Server {
    fn read(&mut self) -> Result<Vec<Reading>, String> {
        let result = self.fetch();
        if let Err(e) = &result {
            observe!(Warn, "LHM read failed: {e}");
        }
        result
    }
}
