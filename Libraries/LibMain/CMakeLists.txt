# LibMain has no C++ sources. Main() lives in the Rust crate, and Main.h and Entry.h are header-only wrappers.
add_library(LibMain INTERFACE)
import_rust_crate(MANIFEST_PATH Rust/Cargo.toml CRATE_NAME libmain_rust FEATURES allocator FFI_OUTPUT_DIR ${CMAKE_CURRENT_BINARY_DIR}/Generated FFI_HEADER LibMainRustFFI.h)
target_link_libraries(LibMain INTERFACE libmain_rust)
test_rust_crate(MANIFEST_PATH Rust/Cargo.toml CRATE_NAME libmain_rust)
