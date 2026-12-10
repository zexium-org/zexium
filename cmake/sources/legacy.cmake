# 明示ソースリスト（GLOB 禁止）。旧 core の Qt / FFmpeg 依存実装。P5〜P7 で clients / live へ解体して削除する。

set(ZEXIUM_LEGACY_SOURCES
    modules/legacy/src/audio_decoder.cpp
    modules/legacy/src/effect_metadata_i18n.cpp
    modules/legacy/src/effect_registry.cpp
    modules/legacy/src/media_decoder.cpp
    modules/legacy/src/package_manager.cpp
    modules/legacy/src/settings_manager.cpp
    modules/legacy/src/theme_controller.cpp
    modules/legacy/src/video_encoder.cpp
)

set(ZEXIUM_LEGACY_HEADERS
    modules/legacy/include/zexium/legacy/audio_decoder.hpp
    modules/legacy/include/zexium/legacy/effect_registry.hpp
    modules/legacy/include/zexium/legacy/ffmpeg_video_buffer.hpp
    modules/legacy/include/zexium/legacy/media_decoder.hpp
    modules/legacy/include/zexium/legacy/package_manager.hpp
    modules/legacy/include/zexium/legacy/settings_manager.hpp
    modules/legacy/include/zexium/legacy/theme_controller.hpp
    modules/legacy/include/zexium/legacy/video_encoder.hpp
)
