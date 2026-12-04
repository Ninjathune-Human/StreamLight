use std::time::SystemTime;

#[derive(Debug, Clone, PartialEq)]
pub struct Countdown {
    pub target: SystemTime,
}
