/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

// Builds the Seatbelt profile that Libraries/LibSandbox/Sandbox.cpp hands to sandbox_init_with_parameters(). The
// profile text is the same as the C++ version produced, and every rule keeps its order, because Seatbelt reads the
// profile top to bottom.

use crate::lexical::{canonicalize, dirname, parts};
use crate::seatbelt_templates::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(
    clippy::enum_variant_names,
    reason = "the names mirror the C++ enum that they replace"
)]
pub enum Access {
    ReadOnly,
    ReadAndExecute,
    ReadWrite,
}

pub struct PathRule<'a> {
    pub path: &'a [u8],
    pub access: Access,
    pub is_directory: bool,
}

// Bit values match Sandbox::SystemService in LibSandbox/Sandbox.h.
pub const SYSTEM_SERVICE_FONTS: u8 = 1 << 0;
pub const SYSTEM_SERVICE_AUDIO: u8 = 1 << 1;
pub const SYSTEM_SERVICE_VIDEO_DECODING: u8 = 1 << 2;
pub const SYSTEM_SERVICE_GPU: u8 = 1 << 3;
pub const SYSTEM_SERVICE_IOSURFACE: u8 = 1 << 4;
pub const SYSTEM_SERVICE_JIT: u8 = 1 << 5;
pub const SYSTEM_SERVICE_DISPLAY: u8 = 1 << 6;
pub const SYSTEM_SERVICE_AUDIO_DECODING: u8 = 1 << 7;

pub struct Profile<'a> {
    pub paths: &'a [PathRule<'a>],
    pub network_allowed: bool,
    pub executable_paths: &'a [&'a [u8]],
    pub iokit_user_client_classes: &'a [&'a [u8]],
    pub mach_server_name: &'a [u8],
    pub system_services: u8,
}

fn has_service(system_services: u8, service: u8) -> bool {
    system_services & service != 0
}

fn append_string_literal(out: &mut Vec<u8>, string: &[u8]) {
    out.push(b'"');
    for &ch in string {
        if ch == b'"' || ch == b'\\' {
            out.push(b'\\');
        }
        out.push(ch);
    }
    out.push(b'"');
}

// /etc, /tmp and /var are symbolic links into /private. Seatbelt checks some operations, such as file-test-existence,
// against the path before it follows those links, so a rule for a path in /private also has to name the short form.
fn path_alias_outside_private(path: &[u8]) -> Option<&[u8]> {
    for prefix in [&b"/private/etc"[..], b"/private/tmp", b"/private/var"] {
        let is_prefix_or_child = path == prefix
            || path
                .strip_prefix(prefix)
                .is_some_and(|rest| rest.first() == Some(&b'/'));
        if is_prefix_or_child {
            return Some(&path[b"/private".len()..]);
        }
    }
    None
}

fn append_path_filter(out: &mut Vec<u8>, filter: &[u8], path: &[u8]) {
    out.push(b'(');
    out.extend_from_slice(filter);
    out.push(b' ');
    append_string_literal(out, path);
    out.push(b')');

    if let Some(alias) = path_alias_outside_private(path) {
        out.extend_from_slice(b" (");
        out.extend_from_slice(filter);
        out.push(b' ');
        append_string_literal(out, alias);
        out.push(b')');
    }
}

fn append_rule_path_filter(out: &mut Vec<u8>, path: &PathRule) {
    let filter: &[u8] = if path.is_directory { b"subpath" } else { b"literal" };
    append_path_filter(out, filter, path.path);
}

fn allows_access(path_access: Access, requested_access: Access) -> bool {
    requested_access == Access::ReadOnly || path_access == requested_access
}

fn append_allowed_paths(out: &mut Vec<u8>, operation: &[u8], paths: &[PathRule], access: Access) {
    let mut emitted_header = false;
    for path in paths {
        if !allows_access(path.access, access) {
            continue;
        }
        if !emitted_header {
            out.extend_from_slice(b"(allow ");
            out.extend_from_slice(operation);
            emitted_header = true;
        }
        out.push(b' ');
        append_rule_path_filter(out, path);
    }
    if emitted_header {
        out.extend_from_slice(b")\n");
    }
}

