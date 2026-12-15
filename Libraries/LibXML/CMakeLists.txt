set(SOURCES
    Parser/Parser.cpp
    DOM/Node.cpp
)

ladybird_lib(LibXML xml EXPLICIT_SYMBOL_EXPORT)

# The imported crate target lists this directory as an include path, and CMake requires it to exist at configure time.
file(MAKE_DIRECTORY ${CMAKE_CURRENT_BINARY_DIR}/Generated)
import_rust_crate(
    MANIFEST_PATH Rust/Cargo.toml
    CRATE_NAME libxml_rust
    FEATURES allocator
    FFI_OUTPUT_DIR ${CMAKE_CURRENT_BINARY_DIR}/Generated
    FFI_HEADER LibXMLRustFFI.h
)
target_link_libraries(LibXML PRIVATE LibXml2::LibXml2 libxml_rust)
ladybird_hide_rust_crate_symbols(LibXML libxml_rust)
test_rust_crate(MANIFEST_PATH Rust/Cargo.toml CRATE_NAME libxml_rust)
