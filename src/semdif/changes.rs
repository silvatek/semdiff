//! The change records read from a semdif file.

use super::fields::SemdifFields;

use crate::change::{
    Change, ChangeList, ConstantChanged, DirectoryChange, ExpressionChanged, FileAdded,
    FileChanged, FileDeleted, FileMoved, FileRenamed, HashCheck, IdentifierRenamed, ImportMoved,
    LineAdded, LineModified, LineRemoved, NamedBlockAdded, NamedBlockRemoved, Scope,
    WhitespaceAdded, WhitespaceRemoved, WordChanged,
};
/// The changes recorded in a semdif file.
///
/// The header and the summary are not needed to replay the edits. A change
/// whose kind is not known is rejected so an unsupported edit is not skipped.
pub(crate) fn parse_changes(document: &str) -> Result<ChangeList, String> {
    let mut lines = document.lines();
    if !lines.any(|line| line.trim() == "changes:") {
        return Ok(ChangeList::new());
    }
    let mut found = ChangeList::new();
    let mut record: Option<PartialChange> = None;
    for line in lines {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("- ") {
            if let Some(done) = record.take() {
                done.finish(&mut found)?;
            }
            record = Some(PartialChange::start(rest)?);
            continue;
        }
        let record = record
            .as_mut()
            .ok_or_else(|| format!("unexpected field in semdif: {trimmed}"))?;
        record.read(trimmed)?;
    }
    if let Some(done) = record {
        done.finish(&mut found)?;
    }
    Ok(found)
}

/// Fields of one change record, gathered before its kind is known.
struct PartialChange {
    scope: String,
    kind: String,
    fields: SemdifFields,
}

impl PartialChange {
    fn start(text: &str) -> Result<Self, String> {
        let mut record = Self {
            scope: String::new(),
            kind: String::new(),
            fields: SemdifFields::new(),
        };
        record.read(text)?;
        Ok(record)
    }

    fn read(&mut self, text: &str) -> Result<(), String> {
        let (key, raw) = super::quote::written_field(text)?;
        let key = fixup_old_fieldnames(key);
        let value = super::quote::unquote(&raw)?;
        match key.to_ascii_lowercase().as_str() {
            "scope" => self.scope = value,
            "type" => self.kind = value,
            "details" => {}
            _ => {
                if self.fields.contains(&key) {
                    return Err(format!("change has duplicate {key}"));
                }
                self.fields.set(key, raw);
            }
        }
        Ok(())
    }

    fn finish(self, changes: &mut ChangeList) -> Result<(), String> {
        if self.scope.is_empty() {
            return Err("change is missing a scope".to_string());
        }
        if self.kind.is_empty() {
            return Err("change is missing a type".to_string());
        }
        let scope = Scope::parse(&self.scope)?;
        let kind = self.kind.as_str();
        let mut fields = self.fields;
        fields.set_summary(format!("{kind} {}", scope.as_str()));
        let change: Box<dyn Change> = match kind {
            "file-renamed" => FileRenamed::from(scope, fields)?,
            "file-moved" => FileMoved::from(scope, fields)?,
            "file-deleted" => FileDeleted::from(scope, fields)?,
            "file-added" => FileAdded::from(scope, fields)?,
            "hash-check" => HashCheck::from(scope, fields)?,
            "file-changed" => FileChanged::from(scope, fields)?,
            "line-added" => LineAdded::from(scope, fields)?,
            "named-block-added" => NamedBlockAdded::from(scope, fields)?,
            "named-block-removed" => NamedBlockRemoved::from(scope, fields)?,
            "line-removed" => LineRemoved::from(scope, fields)?,
            "line-modified" => LineModified::from(scope, fields)?,
            "identifier-renamed" => IdentifierRenamed::from(scope, fields)?,
            "import-moved" => ImportMoved::from(scope, fields)?,
            "constant-changed" => ConstantChanged::from(scope, fields)?,
            "expression-changed" => ExpressionChanged::from(scope, fields)?,
            "word-changed" => WordChanged::from(scope, fields)?,
            "whitespace-added" => WhitespaceAdded::from(scope, fields)?,
            "whitespace-removed" => WhitespaceRemoved::from(scope, fields)?,
            "directory-added" | "directory-deleted" => DirectoryChange::from(scope, fields, kind)?,
            _ => return Err(format!("unknown change type {kind}")),
        };
        changes.add_record(change);
        Ok(())
    }
}

