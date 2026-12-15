/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

// Port of the span merge in Syntax::Document::set_spans. Input must already be sorted by range start, as the C++
// caller guarantees. The merge keeps the order of the C++ code, so the result matches it span for span.

use std::cmp;
use std::slice;

// Syntax::TextPosition uses this sentinel for an unset line or column. It is only 32 bits wide on purpose, to match
// the C++ comparison in TextPosition::is_valid().
const INVALID_COORDINATE: usize = 0xffff_ffff;

// Underline style values used across the C ABI. Zero means no underline style is set.
const UNDERLINE_STYLE_NONE: u8 = 0;
const UNDERLINE_STYLE_SOLID: u8 = 1;
const UNDERLINE_STYLE_WAVY: u8 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Position {
    line: usize,
    column: usize,
}

impl Position {
    const fn new(line: usize, column: usize) -> Self {
        Self { line, column }
    }

    const fn is_valid(self) -> bool {
        self.line != INVALID_COORDINATE && self.column != INVALID_COORDINATE
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Range {
    start: Position,
    end: Position,
}

impl Range {
    fn is_valid(self) -> bool {
        self.start.is_valid() && self.end.is_valid() && self.start != self.end
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum UnderlineStyle {
    Solid,
    Wavy,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Attributes {
    color: u32,
    background_color: Option<u32>,
    bold: bool,
    underline_style: Option<UnderlineStyle>,
    underline_color: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Span {
    range: Range,
    attributes: Attributes,
    data: u64,
    is_skippable: bool,
}

/// One span as seen from C++. The layout must match the generated header, which C++ uses directly.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SyntaxSpan {
    pub start_line: usize,
    pub start_column: usize,
    pub end_line: usize,
    pub end_column: usize,
    pub data: u64,
    pub color: u32,
    pub background_color: u32,
    pub underline_color: u32,
    /// 0 for no underline style, 1 for solid, 2 for wavy.
    pub underline_style: u8,
    pub has_background_color: bool,
    pub has_underline_color: bool,
    pub bold: bool,
    pub is_skippable: bool,
}

impl From<SyntaxSpan> for Span {
    fn from(value: SyntaxSpan) -> Self {
        let underline_style = match value.underline_style {
            UNDERLINE_STYLE_SOLID => Some(UnderlineStyle::Solid),
            UNDERLINE_STYLE_WAVY => Some(UnderlineStyle::Wavy),
            _ => None,
        };
        Self {
            range: Range {
                start: Position::new(value.start_line, value.start_column),
                end: Position::new(value.end_line, value.end_column),
            },
            attributes: Attributes {
                color: value.color,
                background_color: value.has_background_color.then_some(value.background_color),
                bold: value.bold,
                underline_style,
                underline_color: value.has_underline_color.then_some(value.underline_color),
            },
            data: value.data,
            is_skippable: value.is_skippable,
        }
    }
}

impl From<Span> for SyntaxSpan {
    fn from(value: Span) -> Self {
        let underline_style = match value.attributes.underline_style {
            None => UNDERLINE_STYLE_NONE,
            Some(UnderlineStyle::Solid) => UNDERLINE_STYLE_SOLID,
            Some(UnderlineStyle::Wavy) => UNDERLINE_STYLE_WAVY,
        };
        Self {
            start_line: value.range.start.line,
            start_column: value.range.start.column,
            end_line: value.range.end.line,
            end_column: value.range.end.column,
            data: value.data,
            color: value.attributes.color,
            background_color: value.attributes.background_color.unwrap_or(0),
            underline_color: value.attributes.underline_color.unwrap_or(0),
            underline_style,
            has_background_color: value.attributes.background_color.is_some(),
            has_underline_color: value.attributes.underline_color.is_some(),
            bold: value.attributes.bold,
            is_skippable: value.is_skippable,
        }
    }
}

// The C++ adjust_end() moves a range end back by one column so that the end is inclusive. Column 0 stays at 0.
fn inclusive_end(end: Position) -> Position {
    Position::new(end.line, if end.column == 0 { 0 } else { end.column - 1 })
}

fn normalize(sorted: &[Span]) -> Vec<Span> {
    let mut merged: Vec<Span> = Vec::with_capacity(sorted.len());

    for &span in sorted {
        let Some(&last) = merged.last() else {
            merged.push(span);
            continue;
        };

        if span.range.start > inclusive_end(last.range.end) {
            // The span does not intersect the previous one, so it can be appended as is.
            merged.push(span);
            continue;
        }
        merged.pop();

        if span.range.start > last.range.start {
            let mut first_part = last;
            first_part.range.end = span.range.start;
            merged.push(first_part);
        }

        let merged_span = Span {
            range: Range {
                start: span.range.start,
                end: cmp::min(span.range.end, last.range.end),
            },
            attributes: Attributes {
                color: last.attributes.color,
                background_color: span.attributes.background_color.or(last.attributes.background_color),
                bold: span.attributes.bold | last.attributes.bold,
                underline_style: span.attributes.underline_style.or(last.attributes.underline_style),
                underline_color: span.attributes.underline_color.or(last.attributes.underline_color),
            },
            data: if span.data != 0 { span.data } else { last.data },
            is_skippable: span.is_skippable | last.is_skippable,
        };
        merged.push(merged_span);

        if span.range.end == last.range.end {
            continue;
        }

        if span.range.end > last.range.end {
            let mut last_part = span;
            last_part.range.start = last.range.end;
            merged.push(last_part);
            continue;
        }

        let mut last_part = last;
        last_part.range.start = span.range.end;
        merged.push(last_part);
    }

    // Drop spans that are invalid, empty, unsorted or overlapping the one before them.
    let mut result: Vec<Span> = Vec::with_capacity(merged.len());
    let mut previous = Range {
        start: Position::new(0, 0),
        end: Position::new(0, 0),
    };
    for span in merged {
        if !span.range.is_valid() {
            continue;
        }
        if span.range.end < span.range.start {
            continue;
        }
        if span.range.end < previous.start {
            continue;
        }
        if span.range.start < previous.end {
            continue;
        }
        previous = span.range;
        result.push(span);
    }
    result
}

/// Merges and validates spans that are already sorted by start.
///
/// Writes up to `output_capacity` normalized spans to `output` and returns how many spans the result has. If the
/// returned count is larger than `output_capacity`, the caller must call again with an output buffer of that size.
///
/// # Safety
/// `input` must point to `input_count` readable spans, or may be null when `input_count` is zero. `output` must point
/// to `output_capacity` writable spans, or may be null when `output_capacity` is zero.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ladybird_syntax_normalize_spans(
    input: *const SyntaxSpan,
    input_count: usize,
    output: *mut SyntaxSpan,
    output_capacity: usize,
) -> usize {
    let input: &[SyntaxSpan] = if input_count == 0 {
        &[]
    } else {
        unsafe { slice::from_raw_parts(input, input_count) }
    };
    let spans: Vec<Span> = input.iter().map(|span| Span::from(*span)).collect();
    let normalized = normalize(&spans);

    let writable = cmp::min(normalized.len(), output_capacity);
    if writable > 0 && !output.is_null() {
        let output = unsafe { slice::from_raw_parts_mut(output, writable) };
        for (destination, span) in output.iter_mut().zip(normalized.iter()) {
            *destination = SyntaxSpan::from(*span);
        }
    }
    normalized.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: u32 = 0xffff_0000;
    const BLUE: u32 = 0xff00_00ff;

    fn span(start: (usize, usize), end: (usize, usize), color: u32, data: u64) -> Span {
        Span {
            range: Range {
                start: Position::new(start.0, start.1),
                end: Position::new(end.0, end.1),
            },
            attributes: Attributes {
                color,
                background_color: None,
                bold: false,
                underline_style: None,
                underline_color: None,
            },
            data,
            is_skippable: false,
        }
    }

    #[test]
    fn empty_input_gives_empty_output() {
        assert!(normalize(&[]).is_empty());
    }

    #[test]
    fn adjacent_spans_are_kept_as_they_are() {
        let input = [span((0, 0), (0, 5), RED, 1), span((0, 5), (0, 8), BLUE, 2)];
        assert_eq!(normalize(&input), input.to_vec());
    }

    #[test]
    fn empty_and_invalid_spans_are_dropped() {
        let input = [
            span((0, 3), (0, 3), RED, 1),
            Span {
                range: Range {
                    start: Position::new(INVALID_COORDINATE, INVALID_COORDINATE),
                    end: Position::new(INVALID_COORDINATE, INVALID_COORDINATE),
                },
                ..span((0, 0), (0, 0), RED, 1)
            },
        ];
        assert!(normalize(&input).is_empty());
    }

    #[test]
    fn overlapping_spans_are_split_and_merged() {
        let first = span((0, 0), (0, 10), RED, 1);
        let mut second = span((0, 5), (0, 15), BLUE, 2);
        second.attributes.bold = true;
        let result = normalize(&[first, second]);

        let mut overlap = span((0, 5), (0, 10), RED, 2);
        overlap.attributes.bold = true;
        let mut rest = span((0, 10), (0, 15), BLUE, 2);
        rest.attributes.bold = true;
        let expected = [
            // The part of the first span before the overlap keeps its own attributes.
            span((0, 0), (0, 5), RED, 1),
            // In the overlap, the color comes from the earlier span, while bold and data come from the merge rules.
            overlap,
            // The rest of the second span is kept.
            rest,
        ];
        assert_eq!(result, expected.to_vec());
    }

    #[test]
    fn ffi_round_trip_reports_the_full_count_when_the_buffer_is_small() {
        let input = [
            SyntaxSpan::from(span((0, 0), (0, 10), RED, 1)),
            SyntaxSpan::from(span((0, 5), (0, 15), BLUE, 2)),
        ];
        let mut output = [SyntaxSpan::from(span((0, 0), (0, 0), 0, 0)); 1];
        let count = unsafe { ladybird_syntax_normalize_spans(input.as_ptr(), input.len(), output.as_mut_ptr(), 1) };
        assert_eq!(count, 3);
        assert_eq!(Span::from(output[0]), span((0, 0), (0, 5), RED, 1));

        let mut full = [SyntaxSpan::from(span((0, 0), (0, 0), 0, 0)); 3];
        let count = unsafe { ladybird_syntax_normalize_spans(input.as_ptr(), input.len(), full.as_mut_ptr(), 3) };
        assert_eq!(count, 3);
        assert_eq!(Span::from(full[2]).range.end, Position::new(0, 15));
    }
}
