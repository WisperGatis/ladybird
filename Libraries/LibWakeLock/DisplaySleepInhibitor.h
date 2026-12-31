/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#pragma once

#include <AK/Error.h>
#include <AK/StdLibExtras.h>
#include <AK/StringView.h>
#include <LibWakeLock/Generated/LibWakeLockRustFFI.h>

namespace WakeLock {

// The inhibitor is implemented in Rust (Libraries/LibWakeLock/Rust). This class only owns the Rust handle. It has no
// C++ translation unit, as LibFileSystem's FileSystem.h has none either.
class DisplaySleepInhibitor {
public:
    static ErrorOr<DisplaySleepInhibitor> create(StringView reason)
    {
        auto const* reason_bytes = reinterpret_cast<u8 const*>(reason.characters_without_null_termination());
        auto* handle = ladybird_display_sleep_inhibitor_create(reason_bytes, reason.length());
        if (!handle)
            return Error::from_string_literal("Failed to inhibit display sleep");

        return DisplaySleepInhibitor { handle };
    }

    DisplaySleepInhibitor(DisplaySleepInhibitor const&) = delete;
    DisplaySleepInhibitor& operator=(DisplaySleepInhibitor const&) = delete;

    DisplaySleepInhibitor(DisplaySleepInhibitor&& other)
        : m_handle(exchange(other.m_handle, nullptr))
    {
    }

    DisplaySleepInhibitor& operator=(DisplaySleepInhibitor&& other)
    {
        if (this != &other) {
            if (m_handle)
                ladybird_display_sleep_inhibitor_destroy(m_handle);
            m_handle = exchange(other.m_handle, nullptr);
        }
        return *this;
    }

    ~DisplaySleepInhibitor()
    {
        if (m_handle)
            ladybird_display_sleep_inhibitor_destroy(m_handle);
    }

private:
    explicit DisplaySleepInhibitor(void* handle)
        : m_handle(handle)
    {
    }

    void* m_handle { nullptr };
};

}
