//! LAN discovery on SerenityOS (softgl spike): not available. The real module (`mdns.rs`) needs `socket2` for the
//! shared multicast port, which has no SerenityOS support; this keeps the same names so the interface compiles and
//! says, at run time, that there is nothing to find. Joining by address still goes through `net`.
use std::time::Duration;

pub const SERVICE: &str = "_ccstudio._tcp.local.";

/// A session found on the LAN (never produced here).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub addr: String,
    pub port: u16,
    pub app: String,
}

/// A running advertisement (never produced here).
#[derive(Debug)]
pub struct Advert;

impl Advert {
    pub fn stop(&self) {}
}

pub fn lan_addrs() -> Vec<String> {
    Vec::new()
}

pub fn advertise(_tag: &str, _app: &str, _port: u16, _addrs: &[String]) -> Result<Advert, String> {
    Err("LAN discovery is not available on SerenityOS".to_string())
}

pub fn browse(_tag: &str, _wait: Duration) -> Result<Vec<Found>, String> {
    Err("LAN discovery is not available on SerenityOS".to_string())
}
