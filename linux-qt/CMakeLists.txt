cmake_minimum_required(VERSION 3.22)

project(redstone-nbt-qt VERSION 2.0.0 LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_AUTORCC ON)

find_package(Qt6 REQUIRED COMPONENTS Widgets)
qt_standard_project_setup()

set(NATIVE_ROOT "${CMAKE_CURRENT_SOURCE_DIR}/..")
set(RUST_FFI_INCLUDE "${NATIVE_ROOT}/core-ffi/generated")
set(RUST_FFI_LIB "${NATIVE_ROOT}/target/release/libredstone_nbt_ffi.a")

# Automatically build the Rust CXX static library if needed
add_custom_target(rust_core_ffi
    COMMAND cargo build --release -p redstone-nbt-ffi
    WORKING_DIRECTORY "${NATIVE_ROOT}"
    COMMENT "Building Rust redstone-nbt-ffi staticlib..."
    BYPRODUCTS "${RUST_FFI_LIB}" "${RUST_FFI_INCLUDE}/redstone_nbt_ffi.h"
)

qt_add_executable(redstone-nbt-qt
    resources.qrc
    src/main.cpp
    src/NbtTreeModel.h
    src/NbtTreeModel.cpp
    src/NbtItemDelegate.h
    src/NbtItemDelegate.cpp
    src/Dialogs.h
    src/Dialogs.cpp
    src/MainWindow.h
    src/MainWindow.cpp
)

add_dependencies(redstone-nbt-qt rust_core_ffi)

target_include_directories(redstone-nbt-qt PRIVATE
    "${CMAKE_CURRENT_SOURCE_DIR}/src"
    "${RUST_FFI_INCLUDE}"
)

target_link_libraries(redstone-nbt-qt PRIVATE
    Qt6::Widgets
    "${RUST_FFI_LIB}"
    pthread
    dl
    m
)

if(CMAKE_CXX_COMPILER_ID MATCHES "GNU|Clang")
    target_compile_options(redstone-nbt-qt PRIVATE -Wall -Wextra -Wpedantic)
endif()
