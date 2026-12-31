/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#pragma once

#include <AK/Format.h>
#include <AK/StringView.h>
#include <AK/Vector.h>
#include <LibCore/System.h>
#include <LibMain/Generated/LibMainRustFFI.h>
#include <LibMain/Main.h>
#include <string.h>
#if defined(AK_OS_WINDOWS)
#    include <AK/Windows.h>
#endif

namespace Main {

inline int return_code_for_errors()
{
    return libmain_return_code_for_errors();
}

inline void set_return_code_for_errors(int code)
{
    libmain_set_return_code_for_errors(code);
}

// Runs the executable's ladybird_main() with the process arguments. The Rust main() in Libraries/LibMain/Rust owns the
// process start-up and calls this through LADYBIRD_MAIN_ENTRY(). The rlimit result is passed in because the warning is
// formatted with the C++ Error type.
template<typename EntryFunction>
int run_entry(int argc, char** argv, int rlimit_step, int rlimit_errno, EntryFunction&& entry)
{
#if defined(AK_OS_WINDOWS)
    (void)rlimit_step;
    (void)rlimit_errno;
    windows_init();
#else
    switch (rlimit_step) {
    case LIBMAIN_RLIMIT_OK:
        break;
    case LIBMAIN_RLIMIT_GETRLIMIT_FAILED:
        warnln("Unable to increase open file limit: {}", Error::from_syscall("getrlimit"sv, rlimit_errno));
        break;
    case LIBMAIN_RLIMIT_SETRLIMIT_FAILED:
        warnln("Unable to increase open file limit: {}", Error::from_syscall("setrlimit"sv, rlimit_errno));
        break;
    }
#endif

    Vector<StringView> arguments;
    arguments.ensure_capacity(argc);
    for (int i = 0; i < argc; ++i)
        arguments.unchecked_append({ argv[i], strlen(argv[i]) });

    auto result = entry({
        .argc = argc,
        .argv = argv,
        .strings = arguments.span(),
    });

#if defined(AK_OS_WINDOWS)
    windows_shutdown();
#endif

    if (result.is_error()) {
        auto error = result.release_error();
        warnln("\033[31;1mRuntime error\033[0m: {}", error);
        return return_code_for_errors();
    }
    return result.value();
}

}

// Defines the C entry point that the Rust main() calls. Put this once at the end of each executable's file that defines
// ladybird_main().
#define LADYBIRD_MAIN_ENTRY()                                                                     \
    extern "C" int ladybird_main_entry(int argc, char** argv, int rlimit_step, int rlimit_errno) \
    {                                                                                             \
        return Main::run_entry(argc, argv, rlimit_step, rlimit_errno, ladybird_main);             \
    }
