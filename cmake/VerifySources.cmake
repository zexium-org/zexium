# 使用法: cmake -DZEXIUM_ROOT=<dir> -P cmake/VerifySources.cmake
# 検査: (1) ディスク上の対象ファイルが明示リストに無い (2) 明示リストのファイルがディスクに無い
foreach(_list core tca clients features live legacy engine scripting ui qml shaders app)
    include("${ZEXIUM_ROOT}/cmake/sources/${_list}.cmake")
endforeach()

set(_listed
    ${ZEXIUM_CORE_SOURCES} ${ZEXIUM_CORE_HEADERS}
    ${ZEXIUM_TCA_SOURCES} ${ZEXIUM_TCA_HEADERS} ${ZEXIUM_TCA_TESTING_HEADERS}
    ${ZEXIUM_CLIENTS_SOURCES} ${ZEXIUM_CLIENTS_HEADERS}
    ${ZEXIUM_FEATURES_SOURCES} ${ZEXIUM_FEATURES_HEADERS}
    ${ZEXIUM_LIVE_SYSTEM_SOURCES} ${ZEXIUM_LIVE_SYSTEM_HEADERS} ${ZEXIUM_LIVE_QT_SOURCES} ${ZEXIUM_LIVE_QT_HEADERS}
    ${ZEXIUM_LIVE_MEDIA_SOURCES} ${ZEXIUM_LIVE_MEDIA_HEADERS} ${ZEXIUM_LIVE_SCRIPT_SOURCES} ${ZEXIUM_LIVE_SCRIPT_HEADERS}
    ${ZEXIUM_LEGACY_SOURCES} ${ZEXIUM_LEGACY_HEADERS}
    ${ZEXIUM_ENGINE_SOURCES} ${ZEXIUM_ENGINE_HEADERS}
    ${ZEXIUM_SCRIPTING_SOURCES} ${ZEXIUM_SCRIPTING_HEADERS}
    ${ZEXIUM_UI_SOURCES} ${ZEXIUM_UI_HEADERS} ${ZEXIUM_UI_QML_MODULE_SOURCES}
    ${ZEXIUM_QML_FILES}
    ${ZEXIUM_SHADERS_EFFECTS} ${ZEXIUM_SHADERS_OBJECTS} ${ZEXIUM_SHADERS_COMMON}
    ${ZEXIUM_APP_SOURCES}
)

file(GLOB_RECURSE _disk RELATIVE "${ZEXIUM_ROOT}"
    "${ZEXIUM_ROOT}/modules/*.cpp" "${ZEXIUM_ROOT}/modules/*.hpp"
    "${ZEXIUM_ROOT}/apps/*.cpp"
    "${ZEXIUM_ROOT}/ui/qml/*.qml" "${ZEXIUM_ROOT}/ui/qml/*.js"
    "${ZEXIUM_ROOT}/ui/qml/*.frag" "${ZEXIUM_ROOT}/ui/qml/*.vert" "${ZEXIUM_ROOT}/ui/qml/*.comp"
)
# effects / objects の QML は実行時ロード対象でリスト外
list(FILTER _disk EXCLUDE REGEX "^ui/qml/(effects|objects)/.*\\.(qml|js)$")
list(FILTER _disk EXCLUDE REGEX "(^|/)(moc_|qrc_)")
# テストは modules/<m>/tests/CMakeLists.txt が管理
list(FILTER _disk EXCLUDE REGEX "^modules/[^/]+/tests/")

set(_unlisted ${_disk})
list(REMOVE_ITEM _unlisted ${_listed})

set(_missing "")
foreach(_f IN LISTS _listed)
    if(NOT EXISTS "${ZEXIUM_ROOT}/${_f}")
        list(APPEND _missing "${_f}")
    endif()
endforeach()

if(_unlisted OR _missing)
    list(JOIN _unlisted "\n  " _u)
    list(JOIN _missing "\n  " _m)
    message(FATAL_ERROR "source list mismatch\nnot listed in cmake/sources/*.cmake:\n  ${_u}\nlisted but missing on disk:\n  ${_m}")
endif()
