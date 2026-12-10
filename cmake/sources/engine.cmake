# 明示ソースリスト（GLOB 禁止）。追加・削除はこのファイルで行う。整合は zexium_verify_sources が検査する。

set(ZEXIUM_ENGINE_SOURCES
    modules/engine/src/audio_mixer.cpp
    modules/engine/src/plugin/audio_plugin_chain.cpp
    modules/engine/src/plugin/audio_plugin_manager.cpp
    modules/engine/src/timeline/bake_controller.cpp
    modules/engine/src/timeline/ecs_system.cpp
)

set(ZEXIUM_ENGINE_HEADERS
    modules/engine/include/zexium/engine/audio_mixer.hpp
    modules/engine/include/zexium/engine/plugin/audio_plugin_chain.hpp
    modules/engine/include/zexium/engine/plugin/audio_plugin_host.hpp
    modules/engine/include/zexium/engine/plugin/audio_plugin_manager.hpp
    modules/engine/include/zexium/engine/timeline/bake_controller.hpp
    modules/engine/include/zexium/engine/timeline/ecs.hpp
    modules/engine/include/zexium/engine/timeline/ecs_profiler.hpp
)
