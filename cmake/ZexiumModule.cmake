include_guard(GLOBAL)

# 既存の警告抑制。コード修正で解消するたびに 1 つずつ削除し、空になった時点で変数ごと廃止する。
set(ZEXIUM_LEGACY_WARNING_SUPPRESSIONS_COMMON -Wno-unused-parameter)
set(ZEXIUM_LEGACY_WARNING_SUPPRESSIONS_CLANG
    -Wno-nullability-extension
    -Wno-deprecated-declarations
    -Wno-non-virtual-dtor)

function(zexium_apply_warnings TARGET)
    set(_gnu_or_clang "$<OR:$<CXX_COMPILER_ID:Clang>,$<CXX_COMPILER_ID:GNU>>")
    target_compile_options(${TARGET} PRIVATE
        $<${_gnu_or_clang}:-Wall -Wextra -Wpedantic ${ZEXIUM_LEGACY_WARNING_SUPPRESSIONS_COMMON}>
        $<$<CXX_COMPILER_ID:Clang>:-fcolor-diagnostics ${ZEXIUM_LEGACY_WARNING_SUPPRESSIONS_CLANG}>
    )
    if(ZEXIUM_WARNINGS_AS_ERRORS)
        target_compile_options(${TARGET} PRIVATE $<${_gnu_or_clang}:-Werror>)
    endif()
endfunction()

# zexium_add_module(<Name>
#     SOURCES <files...> HEADERS <files...>
#     [PUBLIC_INCLUDES <dirs...>] [PUBLIC_LINKS <targets...>])
# 生成物: ターゲット zexium_<Name> と別名 zexium::<Name>。ソースは明示リストのみ受け付ける。
function(zexium_add_module NAME)
    cmake_parse_arguments(ARG "" "" "SOURCES;HEADERS;PUBLIC_INCLUDES;PUBLIC_LINKS" ${ARGN})
    if(NOT ARG_SOURCES)
        message(FATAL_ERROR "zexium_add_module(${NAME}): SOURCES is required")
    endif()
    set(target zexium_${NAME})
    add_library(${target} STATIC ${ARG_SOURCES} ${ARG_HEADERS})
    add_library(zexium::${NAME} ALIAS ${target})
    if(ARG_PUBLIC_INCLUDES)
        target_include_directories(${target} PUBLIC ${ARG_PUBLIC_INCLUDES})
    endif()
    if(ARG_PUBLIC_LINKS)
        target_link_libraries(${target} PUBLIC ${ARG_PUBLIC_LINKS})
    endif()
    zexium_apply_warnings(${target})
endfunction()

# Qt 非依存モジュールの直接リンクに Qt が含まれていれば構成時に失敗させる（PLAN §10）。
function(zexium_assert_qt_free TARGET)
    get_target_property(_links ${TARGET} LINK_LIBRARIES)
    foreach(_lib IN LISTS _links)
        if(_lib MATCHES "^Qt[0-9]*::")
            message(FATAL_ERROR "${TARGET} must be Qt-free but links ${_lib}")
        endif()
    endforeach()
endfunction()
