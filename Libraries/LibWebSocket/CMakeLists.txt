set(SOURCES
    ConnectionInfo.cpp
    Impl/WebSocketImpl.cpp
    WebSocket.cpp
)

ladybird_lib(LibWebSocket websocket)
# The imported crate target lists this directory as an include path, and CMake requires it to exist at configure time.
file(MAKE_DIRECTORY ${CMAKE_CURRENT_BINARY_DIR}/Generated)
import_rust_crate(
    MANIFEST_PATH Rust/Cargo.toml
    CRATE_NAME libwebsocket_rust
    FEATURES allocator
    FFI_OUTPUT_DIR ${CMAKE_CURRENT_BINARY_DIR}/Generated
    FFI_HEADER LibWebSocketRustFFI.h
)
test_rust_crate(MANIFEST_PATH Rust/Cargo.toml CRATE_NAME libwebsocket_rust)
target_link_libraries(LibWebSocket PRIVATE LibCore LibCrypto LibHTTP LibURL LibDNS libwebsocket_rust)
