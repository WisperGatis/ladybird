/*
 * Copyright (c) 2020, Itamar S. <itamar8910@gmail.com>
 * Copyright (c) 2023, Shannon Booth <shannon@serenityos.org>
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#pragma once

#include <AK/Error.h>
#include <AK/Stream.h>
#include <AK/Vector.h>
#include <LibDiff/Generated/LibDiffRustFFI.h>
#include <LibDiff/Hunks.h>
#include <errno.h>

namespace Diff {

enum class ColorOutput {
    Yes,
    No,
};

// The unified text is formatted in Rust (Libraries/LibDiff/Rust). These functions write the bytes it returns.
inline ErrorOr<void> write_unified(Hunk const& hunk, Stream& stream, ColorOutput color_output = ColorOutput::No)
{
    Vector<LadybirdDiffLineView> views;
    TRY(views.try_ensure_capacity(hunk.lines.size()));
    for (auto const& line : hunk.lines) {
        auto const content = line.content.bytes_as_string_view();
        TRY(views.try_append(LadybirdDiffLineView {
            .operation = static_cast<u8>(line.operation),
            .data = Detail::bytes_of(content),
            .len = content.length(),
        }));
    }

    LadybirdDiffLocation const location {
        .old_start = hunk.location.old_range.start_line,
        .old_count = hunk.location.old_range.number_of_lines,
        .new_start = hunk.location.new_range.start_line,
        .new_count = hunk.location.new_range.number_of_lines,
    };
    auto const buffer = ladybird_diff_format_hunk(location, views.data(), views.size(), color_output == ColorOutput::Yes);
    if (!buffer.data)
        return Error::from_errno(EINVAL);

    auto result = stream.write_until_depleted(ReadonlyBytes { buffer.data, buffer.len });
    ladybird_diff_buffer_free(buffer);
    return result;
}

inline ErrorOr<void> write_unified_header(StringView old_path, StringView new_path, Stream& stream)
{
    auto const buffer = ladybird_diff_format_header(Detail::bytes_of(old_path), old_path.length(), Detail::bytes_of(new_path), new_path.length());
    if (!buffer.data)
        return Error::from_errno(ENOMEM);

    auto result = stream.write_until_depleted(ReadonlyBytes { buffer.data, buffer.len });
    ladybird_diff_buffer_free(buffer);
    return result;
}

}
