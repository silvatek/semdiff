//! Named details read from a semdif record.

use std::collections::BTreeMap;

/// The named details of one semdif record.
///
/// Each name holds the text written for that detail. A missing name, or a
/// value that is not the shape the record requires, is rejected.
pub(crate) struct SemdifFields {
    values: BTreeMap<String, String>,
}

impl SemdifFields {
    /// An empty set of details.
    pub(crate) fn new() -> Self {
        Self {
            values: BTreeMap::new(),
        }
    }

    /// Stores one named detail.
    ///
    /// A later detail with the same name replaces the earlier one.
    pub(crate) fn set(&mut self, key: String, value: String) {
        self.values.insert(key, value);
    }

    /// Each stored name and its text.
    pub(super) fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.values
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str()))
    }

    /// Whether this record names `key`.
    pub(super) fn contains(&self, key: &str) -> bool {
        self.values.contains_key(key)
    }

    /// The text stored for `key`, when the record has that name.
    pub(super) fn get(&self, key: &str) -> Option<&str> {
        self.values.get(key).map(String::as_str)
    }

    /// One detail that the record requires.
    pub(super) fn required(&self, key: &str, kind: &str) -> Result<String, String> {
        self.values
            .get(key)
            .cloned()
            .ok_or_else(|| format!("{kind} is missing {key}"))
    }

    /// A boolean detail that defaults to false.
    ///
    /// Missing and `false` are false. `true` is true. Any other value is rejected.
    pub(super) fn recorded_flag(&self, kind: &str, name: &str) -> Result<bool, String> {
        match self.get(name) {
            None | Some("false") => Ok(false),
            Some("true") => Ok(true),
            Some(other) => Err(format!("{kind} has invalid {name} {other}")),
        }
    }

    /// The `isComment` detail on a line change.
    ///
    /// A full-line comment sets `true`. The attribute is left out when the change
    /// is not a comment, so a missing value is false. An explicit `false` is the
    /// same. Any other value is rejected.
    pub(super) fn comment_flag(&self, kind: &str) -> Result<bool, String> {
        self.recorded_flag(kind, "isComment")
    }

    /// The `isWhitespace` detail on a line change.
    ///
    /// Insignificant whitespace sets `true`. The attribute is left out when the
    /// change is not whitespace, so a missing value is false. An explicit `false`
    /// is the same. Any other value is rejected. This is separate from
    /// `isComment`, and a line may carry both.
    pub(super) fn whitespace_flag(&self, kind: &str) -> Result<bool, String> {
        self.recorded_flag(kind, "isWhitespace")
    }

    /// A 1-based line number when the record includes one.
    ///
    /// A missing field is none. A value that is not a line number is rejected.
    pub(super) fn optional_line(&self, key: &str, kind: &str) -> Result<Option<usize>, String> {
        if !self.contains(key) {
            return Ok(None);
        }
        self.required_line(key, kind).map(Some)
    }

    /// A 1-based line number recorded for a line change.
    pub(super) fn required_line(&self, key: &str, kind: &str) -> Result<usize, String> {
        let text = self.required(key, kind)?;
        match text.parse::<usize>() {
            Ok(line) if line >= 1 => Ok(line),
            _ => Err(format!("{kind} has invalid {key} {text}")),
        }
    }

    /// A byte offset recorded on a span.
    ///
    /// Zero is the start of the line. A value that is not a whole number is rejected.
    pub(super) fn required_offset(&self, key: &str, kind: &str) -> Result<usize, String> {
        let text = self.required(key, kind)?;
        text.parse::<usize>()
            .map_err(|_| format!("{kind} has invalid {key} {text}"))
    }

    /// A SHA-256 hex digest recorded on a change.
    pub(super) fn required_hash(&self, key: &str, kind: &str) -> Result<String, String> {
        let text = self.required(key, kind)?;
        let hex = text.to_ascii_lowercase();
        if hex.len() == 64 && hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            Ok(hex)
        } else {
            Err(format!("{kind} has invalid {key}"))
        }
    }
}
