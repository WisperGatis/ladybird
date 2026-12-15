/*
 * Copyright (c) 2024-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#pragma once

#include <AK/StringView.h>

namespace Requests {

enum class NetworkError {
    UnableToResolveProxy,
    UnableToResolveHost,
    UnableToConnect,
    TimeoutReached,
    TooManyRedirects,
    SSLHandshakeFailed,
    SSLVerificationFailed,
    MalformedUrl,
    IncompleteContent,
    InvalidContentEncoding,
    RequestServerDied,
    CacheReadFailed,
    Unknown,
};

// The messages live in Libraries/LibRequests/Rust/src/network_error.rs.
StringView network_error_to_string(NetworkError network_error);

}
