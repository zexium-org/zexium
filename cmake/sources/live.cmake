# 明示ソースリスト（GLOB 禁止）。追加・削除はこのファイルで行う。整合は zexium_verify_sources が検査する。
# live: Client の本番実装。live/system は Qt 非依存（std のみ）。Qt 依存は live/qt に限る（PLAN R4）。

set(ZEXIUM_LIVE_SYSTEM_SOURCES
    modules/live/system/src/playback_clock.cpp
)

set(ZEXIUM_LIVE_SYSTEM_HEADERS
    modules/live/system/include/zexium/live/system/playback_clock.hpp
)

set(ZEXIUM_LIVE_QT_SOURCES
    modules/live/qt/src/environment.cpp
    modules/live/qt/src/package_client.cpp
    modules/live/qt/src/qt_scheduler.cpp
    modules/live/qt/src/settings_storage.cpp
)

set(ZEXIUM_LIVE_QT_HEADERS
    modules/live/qt/include/zexium/live/qt/environment.hpp
    modules/live/qt/include/zexium/live/qt/package_client.hpp
    modules/live/qt/include/zexium/live/qt/qt_scheduler.hpp
    modules/live/qt/include/zexium/live/qt/settings_storage.hpp
)

set(ZEXIUM_LIVE_MEDIA_SOURCES
    modules/live/media/src/media_probe.cpp
)

set(ZEXIUM_LIVE_MEDIA_HEADERS
    modules/live/media/include/zexium/live/media/media_probe.hpp
)

set(ZEXIUM_LIVE_SCRIPT_SOURCES
    modules/live/script/src/expression_evaluator.cpp
)

set(ZEXIUM_LIVE_SCRIPT_HEADERS
    modules/live/script/include/zexium/live/script/expression_evaluator.hpp
)
