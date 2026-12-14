/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#include <AK/Array.h>
#include <LibDNS/Resolver.h>
#include <RustFFI.h>

namespace DNS {

LookupResult::LookupResult(Messages::DomainName name)
    : m_name(move(name))
{
    m_address_mirror = ladybird_dns_lookup_result_create();
}

LookupResult::~LookupResult()
{
    ladybird_dns_lookup_result_destroy(m_address_mirror);
}

Vector<Variant<IPv4Address, IPv6Address>> LookupResult::cached_addresses() const
{
    Vector<Variant<IPv4Address, IPv6Address>> result;
    size_t count = ladybird_dns_lookup_result_cached_address_count(m_address_mirror);
    result.ensure_capacity(count);
    for (size_t i = 0; i < count; ++i) {
        u8 octets[16] {};
        bool is_ipv6 = false;
        if (!ladybird_dns_lookup_result_cached_address(m_address_mirror, i, octets, &is_ipv6))
            continue;
        if (is_ipv6) {
            Array<u16, 8> pieces {};
            for (size_t piece = 0; piece < 8; ++piece)
                pieces[piece] = static_cast<u16>((octets[2 * piece] << 8) | octets[2 * piece + 1]);
            result.append(IPv6Address(pieces));
        } else {
            result.append(IPv4Address(octets));
        }
    }
    return result;
}

bool LookupResult::has_cached_addresses() const
{
    return ladybird_dns_lookup_result_has_cached_addresses(m_address_mirror);
}

void LookupResult::mirror_address(Messages::ResourceRecord const& record)
{
    record.record.visit(
        [&](Messages::Records::A const& a) {
            u8 octets[4] { a.address[0], a.address[1], a.address[2], a.address[3] };
            ladybird_dns_lookup_result_add_ipv4(m_address_mirror, octets);
        },
        [&](Messages::Records::AAAA const& aaaa) {
            u8 octets[16] {};
            for (size_t piece = 0; piece < 8; ++piece) {
                octets[2 * piece] = static_cast<u8>(aaaa.address[piece] >> 8);
                octets[2 * piece + 1] = static_cast<u8>(aaaa.address[piece] & 0xff);
            }
            ladybird_dns_lookup_result_add_ipv6(m_address_mirror, octets);
        },
        [](auto&) { });
}

void LookupResult::rebuild_address_mirror()
{
    ladybird_dns_lookup_result_destroy(m_address_mirror);
    m_address_mirror = ladybird_dns_lookup_result_create();
    for (auto const& re : m_cached_records)
        mirror_address(re.record);
}

}
