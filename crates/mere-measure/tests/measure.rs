use mere_measure::lhm::{self, Server};
use mere_measure::trace::{self, Replay};
use mere_measure::{Kind, Source};
use std::collections::{BTreeMap, HashSet};

const TREE: &str = r#"{
 "id":0,"Text":"Sensor","Min":"Min","Value":"Value","Max":"Max","ImageURL":"","Children":[
  {"id":1,"Text":"DESKTOP","Min":"","Value":"","Max":"","ImageURL":"computer.png","Children":[
   {"id":2,"Text":"Nuvoton NCT6797D","Min":"","Value":"","Max":"","ImageURL":"","HardwareId":"/lpc/nct6797d/0","Children":[
    {"id":3,"Text":"Voltages","Min":"","Value":"","Max":"","ImageURL":"","Children":[
     {"id":4,"Text":"Vcore","Min":"0.9 V","Value":"1.328 V","Max":"1.4 V","ImageURL":"","SensorId":"/lpc/nct6797d/0/voltage/0","Type":"Voltage","RawMin":"0.9 V","RawValue":"1.328 V","RawMax":"1.4 V","Children":[]},
     {"id":5,"Text":"\u002B3.3V","Min":"3.3 V","Value":"3.3 V","Max":"3.3 V","ImageURL":"","SensorId":"/lpc/nct6797d/0/voltage/1","Type":"Voltage","RawMin":"3.3 V","RawValue":"3.3 V","RawMax":"3.3 V","Children":[]}
    ]}
   ]},
   {"id":6,"Text":"Other Chip","Min":"","Value":"","Max":"","ImageURL":"","HardwareId":"/other/0","Children":[
    {"id":7,"Text":"CPU","Min":"","Value":"56.0 °C","Max":"","ImageURL":"","SensorId":"/other/0/temperature/0","Type":"Temperature","RawMin":"","RawValue":"56.0 °C","RawMax":"","Children":[]},
    {"id":8,"Text":"Fan #1","Min":"-","Value":"-","Max":"-","ImageURL":"","SensorId":"/other/0/fan/0","Type":"Fan","RawMin":" RPM","RawValue":" RPM","RawMax":" RPM","Children":[]},
    {"id":9,"Text":"Memory Used","Min":"","Value":"10.0 GB","Max":"","ImageURL":"","SensorId":"/other/0/smalldata/0","Type":"SmallData","RawMin":"","RawValue":"10240.0 MB","RawMax":"","Children":[]},
    {"id":10,"Text":"Download","Min":"","Value":"3.6 KB/s","Max":"","ImageURL":"","SensorId":"/other/0/throughput/0","Type":"Throughput","RawMin":"","RawValue":"3700.5 B/s","RawMax":"","Children":[]},
    {"id":11,"Text":"Ratio","Min":"","Value":"45.500","Max":"","ImageURL":"","SensorId":"/other/0/factor/0","Type":"Factor","RawMin":"","RawValue":"45.500","RawMax":"","Children":[]},
    {"id":12,"Text":"Strange","Min":"","Value":"1 q","Max":"","ImageURL":"","SensorId":"/other/0/strange/0","Type":"Strange","RawMin":"","RawValue":"1 q","RawMax":"","Children":[]}
   ]}
  ]}
 ]}"#;

#[test]
fn reads_the_tree_in_document_order() {
    let list = lhm::parse(TREE).unwrap();
    let ids: Vec<&str> = list.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "/lpc/nct6797d/0/voltage/0",
            "/lpc/nct6797d/0/voltage/1",
            "/other/0/temperature/0",
            "/other/0/fan/0",
            "/other/0/smalldata/0",
            "/other/0/throughput/0",
            "/other/0/factor/0",
            "/other/0/strange/0",
        ]
    );
    assert_eq!(list[0].name, "Vcore");
    assert_eq!(list[0].hardware, "Nuvoton NCT6797D");
    assert_eq!(list[0].kind, Kind::Voltage);
    assert_eq!(list[0].kind.unit(), "V");
    assert_eq!(list[0].value, Some(1.328));
    assert_eq!(list[1].name, "+3.3V");
    assert_eq!(list[2].hardware, "Other Chip");
    assert_eq!(list[2].kind, Kind::Temperature);
    assert_eq!(list[2].value, Some(56.0));
    assert_eq!(list[3].kind, Kind::Fan);
    assert_eq!(list[3].value, None);
    assert_eq!(list[4].kind, Kind::Data);
    assert_eq!(list[4].value, Some(10.0));
    assert_eq!(list[5].kind, Kind::Throughput);
    assert_eq!(list[5].value, Some(3700.5));
    assert_eq!(list[6].kind, Kind::Factor);
    assert_eq!(list[6].kind.unit(), "");
    assert_eq!(list[6].value, Some(45.5));
    assert_eq!(list[7].kind, Kind::Other);
}

