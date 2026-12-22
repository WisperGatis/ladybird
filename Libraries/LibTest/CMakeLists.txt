add_library(LibTestMain OBJECT TestMain.cpp AssertionHandler.cpp)
target_link_libraries(LibTestMain PUBLIC GenericClangPlugin)

add_library(JavaScriptTestRunnerMain OBJECT JavaScriptTestRunnerMain.cpp)
target_link_libraries(JavaScriptTestRunnerMain PRIVATE LibJS LibGC)

set(SOURCES
    TestSuite.cpp
)

# The imported crate target lists this directory as an include path, and CMake requires it to exist at configure time.
file(MAKE_DIRECTORY ${CMAKE_CURRENT_BINARY_DIR}/Generated)
import_rust_crate(
    MANIFEST_PATH Rust/Cargo.toml
    CRATE_NAME libtest_rust
    FEATURES allocator
    FFI_OUTPUT_DIR ${CMAKE_CURRENT_BINARY_DIR}/Generated
    FFI_HEADER LibTestRustFFI.h
)
test_rust_crate(MANIFEST_PATH Rust/Cargo.toml CRATE_NAME libtest_rust)

add_library(LibTest ${SOURCES})
ladybird_generate_export_header(LibTest test)
target_link_libraries(LibTest PRIVATE AK LibCore LibFileSystem libtest_rust)
set_target_properties(LibTest PROPERTIES OUTPUT_NAME lagom-test)
