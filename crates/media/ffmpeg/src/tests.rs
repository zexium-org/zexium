use std::path::{Path, PathBuf};

use cxx::UniquePtr;

use crate::bridge::ffi;
use crate::{EncoderBackend, EncoderCodec, EncoderConfig, VideoEncoder};

const WIDTH: u32 = 320;
const HEIGHT: u32 = 240;
const FRAMES: i64 = 24;

struct TempVideo(PathBuf);

impl TempVideo {
    fn encode(name: &str, codec: EncoderCodec, backend: EncoderBackend) -> Result<Self, String> {
        let file = format!("zexium-ffmpeg-{}-{name}.mp4", std::process::id());
        let video = Self(std::env::temp_dir().join(file));
        let config = EncoderConfig {
            width: WIDTH,
            height: HEIGHT,
            fps: 30,
            average_bitrate: 2_000_000,
            max_bitrate: 4_000_000,
            codec,
            backend,
        };
        let mut encoder = VideoEncoder::open(&video.0, config)?;
        for index in 0..FRAMES {
            let gray = gray_of(index);
            encoder.encode_rgba8(&[gray, gray, gray, 255].repeat((WIDTH * HEIGHT) as usize))?;
        }
        encoder.finish()?;
        Ok(video)
    }

    fn open(&self) -> UniquePtr<ffi::VideoDecoder> {
        open(&self.0).expect("open")
    }
}

impl Drop for TempVideo {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn open(path: &Path) -> Result<UniquePtr<ffi::VideoDecoder>, cxx::Exception> {
    ffi::open_decoder(&path.to_string_lossy())
}

/// フレーム番号ごとに異なる灰色。
fn gray_of(index: i64) -> u8 {
    u8::try_from(20 + index * 9).expect("8bit")
}

/// `index` のフレームを CPU に読み、輝度が元の灰色（BT.709 limited）と一致することを確かめる。
fn assert_frame(decoder: &mut UniquePtr<ffi::VideoDecoder>, index: i64) {
    let info = decoder.pin_mut().decode(index).expect("decode");
    assert_eq!(
        (info.width, info.height, info.ten_bit),
        (WIDTH, HEIGHT, false)
    );
    let mut pixels = vec![0; (WIDTH * HEIGHT * 3 / 2) as usize];
    decoder.pin_mut().copy_pixels(&mut pixels).expect("pixels");
    let expected = 16 + i32::from(gray_of(index)) * 219 / 255;
    let actual = i32::from(*pixels.first().unwrap());
    assert!(
        (actual - expected).abs() <= 3,
        "frame {index}: {actual} != {expected}"
    );
}

#[test]
fn frames_are_addressed_by_index_in_any_order() {
    let video =
        TempVideo::encode("index", EncoderCodec::H264, EncoderBackend::Software).expect("encode");
    let mut decoder = video.open();
    assert_eq!(decoder.frame_count(), FRAMES);
    assert_eq!((decoder.width(), decoder.height()), (WIDTH, HEIGHT));
    for index in (0..FRAMES).chain([3, 17, 16, 0, FRAMES - 1]) {
        assert_frame(&mut decoder, index);
    }
}

#[test]
fn missing_file_is_an_error() {
    assert!(open(Path::new("/nonexistent/zexium.mp4")).is_err());
}

#[test]
#[ignore = "HW エンコーダと HW デコーダを持つ実機が必要"]
fn hardware_encodes_and_decodes() {
    for codec in [EncoderCodec::H264, EncoderCodec::H265] {
        let video = TempVideo::encode("hardware", codec, EncoderBackend::Hardware)
            .expect("hardware encode");
        let mut decoder = video.open();
        assert_eq!(decoder.frame_count(), FRAMES);
        assert!(decoder.pin_mut().decode(0).expect("decode").shareable);
        // 終端の手前から戻ると、デコーダに出力待ちが残る。
        for index in (0..FRAMES).chain([5, 2, FRAMES - 2, 1]) {
            assert_frame(&mut decoder, index);
        }
    }
}
