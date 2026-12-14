set(SOURCES
    Main.cpp
)

ladybird_lib(LibMain main TYPE STATIC)
import_rust_crate(MANIFEST_PATH Rust/Cargo.toml CRATE_NAME libmain_rust FEATURES allocator FFI_OUTPUT_DIR ${CMAKE_CURRENT_BINARY_DIR}/Generated FFI_HEADER LibMainRustFFI.h)
target_link_libraries(LibMain PUBLIC libmain_rust)
test_rust_crate(MANIFEST_PATH Rust/Cargo.toml CRATE_NAME libmain_rust)
