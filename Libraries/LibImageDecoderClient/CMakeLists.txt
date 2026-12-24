set(SOURCES
    Client.cpp
)

if (NOT SERENITYOS)
    compile_ipc(../../Services/ImageDecoder/ImageDecoderClient.ipc ../../Services/ImageDecoder/ImageDecoderClientEndpoint.h)
    compile_ipc(../../Services/ImageDecoder/ImageDecoderServer.ipc ../../Services/ImageDecoder/ImageDecoderServerEndpoint.h)
endif()

set(GENERATED_SOURCES
    ../../Services/ImageDecoder/ImageDecoderClientEndpoint.h
    ../../Services/ImageDecoder/ImageDecoderServerEndpoint.h
)

# The imported crate target lists this directory as an include path, and CMake requires it to exist at configure time.
file(MAKE_DIRECTORY ${CMAKE_CURRENT_BINARY_DIR}/Generated)
import_rust_crate(MANIFEST_PATH Rust/Cargo.toml CRATE_NAME libimagedecoderclient_rust FEATURES allocator FFI_OUTPUT_DIR ${CMAKE_CURRENT_BINARY_DIR}/Generated FFI_HEADER LibImageDecoderClientRustFFI.h)
test_rust_crate(MANIFEST_PATH Rust/Cargo.toml CRATE_NAME libimagedecoderclient_rust)

ladybird_lib(LibImageDecoderClient imagedecoderclient)
target_link_libraries(LibImageDecoderClient PRIVATE LibCore LibIPC LibGfx libimagedecoderclient_rust)
ladybird_hide_rust_crate_symbols(LibImageDecoderClient libimagedecoderclient_rust)
