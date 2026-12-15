/*
 * Copyright (c) 2021, Mustafa Quraish <mustafa@serenityos.org>
 * Copyright (c) 2023, Shannon Booth <shannon@serenityos.org>
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

// Line-based diff: a longest common subsequence over the lines of the two texts, grouped into hunks with a fixed
// number of context lines. This follows the algorithm of the former LibDiff/Generator.cpp, including how line
// boundaries are found (see split_lines), so the output stays byte-for-byte the same.

use std::collections::TryReserveError;

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    Addition = b'+',
    Removal = b'-',
    Context = b' ',
}

impl Operation {
    pub fn from_symbol(symbol: u8) -> Option<Self> {
        match symbol {
            b'+' => Some(Self::Addition),
            b'-' => Some(Self::Removal),
            b' ' => Some(Self::Context),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Range {
    pub start_line: usize,
    pub number_of_lines: usize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HunkLocation {
    pub old_range: Range,
    pub new_range: Range,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub operation: Operation,
    pub content: Vec<u8>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Hunk {
    pub location: HunkLocation,
    pub lines: Vec<Line>,
}

/// Returned when an allocation fails. The C++ side turns it into ENOMEM.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OutOfMemory;

impl From<TryReserveError> for OutOfMemory {
    fn from(_: TryReserveError) -> Self {
        Self
    }
}

// Splits like AK's StringView::lines() with ConsiderCarriageReturn::Yes: a lone CR or LF ends a line, a CRLF pair ends
// one line, and an empty input has no lines. A trailing newline does not add an empty last line.
pub fn split_lines(text: &[u8]) -> Vec<&[u8]> {
    let mut lines = Vec::new();
    let mut substart = 0;
    let mut last_was_cr = false;

    for (i, &ch) in text.iter().enumerate() {
        match ch {
            b'\n' => {
                if last_was_cr {
                    substart = i + 1;
                } else {
                    lines.push(&text[substart..i]);
                    substart = i + 1;
                }
                last_was_cr = false;
            }
            b'\r' => {
                lines.push(&text[substart..i]);
                substart = i + 1;
                last_was_cr = true;
            }
            _ => last_was_cr = false,
        }
    }

    if substart < text.len() {
        lines.push(&text[substart..]);
    }
    lines
}

fn try_push<T>(vec: &mut Vec<T>, value: T) -> Result<(), OutOfMemory> {
    vec.try_reserve(1)?;
    vec.push(value);
    Ok(())
}

fn try_copy(bytes: &[u8]) -> Result<Vec<u8>, OutOfMemory> {
    let mut copy = Vec::new();
    copy.try_reserve_exact(bytes.len())?;
    copy.extend_from_slice(bytes);
    Ok(copy)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Direction {
    Down,     // Added a new line
    Right,    // Removed a line
    Diagonal, // Line remained the same
}

// A single cell in the DP matrix. Cell (i, j) holds the length of the longest common subsequence of
// old_lines[i..] and new_lines[j..], filled in from the bottom right.
#[derive(Clone, Copy, Debug)]
struct Cell {
    length: usize,
    direction: Direction,
}

fn set_up_hunk_prepended_with_context(
    hunk: &mut Hunk,
    old_lines: &[&[u8]],
    i: usize,
    j: usize,
    context: usize,
) -> Result<(), OutOfMemory> {
    // Prefix the hunk with the requested number of context lines, and start the hunk where that context begins.
    let available_context = i.min(context);
    hunk.location.old_range = Range {
        start_line: i - available_context,
        number_of_lines: available_context,
    };
    hunk.location.new_range = Range {
        start_line: j - available_context,
        number_of_lines: available_context,
    };

    for offset in 0..available_context {
        let context_line = i + offset - available_context;
        try_push(
            &mut hunk.lines,
            Line {
                operation: Operation::Context,
                content: try_copy(old_lines[context_line])?,
            },
        )?;
    }
    Ok(())
}

fn flush_hunk(current: &mut Hunk, hunks: &mut Vec<Hunk>) -> Result<(), OutOfMemory> {
    // A file with no content has a zero indexed start line.
    if current.location.new_range.start_line != 0 || current.location.new_range.number_of_lines != 0 {
        current.location.new_range.start_line += 1;
    }
    if current.location.old_range.start_line != 0 || current.location.old_range.number_of_lines != 0 {
        current.location.old_range.start_line += 1;
    }

    // Every hunk starts by overwriting both ranges, so a taken (reset) hunk is equivalent to a cleared one.
    try_push(hunks, std::mem::take(current))
}

/// Computes the hunks that turn `old_text` into `new_text`, with `context` unchanged lines around each change.
pub fn from_text(old_text: &[u8], new_text: &[u8], context: usize) -> Result<Vec<Hunk>, OutOfMemory> {
    let old_lines = split_lines(old_text);
    let new_lines = split_lines(new_text);

    let width = old_lines.len() + 1;
    let cell_count = width.checked_mul(new_lines.len() + 1).ok_or(OutOfMemory)?;
    let mut dp_matrix: Vec<Cell> = Vec::new();
    dp_matrix.try_reserve_exact(cell_count)?;
    dp_matrix.resize(
        cell_count,
        Cell {
            length: 0,
            direction: Direction::Down,
        },
    );

    let index = |i: usize, j: usize| i + width * j;

    // The last column (no new lines left) is removals, and the last row (no old lines left) is additions.
    for i in 0..=old_lines.len() {
        dp_matrix[index(i, new_lines.len())] = Cell {
            length: 0,
            direction: Direction::Right,
        };
    }
    for j in 0..new_lines.len() {
        dp_matrix[index(old_lines.len(), j)] = Cell {
            length: 0,
            direction: Direction::Down,
        };
    }

    for i in (0..old_lines.len()).rev() {
        for j in (0..new_lines.len()).rev() {
            let cell = if old_lines[i] == new_lines[j] {
                Cell {
                    length: dp_matrix[index(i + 1, j + 1)].length + 1,
                    direction: Direction::Diagonal,
                }
            } else {
                let down = dp_matrix[index(i, j + 1)].length;
                let right = dp_matrix[index(i + 1, j)].length;
                if down > right {
                    Cell {
                        length: down,
                        direction: Direction::Down,
                    }
                } else {
                    Cell {
                        length: right,
                        direction: Direction::Right,
                    }
                }
            };
            dp_matrix[index(i, j)] = cell;
        }
    }

    let mut hunks = Vec::new();
    let mut current = Hunk::default();
    let mut i = 0;
    let mut j = 0;
    let mut current_context = 0;

    while i < old_lines.len() && j < new_lines.len() {
        let cell = dp_matrix[index(i, j)];
        match cell.direction {
            Direction::Down => {
                if current.lines.is_empty() {
                    set_up_hunk_prepended_with_context(&mut current, &old_lines, i, j, context)?;
                }
                try_push(
                    &mut current.lines,
                    Line {
                        operation: Operation::Addition,
                        content: try_copy(new_lines[j])?,
                    },
                )?;
                current.location.new_range.number_of_lines += 1;

                j += 1;
                current_context = 0;
            }
            Direction::Right => {
                if current.lines.is_empty() {
                    set_up_hunk_prepended_with_context(&mut current, &old_lines, i, j, context)?;
                }
                try_push(
                    &mut current.lines,
                    Line {
                        operation: Operation::Removal,
                        content: try_copy(old_lines[i])?,
                    },
                )?;
                current.location.old_range.number_of_lines += 1;

                i += 1;
                current_context = 0;
            }
            Direction::Diagonal => {
                if !current.lines.is_empty() {
                    // Inside a hunk, an unchanged line either extends the hunk as context, or, once the requested
                    // number of context lines has been reached in a row, ends the hunk.
                    if current_context == context {
                        flush_hunk(&mut current, &mut hunks)?;
                    } else {
                        try_push(
                            &mut current.lines,
                            Line {
                                operation: Operation::Context,
                                content: try_copy(old_lines[i])?,
                            },
                        )?;
                        current.location.new_range.number_of_lines += 1;
                        current.location.old_range.number_of_lines += 1;
                    }

                    current_context += 1;
                }

                i += 1;
                j += 1;
            }
        }
    }

    while i < old_lines.len() {
        if current.lines.is_empty() {
            set_up_hunk_prepended_with_context(&mut current, &old_lines, i, j, context)?;
        }
        try_push(
            &mut current.lines,
            Line {
                operation: Operation::Removal,
                content: try_copy(old_lines[i])?,
            },
        )?;
        current.location.old_range.number_of_lines += 1;
        i += 1;
    }

    while j < new_lines.len() {
        if current.lines.is_empty() {
            set_up_hunk_prepended_with_context(&mut current, &old_lines, i, j, context)?;
        }
        try_push(
            &mut current.lines,
            Line {
                operation: Operation::Addition,
                content: try_copy(new_lines[j])?,
            },
        )?;
        current.location.new_range.number_of_lines += 1;
        j += 1;
    }

    if !current.lines.is_empty() {
        flush_hunk(&mut current, &mut hunks)?;
    }

    Ok(hunks)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines_of(text: &str) -> Vec<&[u8]> {
        split_lines(text.as_bytes())
    }

    #[test]
    fn split_lines_matches_string_view_lines() {
        assert!(lines_of("").is_empty());
        assert_eq!(lines_of("\n"), vec![b"".as_slice()]);
        assert_eq!(lines_of("a\nb"), vec![b"a".as_slice(), b"b"]);
        assert_eq!(lines_of("a\nb\n"), vec![b"a".as_slice(), b"b"]);
        assert_eq!(lines_of("a\n\nb"), vec![b"a".as_slice(), b"", b"b"]);
        assert_eq!(lines_of("a\r\nb\r\n"), vec![b"a".as_slice(), b"b"]);
        assert_eq!(lines_of("a\rb"), vec![b"a".as_slice(), b"b"]);
    }

    #[test]
    fn identical_texts_have_no_hunks() {
        assert!(from_text(b"a\nb\n", b"a\nb\n", 3).unwrap().is_empty());
        assert!(from_text(b"", b"", 3).unwrap().is_empty());
    }

    #[test]
    fn single_replacement_without_context() {
        let hunks = from_text(b"a\nb\nc\n", b"a\nX\nc\n", 0).unwrap();
        assert_eq!(hunks.len(), 1);
        let hunk = &hunks[0];
        assert_eq!(
            hunk.location,
            HunkLocation {
                old_range: Range {
                    start_line: 2,
                    number_of_lines: 1
                },
                new_range: Range {
                    start_line: 2,
                    number_of_lines: 1
                },
            }
        );
        assert_eq!(
            hunk.lines,
            vec![
                Line {
                    operation: Operation::Removal,
                    content: b"b".to_vec()
                },
                Line {
                    operation: Operation::Addition,
                    content: b"X".to_vec()
                },
            ]
        );
    }

    #[test]
    fn whole_file_added_to_empty_file() {
        let hunks = from_text(b"", b"x\ny\n", 3).unwrap();
        assert_eq!(hunks.len(), 1);
        assert_eq!(hunks[0].location.old_range, Range::default());
        assert_eq!(
            hunks[0].location.new_range,
            Range {
                start_line: 1,
                number_of_lines: 2
            }
        );
        assert_eq!(hunks[0].lines.len(), 2);
        assert!(hunks[0].lines.iter().all(|line| line.operation == Operation::Addition));
    }
}
