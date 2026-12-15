/*
 * Copyright (c) 2020, Itamar S. <itamar8910@gmail.com>
 * Copyright (c) 2023, Shannon Booth <shannon@serenityos.org>
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

// Unified diff text for the file header and for one hunk, as written by the former LibDiff/Format.cpp.

use crate::generator::{HunkLocation, Operation, Range};

const COLOR_ADDITION: &[u8] = b"\x1b[32;1m";
const COLOR_REMOVAL: &[u8] = b"\x1b[31;1m";
const COLOR_RESET: &[u8] = b"\x1b[0m";

pub fn format_header(old_path: &[u8], new_path: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(old_path.len() + new_path.len() + 10);
    out.extend_from_slice(b"--- ");
    out.extend_from_slice(old_path);
    out.extend_from_slice(b"\n+++ ");
    out.extend_from_slice(new_path);
    out.push(b'\n');
    out
}

fn push_range(out: &mut Vec<u8>, range: Range) {
    out.extend_from_slice(range.start_line.to_string().as_bytes());
    if range.number_of_lines != 1 {
        out.push(b',');
        out.extend_from_slice(range.number_of_lines.to_string().as_bytes());
    }
}

// Formats like the HunkLocation formatter: "@@ -start[,count] +start[,count] @@".
fn push_location(out: &mut Vec<u8>, location: HunkLocation) {
    out.extend_from_slice(b"@@ -");
    push_range(out, location.old_range);
    out.extend_from_slice(b" +");
    push_range(out, location.new_range);
    out.extend_from_slice(b" @@");
}

/// Formats one hunk: its location line, then each line as its operation symbol followed by its content.
/// With `color`, additions are green and removals red, as in the C++ output.
pub fn format_hunk(location: HunkLocation, lines: &[(Operation, &[u8])], color: bool) -> Vec<u8> {
    let mut out = Vec::new();
    push_location(&mut out, location);
    out.push(b'\n');

    for &(operation, content) in lines {
        let (prefix, suffix): (&[u8], &[u8]) = match (color, operation) {
            (true, Operation::Addition) => (COLOR_ADDITION, COLOR_RESET),
            (true, Operation::Removal) => (COLOR_REMOVAL, COLOR_RESET),
            _ => (b"", b""),
        };
        out.extend_from_slice(prefix);
        out.push(operation as u8);
        out.extend_from_slice(content);
        out.extend_from_slice(suffix);
        out.push(b'\n');
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_has_both_paths() {
        assert_eq!(format_header(b"a.txt", b"b.txt"), b"--- a.txt\n+++ b.txt\n".to_vec());
    }

    #[test]
    fn hunk_omits_count_of_one() {
        let location = HunkLocation {
            old_range: Range {
                start_line: 2,
                number_of_lines: 1,
            },
            new_range: Range {
                start_line: 1,
                number_of_lines: 3,
            },
        };
        let lines = [
            (Operation::Removal, b"old".as_slice()),
            (Operation::Addition, b"new".as_slice()),
        ];
        assert_eq!(
            format_hunk(location, &lines, false),
            b"@@ -2 +1,3 @@\n-old\n+new\n".to_vec()
        );
    }

    #[test]
    fn color_wraps_only_changed_lines() {
        let location = HunkLocation {
            old_range: Range {
                start_line: 1,
                number_of_lines: 2,
            },
            new_range: Range {
                start_line: 1,
                number_of_lines: 2,
            },
        };
        let lines = [
            (Operation::Context, b"same".as_slice()),
            (Operation::Removal, b"gone".as_slice()),
        ];
        assert_eq!(
            format_hunk(location, &lines, true),
            b"@@ -1,2 +1,2 @@\n same\n\x1b[31;1m-gone\x1b[0m\n".to_vec()
        );
    }
}
