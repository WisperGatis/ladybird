/*
 * Copyright (c) 2020, Andreas Kling <andreas@ladybird.org>
 * Copyright (c) 2022, Jelle Raaijmakers <jelle@ladybird.org>
 * Copyright (c) 2023, Sam Atkins <atkinssj@serenityos.org>
 * Copyright (c) 2024, Simon Wanner <simon@skyrising.xyz>
 * Copyright (c) 2024, Ben Jilks <benjyjilks@gmail.com>
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

// Thin C++ layer over the Rust implementation in Rust/src/lib.rs. All encoding tables, BOM sniffing, decoding,
// encoding and isomorphic conversions live in Rust. This file only provides the C++ classes and types that the
// LibTextCodec headers declare.

#include <AK/Error.h>
#include <AK/NonnullOwnPtr.h>
#include <AK/StringBuilder.h>
#include <AK/Utf16StringBuilder.h>
#include <AK/Utf16View.h>
#include <AK/Utf8View.h>
#include <AK/Vector.h>
#include <LibTextCodec/Decoder.h>
#include <LibTextCodec/Encoder.h>
#include <RustFFI.h>

namespace TextCodec {

namespace {

struct DecodeContext {
    StringBuilder builder;
    ErrorOr<void> result {};
};

struct Utf16DecodeContext {
    Utf16StringBuilder builder;
};

struct EncodeContext {
    Function<ErrorOr<void>(u8)>* on_byte { nullptr };
    Function<ErrorOr<void>(u32)>* on_error { nullptr };
    ErrorOr<void> result {};
};

void append_decoded_bytes(void* context, u8 const* data, size_t length)
{
    auto& decode_context = *static_cast<DecodeContext*>(context);
    if (decode_context.result.is_error())
        return;
    decode_context.result = decode_context.builder.try_append(StringView { data, length });
}

void append_decoded_utf16(void* context, u16 const* data, size_t length)
{
    auto& decode_context = *static_cast<Utf16DecodeContext*>(context);
    decode_context.builder.append(Utf16View { reinterpret_cast<char16_t const*>(data), length });
}

void append_raw_bytes(void* context, u8 const* data, size_t length)
{
    auto& builder = *static_cast<StringBuilder*>(context);
    MUST(builder.try_append(StringView { data, length }));
}

void append_encoded_bytes(void* context, u8 const* data, size_t length)
{
    auto& encode_context = *static_cast<EncodeContext*>(context);
    if (encode_context.result.is_error())
        return;

    for (size_t i = 0; i < length; ++i) {
        encode_context.result = (*encode_context.on_byte)(data[i]);
        if (encode_context.result.is_error())
            return;
    }
}

void report_unmappable_code_point(void* context, u32 code_point)
{
    auto& encode_context = *static_cast<EncodeContext*>(context);
    if (encode_context.result.is_error())
        return;

    encode_context.result = (*encode_context.on_error)(code_point);
}

u8 const* byte_pointer(StringView view)
{
    return reinterpret_cast<u8 const*>(view.characters_without_null_termination());
}

// Decodes input with the Rust decoder with the given id.
ErrorOr<String> decode_to_utf8(size_t decoder_id, StringView input, bool remove_bom, ErrorMode error_mode)
{
    DecodeContext context { .builder = StringBuilder(input.length()) };
    auto succeeded = FFI::textcodec_rust_decode_to_utf8(
        decoder_id,
        byte_pointer(input),
        input.length(),
        remove_bom,
        error_mode == ErrorMode::Fatal,
        &context,
        append_decoded_bytes);
    if (!succeeded)
        return Error::from_string_literal("Failed to decode input");
    TRY(context.result);
    return context.builder.to_string_without_validation();
}

ErrorOr<Utf16String> rust_streaming_decode_to_utf16(FFI::TextCodecRustStreamingDecoder* decoder, ReadonlyBytes input, bool last, ErrorMode error_mode)
{
    Utf16DecodeContext context { .builder = Utf16StringBuilder(input.size()) };
    auto succeeded = FFI::textcodec_rust_streaming_decoder_decode_to_utf16(
        decoder,
        input.data(),
        input.size(),
        last,
        error_mode == ErrorMode::Fatal,
        &context,
        append_decoded_utf16);
    if (!succeeded)
        return Error::from_string_literal("Failed to decode input");
    return context.builder.to_string();
}

ErrorOr<String> rust_streaming_decode_to_utf8(FFI::TextCodecRustStreamingDecoder* decoder, ReadonlyBytes input, bool last, ErrorMode error_mode)
{
    DecodeContext context { .builder = StringBuilder(input.size()) };
    auto succeeded = FFI::textcodec_rust_streaming_decoder_decode_to_utf8(
        decoder,
        input.data(),
        input.size(),
        last,
        error_mode == ErrorMode::Fatal,
        &context,
        append_decoded_bytes);
    if (!succeeded)
        return Error::from_string_literal("Failed to decode input");
    TRY(context.result);
    return context.builder.to_string_without_validation();
}

Optional<StringView> get_static_encoding_name_from_rust(StringView label)
{
    u8 const* encoding_name = nullptr;
    size_t encoding_name_length = 0;
    auto succeeded = FFI::textcodec_rust_get_standardized_encoding(
        byte_pointer(label),
        label.length(),
        &encoding_name,
        &encoding_name_length);
    if (!succeeded)
        return {};
    return StringView { encoding_name, encoding_name_length };
}

// A Rust-backed decoder. Each instance is identified by the id that Rust assigns in DECODER_LABELS.
class RustDecoder final : public Decoder {
public:
    AK_ALLOC_WITH_KMALLOC;

    explicit RustDecoder(size_t decoder_id)
        : m_decoder_id(decoder_id)
    {
    }

    virtual ErrorOr<String> to_utf8(StringView input, IgnoreBOM ignore_bom, ErrorMode error_mode) override
    {
        return decode_to_utf8(m_decoder_id, input, ignore_bom == IgnoreBOM::No, error_mode);
    }

    virtual ErrorOr<size_t> length_in_utf16_code_units(StringView input) override
    {
        auto remove_bom = FFI::textcodec_rust_decoder_removes_bom_when_measuring(m_decoder_id);
        auto utf8 = TRY(decode_to_utf8(m_decoder_id, input, remove_bom, ErrorMode::Replacement));
        size_t length = 0;
        for (auto code_point : Utf8View { utf8 })
            length += code_point <= 0xffff ? 1 : 2;
        return length;
    }

private:
    virtual ErrorOr<void> process(StringView input, Function<ErrorOr<void>(u32)> on_code_point) override
    {
        auto remove_bom = FFI::textcodec_rust_decoder_removes_bom_when_processing(m_decoder_id);
        auto utf8 = TRY(decode_to_utf8(m_decoder_id, input, remove_bom, ErrorMode::Replacement));
        for (auto code_point : Utf8View { utf8 })
            TRY(on_code_point(code_point));
        return {};
    }

    size_t m_decoder_id;
};

// A Rust-backed encoder. Each instance is identified by the id that Rust assigns in ENCODER_LABELS.
class RustEncoder final : public Encoder {
public:
    AK_ALLOC_WITH_KMALLOC;

    explicit RustEncoder(size_t encoder_id)
        : m_encoder_id(encoder_id)
    {
    }

    virtual ErrorOr<void> process(Utf8View input, Function<ErrorOr<void>(u8)> on_byte, Function<ErrorOr<void>(u32)> on_error) override
    {
        auto input_view = StringView { input.bytes(), input.byte_length() };
        EncodeContext context {
            .on_byte = &on_byte,
            .on_error = &on_error,
        };
        auto succeeded = FFI::textcodec_rust_encode_from_utf8(
            m_encoder_id,
            byte_pointer(input_view),
            input_view.length(),
            &context,
            append_encoded_bytes,
            report_unmappable_code_point);
        if (!succeeded)
            return Error::from_errno(EINVAL);
        TRY(context.result);
        return {};
    }

private:
    size_t m_encoder_id;
};

Decoder& decoder_by_id(size_t decoder_id)
{
    // NOTE: Intentionally leaked so that no static destructor runs at exit.
    static auto& decoders = *[] {
        auto* result = new Vector<NonnullOwnPtr<RustDecoder>>;
        for (size_t id = 0; id < FFI::textcodec_rust_decoder_count(); ++id)
            MUST(result->try_append(AK::make<RustDecoder>(id)));
        return result;
    }();
    VERIFY(decoder_id < decoders.size());
    return *decoders[decoder_id];
}

Encoder& encoder_by_id(size_t encoder_id)
{
    // NOTE: Intentionally leaked so that no static destructor runs at exit.
    static auto& encoders = *[] {
        auto* result = new Vector<NonnullOwnPtr<RustEncoder>>;
        for (size_t id = 0; id < FFI::textcodec_rust_encoder_count(); ++id)
            MUST(result->try_append(AK::make<RustEncoder>(id)));
        return result;
    }();
    VERIFY(encoder_id < encoders.size());
    return *encoders[encoder_id];
}

// Applies BOM sniffing. If a BOM is found, returns the decoder it selects and advances input past the BOM.
Decoder& decoder_after_bom_sniff(Decoder& fallback_decoder, StringView& input)
{
    size_t decoder_id = 0;
    size_t skip = 0;
    if (!FFI::textcodec_rust_bom_sniff(byte_pointer(input), input.length(), &decoder_id, &skip))
        return fallback_decoder;
    input = input.substring_view(skip);
    return decoder_by_id(decoder_id);
}

}

ErrorOr<String> Decoder::to_utf8(StringView input, IgnoreBOM, ErrorMode)
{
    StringBuilder builder(input.length());
    TRY(process(input, [&builder](u32 c) { return builder.try_append_code_point(c); }));
    return builder.to_string_without_validation();
}

ErrorOr<Utf16String> Decoder::to_utf16(StringView input)
{
    Utf16StringBuilder builder;
    TRY(process(input, [&builder](u32 c) -> ErrorOr<void> {
        builder.append_code_point(c);
        return {};
    }));
    return builder.to_string();
}

ErrorOr<size_t> Decoder::length_in_utf16_code_units(StringView input)
{
    size_t length = 0;
    TRY(process(input, [&](u32 code_point) -> ErrorOr<void> {
        length += code_point <= 0xffff ? 1 : 2;
        return {};
    }));
    return length;
}

ErrorOr<void> Decoder::process_code_points(StringView input, Function<ErrorOr<void>(u32)> on_code_point)
{
    return process(input, move(on_code_point));
}

StreamingDecoder::StreamingDecoder(StringView encoding, IgnoreBOM ignore_bom, ErrorMode error_mode)
    : m_error_mode(error_mode)
{
    m_decoder = FFI::textcodec_rust_streaming_decoder_new(
        byte_pointer(encoding),
        encoding.length(),
        ignore_bom == IgnoreBOM::No);
    VERIFY(m_decoder);
}

StreamingDecoder::~StreamingDecoder()
{
    FFI::textcodec_rust_streaming_decoder_free(static_cast<FFI::TextCodecRustStreamingDecoder*>(m_decoder));
}

ErrorOr<String> StreamingDecoder::to_utf8(ReadonlyBytes input)
{
    return rust_streaming_decode_to_utf8(static_cast<FFI::TextCodecRustStreamingDecoder*>(m_decoder), input, false, m_error_mode);
}

ErrorOr<Utf16String> StreamingDecoder::to_utf16(ReadonlyBytes input, Flush flush)
{
    return rust_streaming_decode_to_utf16(static_cast<FFI::TextCodecRustStreamingDecoder*>(m_decoder), input, flush == Flush::Yes, m_error_mode);
}

ErrorOr<String> StreamingDecoder::finish()
{
    return rust_streaming_decode_to_utf8(static_cast<FFI::TextCodecRustStreamingDecoder*>(m_decoder), {}, true, m_error_mode);
}

ErrorOr<Utf16String> StreamingDecoder::finish_to_utf16()
{
    return rust_streaming_decode_to_utf16(static_cast<FFI::TextCodecRustStreamingDecoder*>(m_decoder), {}, true, m_error_mode);
}

Optional<Decoder&> decoder_for_exact_name(StringView encoding)
{
    size_t decoder_id = 0;
    if (FFI::textcodec_rust_decoder_id_for_exact_name(byte_pointer(encoding), encoding.length(), &decoder_id))
        return decoder_by_id(decoder_id);
    dbgln("TextCodec: No decoder implemented for encoding '{}'", encoding);
    return {};
}

Optional<Decoder&> decoder_for(StringView label)
{
    auto encoding = get_standardized_encoding(label);
    return encoding.has_value() ? decoder_for_exact_name(encoding.value()) : Optional<Decoder&> {};
}

Optional<Decoder&> decoder_for(Utf16View label)
{
    auto encoding = get_standardized_encoding(label);
    return encoding.has_value() ? decoder_for_exact_name(encoding.value()) : Optional<Decoder&> {};
}

Optional<StringView> get_standardized_encoding(StringView encoding)
{
    auto standardized_encoding = get_static_encoding_name_from_rust(encoding);
    if (!standardized_encoding.has_value())
        dbgln("TextCodec: Unrecognized encoding: {}", encoding);
    return standardized_encoding;
}

Optional<StringView> get_standardized_encoding(Utf16View encoding)
{
    if (!encoding.is_ascii()) {
        dbgln("TextCodec: Unrecognized encoding: {}", encoding);
        return {};
    }

    if (encoding.has_ascii_storage()) {
        auto ascii = encoding.ascii_span();
        return get_standardized_encoding(StringView { ascii.data(), ascii.size() });
    }

    StringBuilder builder;
    for (auto code_point : encoding)
        builder.append(static_cast<char>(code_point));
    auto ascii_string = builder.to_string_without_validation();
    return get_standardized_encoding(ascii_string.bytes_as_string_view());
}

// https://encoding.spec.whatwg.org/#bom-sniff
Optional<Decoder&> bom_sniff_to_decoder(StringView input)
{
    size_t decoder_id = 0;
    size_t skip = 0;
    if (!FFI::textcodec_rust_bom_sniff(byte_pointer(input), input.length(), &decoder_id, &skip))
        return {};
    return decoder_by_id(decoder_id);
}

// https://encoding.spec.whatwg.org/#decode
ErrorOr<String> convert_input_to_utf8_using_given_decoder_unless_there_is_a_byte_order_mark(Decoder& fallback_decoder, StringView input)
{
    auto& actual_decoder = decoder_after_bom_sniff(fallback_decoder, input);
    // FIXME: This isn't the exact same as the spec, which is written in terms of I/O queues.
    return actual_decoder.to_utf8(input, IgnoreBOM::No, ErrorMode::Replacement);
}

ErrorOr<Utf16String> convert_input_to_utf16_using_given_decoder_unless_there_is_a_byte_order_mark(Decoder& fallback_decoder, StringView input)
{
    auto& actual_decoder = decoder_after_bom_sniff(fallback_decoder, input);
    return actual_decoder.to_utf16(input);
}

ErrorOr<size_t> convert_input_to_utf16_length_using_given_decoder_unless_there_is_a_byte_order_mark(Decoder& fallback_decoder, StringView input)
{
    auto& actual_decoder = decoder_after_bom_sniff(fallback_decoder, input);
    return actual_decoder.length_in_utf16_code_units(input);
}

// https://encoding.spec.whatwg.org/#get-an-output-encoding
StringView get_output_encoding(StringView encoding)
{
    if (FFI::textcodec_rust_output_encoding_is_utf8(byte_pointer(encoding), encoding.length()))
        return "UTF-8"sv;
    return encoding;
}

Optional<Encoder&> encoder_for_exact_name(StringView encoding)
{
    size_t encoder_id = 0;
    if (FFI::textcodec_rust_encoder_id_for_exact_name(byte_pointer(encoding), encoding.length(), &encoder_id))
        return encoder_by_id(encoder_id);
    dbgln("TextCodec: No encoder implemented for encoding '{}'", encoding);
    return {};
}

Optional<Encoder&> encoder_for(StringView label)
{
    auto encoding = get_standardized_encoding(label);
    return encoding.has_value() ? encoder_for_exact_name(encoding.value()) : Optional<Encoder&> {};
}

// https://infra.spec.whatwg.org/#isomorphic-decode
String isomorphic_decode(StringView input)
{
    DecodeContext context { .builder = StringBuilder(input.length()) };
    auto succeeded = FFI::textcodec_rust_isomorphic_decode(byte_pointer(input), input.length(), &context, append_decoded_bytes);
    VERIFY(succeeded);
    MUST(context.result);
    return context.builder.to_string_without_validation();
}

// https://infra.spec.whatwg.org/#isomorphic-decode
Utf16String isomorphic_decode_to_utf16(StringView input)
{
    Utf16DecodeContext context { .builder = Utf16StringBuilder(input.length()) };
    auto succeeded = FFI::textcodec_rust_isomorphic_decode_to_utf16(byte_pointer(input), input.length(), &context, append_decoded_utf16);
    VERIFY(succeeded);
    return context.builder.to_string();
}

// https://infra.spec.whatwg.org/#isomorphic-encode
ByteString isomorphic_encode(StringView input)
{
    StringBuilder builder(input.length());
    auto succeeded = FFI::textcodec_rust_isomorphic_encode(byte_pointer(input), input.length(), &builder, append_raw_bytes);
    VERIFY(succeeded);
    return builder.to_byte_string();
}

// https://infra.spec.whatwg.org/#isomorphic-encode
ByteString isomorphic_encode(Utf16View input)
{
    Vector<u32> code_points;
    MUST(code_points.try_ensure_capacity(input.length_in_code_units()));
    for (auto code_point : input)
        MUST(code_points.try_append(code_point));

    StringBuilder builder(input.length_in_code_units());
    auto succeeded = FFI::textcodec_rust_isomorphic_encode_code_points(code_points.data(), code_points.size(), &builder, append_raw_bytes);
    VERIFY(succeeded);
    return builder.to_byte_string();
}

}
