/*
 * Copyright (c) 2025, Altomani Gianluca <altomanigianluca@gmail.com>
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#include <LibCompress/GenericZlib.h>
#include <LibCompress/Generated/LibCompressRustFFI.h>

namespace Compress {

static u8 ffi_format(GenericZlibFormat format)
{
    switch (format) {
    case GenericZlibFormat::Raw:
        return LC_FORMAT_RAW;
    case GenericZlibFormat::Zlib:
        return LC_FORMAT_ZLIB;
    case GenericZlibFormat::Gzip:
        return LC_FORMAT_GZIP;
    }
    VERIFY_NOT_REACHED();
}

static u8 ffi_compression_level(GenericZlibCompressionLevel compression_level)
{
    switch (compression_level) {
    case GenericZlibCompressionLevel::Fastest:
        return LC_LEVEL_FASTEST;
    case GenericZlibCompressionLevel::Default:
        return LC_LEVEL_DEFAULT;
    case GenericZlibCompressionLevel::Best:
        return LC_LEVEL_BEST;
    }
    VERIFY_NOT_REACHED();
}

static Error handle_codec_error(int status)
{
    switch (status) {
    case LC_STATUS_NEEDS_DICTIONARY:
        // The input data needed a preset dictionary, which this decoder does not support.
        return Error::from_string_literal("zlib data needs dictionary");
    case LC_STATUS_DATA_ERROR:
        // The input data was corrupted.
        return Error::from_string_literal("zlib data error");
    case LC_STATUS_STREAM_ERROR:
        return Error::from_string_literal("zlib stream error");
    default:
        VERIFY_NOT_REACHED();
    }
}

GenericZlibDecompressor::GenericZlibDecompressor(AK::FixedArray<u8> buffer, MaybeOwned<Stream> stream, LibCompressInflater* inflater)
    : m_stream(move(stream))
    , m_inflater(inflater)
    , m_buffer(move(buffer))
{
}

ErrorOr<LibCompressInflater*> GenericZlibDecompressor::new_inflater(GenericZlibFormat format)
{
    auto* inflater = libcompress_inflate_new(ffi_format(format));
    if (!inflater)
        return Error::from_errno(ENOMEM);
    return inflater;
}

GenericZlibDecompressor::~GenericZlibDecompressor()
{
    libcompress_inflate_free(m_inflater);
}

ErrorOr<Bytes> GenericZlibDecompressor::read_some(Bytes bytes)
{
    if (m_pending_input.is_empty())
        m_pending_input = TRY(m_stream->read_some(m_buffer.span()));

    size_t consumed = 0;
    size_t produced = 0;
    auto status = libcompress_inflate(m_inflater, m_pending_input.data(), m_pending_input.size(), bytes.data(), bytes.size(), &consumed, &produced);
    m_pending_input = m_pending_input.slice(consumed);

    if (status != LC_STATUS_OK && status != LC_STATUS_STREAM_END && status != LC_STATUS_BUF_ERROR)
        return handle_codec_error(status);

    // No progress was possible, no more input, stream is EOF and no output was produced.
    // There is no way to get out of this loop, error out.
    if (status == LC_STATUS_BUF_ERROR && m_pending_input.is_empty() && m_stream->is_eof() && produced == 0)
        return Error::from_string_literal("No decompression progress on EOF stream");

    if (status == LC_STATUS_STREAM_END) {
        // Start a new member of the stream. Any input left over belongs to that member.
        libcompress_inflate_reset(m_inflater);
        if (m_pending_input.is_empty())
            m_eof = true;
    }

    return bytes.slice(0, produced);
}

ErrorOr<size_t> GenericZlibDecompressor::write_some(ReadonlyBytes)
{
    return Error::from_errno(EBADF);
}

bool GenericZlibDecompressor::is_eof() const
{
    return m_eof;
}

bool GenericZlibDecompressor::is_open() const
{
    return m_stream->is_open();
}

void GenericZlibDecompressor::close()
{
}

GenericZlibCompressor::GenericZlibCompressor(AK::FixedArray<u8> buffer, MaybeOwned<Stream> stream, LibCompressDeflater* deflater)
    : m_stream(move(stream))
    , m_deflater(deflater)
    , m_buffer(move(buffer))
{
}

ErrorOr<LibCompressDeflater*> GenericZlibCompressor::new_deflater(GenericZlibFormat format, GenericZlibCompressionLevel compression_level)
{
    auto* deflater = libcompress_deflate_new(ffi_format(format), ffi_compression_level(compression_level));
    if (!deflater)
        return Error::from_errno(ENOMEM);
    return deflater;
}

GenericZlibCompressor::~GenericZlibCompressor()
{
    libcompress_deflate_free(m_deflater);
}

ErrorOr<Bytes> GenericZlibCompressor::read_some(Bytes)
{
    return Error::from_errno(EBADF);
}

ErrorOr<size_t> GenericZlibCompressor::write_some(ReadonlyBytes bytes)
{
    auto input = bytes;

    // Keep compressing with no flush until all input is consumed. A call that fills the whole output buffer may have
    // more output pending, so it is drained and the call is repeated.
    do {
        size_t consumed = 0;
        size_t produced = 0;
        auto status = libcompress_deflate(m_deflater, input.data(), input.size(), m_buffer.data(), m_buffer.size(), false, &consumed, &produced);
        if (status != LC_STATUS_OK && status != LC_STATUS_BUF_ERROR)
            return Error::from_string_literal("zlib stream error");

        input = input.slice(consumed);
        TRY(m_stream->write_until_depleted(m_buffer.span().slice(0, produced)));

        if (produced != m_buffer.size())
            break;
    } while (true);

    VERIFY(input.is_empty());
    return bytes.size();
}

bool GenericZlibCompressor::is_eof() const
{
    return false;
}

bool GenericZlibCompressor::is_open() const
{
    return m_stream->is_open();
}

void GenericZlibCompressor::close()
{
}

ErrorOr<void> GenericZlibCompressor::finish()
{
    // Finish the stream with no more input. Each call writes at most one buffer of output, so repeat until the codec
    // reports the end of the stream.
    while (true) {
        size_t consumed = 0;
        size_t produced = 0;
        auto status = libcompress_deflate(m_deflater, nullptr, 0, m_buffer.data(), m_buffer.size(), true, &consumed, &produced);
        if (status != LC_STATUS_OK && status != LC_STATUS_STREAM_END && status != LC_STATUS_BUF_ERROR)
            return Error::from_string_literal("zlib stream error");

        TRY(m_stream->write_until_depleted(m_buffer.span().slice(0, produced)));

        if (status == LC_STATUS_STREAM_END)
            return {};
    }
}

}
