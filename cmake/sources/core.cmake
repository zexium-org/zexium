# 明示ソースリスト（GLOB 禁止）。追加・削除はこのファイルで行う。整合は zexium_verify_sources が検査する。
# core は Qt 非依存。Qt / FFmpeg を使う実装は legacy.cmake。

set(ZEXIUM_CORE_SOURCES
    modules/core/src/interpolation.cpp
)

set(ZEXIUM_CORE_HEADERS
    modules/core/include/zexium/core/clip.hpp
    modules/core/include/zexium/core/document.hpp
    modules/core/include/zexium/core/effect_instance.hpp
    modules/core/include/zexium/core/identified_vector.hpp
    modules/core/include/zexium/core/ids.hpp
    modules/core/include/zexium/core/interpolation.hpp
    modules/core/include/zexium/core/param_value.hpp
    modules/core/include/zexium/core/scene.hpp
    modules/core/include/zexium/core/strong_int.hpp
    modules/core/include/zexium/core/track.hpp
    modules/core/include/zexium/core/version.hpp
)
