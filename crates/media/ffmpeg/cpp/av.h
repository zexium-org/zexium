// FFmpeg の所有型と、失敗を例外にする補助。cxx は例外を Rust の `Result` に変換する。
#pragma once

#include <memory>
#include <stdexcept>
#include <string>

extern "C" {
#include <libavcodec/avcodec.h>
#include <libavformat/avformat.h>
#include <libavutil/hwcontext.h>
#include <libavutil/pixdesc.h>
#include <libswscale/swscale.h>
}

namespace zexium::ffmpeg {

struct AvDeleter {
    void operator()(AVCodecContext* p) const { avcodec_free_context(&p); }
    void operator()(AVFrame* p) const { av_frame_free(&p); }
    void operator()(AVPacket* p) const { av_packet_free(&p); }
    void operator()(AVBufferRef* p) const { av_buffer_unref(&p); }
    void operator()(SwsContext* p) const { sws_freeContext(p); }
};

template <class T>
using Av = std::unique_ptr<T, AvDeleter>;

// 負の戻り値は FFmpeg のエラー。
inline int check(int result, const char* what) {
    if (result < 0) {
        char message[AV_ERROR_MAX_STRING_SIZE] = {};
        av_strerror(result, message, sizeof(message));
        throw std::runtime_error(std::string(what) + ": " + message);
    }
    return result;
}

template <class T>
Av<T> check(T* pointer, const char* what) {
    if (pointer == nullptr) {
        throw std::runtime_error(std::string(what) + " に失敗");
    }
    return Av<T>(pointer);
}

} // namespace zexium::ffmpeg
