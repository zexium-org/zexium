#![recursion_limit = "256"]
#![warn(clippy::pedantic)]
#![warn(clippy::indexing_slicing)]
#![warn(clippy::arithmetic_side_effects)]
pub mod builtin;
pub mod manager;

pub use manager::{default_extensions_dir, global_extension_manager};
