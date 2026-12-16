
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
    pub id: String,
    pub name: String,
    pub hardware: String,
    pub kind: Kind,
    pub value: Option<f64>,
}

pub trait Source {
    fn read(&mut self) -> Result<Vec<Reading>, String>;
}