/// The field name after an old spelling is replaced with the new name.
///
/// Comparison ignores case. A name that is not an old name stays as written.
fn fixup_old_fieldnames(name: String) -> String {
    match name.to_ascii_lowercase().as_str() {
        "oldname" => "originalName".to_string(),
        "newname" => "updatedName".to_string(),
        "oldpath" => "originalPath".to_string(),
        "newpath" => "updatedPath".to_string(),
        "oldvalue" => "originalValue".to_string(),
        "newvalue" => "updatedValue".to_string(),
        "oldtext" => "originalText".to_string(),
        "newtext" => "updatedText".to_string(),
        "old" => "original".to_string(),
        "new" => "updated".to_string(),
        _ => name,
    }
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::parse_changes;
    use super::SemdifFields;
    use crate::change::{FileDeleted, FileMoved, FileRenamed, Scope};

    fn rejected(document: &str) -> String {
        match parse_changes(document) {
            Err(message) => message,
            Ok(_) => panic!("the changes were accepted"),
        }
    }

    /// One change record, with the detail lines written under it.
    ///
    /// A line is the text the semdif shows for that detail, including its quotes.
    fn record(kind: &str, lines: &[&str]) -> String {
        let mut document = format!("changes:\n  - type: {kind}\n    scope: \".\"\n");
        for line in lines {
            document.push_str("    ");
            document.push_str(line);
            document.push('\n');
        }
        document
    }

    /// The details a file record reads, still in the form the semdif stores.
    ///
    /// Each value is the text after the name. Quotes stay in that text.
    fn details(pairs: &[(&str, &str)]) -> SemdifFields {
        let mut fields = SemdifFields::new();
        for (key, value) in pairs {
            fields.set((*key).to_string(), (*value).to_string());
        }
        fields
    }

    /// The error from reading one file record's stored details.
    fn rejected_details(kind: &str, pairs: &[(&str, &str)]) -> String {
        let fields = details(pairs);
        let scope = Scope::global();
        let parsed = match kind {
            "file-renamed" => FileRenamed::from(scope, fields),
            "file-moved" => FileMoved::from(scope, fields),
            "file-deleted" => FileDeleted::from(scope, fields),
            _ => panic!("unexpected kind {kind}"),
        };
        match parsed {
            Err(message) => message,
            Ok(_) => panic!("{kind} was accepted"),
        }
    }

    #[test]
    fn a_blank_line_is_skipped_and_an_empty_changes_section_has_no_records() {
        let empty = parse_changes("changes:\n\n").expect("no records");
        assert!(empty.is_empty());

        let separated = "\
changes:
  - type: directory-added
    scope: \".\"
    path: \"src\"

  - type: directory-added
    scope: \"notes\"
    path: \"notes\"
";
        let changes = parse_changes(separated).expect("both records");
        assert_eq!(changes.len(), 2);
        assert_eq!(changes[0].kind(), "directory-added");
        assert_eq!(changes[0].scope().as_str(), ".");
        assert_eq!(changes[1].kind(), "directory-added");
        assert_eq!(changes[1].scope().as_str(), "notes");
    }

    #[test]
    fn a_field_before_the_first_change_is_rejected() {
        let document = "\
changes:
  scope: \"a\"
";
        assert_eq!(
            rejected(document),
            "unexpected field in semdif: scope: \"a\""
        );
    }

    #[test]
    fn a_change_must_name_its_scope_and_its_type() {
        let missing_scope = "\
changes:
  - type: directory-added
    path: \"src\"
";
        assert_eq!(rejected(missing_scope), "change is missing a scope");

        let missing_type = "\
changes:
  - scope: \".\"
    path: \"src\"
";
        assert_eq!(rejected(missing_type), "change is missing a type");
    }

    #[test]
    fn a_change_line_must_contain_a_colon() {
        let first = "\
changes:
  - nocolon
";
        assert_eq!(rejected(first), "invalid semdif line: nocolon");

        let later = "\
changes:
  - type: directory-added
    nocolon
";
        assert_eq!(rejected(later), "invalid semdif line: nocolon");
    }

    #[test]
    fn a_broken_quote_on_the_first_line_of_a_change_is_rejected() {
        let document = "\
changes:
  - scope: \"abc
";
        assert_eq!(rejected(document), "invalid quoted value: \"abc");
    }

    #[test]
    fn a_change_that_fails_before_the_next_record_is_rejected() {
        let document = "\
changes:
  - type: file-renamed
    scope: \"a\"
  - type: directory-added
    scope: \".\"
    path: \"src\"
";
        assert_eq!(rejected(document), "file-renamed a is missing from");
    }

    #[test]
    fn a_change_is_rejected_when_a_required_detail_is_missing() {
        let cases = [
            (
                "\
changes:
  - type: file-renamed
    scope: \"a\"
",
                "file-renamed a is missing from",
            ),
            (
                "\
changes:
  - type: file-added
    scope: \"a\"
",
                "file-added a is missing path",
            ),
            (
                "\
changes:
  - type: hash-check
    scope: \"a\"
",
                "hash-check a is missing original",
            ),
            (
                "\
changes:
  - type: file-changed
    scope: \"a\"
",
                "file-changed a is missing contents",
            ),
            (
                "\
changes:
  - type: line-modified
    scope: \"src/main.rs\"
",
                "line-modified src/main.rs is missing original",
            ),
            (
                "\
changes:
  - type: identifier-renamed
    scope: \"src/main.rs:1\"
",
                "identifier-renamed src/main.rs:1 is missing originalName",
            ),
            (
                "\
changes:
  - type: word-changed
    scope: \"src/main.rs:1\"
    new: 1
",
                "word-changed src/main.rs:1 is missing originaltext",
            ),
            (
                "\
changes:
  - type: directory-added
    scope: \".\"
",
                "directory-added . is missing path",
            ),
        ];
        for (document, message) in cases {
            assert_eq!(rejected(document), message);
        }
    }

    #[test]
    fn a_file_record_rejects_a_missing_or_malformed_detail() {
        let hash = "a".repeat(64);
        let bad_hash = "z".repeat(64);
        let old = format!("old: \"{hash}\"");
        let valid_hash = format!("hash: \"{hash}\"");
        let invalid_hash = format!("hash: \"{bad_hash}\"");
        let invalid_new = format!("new: \"{bad_hash}\"");
        let cases = [
            (
                record("file-renamed", &["from: \"old.txt\""]),
                "file-renamed . is missing to",
            ),
            (
                record(
                    "file-renamed",
                    &["from: \"old.txt\"", "to: \"new.txt\"", &invalid_hash],
                ),
                "file-renamed . has invalid hash",
            ),
            (
                record("file-moved", &["to: \"new.txt\""]),
                "file-moved . is missing from",
            ),
            (
                record("file-moved", &["from: \"old.txt\""]),
                "file-moved . is missing to",
            ),
            (
                record("file-deleted", &[]),
                "file-deleted . is missing path",
            ),
            (
                record("file-added", &["path: \"new.txt\""]),
                "file-added . is missing hash",
            ),
            (
                record("file-added", &["path: \"new.txt\"", &invalid_hash]),
                "file-added . has invalid hash",
            ),
            (
                record(
                    "file-added",
                    &[
                        "path: \"new.txt\"",
                        &valid_hash,
                        "contents: \"hi\"",
                        "encoding: \"rot13\"",
                    ],
                ),
                "file-added . has unsupported encoding rot13",
            ),
            (
                record(
                    "file-added",
                    &[
                        "path: \"new.txt\"",
                        &valid_hash,
                        "contents: \"!!!\"",
                        "encoding: \"base64\"",
                    ],
                ),
                "file-added . contents are not valid base64",
            ),
            (
                record("file-changed", &["contents: \"hi\"", "encoding: \"rot13\""]),
                "file-changed . has unsupported encoding rot13",
            ),
            (
                record(
                    "file-changed",
                    &["contents: \"!!!\"", "encoding: \"base64\""],
                ),
                "file-changed . contents are not valid base64",
            ),
            (
                record("file-changed", &["contents: \"hi\""]),
                "file-changed . is missing hash",
            ),
            (
                record("file-changed", &["contents: \"hi\"", &invalid_hash]),
                "file-changed . has invalid hash",
            ),
            (
                record("hash-check", &[&old]),
                "hash-check . is missing updated",
            ),
            (
                record("hash-check", &[&old, &invalid_new]),
                "hash-check . has invalid updated",
            ),
        ];
        for (document, message) in cases {
            assert_eq!(rejected(&document), message);
        }
    }

    #[test]
    fn a_broken_quote_on_a_file_detail_is_rejected() {
        let quoted = "\"old.txt\"";
        let cases: &[(&str, &[(&str, &str)], &str)] = &[
            (
                "file-renamed",
                &[("from", quoted), ("to", "\"to-broken")],
                "invalid quoted value: \"to-broken",
            ),
            (
                "file-moved",
                &[("from", "\"from-broken")],
                "invalid quoted value: \"from-broken",
            ),
            (
                "file-moved",
                &[("from", quoted), ("to", "\"to-broken")],
                "invalid quoted value: \"to-broken",
            ),
            (
                "file-deleted",
                &[("path", "\"path-broken")],
                "invalid quoted value: \"path-broken",
            ),
        ];
        for (kind, pairs, message) in cases {
            assert_eq!(rejected_details(kind, pairs), *message);
        }
    }

    #[test]
    fn a_detail_error_names_the_field_when_the_record_is_unknown() {
        assert_eq!(rejected_details("file-renamed", &[]), "is missing from");
    }

    #[test]
    fn old_field_names_are_read_as_the_new_names() {
        let rename = parse_changes(
            "\
changes:
  - type: identifier-renamed
    scope: \"src/main.rs:1\"
    details:
      new: 1
      oldname: \"foo\"
      newname: \"bar\"
",
        )
        .expect("old rename names");
        assert_eq!(rename[0].kind(), "identifier-renamed");

        let import = parse_changes(
            "\
changes:
  - type: import-moved
    scope: \"src/main.rs:1\"
    details:
      new: 1
      oldPath: \"old::path::Item\"
      newPath: \"new::place::Item\"
",
        )
        .expect("old import names");
        assert_eq!(import[0].kind(), "import-moved");

        let constant = parse_changes(
            "\
changes:
  - type: constant-changed
    scope: \"src/main.rs:1\"
    details:
      new: 1
      oldvalue: \"1\"
      newvalue: \"2\"
",
        )
        .expect("old constant names");
        assert_eq!(constant[0].kind(), "constant-changed");

        let expression = parse_changes(
            "\
changes:
  - type: expression-changed
    scope: \"src/main.rs:1\"
    details:
      new: 1
      oldtext: \"a + b\"
      newtext: \"a - b\"
",
        )
        .expect("old expression names");
        assert_eq!(expression[0].kind(), "expression-changed");

        let line = parse_changes(
            "\
changes:
  - type: line-modified
    scope: \"src/main.rs\"
    details:
      old: 1
      lines: +0
      new: 1
      text: \"changed\"
",
        )
        .expect("old line names");
        assert_eq!(line[0].kind(), "line-modified");
    }

    #[test]
    fn mixed_case_and_new_field_names_are_read() {
        let mixed_old = parse_changes(
            "\
changes:
  - type: identifier-renamed
    scope: \"src/main.rs:1\"
    details:
      NEW: 1
      oldName: \"foo\"
      newName: \"bar\"
",
        )
        .expect("mixed-case old names");
        assert_eq!(mixed_old[0].kind(), "identifier-renamed");

        let camel = parse_changes(
            "\
changes:
  - type: identifier-renamed
    scope: \"src/main.rs:1\"
    details:
      updated: 1
      originalName: \"foo\"
      updatedName: \"bar\"
",
        )
        .expect("new camel names");
        assert_eq!(camel[0].kind(), "identifier-renamed");

        let folded = parse_changes(
            "\
changes:
  - type: identifier-renamed
    scope: \"src/main.rs:1\"
    details:
      updated: 1
      originalname: \"foo\"
      updatedname: \"bar\"
",
        )
        .expect("folded new names");
        assert_eq!(folded[0].kind(), "identifier-renamed");

        let word = parse_changes(
            "\
changes:
  - type: word-changed
    scope: \"src/main.rs:1\"
    details:
      new: 1
      originaltext: \"foo-bar\"
      updatedtext: \"foo-baz\"
",
        )
        .expect("word-changed names");
        assert_eq!(word[0].kind(), "word-changed");
    }

    #[test]
    fn a_duplicate_field_is_rejected() {
        let plain = "\
changes:
  - type: identifier-renamed
    scope: \"src/main.rs:1\"
    details:
      oldname: \"foo\"
      oldname: \"baz\"
      newname: \"bar\"
";
        assert_eq!(rejected(plain), "change has duplicate originalName");

        let mixed_case = "\
changes:
  - type: identifier-renamed
    scope: \"src/main.rs:1\"
    details:
      oldname: \"foo\"
      oldName: \"baz\"
      newname: \"bar\"
";
        assert_eq!(rejected(mixed_case), "change has duplicate originalName");

        let old_and_new = "\
changes:
  - type: identifier-renamed
    scope: \"src/main.rs:1\"
    details:
      oldname: \"foo\"
      originalName: \"baz\"
      newname: \"bar\"
";
        assert_eq!(rejected(old_and_new), "change has duplicate originalName");

        let new_cases = "\
changes:
  - type: identifier-renamed
    scope: \"src/main.rs:1\"
    details:
      originalName: \"foo\"
      originalname: \"baz\"
      updatedName: \"bar\"
";
        assert_eq!(rejected(new_cases), "change has duplicate originalname");

        let other = "\
changes:
  - type: directory-added
    scope: \".\"
    path: \"src\"
    path: \"lib\"
";
        assert_eq!(rejected(other), "change has duplicate path");
    }
}
