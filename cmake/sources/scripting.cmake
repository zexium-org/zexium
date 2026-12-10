# 明示ソースリスト（GLOB 禁止）。追加・削除はこのファイルで行う。整合は zexium_verify_sources が検査する。

set(ZEXIUM_SCRIPTING_SOURCES
    modules/script/src/lua_host.cpp
    modules/script/src/mod_engine.cpp
)

set(ZEXIUM_SCRIPTING_HEADERS
    modules/script/include/zexium/script/lua_host.hpp
    modules/script/include/zexium/script/mod_engine.hpp
)
