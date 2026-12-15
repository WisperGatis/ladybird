/*
 * Copyright (c) 2023, Ali Mohammad Pur <mpfard@serenityos.org>
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#include <AK/QuickSort.h>
#include <AK/Utf8View.h>
#include <LibGfx/Color.h>
#include <LibSyntax/Document.h>
#include <LibSyntax/Generated/LibSyntaxRustFFI.h>

namespace Syntax {

TextDocumentLine::TextDocumentLine(Document& document)
{
    clear(document);
}

TextDocumentLine::TextDocumentLine(Document& document, StringView text)
{
    set_text(document, text);
}

void TextDocumentLine::clear(Document& document)
{
    m_text = {};
    m_length = 0;
    document.update_views({});
}

bool TextDocumentLine::set_text(Document& document, StringView text)
{
    if (text.is_empty()) {
        clear(document);
        return true;
    }

    m_text = {};
    m_length = 0;

    Utf8View utf8_view(text);
    if (!utf8_view.validate())
        return false;

    m_text = String::from_utf8_without_validation(text.bytes());
    m_length = utf8_view.length();
    document.update_views({});
    return true;
}

namespace {

// Mirrors the C++ Gfx::TextAttributes::UnderlineStyle values on the C ABI side. Zero means "no underline style".
enum : u8 {
    UnderlineStyleNone = 0,
    UnderlineStyleSolid = 1,
    UnderlineStyleWavy = 2,
};

SyntaxSpan to_rust_span(TextDocumentSpan const& span)
{
    u8 underline_style = UnderlineStyleNone;
    if (span.attributes.underline_style.has_value()) {
        underline_style = span.attributes.underline_style.value() == Gfx::TextAttributes::UnderlineStyle::Wavy
            ? UnderlineStyleWavy
            : UnderlineStyleSolid;
    }

    return {
        .start_line = span.range.start().line(),
        .start_column = span.range.start().column(),
        .end_line = span.range.end().line(),
        .end_column = span.range.end().column(),
        .data = span.data,
        .color = span.attributes.color.value(),
        .background_color = span.attributes.background_color.has_value() ? span.attributes.background_color.value().value() : 0,
        .underline_color = span.attributes.underline_color.has_value() ? span.attributes.underline_color.value().value() : 0,
        .underline_style = underline_style,
        .has_background_color = span.attributes.background_color.has_value(),
        .has_underline_color = span.attributes.underline_color.has_value(),
        .bold = span.attributes.bold,
        .is_skippable = span.is_skippable,
    };
}

TextDocumentSpan from_rust_span(SyntaxSpan const& span)
{
    TextDocumentSpan result;
    result.range = { TextPosition(span.start_line, span.start_column), TextPosition(span.end_line, span.end_column) };
    result.data = span.data;
    result.is_skippable = span.is_skippable;
    result.attributes.color = Gfx::Color::from_bgra(span.color);
    result.attributes.bold = span.bold;
    if (span.has_background_color)
        result.attributes.background_color = Gfx::Color::from_bgra(span.background_color);
    if (span.has_underline_color)
        result.attributes.underline_color = Gfx::Color::from_bgra(span.underline_color);
    if (span.underline_style == UnderlineStyleSolid)
        result.attributes.underline_style = Gfx::TextAttributes::UnderlineStyle::Solid;
    else if (span.underline_style == UnderlineStyleWavy)
        result.attributes.underline_style = Gfx::TextAttributes::UnderlineStyle::Wavy;
    return result;
}

}

void Document::set_spans(Vector<TextDocumentSpan> spans)
{
    // The sort stays on the C++ side. AK::quick_sort is not stable, and the order of spans with the same start decides
    // which of them survive the merge in Libraries/LibSyntax/Rust/src/spans.rs.
    quick_sort(spans, [](TextDocumentSpan const& a, TextDocumentSpan const& b) {
        return a.range.start() < b.range.start();
    });

    Vector<SyntaxSpan> input;
    input.ensure_capacity(spans.size());
    for (auto const& span : spans)
        input.append(to_rust_span(span));

    // The Rust side reports the full count even when the buffer is too small, so a second call always fits.
    Vector<SyntaxSpan> output;
    output.resize(input.size());
    auto count = ladybird_syntax_normalize_spans(input.data(), input.size(), output.data(), output.size());
    if (count > output.size()) {
        output.resize(count);
        ladybird_syntax_normalize_spans(input.data(), input.size(), output.data(), output.size());
    } else {
        output.resize(count);
    }

    m_spans.clear();
    m_spans.ensure_capacity(output.size());
    for (auto const& span : output)
        m_spans.append(from_rust_span(span));
}

}
