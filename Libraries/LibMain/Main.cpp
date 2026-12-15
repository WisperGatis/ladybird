/*
 * Copyright (c) 2021, Andreas Kling <andreas@ladybird.org>
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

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

// The state and the process setup live in Rust (Libraries/LibMain/Rust). main() stays here because ladybird_main() is
// still a C++ function.

namespace Main {

int return_code_for_errors()
{
    return libmain_return_code_for_errors();
}

void set_return_code_for_errors(int code)
{
    libmain_set_return_code_for_errors(code);
}

}

int main(int argc, char** argv)
{
    libmain_set_time_zone();

#if defined(AK_OS_WINDOWS)
    windows_init();
#else
    // Raise the open file limit well above the platform default. Each decoded image is backed by its own shared-memory
    // file descriptor — so a document with thousands of images (or many open tabs) otherwise exhausts the descriptor
    // table, and aborts when the next descriptor is sent over IPC.
    int errno_value = 0;
    switch (libmain_raise_open_file_limit(65536, &errno_value)) {
    case LIBMAIN_RLIMIT_OK:
        break;
    case LIBMAIN_RLIMIT_GETRLIMIT_FAILED:
        warnln("Unable to increase open file limit: {}", Error::from_syscall("getrlimit"sv, errno_value));
        break;
    case LIBMAIN_RLIMIT_SETRLIMIT_FAILED:
        warnln("Unable to increase open file limit: {}", Error::from_syscall("setrlimit"sv, errno_value));
        break;
    }
#endif

    Vector<StringView> arguments;
    arguments.ensure_capacity(argc);
    for (int i = 0; i < argc; ++i)
        arguments.unchecked_append({ argv[i], strlen(argv[i]) });

    auto result = ladybird_main({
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
        return Main::return_code_for_errors();
    }
    return result.value();
}
