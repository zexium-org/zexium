# 明示ソースリスト（GLOB 禁止）。追加・削除はこのファイルで行う。整合は zexium_verify_sources が検査する。
# features は Qt 非依存。依存は tca、clients、core のみ（PLAN R3）。

set(ZEXIUM_FEATURES_SOURCES
    modules/features/src/app/app_feature.cpp
)

set(ZEXIUM_FEATURES_HEADERS
    modules/features/include/zexium/features/app/action.hpp
    modules/features/include/zexium/features/app/feature.hpp
    modules/features/include/zexium/features/app/state.hpp
)
