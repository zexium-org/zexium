include_guard(GLOBAL)

# ZEXIUM_BUILD_TESTS=ON 時のみ include される。Qt6::Test はここでのみ要求する。
find_package(Qt6 REQUIRED COMPONENTS Test)

# zexium_add_test(NAME <name> SOURCES <files...> LINKS <targets...>)
# 生成物: 実行ファイル zexium_Test_<name>、CTest 登録名 <name>
function(zexium_add_test)
    cmake_parse_arguments(ARG "" "NAME" "SOURCES;LINKS" ${ARGN})
    set(target zexium_Test_${ARG_NAME})
    add_executable(${target} ${ARG_SOURCES})
    target_link_libraries(${target} PRIVATE Qt6::Test ${ARG_LINKS})
    add_test(NAME ${ARG_NAME} COMMAND ${target})
    if(WIN32)
        # Carla の DLL を実行時に解決する
        set_tests_properties(${ARG_NAME} PROPERTIES
            ENVIRONMENT_MODIFICATION "PATH=path_list_prepend:${CMAKE_SOURCE_DIR}/vendor/carla/lib")
    endif()
endfunction()

# Qt 非依存モジュール用。doctest（ヘッダオンリー）を使い、Qt Test に依存しない。
# zexium_add_pure_test(NAME <n> SOURCES <files...> LINKS <targets...>)
find_package(doctest CONFIG REQUIRED)
function(zexium_add_pure_test)
    cmake_parse_arguments(ARG "" "NAME" "SOURCES;LINKS" ${ARGN})
    set(target zexium_Test_${ARG_NAME})
    add_executable(${target} ${ARG_SOURCES})
    target_link_libraries(${target} PRIVATE doctest::doctest ${ARG_LINKS})
    add_test(NAME ${ARG_NAME} COMMAND ${target})
endfunction()

# tca のテスト用ヘッダ（TestStore、TestScheduler）。本番ターゲットはリンクしない。
add_library(zexium_TcaTesting INTERFACE)
add_library(zexium::TcaTesting ALIAS zexium_TcaTesting)
target_include_directories(zexium_TcaTesting INTERFACE ${CMAKE_SOURCE_DIR}/modules/tca/testing/include)
target_link_libraries(zexium_TcaTesting INTERFACE zexium_Tca)
