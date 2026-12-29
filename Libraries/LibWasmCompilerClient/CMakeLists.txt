# The imported crate target lists this directory as an include path, and CMake requires it to exist at configure time.
file(MAKE_DIRECTORY ${CMAKE_CURRENT_BINARY_DIR}/Generated)
import_rust_crate(
    MANIFEST_PATH Rust/Cargo.toml
    CRATE_NAME libwasmcompilerclient_rust
    FEATURES allocator
    FFI_OUTPUT_DIR ${CMAKE_CURRENT_BINARY_DIR}/Generated
    FFI_HEADER LibWasmCompilerClientRustFFI.h
)
test_rust_crate(MANIFEST_PATH Rust/Cargo.toml CRATE_NAME libwasmcompilerclient_rust)

set(SOURCES
    Client.cpp
    State.cpp
    ThreadedClient.cpp
)

compile_ipc(../../Services/WasmCompiler/WasmCompilerClient.ipc ../../Services/WasmCompiler/WasmCompilerClientEndpoint.h)
compile_ipc(../../Services/WasmCompiler/WasmCompilerServer.ipc ../../Services/WasmCompiler/WasmCompilerServerEndpoint.h)

set(GENERATED_SOURCES
    ../../Services/WasmCompiler/WasmCompilerClientEndpoint.h
    ../../Services/WasmCompiler/WasmCompilerServerEndpoint.h
)

ladybird_lib(LibWasmCompilerClient wasmcompilerclient)
target_link_libraries(LibWasmCompilerClient PRIVATE LibCore LibIPC LibThreading libwasmcompilerclient_rust)
target_compile_definitions(LibWasmCompilerClient PUBLIC HAVE_WASM_COMPILER_SERVICE=1)
