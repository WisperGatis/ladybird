/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#include <AK/Assertions.h>
#include <LibRequests/NetworkError.h>
#include <RustFFI.h>

namespace Requests {

StringView network_error_to_string(NetworkError network_error)
{
    u8 const* data = nullptr;
    size_t length = 0;
    bool found = ladybird_requests_network_error_message(static_cast<u32>(network_error), &data, &length);
    VERIFY(found);
    return StringView { reinterpret_cast<char const*>(data), length };
}

}
