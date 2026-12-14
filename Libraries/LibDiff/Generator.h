/*
 * Copyright (c) 2021, Mustafa Quraish <mustafa@serenityos.org>
 * Copyright (c) 2023, Shannon Booth <shannon@serenityos.org>
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#pragma once

#include <AK/Error.h>
#include <AK/ScopeGuard.h>
#include <AK/Vector.h>
#include <LibDiff/Generated/LibDiffRustFFI.h>
#include <LibDiff/Hunks.h>
#include <errno.h>

namespace Diff {

// The line diff is computed in Rust (Libraries/LibDiff/Rust). This converts its result into Diff::Hunk values.
inline ErrorOr<Vector<Hunk>> from_text(StringView old_text, StringView new_text, size_t context = 0)
{
    auto* handle = ladybird_diff_generate(Detail::bytes_of(old_text), old_text.length(), Detail::bytes_of(new_text), new_text.length(), context);
    if (!handle)
        return Error::from_errno(ENOMEM);
    ScopeGuard destroy_handle { [&] { ladybird_diff_hunks_destroy(handle); } };

    auto const hunk_count = ladybird_diff_hunks_count(handle);
    Vector<Hunk> hunks;
    TRY(hunks.try_ensure_capacity(hunk_count));

    for (size_t hunk_index = 0; hunk_index < hunk_count; ++hunk_index) {
        auto const location = ladybird_diff_hunks_location(handle, hunk_index);
        auto const line_count = ladybird_diff_hunks_line_count(handle, hunk_index);

        Hunk hunk;
        hunk.location = HunkLocation {
            .old_range = Range { location.old_start, location.old_count },
            .new_range = Range { location.new_start, location.new_count },
        };
        TRY(hunk.lines.try_ensure_capacity(line_count));

        for (size_t line_index = 0; line_index < line_count; ++line_index) {
            auto const view = ladybird_diff_hunks_line(handle, hunk_index, line_index);
            auto content = TRY(String::from_utf8(Detail::string_view_of(view.data, view.len)));
            TRY(hunk.lines.try_append(Line { static_cast<Line::Operation>(view.operation), move(content) }));
        }

        TRY(hunks.try_append(move(hunk)));
    }

    return hunks;
}

}
