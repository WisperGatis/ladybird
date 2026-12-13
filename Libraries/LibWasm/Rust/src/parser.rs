/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

//! Rust side of the WebAssembly binary parser.
//!
//! This is the first step of replacing `Libraries/LibWasm/Parser/Parser.cpp`. It
//! walks a module's sections with `wasmparser` and reports what the module
//! contains. It does not yet build the full module tree that the C++ parser
//! produces, so the C++ parser is still the one in use.

use wasmparser::BinaryReaderError;
use wasmparser::Parser;
use wasmparser::Payload;
use wasmparser::Validator;

/// Section counts and names collected from a single pass over a module.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ModuleSummary {
    pub type_count: u32,
    pub import_count: u32,
    pub function_count: u32,
    pub table_count: u32,
    pub memory_count: u32,
    pub global_count: u32,
    pub tag_count: u32,
    pub export_count: u32,
    pub element_count: u32,
    pub code_count: u32,
    pub data_count: u32,
    pub start_function: Option<u32>,
    pub custom_section_names: Vec<String>,
}

/// Parses and validates `bytes` as a WebAssembly module, returning a summary of its sections.
pub fn summarize(bytes: &[u8]) -> Result<ModuleSummary, BinaryReaderError> {
    Validator::new().validate_all(bytes)?;

    let mut summary = ModuleSummary::default();
    for payload in Parser::new(0).parse_all(bytes) {
        match payload? {
            Payload::TypeSection(reader) => summary.type_count = reader.count(),
            Payload::ImportSection(reader) => summary.import_count = reader.count(),
            Payload::FunctionSection(reader) => summary.function_count = reader.count(),
            Payload::TableSection(reader) => summary.table_count = reader.count(),
            Payload::MemorySection(reader) => summary.memory_count = reader.count(),
            Payload::GlobalSection(reader) => summary.global_count = reader.count(),
            Payload::TagSection(reader) => summary.tag_count = reader.count(),
            Payload::ExportSection(reader) => summary.export_count = reader.count(),
            Payload::ElementSection(reader) => summary.element_count = reader.count(),
            Payload::CodeSectionStart { count, .. } => summary.code_count = count,
            Payload::DataSection(reader) => summary.data_count = reader.count(),
            Payload::StartSection { func, .. } => summary.start_function = Some(func),
            Payload::CustomSection(reader) => summary.custom_section_names.push(reader.name().to_owned()),
            _ => {}
        }
    }
    Ok(summary)
}

#[cfg(test)]
mod tests {
    use super::*;

    const EMPTY_MODULE: &[u8] = include_bytes!("../../Tests/Fixtures/Modules/empty-module.wasm");

    #[test]
    fn empty_module_fixture_contents() {
        // The fixture has no code, types or imports, but does declare one memory,
        // one export and a sourceMappingURL custom section.
        let summary = summarize(EMPTY_MODULE).expect("empty module should parse");
        assert_eq!(summary.type_count, 0);
        assert_eq!(summary.code_count, 0);
        assert_eq!(summary.memory_count, 1);
        assert_eq!(summary.export_count, 1);
        assert_eq!(summary.custom_section_names, vec!["sourceMappingURL".to_owned()]);
    }

    #[test]
    fn rejects_bad_magic() {
        let bytes = b"\0asx\x01\0\0\0";
        assert!(summarize(bytes).is_err());
    }

    #[test]
    fn rejects_truncated_header() {
        assert!(summarize(&EMPTY_MODULE[..6]).is_err());
    }

    #[test]
    fn rejects_empty_input() {
        assert!(summarize(&[]).is_err());
    }

    #[test]
    fn counts_fixture_sections() {
        // A module with a function type, a function, an export and a code body.
        let bytes = hand_assembled_module();
        let summary = summarize(&bytes).expect("fixture should parse");
        assert_eq!(summary.type_count, 1);
        assert_eq!(summary.function_count, 1);
        assert_eq!(summary.export_count, 1);
        assert_eq!(summary.code_count, 1);
    }

    fn hand_assembled_module() -> Vec<u8> {
        vec![
            0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00, //
            0x01, 0x05, 0x01, 0x60, 0x00, 0x01, 0x7f, // type section
            0x03, 0x02, 0x01, 0x00, // function section
            0x07, 0x05, 0x01, 0x01, 0x66, 0x00, 0x00, // export section: "f" -> func 0
            0x0a, 0x06, 0x01, 0x04, 0x00, 0x41, 0x07, 0x0b, // code section
        ]
    }
}
