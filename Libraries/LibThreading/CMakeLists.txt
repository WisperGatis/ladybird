set(SOURCES
    Thread.cpp
    ThreadPool.cpp
)

ladybird_lib(LibThreading threading)
import_rust_crate(
    MANIFEST_PATH Rust/Cargo.toml
    CRATE_NAME libthreading_rust
    FEATURES allocator
    FFI_OUTPUT_DIR ${CMAKE_CURRENT_BINARY_DIR}/Generated
    FFI_HEADER LibThreadingRustFFI.h
)
test_rust_crate(MANIFEST_PATH Rust/Cargo.toml CRATE_NAME libthreading_rust)
target_link_libraries(LibThreading PRIVATE LibCore libthreading_rust)
ladybird_hide_rust_crate_symbols(LibThreading libthreading_rust)

if (WIN32)
    target_include_directories(LibThreading PUBLIC $<BUILD_INTERFACE:${PTHREAD_INCLUDE_DIR}>)
    target_link_libraries(LibThreading PUBLIC ${PTHREAD_LIBRARY})
endif()
