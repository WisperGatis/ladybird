/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

// Address storage for DNS::DnsLookupResult. The C++ class keeps the same accessors (cached_addresses() and
// has_cached_addresses()) as thin wrappers over these functions. Only address records are stored here: expiry and
// record types other than A and AAAA stay on the C++ side until a later slice.

use std::ptr;
use std::slice;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CachedAddress {
    V4([u8; 4]),
    V6([u8; 16]),
}

#[derive(Debug, Default)]
pub struct DnsLookupResult {
    addresses: Vec<CachedAddress>,
}

impl DnsLookupResult {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_address(&mut self, address: CachedAddress) {
        self.addresses.push(address);
    }

    pub fn cached_addresses(&self) -> &[CachedAddress] {
        &self.addresses
    }

    pub fn has_cached_addresses(&self) -> bool {
        !self.addresses.is_empty()
    }
}

/// Creates an empty lookup result. The caller owns it and must release it with `ladybird_dns_lookup_result_destroy`.
#[unsafe(no_mangle)]
pub extern "C" fn ladybird_dns_lookup_result_create() -> *mut DnsLookupResult {
    Box::into_raw(Box::new(DnsLookupResult::new()))
}

/// Releases a lookup result created by `ladybird_dns_lookup_result_create`. Passing null is a no-op.
///
/// # Safety
/// `result` must be null or a pointer returned by `ladybird_dns_lookup_result_create` that has not been destroyed yet.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ladybird_dns_lookup_result_destroy(result: *mut DnsLookupResult) {
    if !result.is_null() {
        drop(unsafe { Box::from_raw(result) });
    }
}

/// Appends an IPv4 address (4 octets in network order).
///
/// # Safety
/// `result` must be a live pointer from `ladybird_dns_lookup_result_create`, and `octets` must be valid for 4 reads.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ladybird_dns_lookup_result_add_ipv4(result: *mut DnsLookupResult, octets: *const u8) {
    if result.is_null() || octets.is_null() {
        return;
    }
    let mut address = [0u8; 4];
    address.copy_from_slice(unsafe { slice::from_raw_parts(octets, 4) });
    unsafe { (*result).add_address(CachedAddress::V4(address)) };
}

/// Appends an IPv6 address (16 octets in network order).
///
/// # Safety
/// `result` must be a live pointer from `ladybird_dns_lookup_result_create`, and `octets` must be valid for 16 reads.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ladybird_dns_lookup_result_add_ipv6(result: *mut DnsLookupResult, octets: *const u8) {
    if result.is_null() || octets.is_null() {
        return;
    }
    let mut address = [0u8; 16];
    address.copy_from_slice(unsafe { slice::from_raw_parts(octets, 16) });
    unsafe { (*result).add_address(CachedAddress::V6(address)) };
}

/// Returns the number of cached addresses. Returns 0 for a null result.
///
/// # Safety
/// `result` must be null or a live pointer from `ladybird_dns_lookup_result_create`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ladybird_dns_lookup_result_cached_address_count(result: *const DnsLookupResult) -> usize {
    if result.is_null() {
        return 0;
    }
    unsafe { (*result).cached_addresses().len() }
}

/// Returns true when the result holds at least one address. Returns false for a null result.
///
/// # Safety
/// `result` must be null or a live pointer from `ladybird_dns_lookup_result_create`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ladybird_dns_lookup_result_has_cached_addresses(result: *const DnsLookupResult) -> bool {
    if result.is_null() {
        return false;
    }
    unsafe { (*result).has_cached_addresses() }
}

/// Reads the address at `index`. Writes 4 octets for IPv4 or 16 for IPv6 to `octets` (which needs 16 bytes of room),
/// sets `is_ipv6`, and returns true. Returns false for a null result or an out-of-range index.
///
/// # Safety
/// `result` must be null or a live pointer from `ladybird_dns_lookup_result_create`. `octets` must be valid for 16
/// writes, and `is_ipv6` must be valid for a write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ladybird_dns_lookup_result_cached_address(
    result: *const DnsLookupResult,
    index: usize,
    octets: *mut u8,
    is_ipv6: *mut bool,
) -> bool {
    if result.is_null() || octets.is_null() || is_ipv6.is_null() {
        return false;
    }
    let address = unsafe { (*result).cached_addresses().get(index).copied() };
    if let Some(address) = address {
        let out = unsafe { slice::from_raw_parts_mut(octets, 16) };
        match address {
            CachedAddress::V4(bytes) => {
                out[..4].copy_from_slice(&bytes);
                unsafe { ptr::write(is_ipv6, false) };
            }
            CachedAddress::V6(bytes) => {
                out.copy_from_slice(&bytes);
                unsafe { ptr::write(is_ipv6, true) };
            }
        }
        true
    } else {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_result_has_no_addresses() {
        let result = DnsLookupResult::new();
        assert!(!result.has_cached_addresses());
        assert!(result.cached_addresses().is_empty());
    }

    #[test]
    fn addresses_keep_insertion_order() {
        let mut result = DnsLookupResult::new();
        result.add_address(CachedAddress::V4([192, 0, 2, 1]));
        result.add_address(CachedAddress::V6([
            0x20, 0x01, 0x0d, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1,
        ]));
        assert!(result.has_cached_addresses());
        assert_eq!(result.cached_addresses()[0], CachedAddress::V4([192, 0, 2, 1]));
        assert!(matches!(result.cached_addresses()[1], CachedAddress::V6(_)));
    }

    #[test]
    fn c_abi_round_trip() {
        let handle = ladybird_dns_lookup_result_create();
        let v4 = [10u8, 0, 0, 7];
        let v6 = [
            0xfeu8, 0x80, 0, 0, 0, 0, 0, 0, 0x02, 0x11, 0x22, 0xff, 0xfe, 0x33, 0x44, 0x55,
        ];
        unsafe {
            ladybird_dns_lookup_result_add_ipv4(handle, v4.as_ptr());
            ladybird_dns_lookup_result_add_ipv6(handle, v6.as_ptr());
            assert_eq!(ladybird_dns_lookup_result_cached_address_count(handle), 2);

            let mut out = [0u8; 16];
            let mut is_ipv6 = true;
            assert!(ladybird_dns_lookup_result_cached_address(
                handle,
                0,
                out.as_mut_ptr(),
                &raw mut is_ipv6
            ));
            assert!(!is_ipv6);
            assert_eq!(&out[..4], &v4);

            assert!(ladybird_dns_lookup_result_cached_address(
                handle,
                1,
                out.as_mut_ptr(),
                &raw mut is_ipv6
            ));
            assert!(is_ipv6);
            assert_eq!(out, v6);

            assert!(!ladybird_dns_lookup_result_cached_address(
                handle,
                2,
                out.as_mut_ptr(),
                &raw mut is_ipv6
            ));
            ladybird_dns_lookup_result_destroy(handle);
        }
    }

    #[test]
    fn null_handles_are_safe() {
        let mut out = [0u8; 16];
        let mut is_ipv6 = false;
        unsafe {
            assert!(!ladybird_dns_lookup_result_has_cached_addresses(ptr::null()));
            ladybird_dns_lookup_result_destroy(ptr::null_mut());
            assert_eq!(ladybird_dns_lookup_result_cached_address_count(ptr::null()), 0);
            assert!(!ladybird_dns_lookup_result_cached_address(
                ptr::null(),
                0,
                out.as_mut_ptr(),
                &raw mut is_ipv6
            ));
            ladybird_dns_lookup_result_add_ipv4(ptr::null_mut(), out.as_ptr());
        }
    }
}
