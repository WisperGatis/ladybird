set(SOURCES
    ALPNHttpVersion.cpp
    CacheSizes.cpp
    NetworkError.cpp
    NetworkUsage.cpp
    Request.cpp
    RequestClient.cpp
    RequestControlClient.cpp
    RequestTimingInfo.cpp
    WebSocket.cpp
)

set(GENERATED_SOURCES
    ../../Services/RequestServer/RequestClientEndpoint.h
    ../../Services/RequestServer/RequestServerControlClientEndpoint.h
    ../../Services/RequestServer/RequestServerControlEndpoint.h
    ../../Services/RequestServer/RequestServerEndpoint.h
)

compile_ipc(${LADYBIRD_SOURCE_DIR}/Services/RequestServer/RequestClient.ipc ${CMAKE_BINARY_DIR}/Services/RequestServer/RequestClientEndpoint.h)
compile_ipc(${LADYBIRD_SOURCE_DIR}/Services/RequestServer/RequestServer.ipc ${CMAKE_BINARY_DIR}/Services/RequestServer/RequestServerEndpoint.h)
compile_ipc(${LADYBIRD_SOURCE_DIR}/Services/RequestServer/RequestServerControlClient.ipc ${CMAKE_BINARY_DIR}/Services/RequestServer/RequestServerControlClientEndpoint.h)
compile_ipc(${LADYBIRD_SOURCE_DIR}/Services/RequestServer/RequestServerControl.ipc ${CMAKE_BINARY_DIR}/Services/RequestServer/RequestServerControlEndpoint.h)

ladybird_lib(LibRequests requests)
import_rust_crate(MANIFEST_PATH Rust/Cargo.toml CRATE_NAME librequests_rust FFI_HEADER RustFFI.h)
target_link_libraries(LibRequests PRIVATE librequests_rust)
ladybird_hide_rust_crate_symbols(LibRequests librequests_rust)
test_rust_crate(MANIFEST_PATH Rust/Cargo.toml CRATE_NAME librequests_rust)
target_link_libraries(LibRequests PRIVATE LibCore LibHTTP LibIPC LibURL)
