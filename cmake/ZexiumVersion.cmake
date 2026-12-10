include_guard(GLOBAL)

# tools/build.lua が -DZEXIUM_VERSION_* を渡す。未指定時は暫定値。
foreach(_part MAJOR MINOR PATCH)
    if(NOT DEFINED ZEXIUM_VERSION_${_part})
        set(ZEXIUM_VERSION_${_part} 0)
    endif()
endforeach()
if(NOT DEFINED ZEXIUM_VERSION_STRING)
    set(ZEXIUM_VERSION_STRING "0.0.0")
endif()
if(NOT DEFINED ZEXIUM_VERSION_CODENAME)
    set(ZEXIUM_VERSION_CODENAME "Unstable")
endif()

# modules/core/include/zexium/core/version.hpp が参照するマクロを定義する
function(zexium_apply_version TARGET)
    target_compile_definitions(${TARGET} PUBLIC
        ZEXIUM_VERSION_MAJOR=${ZEXIUM_VERSION_MAJOR}
        ZEXIUM_VERSION_MINOR=${ZEXIUM_VERSION_MINOR}
        ZEXIUM_VERSION_PATCH=${ZEXIUM_VERSION_PATCH}
        ZEXIUM_VERSION_STRING="${ZEXIUM_VERSION_STRING}"
        ZEXIUM_VERSION_CODENAME="${ZEXIUM_VERSION_CODENAME}"
    )
endfunction()
