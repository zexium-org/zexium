include_guard(GLOBAL)

foreach(_list core tca clients features live legacy engine scripting ui qml shaders app)
    include("${CMAKE_SOURCE_DIR}/cmake/sources/${_list}.cmake")
endforeach()

# --- Module: Core (Qt 非依存) ---
zexium_add_module(Core
    SOURCES ${ZEXIUM_CORE_SOURCES}
    HEADERS ${ZEXIUM_CORE_HEADERS}
    PUBLIC_INCLUDES modules/core/include
)
zexium_apply_version(zexium_Core)
zexium_assert_qt_free(zexium_Core)

# --- Module: Tca (Qt 非依存。依存は std のみ) ---
zexium_add_module(Tca
    SOURCES ${ZEXIUM_TCA_SOURCES}
    HEADERS ${ZEXIUM_TCA_HEADERS}
    PUBLIC_INCLUDES modules/tca/include
)
zexium_assert_qt_free(zexium_Tca)

# --- Module: Clients (Qt 非依存。Client 型とテスト値) ---
zexium_add_module(Clients
    SOURCES ${ZEXIUM_CLIENTS_SOURCES}
    HEADERS ${ZEXIUM_CLIENTS_HEADERS}
    PUBLIC_INCLUDES modules/clients/include
    PUBLIC_LINKS zexium_Tca zexium_Core
)
zexium_assert_qt_free(zexium_Clients)

# --- Module: Features (Qt 非依存。Reducer 群。副作用は clients 経由のみ) ---
zexium_add_module(Features
    SOURCES ${ZEXIUM_FEATURES_SOURCES}
    HEADERS ${ZEXIUM_FEATURES_HEADERS}
    PUBLIC_INCLUDES modules/features/include
    PUBLIC_LINKS zexium_Clients zexium_Tca zexium_Core
)
zexium_assert_qt_free(zexium_Features)

# --- Module: LiveSystem (Qt 非依存。std による Client 本番実装) ---
zexium_add_module(LiveSystem
    SOURCES ${ZEXIUM_LIVE_SYSTEM_SOURCES}
    HEADERS ${ZEXIUM_LIVE_SYSTEM_HEADERS}
    PUBLIC_INCLUDES modules/live/system/include
    PUBLIC_LINKS zexium_Clients
)
zexium_assert_qt_free(zexium_LiveSystem)

# --- Module: LiveQt (Qt Core による Client 本番実装) ---
zexium_add_module(LiveQt
    SOURCES ${ZEXIUM_LIVE_QT_SOURCES}
    HEADERS ${ZEXIUM_LIVE_QT_HEADERS}
    PUBLIC_INCLUDES modules/live/qt/include
    PUBLIC_LINKS zexium_Clients Qt6::Core Qt6::Network
)

# --- Module: LiveMedia (Qt 非依存。libavformat による MediaClient) ---
zexium_add_module(LiveMedia
    SOURCES ${ZEXIUM_LIVE_MEDIA_SOURCES}
    HEADERS ${ZEXIUM_LIVE_MEDIA_HEADERS}
    PUBLIC_INCLUDES modules/live/media/include
    PUBLIC_LINKS zexium_Clients PkgConfig::FFMPEG
)
zexium_assert_qt_free(zexium_LiveMedia)

# --- Module: LiveScript (Qt 非依存。式評価の ScriptClient 実装) ---
zexium_add_module(LiveScript
    SOURCES ${ZEXIUM_LIVE_SCRIPT_SOURCES}
    HEADERS ${ZEXIUM_LIVE_SCRIPT_HEADERS}
    PUBLIC_INCLUDES modules/live/script/include
    PUBLIC_LINKS zexium_Clients zexium_Scripting
)
zexium_assert_qt_free(zexium_LiveScript)

# --- Module: Legacy（旧 core の Qt / FFmpeg 依存実装。P5〜P7 で解体）---
zexium_add_module(Legacy
    SOURCES ${ZEXIUM_LEGACY_SOURCES}
    HEADERS ${ZEXIUM_LEGACY_HEADERS}
    PUBLIC_INCLUDES modules/legacy/include
    PUBLIC_LINKS zexium_Core Qt6::Core Qt6::Gui Qt6::Widgets Qt6::Concurrent Qt6::Network Qt6::Multimedia Qt6::Qml
                 PkgConfig::FFMPEG
)

# --- Module: Engine ---
zexium_add_module(Engine
    SOURCES ${ZEXIUM_ENGINE_SOURCES}
    HEADERS ${ZEXIUM_ENGINE_HEADERS}
    PUBLIC_INCLUDES modules/engine/include ${CARLA_INCLUDE_DIRS}
    PUBLIC_LINKS zexium_Legacy Qt6::Qml Qt6::Quick ${ZEXIUM_CARLA_LINKS}
)
# 層の逆流（V5: ecs_system -> ui/bridge）。解消時に削除
target_include_directories(zexium_Engine PRIVATE modules/ui/include)

# --- Module: Scripting (Qt 非依存。Lua 式評価) ---
zexium_add_module(Scripting
    SOURCES ${ZEXIUM_SCRIPTING_SOURCES}
    HEADERS ${ZEXIUM_SCRIPTING_HEADERS}
    PUBLIC_INCLUDES modules/script/include
    PUBLIC_LINKS zexium_Core PkgConfig::LUAJIT
)
zexium_assert_qt_free(zexium_Scripting)

# --- Module: UI (Bridge & Controllers) ---
zexium_add_module(UI
    SOURCES ${ZEXIUM_UI_SOURCES}
    HEADERS ${ZEXIUM_UI_HEADERS}
    PUBLIC_INCLUDES modules/ui/include
    PUBLIC_LINKS zexium_Legacy zexium_Engine zexium_Scripting zexium_Features zexium_Tca
                 Qt6::Quick Qt6::QuickControls2 Qt6::Quick3D Qt6::Multimedia Qt6::Svg Qt6::Core5Compat Qt6::GuiPrivate
                 Vulkan::Vulkan
)
# qmltyperegistrar はヘッダをファイル名のみで include する
target_include_directories(zexium_UI PRIVATE modules/ui/include/zexium/ui)

# --- QML Module (Attached to UI Module) ---
qt_add_qml_module(zexium_UI
    URI "zexium"
    VERSION 1.0
    RESOURCE_PREFIX "/qt/qml"
    SOURCES ${ZEXIUM_UI_QML_MODULE_SOURCES}
    QML_FILES ${ZEXIUM_QML_FILES}
)

# --- External Assets: Shaders ---
# effects と objects は実行時ロード。.qsb を出力し、tools/assets.lua が収集する。
zexium_compile_shaders(OUT _qsb_effects DIR "effects"        SOURCES ${ZEXIUM_SHADERS_EFFECTS})
zexium_compile_shaders(OUT _qsb_objects DIR "objects"        SOURCES ${ZEXIUM_SHADERS_OBJECTS})
zexium_compile_shaders(OUT _qsb_common  DIR "common/shaders" SOURCES ${ZEXIUM_SHADERS_COMMON})
add_custom_target(zexium_ExternalShaders ALL DEPENDS ${_qsb_effects} ${_qsb_objects} ${_qsb_common})

# --- ソースリスト整合検査 (明示リストとディスク上のファイルの差分で失敗) ---
add_custom_target(zexium_verify_sources ALL
    COMMAND ${CMAKE_COMMAND} -DZEXIUM_ROOT=${CMAKE_SOURCE_DIR} -P ${CMAKE_SOURCE_DIR}/cmake/VerifySources.cmake
    VERBATIM
)
