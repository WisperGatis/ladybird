set(SOURCES
    Main.cpp
)

ladybird_lib(LibMain main TYPE STATIC)
# The imported crate target lists this directory as an include path, and CMake requires it to exist at configure time.
file(MAKE_DIRECTORY ${CMAKE_CURRENT_BINARY_DIR}/Generated)
import_rust_crate(MANIFEST_PATH Rust/Cargo.toml CRATE_NAME libmain_rust FEATURES allocator FFI_OUTPUT_DIR ${CMAKE_CURRENT_BINARY_DIR}/Generated FFI_HEADER LibMainRustFFI.h)
target_link_libraries(LibMain PUBLIC libmain_rust)
test_rust_crate(MANIFEST_PATH Rust/Cargo.toml CRATE_NAME libmain_rust)
