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

# LibWakeLock has no C++ translation units. DisplaySleepInhibitor.h wraps the Rust crate in inline functions.
add_library(LibWakeLock INTERFACE)
target_link_libraries(LibWakeLock INTERFACE libwakelock_rust)

if (APPLE)
    target_link_libraries(LibWakeLock INTERFACE "-framework CoreFoundation" "-framework IOKit")
endif()
