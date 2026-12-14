set(SOURCES
    Document.cpp
    Highlighter.cpp
)

ladybird_lib(LibSyntax syntax)
import_rust_crate(MANIFEST_PATH Rust/Cargo.toml CRATE_NAME libsyntax_rust FEATURES allocator FFI_OUTPUT_DIR ${CMAKE_CURRENT_BINARY_DIR}/Generated FFI_HEADER LibSyntaxRustFFI.h)
target_link_libraries(LibSyntax PRIVATE libsyntax_rust)
ladybird_hide_rust_crate_symbols(LibSyntax libsyntax_rust)
test_rust_crate(MANIFEST_PATH Rust/Cargo.toml CRATE_NAME libsyntax_rust)
