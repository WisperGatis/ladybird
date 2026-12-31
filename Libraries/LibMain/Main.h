/*
 * Copyright (c) 2021, Andreas Kling <andreas@ladybird.org>
 * Copyright (c) 2022, the SerenityOS developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#pragma once

#include <AK/Error.h>
#include <AK/Span.h>
#include <AK/StringView.h>

namespace Main {

struct Arguments {
    int argc {};
    char** argv {};
    Span<StringView> strings;
};

// The exit code used when a tool reports an error. The state is kept in the Rust crate, and the definitions are in
// LibMain/Entry.h.
inline int return_code_for_errors();
inline void set_return_code_for_errors(int);

}

ErrorOr<int> ladybird_main(Main::Arguments);
