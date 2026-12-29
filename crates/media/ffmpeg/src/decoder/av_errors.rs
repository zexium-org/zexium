use crate::bridge::ffi;

pub(crate) fn averror_eagain() -> i32 {
    ffi::averror_eagain()
}

pub(crate) fn averror_eof() -> i32 {
    ffi::averror_eof()
}

pub(crate) fn ignore_send_packet_result(result: i32) -> bool {
    ffi::ignore_send_packet_result(result)
}
