import_rust_crate(MANIFEST_PATH Rust/Cargo.toml CRATE_NAME libfilesystem_rust FEATURES allocator FFI_HEADER LibFileSystemRustFFI.h)
test_rust_crate(MANIFEST_PATH Rust/Cargo.toml CRATE_NAME libfilesystem_rust)

# LibFileSystem has no C++ translation units. FileSystem.h wraps the Rust crate in inline functions.
add_library(LibFileSystem INTERFACE)
target_link_libraries(LibFileSystem INTERFACE LibCore libfilesystem_rust)