#[test]
fn a_decimal_comma_reads() {
    let text = r#"{"Text":"H","HardwareId":"/cpu/0","Children":[{"Text":"T","SensorId":"/cpu/0/temperature/0","Type":"Temperature","RawValue":"72,5 °C","Children":[]}]}"#;
    let list = lhm::parse(text).unwrap();
    assert_eq!(list[0].value, Some(72.5));
}

fn line(t: &str) -> String {
    format!(r#"{{"t":"{t}","data":{TREE_ONE}}}"#)
}

const TREE_ONE: &str = r#"{"Text":"H","HardwareId":"/cpu/0","Children":[{"Text":"T","SensorId":"/cpu/0/temperature/0","Type":"Temperature","RawValue":"50.0 °C","Children":[]}]}"#;

#[test]
fn a_trace_keeps_complete_lines_only() {
    let text = format!("{}\n\n{}\n{{\"t\":\"2026-12-08T03:1", line("a"), line("b"));
    let list = trace::snapshots(&text).unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].time, "a");
    assert_eq!(list[1].time, "b");
    assert_eq!(list[1].readings.len(), 1);

    let bad = format!("{}\n{{\"t\":\n{}\n", line("a"), line("b"));
    let err = trace::snapshots(&bad).err().unwrap();
    assert!(err.starts_with("line 2"), "{err}");

    let mut replay = Replay::new(list);
    assert!(replay.read().is_ok());
    assert!(replay.read().is_ok());
    assert!(replay.read().is_err());
}

#[test]
fn real_traces() {
    let Some(folder) = std::env::var_os("MERE_MEASURE_TRACES") else {
        println!("skipped: MERE_MEASURE_TRACES is not set");
        return;
    };
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) != Some("jsonl") {
            continue;
        }
        let list = trace::read(&path).unwrap();
        assert!(!list.is_empty());
        let count = list[0].readings.len();
        assert!(count > 0);
        for snap in &list {
            assert_eq!(snap.readings.len(), count, "at {}", snap.time);
            let ids: HashSet<&str> = snap.readings.iter().map(|r| r.id.as_str()).collect();
            assert_eq!(ids.len(), count, "duplicate ids at {}", snap.time);
            for r in &snap.readings {
                assert_ne!(r.kind, Kind::Other, "{} at {}", r.id, snap.time);
                if let Some(v) = r.value {
                    assert!(v.is_finite(), "{} at {}", r.id, snap.time);
                }
            }
        }
        let has = |kind| list.iter().any(|s| s.readings.iter().any(|r| r.kind == kind && r.value.is_some()));
        assert!(has(Kind::Temperature));
        assert!(has(Kind::Fan));
        let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
        for r in &list[0].readings {
            *kinds.entry(format!("{:?}", r.kind)).or_default() += 1;
        }
        println!(
            "{}: {} snapshots, {} readings each, {:?}",
            path.file_name().unwrap().to_string_lossy(),
            list.len(),
            count,
            kinds
        );
    }
}

#[test]
fn a_live_server() {
    let Some(addr) = std::env::var_os("MERE_MEASURE_LHM") else {
        println!("skipped: MERE_MEASURE_LHM is not set");
        return;
    };
    let mut server = Server::new(addr.to_string_lossy());
    assert!(!server.read().unwrap().is_empty());
}
