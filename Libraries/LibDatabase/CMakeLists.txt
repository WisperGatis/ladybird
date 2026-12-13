set(SOURCES
    Database.cpp
)

import_rust_crate(MANIFEST_PATH Rust/Cargo.toml CRATE_NAME libdatabase_rust FFI_HEADER RustFFI.h)

if (CMAKE_VERSION VERSION_GREATER_EQUAL 4.3.1)
    set(LIBDATABASE_SQLITE SQLite3::SQLite3)
else()
    set(LIBDATABASE_SQLITE SQLite::SQLite3)
endif()

target_link_libraries(libdatabase_rust INTERFACE ${LIBDATABASE_SQLITE})

ladybird_lib(LibDatabase database EXPLICIT_SYMBOL_EXPORT)
target_link_libraries(LibDatabase PRIVATE libdatabase_rust LibCore ${LIBDATABASE_SQLITE})
