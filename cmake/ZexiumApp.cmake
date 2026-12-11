include_guard(GLOBAL)

# --- Executable ---
set(_exe_sources ${ZEXIUM_APP_SOURCES})
if(WIN32)
    list(APPEND _exe_sources assets/windows/zexium.rc)
endif()

qt_add_executable(zexium ${_exe_sources})

if(APPLE)
    set_target_properties(zexium PROPERTIES
        MACOSX_BUNDLE TRUE
        MACOSX_BUNDLE_BUNDLE_NAME "zexium"
        MACOSX_BUNDLE_GUI_IDENTIFIER "org.zexium.zexium"
        MACOSX_BUNDLE_BUNDLE_VERSION "${PROJECT_VERSION}"
        MACOSX_BUNDLE_SHORT_VERSION_STRING "${PROJECT_VERSION}"
    )
endif()

add_dependencies(zexium zexium_ExternalShaders zexium_verify_sources)
target_link_libraries(zexium PRIVATE zexium_UI zexium_Features zexium_LiveSystem zexium_LiveQt)
zexium_apply_warnings(zexium)

# --- Translation ---
file(GLOB TS_FILES "i18n/zexium_*.ts")
if(TS_FILES)
    qt_add_translations(zexium TS_FILES ${TS_FILES})
    add_dependencies(zexium zexium_lupdate zexium_lrelease)
    set(QM_FILES "")
    foreach(TS_FILE ${TS_FILES})
        get_filename_component(TS_NAME "${TS_FILE}" NAME_WE)
        list(APPEND QM_FILES "${CMAKE_BINARY_DIR}/${TS_NAME}.qm")
    endforeach()
    if(APPLE)
        set(zexium_I18N_OUTPUT_DIR "$<TARGET_BUNDLE_DIR:zexium>/Contents/Resources/i18n")
    else()
        set(zexium_I18N_OUTPUT_DIR "$<TARGET_FILE_DIR:zexium>/i18n")
    endif()
    add_custom_command(TARGET zexium POST_BUILD
        COMMAND ${CMAKE_COMMAND} -E make_directory "${zexium_I18N_OUTPUT_DIR}"
        COMMAND ${CMAKE_COMMAND} -E copy_if_different ${QM_FILES} "${zexium_I18N_OUTPUT_DIR}"
        VERBATIM
    )
endif()

# --- Platform Specific ---
if(CMAKE_SYSTEM_NAME STREQUAL "Linux")
    target_link_options(zexium PRIVATE "-rdynamic")
    target_link_libraries(zexium PRIVATE Qt6::WaylandClient)
endif()

# --- Linker selection ---
# 元の記述順 (ターゲット生成後) を維持する。CMAKE_LINKER_TYPE はターゲット生成時に初期化されるため、
# 現状この設定が実際に mold を有効化しているかは未検証。
if(CMAKE_SYSTEM_NAME STREQUAL "Linux" AND NOT DEFINED CMAKE_LINKER_TYPE)
    find_program(MOLD_LINKER mold)
    if(MOLD_LINKER)
        set(CMAKE_LINKER_TYPE MOLD CACHE STRING "" FORCE)
    endif()
endif()
