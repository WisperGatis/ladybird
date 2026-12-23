/*
 * Copyright (c) 2021, the SerenityOS developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#include <AK/Format.h>
#include <AK/Noncopyable.h>
#include <AK/Vector.h>
#include <LibCrypto/ASN1/PEM.h>
#include <RustFFI.h>

// PEM framing and base64 are parsed and produced by the Rust decoder in LibCrypto/Rust (pem.rs). This file converts
// between that C ABI and the C++ types.

namespace Crypto {

namespace {

// Owns a result handle from the Rust side and frees it on scope exit.
template<typename T, void (*Free)(T*)>
class RustHandle {
    AK_MAKE_NONCOPYABLE(RustHandle);

public:
    explicit RustHandle(T* pointer)
        : m_pointer(pointer)
    {
    }

    ~RustHandle()
    {
        Free(m_pointer);
    }

    T* pointer() const { return m_pointer; }

private:
    T* m_pointer;
};

using PemBundleHandle = RustHandle<PemBundle, ladybird_pem_bundle_free>;
using PemBufferHandle = RustHandle<PemBuffer, ladybird_pem_buffer_free>;

PEMType pem_type_from_rust(PemType type)
{
    switch (type) {
    case PemType::PemType_Unknown:
        return PEMType::Unknown;
    case PemType::PemType_Certificate:
        return PEMType::Certificate;
    case PemType::PemType_PrivateKey:
        return PEMType::PrivateKey;
    case PemType::PemType_PublicKey:
        return PEMType::PublicKey;
    case PemType::PemType_RsaPrivateKey:
        return PEMType::RSAPrivateKey;
    case PemType::PemType_RsaPublicKey:
        return PEMType::RSAPublicKey;
    }
    VERIFY_NOT_REACHED();
}

PemType pem_type_to_rust(PEMType type)
{
    switch (type) {
    case PEMType::Unknown:
        return PemType::PemType_Unknown;
    case PEMType::Certificate:
        return PemType::PemType_Certificate;
    case PEMType::PrivateKey:
        return PemType::PemType_PrivateKey;
    case PEMType::PublicKey:
        return PemType::PemType_PublicKey;
    case PEMType::RSAPrivateKey:
        return PemType::PemType_RsaPrivateKey;
    case PEMType::RSAPublicKey:
        return PemType::PemType_RsaPublicKey;
    }
    VERIFY_NOT_REACHED();
}

ErrorOr<Vector<DecodedPEM>> copy_blocks(PemBundle const* bundle)
{
    Vector<DecodedPEM> pems;
    auto count = ladybird_pem_bundle_count(bundle);
    TRY(pems.try_ensure_capacity(count));
    for (size_t index = 0; index < count; ++index) {
        DecodedPEM decoded;
        decoded.type = pem_type_from_rust(ladybird_pem_bundle_type(bundle, index));
        decoded.data = TRY(ByteBuffer::copy(ladybird_pem_bundle_data(bundle, index), ladybird_pem_bundle_size(bundle, index)));
        TRY(pems.try_append(move(decoded)));
    }
    return pems;
}

ErrorOr<Vector<DecodedPEM>> decode_blocks(ReadonlyBytes data, bool decode_all, PemStatus& status)
{
    status = PemStatus::PemStatus_Ok;
    auto* bundle = ladybird_pem_decode(data.data(), data.size(), decode_all, &status);
    if (bundle == nullptr) {
        if (status == PemStatus::PemStatus_TypeMismatch)
            return Error::from_string_literal("PEM type mismatch");
        return Error::from_string_literal("Failed to decode PEM: invalid base64");
    }
    PemBundleHandle handle { bundle };
    return copy_blocks(bundle);
}

}

DecodedPEM decode_pem(ReadonlyBytes data)
{
    PemStatus status;
    auto blocks = decode_blocks(data, false, status);
    if (blocks.is_error()) {
        dbgln("Failed to decode PEM: {}", blocks.error().string_literal());
        return {};
    }
    // Single-block mode always yields exactly one entry on success.
    auto& pems = blocks.value();
    if (pems.is_empty())
        return {};
    return move(pems.first());
}

ErrorOr<Vector<DecodedPEM>> decode_pems(ReadonlyBytes data)
{
    PemStatus status;
    return decode_blocks(data, true, status);
}

ErrorOr<ByteBuffer> encode_pem(ReadonlyBytes data, PEMType type)
{
    auto* buffer = ladybird_pem_encode(data.data(), data.size(), pem_type_to_rust(type));
    VERIFY(buffer != nullptr);
    PemBufferHandle handle { buffer };
    return ByteBuffer::copy(ladybird_pem_buffer_data(buffer), ladybird_pem_buffer_size(buffer));
}

}
