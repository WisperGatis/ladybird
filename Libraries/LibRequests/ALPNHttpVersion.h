/*
 * Copyright (c) 2024-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#pragma once

#include <AK/ByteString.h>

namespace Requests {

// https://www.iana.org/assignments/tls-extensiontype-values/tls-extensiontype-values.xhtml#alpn-protocol-ids
enum class ALPNHttpVersion {
    None,
    Http1_0,
    Http1_1,
    Http2_TLS,
    Http2_TCP,
    Http3,
};

// The identifier names live in Libraries/LibRequests/Rust/src/alpn_http_version.rs.
ByteString alpn_http_version_to_byte_string(ALPNHttpVersion version);

}
