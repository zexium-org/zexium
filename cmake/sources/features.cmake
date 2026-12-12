# 明示ソースリスト（GLOB 禁止）。追加・削除はこのファイルで行う。整合は zexium_verify_sources が検査する。
# features は Qt 非依存。依存は tca、clients、core のみ（PLAN R3）。

set(ZEXIUM_FEATURES_SOURCES
    modules/features/src/about/about_feature.cpp
    modules/features/src/app/app_feature.cpp
    modules/features/src/settings/defaults.cpp
    modules/features/src/settings/settings_feature.cpp
    modules/features/src/settings/window_geometry.cpp
    modules/features/src/system_settings/system_settings_feature.cpp
)

set(ZEXIUM_FEATURES_HEADERS
    modules/features/include/zexium/features/about/action.hpp
    modules/features/include/zexium/features/about/feature.hpp
    modules/features/include/zexium/features/about/state.hpp
    modules/features/include/zexium/features/app/action.hpp
    modules/features/include/zexium/features/app/destination.hpp
    modules/features/include/zexium/features/app/feature.hpp
    modules/features/include/zexium/features/app/state.hpp
    modules/features/include/zexium/features/settings/action.hpp
    modules/features/include/zexium/features/settings/defaults.hpp
    modules/features/include/zexium/features/settings/feature.hpp
    modules/features/include/zexium/features/settings/state.hpp
    modules/features/include/zexium/features/settings/theme.hpp
    modules/features/include/zexium/features/settings/window_geometry.hpp
    modules/features/include/zexium/features/system_settings/action.hpp
    modules/features/include/zexium/features/system_settings/feature.hpp
    modules/features/include/zexium/features/system_settings/state.hpp
)
