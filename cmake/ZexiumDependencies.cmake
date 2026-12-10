include_guard(GLOBAL)

set(CMAKE_RUNTIME_OUTPUT_DIRECTORY ${CMAKE_BINARY_DIR}/bin)
set(QT_QML_OUTPUT_DIRECTORY ${CMAKE_BINARY_DIR}/qml)

set(CMAKE_AUTOMOC ON)
set(CMAKE_AUTORCC ON)
set(CMAKE_AUTOUIC ON)
set(CMAKE_EXPORT_COMPILE_COMMANDS ON)

# --- Qt ---
set(EXTRA_QT_COMPONENTS "")
if(CMAKE_SYSTEM_NAME STREQUAL "Linux")
    list(APPEND EXTRA_QT_COMPONENTS WaylandClient)
endif()

# Qt6::Test は tests/ 側でのみ要求する (本番ビルドから隔離)
find_package(Qt6 REQUIRED COMPONENTS
    Core Gui GuiPrivate Quick QuickControls2 Quick3D
    Widgets Core5Compat Sql Svg Multimedia Concurrent
    ShaderTools LinguistTools Network ${EXTRA_QT_COMPONENTS}
)

if(COMMAND qt_policy)
    qt_policy(SET QTP0004 NEW)
endif()

# --- Vulkan / ECM / pkg-config ---
if(APPLE)
    find_package(Vulkan)
else()
    find_package(Vulkan REQUIRED)
endif()

find_package(ECM REQUIRED NO_MODULE)
list(APPEND CMAKE_MODULE_PATH ${ECM_MODULE_PATH})
find_package(PkgConfig REQUIRED)

pkg_check_modules(FFMPEG IMPORTED_TARGET REQUIRED libavcodec libavformat libavutil libswscale libswresample)
pkg_check_modules(LUAJIT IMPORTED_TARGET REQUIRED luajit)

# --- Carla Audio Plugin Backend ---
if(WIN32)
    if(NOT CARLA_SDK_DIR)
        set(CARLA_SDK_DIR "${CMAKE_SOURCE_DIR}/vendor/carla")
    else()
        file(TO_CMAKE_PATH "${CARLA_SDK_DIR}" CARLA_SDK_DIR)
    endif()
    # インクルードパスはライブラリ検出と独立して設定
    # CarlaBackend.h は source/backend/ 由来、CarlaNativePlugin.h は source/includes/ 由来
    if(EXISTS "${CARLA_SDK_DIR}/include/CarlaNativePlugin.h")
        set(CARLA_INCLUDE_DIRS "${CARLA_SDK_DIR}/include")
    endif()
    # MSYS2/MinGW では .dll を直接リンクする (.lib/.dll.a が不在のため)
    set(_carla_dll_dir "${CARLA_SDK_DIR}/lib")
    foreach(_carla_name
            libcarla_standalone2
            libcarla_native-plugin
            libcarla_host-plugin
            libcarla_utils)
        if(EXISTS "${_carla_dll_dir}/${_carla_name}.dll")
            list(APPEND CARLA_LIBRARIES "${_carla_dll_dir}/${_carla_name}.dll")
        endif()
    endforeach()
    set(ZEXIUM_CARLA_LINKS ${CARLA_LIBRARIES})
else()
    pkg_check_modules(CARLA IMPORTED_TARGET REQUIRED carla-standalone carla-native-plugin carla-host-plugin carla-utils)
    set(ZEXIUM_CARLA_LINKS PkgConfig::CARLA)
endif()

# --- Common Settings ---
if(NOT CMAKE_CXX_STANDARD EQUAL 26)
    message(FATAL_ERROR "Configure with a preset: cmake --preset <n>")
endif()
