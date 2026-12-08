//! Sensor readings as one uniform list. Every source (LibreHardwareMonitor today) names its sensors and
//! units its own way; the applications that show them should not care. A source is a trait, so that a
//! Linux `/sys/class/hwmon` reader is later a sibling implementation and nothing above changes.
//! Pure: no OS code, the only I/O is a plain TCP socket and reading files.

pub mod lhm;
pub mod trace;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Temperature,
    Voltage,
    Current,
    Power,
    Energy,
    Fan,
    Control,
    Load,
    Clock,
    Data,
    Throughput,
    Factor,
    Timing,
    Level,
    Humidity,
    Other,
}

impl Kind {
    /// The unit every value of this kind is converted to, whatever the source gave.
    pub fn unit(self) -> &'static str {
        match self {
            Kind::Temperature => "°C",
            Kind::Voltage => "V",
            Kind::Current => "A",
            Kind::Power => "W",
            Kind::Energy => "J",
            Kind::Fan => "RPM",
            Kind::Control | Kind::Load | Kind::Level | Kind::Humidity => "%",
            Kind::Clock => "MHz",
            Kind::Data => "GB",
            Kind::Throughput => "B/s",
            Kind::Timing => "ns",
            Kind::Factor | Kind::Other => "",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Reading {
    /// Stable key across snapshots: LHM's SensorId (later: the hwmon file path).
    pub id: String,
    pub name: String,
    /// Name of the hardware the sensor belongs to, "" if the source does not say.
    pub hardware: String,
    pub kind: Kind,
    /// In `kind.unit()`; None when the source gives no value.
    pub value: Option<f64>,
}

pub trait Source {
    fn read(&mut self) -> Result<Vec<Reading>, String>;
}