// Resolving a path, as realpath() does, needs the metadata of every directory above it.
fn append_allowed_ancestor_directories(out: &mut Vec<u8>, paths: &[PathRule]) {
    let mut ancestors: Vec<Vec<u8>> = Vec::new();
    for path in paths {
        let mut ancestor = dirname(&canonicalize(path.path)).to_vec();
        // A relative path ends at "." rather than "/", so stop there too. AK's loop would never finish for one.
        while ancestor != b"/" && ancestor != b"." && !ancestor.is_empty() {
            if !ancestors.contains(&ancestor) {
                ancestors.push(ancestor.clone());
            }
            ancestor = dirname(&ancestor).to_vec();
        }
    }

    if ancestors.is_empty() {
        return;
    }

    out.extend_from_slice(b"(allow file-read-metadata file-test-existence");
    for ancestor in &ancestors {
        out.push(b' ');
        append_path_filter(out, b"literal", ancestor);
    }
    out.extend_from_slice(b")\n");
}

fn append_allowed_path_extensions(out: &mut Vec<u8>, paths: &[PathRule], access: Access) {
    let extension_class: &[u8] = if access == Access::ReadWrite {
        b"com.apple.app-sandbox.read-write"
    } else {
        b"com.apple.app-sandbox.read"
    };

    let mut emitted_header = false;
    for path in paths {
        if !allows_access(path.access, access) {
            continue;
        }
        if !emitted_header {
            out.extend_from_slice(b"(allow file-issue-extension");
            emitted_header = true;
        }
        out.extend_from_slice(b" (require-all (extension-class ");
        append_string_literal(out, extension_class);
        out.extend_from_slice(b") (require-any ");
        append_rule_path_filter(out, path);
        out.extend_from_slice(b"))");
    }
    if emitted_header {
        out.extend_from_slice(b")\n");
    }
}

fn append_allowed_executables(out: &mut Vec<u8>, executable_paths: &[&[u8]]) {
    if executable_paths.is_empty() {
        return;
    }

    out.extend_from_slice(b"(allow syscall-unix (syscall-number SYS_posix_spawn SYS_wait4))\n");
    out.extend_from_slice(b"(allow process-fork)\n(allow process-exec");
    for path in executable_paths {
        out.extend_from_slice(b" (literal ");
        append_string_literal(out, path);
        out.push(b')');
    }
    out.extend_from_slice(b")\n");

    // NB: Child processes inherit the sandbox, and dyld needs F_GETPATH to find the shared library cache during startup.
    out.extend_from_slice(b"(allow system-fcntl (fcntl-command F_GETPATH))\n");
}

fn append_allowed_iokit_user_client_classes(out: &mut Vec<u8>, classes: &[&[u8]]) {
    for class in classes {
        out.extend_from_slice(b"(allow iokit-open-user-client (iokit-user-client-class ");
        append_string_literal(out, class);
        out.extend_from_slice(b"))\n");
    }
}

