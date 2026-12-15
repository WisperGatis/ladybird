# The imported crate target lists this directory as an include path, and CMake requires it to exist at configure time.
file(MAKE_DIRECTORY ${CMAKE_CURRENT_BINARY_DIR}/Generated)
import_rust_crate(
    MANIFEST_PATH Rust/Cargo.toml
    CRATE_NAME libwakelock_rust
    FEATURES allocator
    FFI_OUTPUT_DIR ${CMAKE_CURRENT_BINARY_DIR}/Generated
    FFI_HEADER LibWakeLockRustFFI.h
)
test_rust_crate(MANIFEST_PATH Rust/Cargo.toml CRATE_NAME libwakelock_rust)

set(SOURCES
    DisplaySleepInhibitor.cpp
)

ladybird_lib(LibWakeLock wakelock)
target_link_libraries(LibWakeLock PRIVATE libwakelock_rust)

if (APPLE)
    target_link_libraries(LibWakeLock PRIVATE "-framework CoreFoundation" "-framework IOKit")
endif()
