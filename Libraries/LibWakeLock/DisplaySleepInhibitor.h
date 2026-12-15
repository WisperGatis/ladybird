/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#pragma once

#include <AK/Error.h>
#include <AK/StringView.h>

namespace WakeLock {

// The inhibitor is implemented in Rust (Libraries/LibWakeLock/Rust). This class only owns its handle.
class DisplaySleepInhibitor {
public:
    static ErrorOr<DisplaySleepInhibitor> create(StringView reason);

    DisplaySleepInhibitor(DisplaySleepInhibitor const&) = delete;
    DisplaySleepInhibitor& operator=(DisplaySleepInhibitor const&) = delete;

    DisplaySleepInhibitor(DisplaySleepInhibitor&&);
    DisplaySleepInhibitor& operator=(DisplaySleepInhibitor&&);

    ~DisplaySleepInhibitor();

private:
    explicit DisplaySleepInhibitor(void* handle);

    void* m_handle { nullptr };
};

}
