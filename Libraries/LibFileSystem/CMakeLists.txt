# The generated header goes in its own directory. import_rust_crate adds that directory to the include path of every
# library that links LibFileSystem, so it must not hold a generic name such as RustFFI.h that other libraries use.
import_rust_crate(
    MANIFEST_PATH Rust/Cargo.toml
    CRATE_NAME libfilesystem_rust
    FEATURES allocator
    FFI_OUTPUT_DIR ${CMAKE_CURRENT_BINARY_DIR}/Generated
    FFI_HEADER LibFileSystemRustFFI.h
)
test_rust_crate(MANIFEST_PATH Rust/Cargo.toml CRATE_NAME libfilesystem_rust)

# LibFileSystem has no C++ translation units. FileSystem.h wraps the Rust crate in inline functions.
add_library(LibFileSystem INTERFACE)
target_link_libraries(LibFileSystem INTERFACE LibCore libfilesystem_rust)
