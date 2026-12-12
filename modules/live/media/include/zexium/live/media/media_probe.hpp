#pragma once
#include <zexium/clients/media_client.hpp>

namespace zexium::LiveMedia {

/// FFmpeg（libavformat）による MediaClient。Qt 非依存。probe は任意のスレッドから呼べ、呼び出しスレッド上で完結する。
/// ヘッダのみを読み、デコードはしない。映像と音声の先頭ストリームの情報を返す。
[[nodiscard]] auto makeMediaClient() -> Clients::MediaClient;

} // namespace zexium::LiveMedia
