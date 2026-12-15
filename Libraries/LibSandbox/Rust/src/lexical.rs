/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

// The subset of AK's LexicalPath that the sandbox profile code uses. It works on bytes, and it follows AK's rules:
// empty path parts are dropped, "." parts are dropped, and ".." cancels the part before it.

pub fn canonicalize(path: &[u8]) -> Vec<u8> {
    if path.is_empty() {
        return b".".to_vec();
    }

    let is_absolute = path[0] == b'/';
    let mut canonical_parts: Vec<&[u8]> = Vec::new();
    for part in path.split(|&ch| ch == b'/').filter(|part| !part.is_empty()) {
        if part == b"." {
            continue;
        }
        if part == b".." {
            match canonical_parts.last() {
                None if is_absolute => continue,
                Some(last) if *last != b".." => {
                    canonical_parts.pop();
                    continue;
                }
                _ => {}
            }
        }
        canonical_parts.push(part);
    }

    if canonical_parts.is_empty() && !is_absolute {
        canonical_parts.push(b".");
    }

    let mut result = Vec::with_capacity(path.len());
    if is_absolute {
        result.push(b'/');
    }
    for (index, part) in canonical_parts.iter().enumerate() {
        if index > 0 {
            result.push(b'/');
        }
        result.extend_from_slice(part);
    }
    result
}

// AK's LexicalPath::dirname() on an already canonical path.
pub fn dirname(canonical: &[u8]) -> &[u8] {
    match canonical.iter().rposition(|&ch| ch == b'/') {
        None => b".",
        Some(0) => b"/",
        Some(index) => &canonical[..index],
    }
}

// The parts of a canonical path, as LexicalPath::parts_view() returns them.
pub fn parts(canonical: &[u8]) -> Vec<&[u8]> {
    canonical
        .split(|&ch| ch == b'/')
        .filter(|part| !part.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonicalizes_like_ak() {
        assert_eq!(canonicalize(b""), b".");
        assert_eq!(canonicalize(b"/"), b"/");
        assert_eq!(canonicalize(b"/a//b/"), b"/a/b");
        assert_eq!(canonicalize(b"/a/./b/../c"), b"/a/c");
        assert_eq!(canonicalize(b"/../a"), b"/a");
        assert_eq!(canonicalize(b"a/../.."), b"..");
        assert_eq!(canonicalize(b"./"), b".");
    }

    #[test]
    fn dirname_matches_ak() {
        assert_eq!(dirname(b"/a/b"), b"/a");
        assert_eq!(dirname(b"/a"), b"/");
        assert_eq!(dirname(b"a"), b".");
        assert_eq!(dirname(b"/"), b"/");
    }
}
