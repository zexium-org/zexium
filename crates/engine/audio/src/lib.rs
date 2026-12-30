#![recursion_limit = "256"]
#![warn(clippy::pedantic)]
#![warn(clippy::indexing_slicing)]
#![warn(clippy::arithmetic_side_effects)]
rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;
macro_rules! t {
    ($($args:tt)*) => {
        rust_i18n::t!($($args)*).to_string()
    };
}
mod effects;
pub mod mixer;
pub mod plugin_registry;
pub mod plugin_settings;

pub use mixer::AudioMixer;
