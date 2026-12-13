import_rust_crate(MANIFEST_PATH Rust/Cargo.toml CRATE_NAME libregex_rust FEATURES allocator FFI_HEADER RustFFI.h)

# LibRegex no longer has C++ sources. Its consumers use the Rust regex engine through RustFFI.h.
add_library(LibRegex INTERFACE)
target_link_libraries(LibRegex INTERFACE libregex_rust LibUnicode)
if ((LINUX OR BSD) AND BUILD_SHARED_LIBS)
    # Keep the Rust crate's symbols local to each library that links them, as LibJS does.
    get_target_property(libregex_rust_archive libregex_rust IMPORTED_LOCATION)
    cmake_path(GET libregex_rust_archive FILENAME libregex_rust_archive_name)
    target_link_options(LibRegex INTERFACE "LINKER:--exclude-libs,${libregex_rust_archive_name}")
endif()
if ((LINUX OR BSD) AND NOT BUILD_SHARED_LIBS)
    target_link_options(LibRegex INTERFACE LINKER:--allow-multiple-definition)
endif()
