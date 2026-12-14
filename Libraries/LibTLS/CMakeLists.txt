add_cxx_compile_options(-Wvla)

set(SOURCES
    TLSv12.cpp
)

ladybird_lib(LibTLS tls)
import_rust_crate(MANIFEST_PATH Rust/Cargo.toml CRATE_NAME libtls_rust FEATURES allocator FFI_HEADER RustFFI.h)
target_link_libraries(LibTLS PRIVATE libtls_rust)
ladybird_hide_rust_crate_symbols(LibTLS libtls_rust)
test_rust_crate(MANIFEST_PATH Rust/Cargo.toml CRATE_NAME libtls_rust)
target_link_libraries(LibTLS PRIVATE LibCore LibCrypto LibFileSystem)

target_link_libraries(LibTLS PUBLIC OpenSSL::SSL)
