//! Hyfetch-compatible flag palettes, config, and ASCII recoloring.

mod ascii;
mod cli;
mod color;
mod config;
mod font;
mod okhsl;
mod paint;
mod presets;
mod pride;
mod rng;
mod shell;

pub use cli::{configure, resolve_theme, split_args, Options, HELP};
pub use config::{config_path, load, ColorAlign, Config, LightnessPerTheme};
pub use font::font_logo;
pub use paint::{paint, run_fastfetch, run_macchina, PaintResult};
pub use presets::preset_names;
pub use pride::{mark_pride_shown, pride, should_pride};

#[cfg(test)]
mod tests;
