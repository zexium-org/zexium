#![recursion_limit = "256"]
#![warn(clippy::pedantic)]
#![warn(clippy::indexing_slicing)]
#![warn(clippy::arithmetic_side_effects)]
//! 基盤モジュール。document/config等のドメイン型を置き、
//! ecs/project/audio/infra/rendererはここへ依存する（逆向き依存は禁止）。

pub mod accelerator;
pub mod active_audio;
pub mod audio_plugins;
pub mod components;
pub mod config;
pub mod document;
pub use zexium_shared_abi::{lane, num};
pub mod scene;
pub mod schema;
pub mod track;
pub mod transform;
pub mod types;

pub use active_audio::ActiveAudioEntity;
pub use scene::SceneMeta;
