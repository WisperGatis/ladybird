set(SOURCES
    Document.cpp
    Highlighter.cpp
)

ladybird_lib(LibSyntax syntax)

# The imported crate target lists this directory as an include path, and CMake requires it to exist at configure time.
file(MAKE_DIRECTORY ${CMAKE_CURRENT_BINARY_DIR}/Generated)
import_rust_crate(MANIFEST_PATH Rust/Cargo.toml CRATE_NAME libsyntax_rust FEATURES allocator FFI_OUTPUT_DIR ${CMAKE_CURRENT_BINARY_DIR}/Generated FFI_HEADER LibSyntaxRustFFI.h)
target_link_libraries(LibSyntax PRIVATE libsyntax_rust)
ladybird_hide_rust_crate_symbols(LibSyntax libsyntax_rust)
test_rust_crate(MANIFEST_PATH Rust/Cargo.toml CRATE_NAME libsyntax_rust)
