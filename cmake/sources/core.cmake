# 明示ソースリスト（GLOB 禁止）。追加・削除はこのファイルで行う。整合は zexium_verify_sources が検査する。

set(ZEXIUM_CORE_SOURCES
    modules/core/src/audio_decoder.cpp
    modules/core/src/document_model.cpp
    modules/core/src/effect_registry.cpp
    modules/core/src/media_decoder.cpp
    modules/core/src/package_manager.cpp
    modules/core/src/project_serializer.cpp
    modules/core/src/settings_manager.cpp
    modules/core/src/theme_controller.cpp
    modules/core/src/video_encoder.cpp
    modules/core/src/effect_metadata_i18n.cpp
)

set(ZEXIUM_CORE_HEADERS
    modules/core/include/zexium/core/audio_decoder.hpp
    modules/core/include/zexium/core/aviqtl_context.hpp
    modules/core/include/zexium/core/document_model.hpp
    modules/core/include/zexium/core/effect_registry.hpp
    modules/core/include/zexium/core/ffmpeg_video_buffer.hpp
    modules/core/include/zexium/core/media_decoder.hpp
    modules/core/include/zexium/core/package_manager.hpp
    modules/core/include/zexium/core/project_serializer.hpp
    modules/core/include/zexium/core/settings_manager.hpp
    modules/core/include/zexium/core/theme_controller.hpp
    modules/core/include/zexium/core/version.hpp
    modules/core/include/zexium/core/video_encoder.hpp
)
