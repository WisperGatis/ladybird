/*
 * Copyright (c) 2020, the SerenityOS developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#include <AK/StringView.h>
#include <AK/Utf16String.h>
#include <RustFFI.h>
#include <stddef.h>
#include <stdint.h>

extern "C" int LLVMFuzzerTestOneInput(uint8_t const* data, size_t size)
{
    AK::set_debug_enabled(false);
    auto pattern = Utf16String::from_utf8_with_replacement_character(StringView(static_cast<unsigned char const*>(data), size));
    RustRegexFlags flags {};
    unsigned char const* error_ptr = nullptr;
    size_t error_len = 0;
    auto view = pattern.utf16_view();
    RustRegex* regex = nullptr;
    if (view.has_ascii_storage()) {
        auto ascii = view.ascii_span();
        regex = rust_regex_compile_ascii(reinterpret_cast<unsigned char const*>(ascii.data()), ascii.size(), flags, &error_ptr, &error_len);
    } else {
        auto utf16 = view.utf16_span();
        regex = rust_regex_compile(reinterpret_cast<unsigned short const*>(utf16.data()), utf16.size(), flags, &error_ptr, &error_len);
    }
    if (regex)
        rust_regex_free(regex);
    if (error_ptr)
        rust_regex_free_error(const_cast<unsigned char*>(error_ptr), error_len);
    return 0;
}
