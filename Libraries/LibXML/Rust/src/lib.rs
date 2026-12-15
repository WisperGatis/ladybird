/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

// Namespace and public-identifier rules for the libxml2-backed parser in Libraries/LibXML/Parser/Parser.cpp. The
// C++ side keeps the libxml2 SAX callbacks and the DOM tree; these functions only classify the strings they pass in,
// and they never read outside the slices they are given. The C++ caller turns each classification into the message
// that the parser reports.

#[cfg(feature = "allocator")]
extern crate ladybird_allocator;

#[path = "../../../RustDemangle.rs"]
mod rust_demangle;

#[path = "../../../RustPanic.rs"]
mod rust_panic;

use std::slice;

// Namespaces in XML 1.0, section 3 (Reserved Prefixes and Namespace Names).
const XML_NAMESPACE: &[u8] = b"http://www.w3.org/XML/1998/namespace";
const XMLNS_NAMESPACE: &[u8] = b"http://www.w3.org/2000/xmlns/";

// Public identifiers of the XHTML and MathML DTDs that switch the parser into XHTML mode.
const KNOWN_XHTML_PUBLIC_IDS: [&[u8]; 11] = [
    b"-//W3C//DTD XHTML 1.0 Transitional//EN",
    b"-//W3C//DTD XHTML 1.1//EN",
    b"-//W3C//DTD XHTML 1.0 Strict//EN",
    b"-//W3C//DTD XHTML 1.0 Frameset//EN",
    b"-//W3C//DTD XHTML Basic 1.0//EN",
    b"-//W3C//DTD XHTML 1.1 plus MathML 2.0//EN",
    b"-//W3C//DTD XHTML 1.1 plus MathML 2.0 plus SVG 1.1//EN",
    b"-//W3C//DTD MathML 2.0//EN",
    b"-//WAPFORUM//DTD XHTML Mobile 1.0//EN",
    b"-//WAPFORUM//DTD XHTML Mobile 1.1//EN",
    b"-//WAPFORUM//DTD XHTML Mobile 1.2//EN",
];

/// Why a namespace declaration is rejected. `None` means the declaration is allowed.
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LibXMLReservedBindingError {
    None = 0,
    // The default namespace is bound to the XML namespace name.
    DefaultXmlNamespace = 1,
    // The default namespace is bound to the xmlns namespace name.
    DefaultXmlnsNamespace = 2,
    // The xml prefix is bound to a namespace name other than the XML namespace.
    XmlPrefixWrongNamespace = 3,
    // The xmlns prefix is declared at all.
    XmlnsPrefix = 4,
    // A prefix is bound to an empty namespace name.
    EmptyNamespaceName = 5,
    // A prefix other than xml is bound to the XML namespace name.
    PrefixBoundToXmlNamespace = 6,
    // A prefix other than xmlns is bound to the xmlns namespace name.
    PrefixBoundToXmlnsNamespace = 7,
}

/// Checks a namespace declaration. `prefix` is `None` for the default namespace.
pub fn reserved_binding_error(prefix: Option<&[u8]>, uri: &[u8]) -> LibXMLReservedBindingError {
    match prefix {
        None if uri == XML_NAMESPACE => LibXMLReservedBindingError::DefaultXmlNamespace,
        None if uri == XMLNS_NAMESPACE => LibXMLReservedBindingError::DefaultXmlnsNamespace,
        None => LibXMLReservedBindingError::None,
        Some(p) if p == b"xml" => {
            if uri == XML_NAMESPACE {
                LibXMLReservedBindingError::None
            } else {
                LibXMLReservedBindingError::XmlPrefixWrongNamespace
            }
        }
        Some(p) if p == b"xmlns" => LibXMLReservedBindingError::XmlnsPrefix,
        Some(_) if uri.is_empty() => LibXMLReservedBindingError::EmptyNamespaceName,
        Some(_) if uri == XML_NAMESPACE => LibXMLReservedBindingError::PrefixBoundToXmlNamespace,
        Some(_) if uri == XMLNS_NAMESPACE => LibXMLReservedBindingError::PrefixBoundToXmlnsNamespace,
        Some(_) => LibXMLReservedBindingError::None,
    }
}

pub fn is_known_xhtml_public_id(public_id: &[u8]) -> bool {
    KNOWN_XHTML_PUBLIC_IDS.contains(&public_id)
}

// A null pointer stands for an absent string (no prefix, or no namespace name) and is never dereferenced.
unsafe fn bytes_or_empty<'a>(data: *const u8, length: usize) -> &'a [u8] {
    if data.is_null() {
        &[]
    } else {
        unsafe { slice::from_raw_parts(data, length) }
    }
}

