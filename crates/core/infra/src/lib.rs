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
pub mod crash_report;
pub mod device_lost;
pub mod gpu_shared;
pub mod hot_reload;
pub mod localization;
