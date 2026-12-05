# The program's windows, built with CMake (docs/EDITOR.md). The core crates are built and tested by Cargo.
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

enable_testing()
add_subdirectory(ui/window)
