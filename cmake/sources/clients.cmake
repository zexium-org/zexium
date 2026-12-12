# 明示ソースリスト（GLOB 禁止）。追加・削除はこのファイルで行う。整合は zexium_verify_sources が検査する。
# clients は Qt 非依存。Client 型定義とテスト値のみ。実装は live.cmake（PLAN R5）。

set(ZEXIUM_CLIENTS_SOURCES
    modules/clients/src/unimplemented.cpp
)

set(ZEXIUM_CLIENTS_HEADERS
    modules/clients/include/zexium/clients/encoder_client.hpp
    modules/clients/include/zexium/clients/environment_client.hpp
    modules/clients/include/zexium/clients/media_client.hpp
    modules/clients/include/zexium/clients/package_client.hpp
    modules/clients/include/zexium/clients/playback_clock.hpp
    modules/clients/include/zexium/clients/scheduler.hpp
    modules/clients/include/zexium/clients/script_client.hpp
    modules/clients/include/zexium/clients/setting_value.hpp
    modules/clients/include/zexium/clients/settings_storage_client.hpp
    modules/clients/include/zexium/clients/unimplemented.hpp
)
