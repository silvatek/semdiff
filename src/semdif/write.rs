//! The text of a semdif, built from the change records.

use std::collections::BTreeSet;

use base64::engine::general_purpose::STANDARD;
use base64::Engine;

use crate::change::{Change, ChangeList};

use super::Summary;

/// The semdif text for one comparison.
///
/// The header is always present. A comparison that found changes writes a
/// summary of those changes, then the changes. An unchanged pair does not
/// gain an empty change list.
pub(super) fn semdif_document(version: &str, timestamp: &str, changes: &ChangeList) -> String {
    let mut document = header_document(version, timestamp);
    if changes.is_empty() {
        return document;
    }
    write_summary(&mut document, &summarize(changes));
    document.push_str("changes:\n");
    for change in changes {
        write_change(&mut document, change);
    }
    document
}

/// Totals for the summary, taken from the change records.
fn summarize(changes: &ChangeList) -> Summary {
    let mut files = BTreeSet::new();
    let mut lines_added = 0;
    let mut lines_removed = 0;
    for change in changes {
        if let Some(file) = change.changed_file() {
            files.insert(file);
        }
        lines_added += change.lines_added();
        lines_removed += change.lines_removed();
    }
    Summary {
        changes: changes.len(),
        files: files.len(),
        lines_added,
        lines_removed,
    }
}

/// Writes the summary section.
fn write_summary(document: &mut String, summary: &Summary) {
    document.push_str("summary:\n");
    document.push_str(&format!("  changes: {}\n", summary.changes));
    document.push_str(&format!("  files: {}\n", summary.files));
    document.push_str(&format!("  lines-added: {}\n", summary.lines_added));
    document.push_str(&format!("  lines-removed: {}\n", summary.lines_removed));
}

/// One change record in the changes section.
fn write_change(document: &mut String, change: &dyn Change) {
    document.push_str(&format!("  - type: {}\n", change.kind()));
    document.push_str(&format!(
        "    scope: {}\n",
        yaml_string(change.scope().as_str())
    ));
    document.push_str("    details:\n");
    change.write_details(document);
}

/// One named detail whose value is quoted.
pub(crate) fn write_detail(document: &mut String, key: &str, value: &str) {
    document.push_str(&format!("      {key}: {}\n", yaml_string(value)));
}

/// One named detail whose value is already in the form the file should show.
pub(crate) fn write_plain(document: &mut String, key: &str, value: &str) {
    document.push_str(&format!("      {key}: {value}\n"));
}

/// The hash named in a semdif header.
///
/// File digests are SHA-256, written as lowercase hex. The header records that
/// choice with the comparison.
const HASH_ALGORITHM: &str = "sha256";

/// The text encoding named in a semdif header.
///
/// Quoted text in the file is UTF-8. A reader uses this to turn those values
/// back into text.
const TEXT_ENCODING: &str = "utf-8";

/// The binary encoding named in a semdif header.
///
/// Bytes that are not text cannot sit in a YAML string, so a change stores them
/// with this encoding. The same name is written on that change.
pub(super) const BINARY_ENCODING: &str = "base64";

/// Stores one file's bytes inside the semdif.
///
/// Text stays in the record as a quoted value, with quotes and line breaks escaped so
/// they do not change the record. Bytes that are not text are encoded, because a YAML
/// text value cannot hold them, and the original bytes still have to be restored.
pub(crate) fn write_file_contents(document: &mut String, contents: &[u8]) {
    match std::str::from_utf8(contents) {
        Ok(text) => {
            document.push_str(&format!("      contents: {}\n", yaml_string(text)));
        }
        Err(_) => {
            document.push_str(&format!("      encoding: \"{BINARY_ENCODING}\"\n"));
            document.push_str(&format!(
                "      contents: {}\n",
                yaml_string(&STANDARD.encode(contents))
            ));
        }
    }
}

/// The header that identifies a semdif file.
///
/// It records which tool version produced the file, the UTC time it was produced,
/// the hash used for file contents, the encoding of text, and the encoding of
/// bytes that are not text.
pub(super) fn header_document(version: &str, timestamp: &str) -> String {
    format!(
        "\
header:
  semdiff: \"{version}\"
  timestamp: \"{timestamp}\"
  hash: \"{HASH_ALGORITHM}\"
  text-encoding: \"{TEXT_ENCODING}\"
  binary-encoding: \"{BINARY_ENCODING}\"
"
    )
}

/// A YAML-safe form of a text value.
///
/// Paths and file contents must stay literal when they are written into the semdif
/// file, including when the text contains quotes or line breaks.
fn yaml_string(value: &str) -> String {
    let mut escaped = String::from("\"");
    for character in value.chars() {
        match character {
            '\\' => escaped.push_str("\\\\"),
            '"' => escaped.push_str("\\\""),
            '\n' => escaped.push_str("\\n"),
            '\r' => escaped.push_str("\\r"),
            '\t' => escaped.push_str("\\t"),
            c if (c as u32) < 0x20 || matches!(c, '\u{0085}' | '\u{2028}' | '\u{2029}') => {
                escaped.push_str(&format!("\\u{code:04x}", code = c as u32));
            }
            c => escaped.push(c),
        }
    }
    escaped.push('"');
    escaped
}

#[cfg(test)]
mod tests {
    use super::{header_document, semdif_document, yaml_string};
    use crate::change::ChangeList;

    #[test]
    fn an_empty_change_list_is_only_the_header() {
        let document = semdif_document("0.1.0", "2020-01-01T00:00:00Z", &ChangeList::new());
        assert_eq!(document, header_document("0.1.0", "2020-01-01T00:00:00Z"));
        assert!(!document.contains("summary:"));
        assert!(!document.contains("changes:"));
    }

    #[test]
    fn a_quoted_value_escapes_backslash_return_and_controls() {
        assert_eq!(yaml_string("a\\b"), "\"a\\\\b\"");
        assert_eq!(yaml_string("a\rb"), "\"a\\rb\"");
        assert_eq!(yaml_string("a\u{0001}b"), "\"a\\u0001b\"");
        assert_eq!(yaml_string("\u{0085}"), "\"\\u0085\"");
        assert_eq!(yaml_string("\u{2028}"), "\"\\u2028\"");
        assert_eq!(yaml_string("\u{2029}"), "\"\\u2029\"");
    }
}
