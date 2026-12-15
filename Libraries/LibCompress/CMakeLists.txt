set(SOURCES
    Brotli.cpp
    Deflate.cpp
    GenericZlib.cpp
    Gzip.cpp
    Zlib.cpp
)

ladybird_lib(LibCompress compress)
# The imported crate target lists this directory as an include path, and CMake requires it to exist at configure time.
file(MAKE_DIRECTORY ${CMAKE_CURRENT_BINARY_DIR}/Generated)
import_rust_crate(
    MANIFEST_PATH Rust/Cargo.toml
    CRATE_NAME libcompress_rust
    FEATURES allocator
    FFI_OUTPUT_DIR ${CMAKE_CURRENT_BINARY_DIR}/Generated
    FFI_HEADER LibCompressRustFFI.h
)
target_link_libraries(LibCompress PRIVATE LibCore LibCrypto libcompress_rust)

target_link_libraries(LibCompress PRIVATE ${BROTLI_TARGETS})
ladybird_hide_rust_crate_symbols(LibCompress libcompress_rust)
test_rust_crate(MANIFEST_PATH Rust/Cargo.toml CRATE_NAME libcompress_rust)
