//! Tintfetch shows the current machine beside a distribution logo.

pub mod catalog;
pub mod config;
pub mod desktop;
pub mod ffmod;
pub mod hw;
pub mod hyfetch;
pub mod layout;
pub mod logo;
pub mod sysinfo;
pub mod util;

pub mod app;

pub const VERSION: &str = env!("TINTFETCH_VERSION");
