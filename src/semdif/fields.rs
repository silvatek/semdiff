//! Named details read from a semdif record.

use std::collections::BTreeMap;

use base64::engine::general_purpose::STANDARD;
use base64::Engine;

use super::write::BINARY_ENCODING;

/// The named details of one semdif record.
///
/// Each name holds the text written for that detail. A missing name, or a
/// value that is not the shape the record requires, is rejected. When the
/// record is known, a short account of it is stored with the details.
pub(crate) struct SemdifFields {
    values: BTreeMap<String, String>,
    summary: Option<String>,
}

impl SemdifFields {
    /// An empty set of details.
    pub(crate) fn new() -> Self {
        Self {
            values: BTreeMap::new(),
            summary: None,
        }
    }

    /// Stores a short account of the record these details belong to.
    pub(crate) fn set_summary(&mut self, summary: String) {
        self.summary = Some(summary);
    }

    /// Stores the text written for one detail.
    ///
    /// That text is what the semdif shows after the name. A later detail with
    /// the same name replaces the earlier one.
    pub(super) fn set(&mut self, key: String, value: String) {
        self.values.insert(key, value);
    }

    /// Stores one string as the quoted text the semdif shows.
    pub(crate) fn set_string(&mut self, key: &str, value: &str) {
        self.set(key.to_string(), super::quote::yaml_string(value));
    }

    /// Stores one flag as `true` or `false`.
    pub(crate) fn set_boolean(&mut self, key: &str, value: bool) {
        self.set(key.to_string(), value.to_string());
    }

    /// Stores one whole number as digits.
    ///
    /// Zero is `0`.
    pub(crate) fn set_number(&mut self, key: &str, value: usize) {
        self.set(key.to_string(), value.to_string());
    }

    /// Stores one 1-based line number as digits.
    pub(crate) fn set_line(&mut self, key: &str, line: usize) {
        self.set_number(key, line);
    }

    /// Stores a line count as the semdif shows it.
    ///
    /// A positive count has a plus sign. Zero is `+0`. A negative count is the
    /// number of lines removed.
    pub(crate) fn set_lines(&mut self, key: &str, lines: isize) {
        let text = if lines > 0 {
            format!("+{lines}")
        } else if lines == 0 {
            "+0".to_string()
        } else {
            lines.to_string()
        };
        self.set(key.to_string(), text);
    }

    /// Stores file bytes under `name`.
    ///
    /// Text is stored as text. Bytes that are not text are stored with the
    /// binary encoding, and that encoding's name is stored under `encoding`,
    /// because a semdif value is text and the original bytes still have to be
    /// restored.
    pub(crate) fn set_bytes(&mut self, name: &str, content: &[u8], encoding: &str) {
        match std::str::from_utf8(content) {
            Ok(text) => self.set_string(name, text),
            Err(_) => {
                self.set_string(encoding, BINARY_ENCODING);
                self.set_string(name, &STANDARD.encode(content));
            }
        }
    }

    /// The text of one string detail.
    ///
    /// Quotes and escapes are removed. A missing name is rejected.
    pub(crate) fn get_string(&self, key: &str) -> Result<String, String> {
        let raw = self.written(key)?;
        super::quote::unquote(raw)
    }

    /// A flag that defaults to false.
    ///
    /// Missing and `false` are false. `true` is true. Any other value is rejected.
    /// A full-line comment and insignificant whitespace use this, and a line may
    /// carry both. A word in a string or a comment uses it too.
    pub(crate) fn get_boolean(&self, key: &str) -> Result<bool, String> {
        let Some(raw) = self.value(key) else {
            return Ok(false);
        };
        match super::quote::unquote(raw)?.as_str() {
            "false" => Ok(false),
            "true" => Ok(true),
            other => Err(self.error(format!("has invalid {key} {other}"))),
        }
    }

    /// A whole number, including zero.
    pub(crate) fn get_number(&self, key: &str) -> Result<usize, String> {
        let text = self.logical(key)?;
        text.parse::<usize>()
            .map_err(|_| self.error(format!("has invalid {key} {text}")))
    }

    /// A 1-based line number.
    pub(crate) fn get_line(&self, key: &str) -> Result<usize, String> {
        let text = self.logical(key)?;
        match text.parse::<usize>() {
            Ok(line) if line >= 1 => Ok(line),
            _ => Err(self.error(format!("has invalid {key} {text}"))),
        }
    }

    /// A 1-based line number when the record includes one.
    ///
    /// A missing field is none. A value that is not a line number is rejected.
    pub(crate) fn get_optional_line(&self, key: &str) -> Result<Option<usize>, String> {
        if !self.contains(key) {
            return Ok(None);
        }
        self.get_line(key).map(Some)
    }

    /// A line count, written with a plus sign when it is not negative.
    pub(crate) fn get_lines(&self, key: &str) -> Result<isize, String> {
        let text = self.logical(key)?;
        text.parse::<isize>()
            .map_err(|_| self.error(format!("has invalid {key} {text}")))
    }

    /// A SHA-256 hex digest stored as a string.
    pub(crate) fn get_hash(&self, key: &str) -> Result<String, String> {
        let text = self.get_string(key)?;
        let hex = text.to_ascii_lowercase();
        if hex.len() == 64 && hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            Ok(hex)
        } else {
            Err(self.error(format!("has invalid {key}")))
        }
    }

    /// The file bytes stored under `name`.
    ///
    /// Text is the stored characters. When `encoding` names the binary
    /// encoding, the stored text is decoded back to those bytes. Any other
    /// encoding is rejected.
    pub(crate) fn get_bytes(&self, name: &str, encoding: &str) -> Result<Vec<u8>, String> {
        let content = self.get_string(name)?;
        let stored = if self.contains(encoding) {
            Some(self.get_string(encoding)?)
        } else {
            None
        };
        match stored.as_deref() {
            None => Ok(content.into_bytes()),
            Some(BINARY_ENCODING) => STANDARD
                .decode(content)
                .map_err(|_| self.error(format!("{name} are not valid {BINARY_ENCODING}"))),
            Some(other) => Err(self.error(format!("has unsupported encoding {other}"))),
        }
    }

    /// The text written for `key`, when the record has that name.
    fn written(&self, key: &str) -> Result<&str, String> {
        self.value(key)
            .ok_or_else(|| self.error(format!("is missing {key}")))
    }

    /// The error text, with the record summary in front when one is stored.
    fn error(&self, text: String) -> String {
        match &self.summary {
            Some(summary) => format!("{summary} {text}"),
            None => text,
        }
    }

    /// The stored text for `key`, ignoring the case of the name.
    ///
    /// The stored name is the written name. Lowercase is used only for this
    /// comparison, so `originalName` and `originalname` are the same detail.
    fn value(&self, key: &str) -> Option<&str> {
        let folded = key.to_ascii_lowercase();
        for (stored, value) in &self.values {
            if stored.to_ascii_lowercase() == folded {
                return Some(value.as_str());
            }
        }
        None
    }

    /// The detail text with quotes and escapes removed.
    fn logical(&self, key: &str) -> Result<String, String> {
        super::quote::unquote(self.written(key)?)
    }

    /// Each stored name and the text written for it.
    pub(super) fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.values
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str()))
    }

    /// Whether this record names `key`, ignoring the case of the name.
    pub(crate) fn contains(&self, key: &str) -> bool {
        self.value(key).is_some()
    }
}