/// Classifies a namespace declaration. A null `prefix` means the default namespace; a null `uri` means an empty name.
///
/// # Safety
/// `prefix` must be null or valid for reads of `prefix_length` bytes, and `uri` must be null or valid for reads of
/// `uri_length` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ladybird_xml_reserved_binding_error(
    prefix: *const u8,
    prefix_length: usize,
    uri: *const u8,
    uri_length: usize,
) -> LibXMLReservedBindingError {
    let prefix = if prefix.is_null() {
        None
    } else {
        Some(unsafe { bytes_or_empty(prefix, prefix_length) })
    };
    let uri = unsafe { bytes_or_empty(uri, uri_length) };
    reserved_binding_error(prefix, uri)
}

/// Returns whether a public identifier is one of the XHTML or MathML identifiers listed above.
///
/// # Safety
/// `public_id` must be null or valid for reads of `length` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ladybird_xml_is_known_xhtml_public_id(public_id: *const u8, length: usize) -> bool {
    is_known_xhtml_public_id(unsafe { bytes_or_empty(public_id, length) })
}

#[cfg(test)]
mod tests {
    use super::*;

    const XHTML_NS: &[u8] = b"http://www.w3.org/1999/xhtml";

    #[test]
    fn default_namespace_rules() {
        assert_eq!(
            reserved_binding_error(None, XML_NAMESPACE),
            LibXMLReservedBindingError::DefaultXmlNamespace
        );
        assert_eq!(
            reserved_binding_error(None, XMLNS_NAMESPACE),
            LibXMLReservedBindingError::DefaultXmlnsNamespace
        );
        assert_eq!(reserved_binding_error(None, XHTML_NS), LibXMLReservedBindingError::None);
        assert_eq!(reserved_binding_error(None, b""), LibXMLReservedBindingError::None);
    }

    #[test]
    fn xml_prefix_must_bind_xml_namespace() {
        assert_eq!(
            reserved_binding_error(Some(b"xml"), XML_NAMESPACE),
            LibXMLReservedBindingError::None
        );
        assert_eq!(
            reserved_binding_error(Some(b"xml"), XHTML_NS),
            LibXMLReservedBindingError::XmlPrefixWrongNamespace
        );
        assert_eq!(
            reserved_binding_error(Some(b"xml"), b""),
            LibXMLReservedBindingError::XmlPrefixWrongNamespace
        );
    }

    #[test]
    fn xmlns_prefix_is_never_declared() {
        assert_eq!(
            reserved_binding_error(Some(b"xmlns"), XMLNS_NAMESPACE),
            LibXMLReservedBindingError::XmlnsPrefix
        );
        assert_eq!(
            reserved_binding_error(Some(b"xmlns"), XHTML_NS),
            LibXMLReservedBindingError::XmlnsPrefix
        );
    }

    #[test]
    fn other_prefixes() {
        assert_eq!(
            reserved_binding_error(Some(b"a"), b""),
            LibXMLReservedBindingError::EmptyNamespaceName
        );
        assert_eq!(
            reserved_binding_error(Some(b"a"), XML_NAMESPACE),
            LibXMLReservedBindingError::PrefixBoundToXmlNamespace
        );
        assert_eq!(
            reserved_binding_error(Some(b"a"), XMLNS_NAMESPACE),
            LibXMLReservedBindingError::PrefixBoundToXmlnsNamespace
        );
        assert_eq!(
            reserved_binding_error(Some(b"a"), XHTML_NS),
            LibXMLReservedBindingError::None
        );
    }

    #[test]
    fn known_xhtml_public_ids() {
        assert!(is_known_xhtml_public_id(b"-//W3C//DTD XHTML 1.0 Strict//EN"));
        assert!(is_known_xhtml_public_id(b"-//WAPFORUM//DTD XHTML Mobile 1.2//EN"));
        assert!(!is_known_xhtml_public_id(b"-//W3C//DTD XHTML 1.0 Strict//en"));
        assert!(!is_known_xhtml_public_id(b""));
    }

    #[test]
    fn null_pointers_are_empty() {
        unsafe {
            assert_eq!(
                ladybird_xml_reserved_binding_error(std::ptr::null(), 0, std::ptr::null(), 0),
                LibXMLReservedBindingError::None
            );
            assert_eq!(
                ladybird_xml_reserved_binding_error(b"a".as_ptr(), 1, std::ptr::null(), 0),
                LibXMLReservedBindingError::EmptyNamespaceName
            );
            assert!(!ladybird_xml_is_known_xhtml_public_id(std::ptr::null(), 0));
        }
    }
}