fn append_allowed_mach_services(out: &mut Vec<u8>, profile: &Profile) {
    let system_services = profile.system_services;

    // The frameworks behind these services read properties of the GPU, media and audio devices, and of the platform.
    // Keep the properties that identify the machine out of reach.
    if has_service(system_services, SYSTEM_SERVICE_GPU)
        || has_service(system_services, SYSTEM_SERVICE_VIDEO_DECODING)
        || has_service(system_services, SYSTEM_SERVICE_AUDIO)
    {
        out.extend_from_slice(MACH_IOKIT_PROPERTIES_DENY.as_bytes());
    }

    if !profile.mach_server_name.is_empty() {
        out.extend_from_slice(b"(allow mach-lookup (global-name ");
        append_string_literal(out, profile.mach_server_name);
        out.extend_from_slice(b"))\n");
    }

    if has_service(system_services, SYSTEM_SERVICE_FONTS) {
        out.extend_from_slice(MACH_FONTS.as_bytes());
    }

    if has_service(system_services, SYSTEM_SERVICE_AUDIO) {
        out.extend_from_slice(MACH_AUDIO.as_bytes());
    }

    // Audio output units and audio decoders alike go through the component registrar.
    if has_service(system_services, SYSTEM_SERVICE_AUDIO) {
        out.extend_from_slice(MACH_AUDIO_COMPONENT.as_bytes());
    }

    if has_service(system_services, SYSTEM_SERVICE_VIDEO_DECODING) {
        out.extend_from_slice(MACH_VIDEO_DECODING.as_bytes());
    }

    // Two frameworks ask for the path behind a descriptor they hold: ANGLE for its own descriptors while it sets up an
    // EGL display, and AudioToolbox's code-signing workaround checks while it creates its first AudioConverter, which
    // crash with SIGBUS rather than fail when the command is denied. F_GETPATH also reveals the path of a descriptor
    // that was handed over without one, so the Audio service alone doesn't grant it: The renderer plays WebAudio, but
    // it also receives files from the Browser. MediaServer decodes, and receives nothing but sockets.
    if has_service(system_services, SYSTEM_SERVICE_GPU) || has_service(system_services, SYSTEM_SERVICE_AUDIO_DECODING) {
        out.extend_from_slice(FCNTL_GETPATH.as_bytes());
    }

    if has_service(system_services, SYSTEM_SERVICE_JIT) {
        out.extend_from_slice(b"(allow dynamic-code-generation)\n");
    }

    if has_service(system_services, SYSTEM_SERVICE_IOSURFACE) {
        out.extend_from_slice(MACH_IOSURFACE.as_bytes());
    }

    if has_service(system_services, SYSTEM_SERVICE_GPU) {
        out.extend_from_slice(MACH_GPU.as_bytes());
    }

    // CoreGraphics and CoreVideo reach the window server for anything about displays. Without it,
    // CGGetActiveDisplayList() reports no displays and CVDisplayLinkCreateWithCGDisplay() fails with
    // kCVReturnInvalidDisplay. The GPU processes of Chromium and WebKit allow the same service.
    if has_service(system_services, SYSTEM_SERVICE_DISPLAY) {
        out.extend_from_slice(MACH_DISPLAY.as_bytes());
    }
}

pub fn build_profile(profile: &Profile) -> Vec<u8> {
    let mut out = Vec::with_capacity(PROFILE_BASE.len() + PROFILE_NETWORK.len() + 4096);
    out.extend_from_slice(PROFILE_BASE.as_bytes());

    if profile.network_allowed {
        out.extend_from_slice(PROFILE_NETWORK.as_bytes());
    }

    append_allowed_paths(
        &mut out,
        b"file-read* file-test-existence",
        profile.paths,
        Access::ReadOnly,
    );
    append_allowed_ancestor_directories(&mut out, profile.paths);
    append_allowed_paths(&mut out, b"file-map-executable", profile.paths, Access::ReadAndExecute);
    append_allowed_paths(&mut out, b"file-write*", profile.paths, Access::ReadWrite);
    append_allowed_paths(&mut out, b"file-lock", profile.paths, Access::ReadWrite);
    append_allowed_path_extensions(&mut out, profile.paths, Access::ReadOnly);
    append_allowed_path_extensions(&mut out, profile.paths, Access::ReadWrite);
    append_allowed_executables(&mut out, profile.executable_paths);
    append_allowed_iokit_user_client_classes(&mut out, profile.iokit_user_client_classes);
    append_allowed_mach_services(&mut out, profile);

    out
}

