cmake_minimum_required(VERSION 4.0)
project(zexium LANGUAGES CXX C)

option(ZEXIUM_BUILD_TESTS "Build tests (isolated from production targets)" OFF)
option(ZEXIUM_WARNINGS_AS_ERRORS "Treat warnings as errors" OFF)

list(PREPEND CMAKE_MODULE_PATH "${CMAKE_SOURCE_DIR}/cmake")

include(ZexiumDependencies)
include(ZexiumModule)
include(ZexiumVersion)
include(ZexiumShaders)
include(ZexiumModules)
include(ZexiumApp)

if(ZEXIUM_BUILD_TESTS)
    enable_testing()
    include(ZexiumTest)
    foreach(_module core tca clients features live legacy engine script ui)
        add_subdirectory(modules/${_module}/tests)
    endforeach()
endif()
