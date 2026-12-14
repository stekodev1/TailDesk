//! Central brand and protocol constants for TailDesk.
//! Changing the product name only requires editing this file and `tauri.conf.json`.

pub const APP_NAME: &str = "TailDesk";
pub const APP_QUALIFIER: &str = "dev";
pub const APP_ORG: &str = "TailDesk";
pub const APP_ID: &str = "dev.taildesk.app";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

pub const DEFAULT_PORT: u16 = 47800;
pub const ALPN_SESSION: &[u8] = b"taildesk/1";
pub const ALPN_PROBE: &[u8] = b"taildesk/1-probe";
pub const MDNS_SERVICE_TYPE: &str = "_taildesk._udp.local.";

pub const PROTOCOL_MAJOR: u16 = 1;
pub const PROTOCOL_MINOR: u16 = 0;
