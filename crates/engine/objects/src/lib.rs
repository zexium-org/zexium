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
pub mod loader;
#[cfg(feature = "test-support")]
pub mod stub;

pub use loader::{
    broadcast_setup_accelerator, by_kind_id, default_objects_dir, load_all, registry,
};
