/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#include <LibWakeLock/DisplaySleepInhibitor.h>

#include <AK/StdLibExtras.h>
#include <LibWakeLock/Generated/LibWakeLockRustFFI.h>

namespace WakeLock {

ErrorOr<DisplaySleepInhibitor> DisplaySleepInhibitor::create(StringView reason)
{
    auto const* reason_bytes = reinterpret_cast<u8 const*>(reason.characters_without_null_termination());
    auto* handle = ladybird_display_sleep_inhibitor_create(reason_bytes, reason.length());
    if (!handle)
        return Error::from_string_literal("Failed to inhibit display sleep");

    return DisplaySleepInhibitor { handle };
}

DisplaySleepInhibitor::DisplaySleepInhibitor(void* handle)
    : m_handle(handle)
{
}

DisplaySleepInhibitor::DisplaySleepInhibitor(DisplaySleepInhibitor&& other)
    : m_handle(exchange(other.m_handle, nullptr))
{
}

DisplaySleepInhibitor& DisplaySleepInhibitor::operator=(DisplaySleepInhibitor&& other)
{
    if (this != &other) {
        if (m_handle)
            ladybird_display_sleep_inhibitor_destroy(m_handle);
        m_handle = exchange(other.m_handle, nullptr);
    }
    return *this;
}

DisplaySleepInhibitor::~DisplaySleepInhibitor()
{
    if (m_handle)
        ladybird_display_sleep_inhibitor_destroy(m_handle);
}

}