// Returns the .app bundle that contains the executable, if the executable is in the bundle's Contents/MacOS directory.
pub fn application_bundle_for_executable(executable_path: &[u8]) -> Option<Vec<u8>> {
    let canonical = canonicalize(executable_path);
    let path_parts = parts(&canonical);
    if path_parts.len() < 4 {
        return None;
    }

    let count = path_parts.len();
    let bundle_name = path_parts[count - 4];
    if path_parts[count - 2] != b"MacOS"
        || path_parts[count - 3] != b"Contents"
        || !bundle_name.ends_with(b".app")
        || bundle_name == b".app"
    {
        return None;
    }

    Some(dirname(dirname(dirname(&canonical))).to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile_text(paths: &[PathRule], system_services: u8) -> String {
        let profile = Profile {
            paths,
            network_allowed: false,
            executable_paths: &[],
            iokit_user_client_classes: &[],
            mach_server_name: b"",
            system_services,
        };
        String::from_utf8(build_profile(&profile)).unwrap()
    }

    #[test]
    fn bundle_for_executable() {
        let bundle =
            |path: &str| application_bundle_for_executable(path.as_bytes()).map(|b| String::from_utf8(b).unwrap());
        assert_eq!(
            bundle("/Applications/Ladybird.app/Contents/MacOS/WebContent").as_deref(),
            Some("/Applications/Ladybird.app")
        );
        assert_eq!(
            bundle("/Users/user/Applications/Ladybird.app/Contents/MacOS/Compositor").as_deref(),
            Some("/Users/user/Applications/Ladybird.app")
        );
        assert_eq!(
            bundle("/src/Build/release/bin/Ladybird.app/Contents/MacOS/WebContent").as_deref(),
            Some("/src/Build/release/bin/Ladybird.app")
        );
        assert_eq!(bundle("/src/Build/release/bin/TestSeatbelt"), None);
        assert_eq!(bundle("/Users/user/Ladybird/Contents/MacOS/WebContent"), None);
        assert_eq!(bundle("/Contents/MacOS/WebContent"), None);
        assert_eq!(bundle("WebContent"), None);
        assert_eq!(bundle("/x/.app/Contents/MacOS/WebContent"), None);
    }

    #[test]
    fn path_filters_add_private_alias() {
        let mut out = Vec::new();
        append_path_filter(&mut out, b"literal", b"/private/tmp/x");
        assert_eq!(out, b"(literal \"/private/tmp/x\") (literal \"/tmp/x\")");

        let mut out = Vec::new();
        append_path_filter(&mut out, b"subpath", b"/private/tmpfoo");
        assert_eq!(out, b"(subpath \"/private/tmpfoo\")");
    }

    #[test]
    fn string_literals_escape_quotes_and_backslashes() {
        let mut out = Vec::new();
        append_string_literal(&mut out, br#"a"b\c"#);
        assert_eq!(out, br#""a\"b\\c""#);
    }

    #[test]
    fn read_write_paths_get_their_rules() {
        let paths = [
            PathRule {
                path: b"/opt/app",
                access: Access::ReadWrite,
                is_directory: true,
            },
            PathRule {
                path: b"/opt/app/bin/tool",
                access: Access::ReadAndExecute,
                is_directory: false,
            },
        ];
        let text = profile_text(&paths, 0);
        assert!(
            text.contains(
                "(allow file-read* file-test-existence (subpath \"/opt/app\") (literal \"/opt/app/bin/tool\")"
            )
        );
        assert!(text.contains("(allow file-write* (subpath \"/opt/app\"))\n"));
        assert!(text.contains("(allow file-map-executable (literal \"/opt/app/bin/tool\"))\n"));
        assert!(text.contains("(allow file-lock (subpath \"/opt/app\"))\n"));
        assert!(text.contains("(allow file-issue-extension (require-all (extension-class \"com.apple.app-sandbox.read\") (require-any (subpath \"/opt/app\")))"));
        assert!(text.contains("(allow file-read-metadata file-test-existence (literal \"/opt\")"));
    }

    #[test]
    fn system_services_add_their_rules() {
        let text = profile_text(&[], SYSTEM_SERVICE_FONTS | SYSTEM_SERVICE_JIT);
        assert!(text.contains(MACH_FONTS));
        assert!(text.contains("(allow dynamic-code-generation)\n"));
        assert!(!text.contains("\"IOPlatformUUID\""));

        let text = profile_text(&[], SYSTEM_SERVICE_DISPLAY);
        assert!(text.contains("com.apple.windowserver.active"));
        assert!(!text.contains("com.apple.fonts"));
    }

    #[test]
    fn network_block_is_optional() {
        let mut profile = Profile {
            paths: &[],
            network_allowed: true,
            executable_paths: &[],
            iokit_user_client_classes: &[],
            mach_server_name: b"",
            system_services: 0,
        };
        assert!(
            String::from_utf8(build_profile(&profile))
                .unwrap()
                .contains("com.apple.trustd.agent")
        );
        profile.network_allowed = false;
        assert!(
            !String::from_utf8(build_profile(&profile))
                .unwrap()
                .contains("com.apple.trustd.agent")
        );
    }
}
