/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#include <AK/Assertions.h>
#include <LibRequests/ALPNHttpVersion.h>
#include <RustFFI.h>

namespace Requests {

ByteString alpn_http_version_to_byte_string(ALPNHttpVersion version)
{
    u8 const* data = nullptr;
    size_t length = 0;
    bool found = ladybird_requests_alpn_http_version_name(static_cast<u32>(version), &data, &length);
    VERIFY(found);
    return ByteString { StringView { reinterpret_cast<char const*>(data), length } };
}

}
