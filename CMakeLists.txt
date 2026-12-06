# The program's windows, built with CMake (docs/EDITOR.md), with the app's Rust library. The core crates are built
# and tested by Cargo.
#   cmake --preset windows && cmake --build --preset windows && ctest --preset windows
cmake_minimum_required(VERSION 3.25)
project(TexType LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
if(MSVC)
    add_compile_options(/W4 /WX /utf-8 /permissive-)
endif()

# Qt as tools/qt/build-qt.ps1 builds it (the one pinned version).
set(QT_DIR_TEXTYPE "$ENV{SystemDrive}/TexTypeQt/6.12.1/msvc2022_64" CACHE PATH "the Qt that tools/qt/build-qt.ps1 built")
list(APPEND CMAKE_PREFIX_PATH "${QT_DIR_TEXTYPE}")

# The app's Rust library (app/src/lib.rs) through Corrosion, and the C header of its interface through cbindgen
# (cargo install cbindgen --locked --version 0.29.4).
include(FetchContent)
FetchContent_Declare(Corrosion
    URL https://github.com/corrosion-rs/corrosion/archive/refs/tags/v0.6.1.tar.gz
    URL_HASH SHA256=e9e95b1ee2bad52681f347993fb1a5af5cce458c5ce8a2636c9e476e4babf8e3)
FetchContent_MakeAvailable(Corrosion)
corrosion_import_crate(MANIFEST_PATH Cargo.toml CRATES app CRATE_TYPES staticlib)

find_program(CBINDGEN cbindgen REQUIRED)
set(APP_FFI_DIR "${CMAKE_BINARY_DIR}/include")
# the header follows every file of the interface (a new file is found at the next configure)
file(GLOB APP_FFI_SOURCES CONFIGURE_DEPENDS app/src/ffi/*.rs)
add_custom_command(
    OUTPUT "${APP_FFI_DIR}/app_ffi.h"
    COMMAND "${CBINDGEN}" --config app/cbindgen.toml --output "${APP_FFI_DIR}/app_ffi.h" app
    DEPENDS ${APP_FFI_SOURCES} app/cbindgen.toml
    WORKING_DIRECTORY "${CMAKE_SOURCE_DIR}"
    COMMENT "the C header of the app's interface")
add_custom_target(app_ffi_header DEPENDS "${APP_FFI_DIR}/app_ffi.h")
add_library(app_ffi INTERFACE)
target_include_directories(app_ffi INTERFACE "${APP_FFI_DIR}")
target_link_libraries(app_ffi INTERFACE app)
add_dependencies(app_ffi app_ffi_header)

enable_testing()
add_subdirectory(ui/window)
