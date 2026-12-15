# The imported crate target lists this directory as an include path, and CMake requires it to exist at configure time.
file(MAKE_DIRECTORY ${CMAKE_CURRENT_BINARY_DIR}/Generated)
import_rust_crate(
    MANIFEST_PATH Rust/Cargo.toml
    CRATE_NAME libdiff_rust
    FEATURES allocator
    FFI_OUTPUT_DIR ${CMAKE_CURRENT_BINARY_DIR}/Generated
    FFI_HEADER LibDiffRustFFI.h
)
test_rust_crate(MANIFEST_PATH Rust/Cargo.toml CRATE_NAME libdiff_rust)

# LibDiff has no C++ translation units. Format.h and Generator.h wrap the Rust crate in inline functions.
add_library(LibDiff INTERFACE)
target_link_libraries(LibDiff INTERFACE AK libdiff_rust)
