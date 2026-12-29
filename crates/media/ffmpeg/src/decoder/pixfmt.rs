use crate::bridge::ffi;

macro_rules! def_pix_fmt {
    ($($fn_name:ident),+ $(,)?) => {
        $(
            pub(crate) fn $fn_name() -> i32 {
                ffi::$fn_name()
            }
        )+
    };
}

def_pix_fmt! {
    av_pix_fmt_nv12,
    av_pix_fmt_p010le,
}

pub(crate) fn av_color_meta_to_uniform(colorspace: i32, color_range: i32) -> (u32, u32) {
    let meta = ffi::av_color_meta(colorspace, color_range);
    if meta.unknown_colorspace {
        eprintln!(
            "[zexium-video-decoder][診断] 未対応AVColorSpace={colorspace} BT709へフォールバック"
        );
    }
    if meta.unknown_range {
        eprintln!(
            "[zexium-video-decoder][診断] 未対応AVColorRange={color_range} MPEGへフォールバック"
        );
    }
    (meta.matrix, meta.range)
}
