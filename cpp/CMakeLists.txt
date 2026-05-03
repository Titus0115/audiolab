cmake_minimum_required(VERSION 3.16)
project(noise_reduction)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_POSITION_INDEPENDENT_CODE ON)

if(WIN32)
    set(CMAKE_MSVC_RUNTIME_LIBRARY "MultiThreaded$<$<CONFIG:Debug>:Debug>DLL")
endif()

add_library(noise_reduction SHARED
    src/noise_reduction.cpp
)

target_include_directories(noise_reduction PUBLIC
    ${CMAKE_CURRENT_SOURCE_DIR}/include
)

set_target_properties(noise_reduction PROPERTIES
    OUTPUT_NAME "noise_reduction"
    WINDOWS_EXPORT_ALL_SYMBOLS ON
)

if(MSVC)
    target_compile_options(noise_reduction PRIVATE /W4 /O2)
else()
    target_compile_options(noise_reduction PRIVATE -Wall -Wextra -O3)
endif()
