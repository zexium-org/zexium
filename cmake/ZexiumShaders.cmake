include_guard(GLOBAL)

# zexium_compile_shaders(OUT <var> DIR <dir> SOURCES <ui/qml/<dir>/...>)
# 出力: ${CMAKE_BINARY_DIR}/<dir>/<file>.qsb。生成物の一覧を <var> へ返す。
function(zexium_compile_shaders)
    cmake_parse_arguments(ARG "" "OUT;DIR" "SOURCES" ${ARGN})
    set(outputs "")
    foreach(SH IN LISTS ARG_SOURCES)
        get_filename_component(SH_FILE_NAME ${SH} NAME)
        get_filename_component(SH_EXT ${SH} EXT)

        set(OUTPUT_QSB "${CMAKE_BINARY_DIR}/${ARG_DIR}/${SH_FILE_NAME}.qsb")
        list(APPEND outputs ${OUTPUT_QSB})

        set(QSB_ARGS "--glsl" "100es,120,150" "--hlsl" "50" "--msl" "12")
        if(SH_EXT STREQUAL ".comp")
            set(QSB_ARGS "--glsl" "310es,430" "--hlsl" "50" "--msl" "12")
        endif()

        add_custom_command(
            OUTPUT ${OUTPUT_QSB}
            COMMAND ${CMAKE_COMMAND} -E make_directory "${CMAKE_BINARY_DIR}/${ARG_DIR}"
            COMMAND Qt6::qsb ${QSB_ARGS} -o ${OUTPUT_QSB} "${CMAKE_SOURCE_DIR}/${SH}"
            DEPENDS "${CMAKE_SOURCE_DIR}/${SH}"
            VERBATIM
        )
    endforeach()
    set(${ARG_OUT} ${outputs} PARENT_SCOPE)
endfunction()
