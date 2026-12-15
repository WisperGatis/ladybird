set(SOURCES
    ConnectBroker.cpp
    Sandbox.cpp
)

if (LINUX)
    list(APPEND SOURCES
        Seccomp.cpp
    )
endif()

ladybird_lib(LibSandbox sandbox)

# The Seatbelt profile text is built in Rust. The generated header has a name of its own, because import_rust_crate
# adds its output directory to the include path of this library.
# The imported crate target lists this directory as an include path, and CMake requires it to exist at configure time.
file(MAKE_DIRECTORY ${CMAKE_CURRENT_BINARY_DIR}/Generated)
import_rust_crate(
    MANIFEST_PATH Rust/Cargo.toml
    CRATE_NAME libsandbox_rust
    FEATURES allocator
    FFI_OUTPUT_DIR ${CMAKE_CURRENT_BINARY_DIR}/Generated
    FFI_HEADER LibSandboxRustFFI.h
)
target_link_libraries(LibSandbox PRIVATE libsandbox_rust)
ladybird_hide_rust_crate_symbols(LibSandbox libsandbox_rust)
test_rust_crate(MANIFEST_PATH Rust/Cargo.toml CRATE_NAME libsandbox_rust)
