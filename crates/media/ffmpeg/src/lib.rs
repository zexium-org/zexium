//! `FFmpeg` による動画の復号と符号化。

mod bridge;
mod encoder;
mod owned;
mod source;
#[cfg(test)]
mod tests;

pub use encoder::{EncoderBackend, EncoderCodec, EncoderConfig, VideoEncoder};
pub use source::native_vtable;
