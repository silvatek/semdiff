//! Code that reads or writes semdif files, including serialising and deserialising
//! change records.

mod changes;
pub(crate) mod fields;
mod preamble;
mod quote;
mod write;

pub(crate) use changes::parse_changes;
pub use fields::SemdifFields;
pub(crate) use preamble::{parse_preamble, Header, Preamble, Summary};
#[cfg(test)]
pub(crate) use write::write_fields;

use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

use crate::change::ChangeList;
use crate::diff::Differences;
use crate::filesystem::FileSystem;

/// The semdif text for these changes, including the header.
pub(crate) fn document(changes: &ChangeList) -> String {
    write::semdif_document(env!("CARGO_PKG_VERSION"), &utc_timestamp(), changes)
}

/// Saves the semdif and lists the shared paths.
///
/// The semdif is the command's result. The listing shows which files were eligible
/// for comparison. A failure to save the semdif returns exit code 1. Every output
/// path, including `-`, is written through the filesystem. The listing goes to
/// standard error when the output is `-`, and to standard output otherwise, so
/// a pipe stays a semdif.
pub(crate) fn write_output(
    fs: &dyn FileSystem,
    output: &str,
    sources: &crate::Sources,
    differences: &Differences,
) -> ExitCode {
    let document = document(&differences.changes);
    if let Err(error) = fs.write(Path::new(output), document.as_bytes()) {
        eprintln!("cannot write {output}: {error}");
        return ExitCode::from(1);
    }
    if output == crate::args::STANDARD_STREAM {
        report_comparison(&mut io::stderr(), sources, differences);
    } else {
        report_comparison(&mut io::stdout(), sources, differences);
    }
    ExitCode::SUCCESS
}

/// The version, the two sources, and the paths that were compared.
///
/// The semdif is the data a later command reads. When that data is on standard
/// output, this listing uses standard error so a pipe stays a semdif.
fn report_comparison(out: &mut dyn Write, sources: &crate::Sources, differences: &Differences) {
    let _ = writeln!(out, "Semdiff {}", env!("CARGO_PKG_VERSION"));
    let _ = writeln!(out, "Comparing {} and {}", sources.left, sources.right);
    for path in &differences.paths {
        let _ = writeln!(out, "{path}");
    }
}

/// The UTC time to record in a semdif header.
///
/// Readers can see when the file was produced without depending on a local timezone.
fn utc_timestamp() -> String {
    chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

/// The semdif text at `path`.
///
/// The filesystem reads the bytes and decodes them as UTF-8.
pub(crate) fn read_document(fs: &dyn FileSystem, path: &str) -> Result<String, String> {
    Ok(fs.read_text(Path::new(path))?)
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::write::header_document;
    use super::{parse_changes, parse_preamble, read_document, write_fields};
    use crate::change::{
        disambiguate_file, ChangeList, ConstantChanged, IdentifierRenamed, Scope, ScopeKind,
    };
    use crate::filesystem::{FileSystem, MemoryFileSystem};
    use std::path::Path;

    /// A record check that prints the record when `needle` is absent.
    #[track_caller]
    fn assert_contains(record: &str, needle: &str) {
        assert!(record.contains(needle), "{record}");
    }

    /// A record check that prints the record when `needle` is present.
    #[track_caller]
    fn assert_omits(record: &str, needle: &str) {
        assert!(!record.contains(needle), "{record}");
    }

    /// The parser error, or `accepted` when the document was accepted.
    #[track_caller]
    fn rejection(error: Option<String>, accepted: &str) -> String {
        match error {
            Some(error) => error,
            None => panic!("{accepted}"),
        }
    }

    /// The text a failing check prints. A passing check prints nothing.
    fn check_text(check: &dyn Fn()) -> Option<String> {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(check));
        std::panic::set_hook(previous);
        match result {
            Ok(()) => None,
            Err(payload) => Some(*payload.downcast::<String>().expect("text")),
        }
    }

    #[test]
    fn a_span_scope_round_trips_and_old_place_fields_are_ignored() {
        let document = "\
changes:
  - type: constant-changed
    scope: \"src/main.rs:1(15-16)\"
    details:
      new: 1
      oldvalue: \"1\"
      newvalue: \"3\"
  - type: constant-changed
    scope: \"src/main.rs:1(19-20)\"
    details:
      new: 1
      oldvalue: \"2\"
      newvalue: \"4\"
  - type: constant-changed
    scope: \"src/main.rs:2\"
    details:
      new: 2
      oldvalue: \"7\"
      newvalue: \"8\"
";
        let changes = parse_changes(document).expect("constants");
        assert_eq!(changes[0].scope().as_str(), "src/main.rs:1(15-16)");
        assert_eq!(changes[1].scope().as_str(), "src/main.rs:1(19-20)");
        assert_eq!(changes[2].scope().as_str(), "src/main.rs:2");
        let is_span = |kind: &ScopeKind| {
            matches!(
                kind,
                ScopeKind::Span {
                    line: 1,
                    start: 15,
                    end: 16,
                    ..
                }
            )
        };
        let is_lines = |kind: &ScopeKind| matches!(kind, ScopeKind::Lines { .. });
        let span = changes[0].scope().kind();
        let lines = changes[2].scope().kind();
        assert!(is_span(span));
        assert!(!is_span(lines));
        assert_eq!(changes[0].scope().start(), 1);
        assert_eq!(changes[0].scope().end(), 1);
        assert!(is_lines(lines));
        assert!(!is_lines(span));
        assert_eq!(changes[0].covered(), None);
        let mut details = String::new();
        write_fields(&mut details, &changes[0]);
        assert_omits(&details, "occurrence");
        assert_omits(&details, "position");

        let with_old_fields = "\
changes:
  - type: constant-changed
    scope: \"src/main.rs:1\"
    details:
      new: 1
      oldvalue: \"1\"
      newvalue: \"3\"
      occurrence: 1
      position: 16
";
        let changes = parse_changes(with_old_fields).expect("old place fields");
        assert_eq!(changes[0].scope().as_str(), "src/main.rs:1");
        assert_eq!(changes[0].covered(), None);
        let mut details = String::new();
        write_fields(&mut details, &changes[0]);
        assert_omits(&details, "occurrence");
        assert_omits(&details, "position");
    }

    #[test]
    fn repeated_constants_name_characters_from_where_they_start() {
        let line = Scope::line("src/main.rs", 1);
        let mut changes = ChangeList::new();
        changes.add(ConstantChanged::new(line.clone(), 1, "1".to_string(), "3".to_string()).at(16));
        changes.add(ConstantChanged::new(line.clone(), 1, "2".to_string(), "4".to_string()).at(20));
        changes.add(
            ConstantChanged::new(
                Scope::line("src/main.rs", 2),
                2,
                "7".to_string(),
                "8".to_string(),
            )
            .at(15),
        );
        let lines = vec![
            "    let café = 1 + 2;".to_string(),
            "    let only = 7;".to_string(),
        ];
        disambiguate_file(&mut changes, "src/main.rs", &lines);
        assert_eq!(changes[0].scope().as_str(), "src/main.rs:1(15-16)");
        assert_eq!(changes[1].scope().as_str(), "src/main.rs:1(19-20)");
        assert_eq!(changes[2].scope().as_str(), "src/main.rs:2");
    }

    #[test]
    fn a_one_line_rename_needs_no_position() {
        let document = "\
changes:
  - type: identifier-renamed
    scope: \"src/main.rs:1\"
    details:
      new: 1
      oldname: \"foo\"
      newname: \"bar\"
";
        let changes = parse_changes(document).expect("rename");
        assert_eq!(changes[0].covered(), None);
        let mut details = String::new();
        write_fields(&mut details, &changes[0]);
        assert_omits(&details, "position");

        let with_position = "\
changes:
  - type: identifier-renamed
    scope: \"src/main.rs:1\"
    details:
      new: 1
      oldname: \"foo\"
      newname: \"bar\"
      position: 0
";
        let changes = parse_changes(with_position).expect("position is ignored");
        assert_eq!(changes[0].scope().as_str(), "src/main.rs:1");
        assert_eq!(changes[0].covered(), None);
        let mut details = String::new();
        write_fields(&mut details, &changes[0]);
        assert_omits(&details, "position");

        let range = "\
changes:
  - type: identifier-renamed
    scope: \"src/main.rs:1-2\"
    details:
      oldname: \"foo\"
      newname: \"bar\"
";
        let changes = parse_changes(range).expect("a run of lines");
        assert_eq!(changes[0].covered(), None);

        let line = Scope::line("src/main.rs", 1);
        let mut changes = ChangeList::new();
        changes.add(IdentifierRenamed::new(
            line.clone(),
            1,
            "foo".to_string(),
            "bar".to_string(),
            0,
        ));
        changes.add(IdentifierRenamed::new(
            line,
            1,
            "foo".to_string(),
            "baz".to_string(),
            4,
        ));
        disambiguate_file(&mut changes, "src/main.rs", &["foo foo".to_string()]);
        assert_eq!(changes[0].scope().as_str(), "src/main.rs:1(0-3)");
        assert_eq!(changes[1].scope().as_str(), "src/main.rs:1(4-7)");
        assert_eq!(changes[0].covered(), Some((0, 3)));
        assert_eq!(changes[1].covered(), Some((4, 7)));
    }

    fn named_block(scope: &str) -> String {
        format!(
            "\
changes:
  - type: named-block-added
    scope: \"{scope}\"
    details:
      old: 1
      lines: +1
      new: 1
      text: \"fn fib() {{}}\"
      category: \"function\"
      name: \"fib\"
"
        )
    }

    #[test]
    fn a_named_block_keeps_the_scope_it_was_given() {
        let lines = parse_changes(&named_block("src/main.rs:4")).expect("line scope");
        assert_eq!(lines[0].scope().as_str(), "src/main.rs:4");
        assert_eq!(lines[0].scope().start(), 4);
        assert_eq!(lines[0].scope().end(), 4);

        let span = parse_changes(&named_block("src/main.rs:4(1-2)")).expect("span scope");
        assert_eq!(span[0].scope().as_str(), "src/main.rs:4(1-2)");
        assert_eq!(span[0].scope().character_range(), Some((1, 2)));

        let block = parse_changes(&named_block("src/main.rs[Count]")).expect("block scope");
        assert_eq!(block[0].scope().as_str(), "src/main.rs[Count]");
        assert_eq!(block[0].scope().path(), "src/main.rs");
    }

    #[test]
    fn an_odd_scope_is_attached_to_the_change() {
        let rename = "\
changes:
  - type: identifier-renamed
    scope: \"src/main.rs[Count]\"
    details:
      oldname: \"foo\"
      newname: \"bar\"
";
        let changes = parse_changes(rename).expect("rename");
        assert_eq!(changes[0].kind(), "identifier-renamed");
        assert_eq!(changes[0].scope().as_str(), "src/main.rs[Count]");
        assert_eq!(changes[0].scope().path(), "src/main.rs");

        let moved = "\
changes:
  - type: import-moved
    scope: \"src/main.rs[Count]\"
    details:
      oldPath: \"old::Item\"
      newPath: \"new::Item\"
";
        let changes = parse_changes(moved).expect("import");
        assert_eq!(changes[0].kind(), "import-moved");
        assert_eq!(changes[0].scope().as_str(), "src/main.rs[Count]");
        assert_eq!(changes[0].scope().path(), "src/main.rs");
    }

    #[test]
    fn the_header_names_the_hash_and_both_encodings() {
        let header = header_document("0.1.0", "2020-01-01T00:00:00Z");
        assert_eq!(
            header,
            "\
header:
  semdiff: \"0.1.0\"
  timestamp: \"2020-01-01T00:00:00Z\"
  hash: \"sha256\"
  text-encoding: \"utf-8\"
  binary-encoding: \"base64\"
"
        );
    }

    fn line_change(kind: &str, lines: &str, comment: &str, whitespace: &str) -> String {
        let mut flags = String::new();
        if !comment.is_empty() {
            flags.push_str(&format!("      isComment: {comment}\n"));
        }
        if !whitespace.is_empty() {
            flags.push_str(&format!("      isWhitespace: {whitespace}\n"));
        }
        format!(
            "\
changes:
  - type: {kind}
    scope: \"src/main.rs\"
    details:
      old: 1
      lines: {lines}
      new: 1
      text: \"// note\"
{flags}"
        )
    }

    fn assert_flags(document: &str, is_comment: bool, is_whitespace: bool) {
        let changes = parse_changes(document).expect("line change");
        assert_eq!(changes.len(), 1);
        let line = changes[0].line_edit().expect("line edit");
        assert_eq!(line.is_comment(), is_comment);
        assert_eq!(line.is_whitespace(), is_whitespace);
        let mut details = String::new();
        write_fields(&mut details, &changes[0]);
        if is_comment {
            assert_contains(&details, "isComment: true\n");
        } else {
            assert_omits(&details, "isComment");
        }
        if is_whitespace {
            assert_contains(&details, "isWhitespace: true\n");
        } else {
            assert_omits(&details, "isWhitespace");
        }
    }

    #[test]
    fn a_comment_flag_round_trips_and_defaults_to_false() {
        for (kind, lines) in [
            ("line-added", "+1"),
            ("line-removed", "-1"),
            ("line-modified", "+0"),
        ] {
            assert_flags(&line_change(kind, lines, "true", ""), true, false);
            assert_flags(&line_change(kind, lines, "", ""), false, false);
            assert_flags(&line_change(kind, lines, "false", ""), false, false);
        }
    }

    #[test]
    fn rejects_an_invalid_comment_flag() {
        let message = rejection(
            parse_changes(&line_change("line-added", "+1", "yes", "")).err(),
            "invalid isComment was accepted",
        );
        assert_eq!(message, "line-added src/main.rs has invalid isComment yes");
    }

    #[test]
    fn a_whitespace_flag_round_trips_and_defaults_to_false() {
        for (kind, lines) in [
            ("line-added", "+1"),
            ("line-removed", "-1"),
            ("line-modified", "+0"),
        ] {
            assert_flags(&line_change(kind, lines, "", "true"), false, true);
            assert_flags(&line_change(kind, lines, "", ""), false, false);
            assert_flags(&line_change(kind, lines, "", "false"), false, false);
        }
    }

    #[test]
    fn rejects_an_invalid_whitespace_flag() {
        let message = rejection(
            parse_changes(&line_change("line-added", "+1", "", "yes")).err(),
            "invalid isWhitespace was accepted",
        );
        assert_eq!(
            message,
            "line-added src/main.rs has invalid isWhitespace yes"
        );
    }

    #[test]
    fn a_line_can_be_a_comment_and_whitespace() {
        assert_flags(
            &line_change("line-modified", "+0", "true", "true"),
            true,
            true,
        );
    }

    #[test]
    fn a_constant_change_records_the_digits() {
        let document = "\
changes:
  - type: constant-changed
    scope: \"src/main.rs:2\"
    details:
      new: 2
      oldvalue: \"1\"
      newvalue: \"42\"
";
        let changes = parse_changes(document).expect("constant");
        assert_eq!(changes[0].kind(), "constant-changed");
        assert_eq!(changes[0].covered(), None);
        let mut details = String::new();
        write_fields(&mut details, &changes[0]);
        assert_contains(&details, "originalValue: \"1\"\n");
        assert_contains(&details, "updatedValue: \"42\"\n");
        assert_omits(&details, "occurrence");
        assert_omits(&details, "position");

        let invalid = "\
changes:
  - type: constant-changed
    scope: \"src/main.rs:2\"
    details:
      new: 2
      oldvalue: \"1a\"
      newvalue: \"42\"
";
        let message = rejection(
            parse_changes(invalid).err(),
            "invalid originalValue was accepted",
        );
        assert_contains(&message, "invalid originalValue 1a");

        let negative = "\
changes:
  - type: constant-changed
    scope: \"src/main.rs:2\"
    details:
      new: 2
      oldvalue: \"-1\"
      newvalue: \"-2\"
";
        let changes = parse_changes(negative).expect("negative integer");
        let mut details = String::new();
        write_fields(&mut details, &changes[0]);
        assert_contains(&details, "originalValue: \"-1\"\n");

        let operator = "\
changes:
  - type: constant-changed
    scope: \"src/main.rs:2\"
    details:
      new: 2
      oldvalue: \"--1\"
      newvalue: \"2\"
";
        let message = rejection(parse_changes(operator).err(), "--1 was accepted");
        assert_contains(&message, "invalid originalValue --1");

        let boolean = "\
changes:
  - type: constant-changed
    scope: \"src/main.rs:2\"
    details:
      new: 2
      oldvalue: \"true\"
      newvalue: \"false\"
";
        let changes = parse_changes(boolean).expect("boolean");
        let mut details = String::new();
        write_fields(&mut details, &changes[0]);
        assert_contains(&details, "originalValue: \"true\"\n");
        assert_contains(&details, "updatedValue: \"false\"\n");

        let python = "\
changes:
  - type: constant-changed
    scope: \"calc.py:1\"
    details:
      new: 1
      oldvalue: \"True\"
      newvalue: \"False\"
";
        parse_changes(python).expect("python boolean");

        let c_name = "\
changes:
  - type: constant-changed
    scope: \"src/main.c:2\"
    details:
      new: 2
      oldvalue: \"true\"
      newvalue: \"false\"
";
        let message = rejection(parse_changes(c_name).err(), "a C boolean was accepted");
        assert_contains(&message, "invalid originalValue true");

        let rust_python = "\
changes:
  - type: constant-changed
    scope: \"src/main.rs:2\"
    details:
      new: 2
      oldvalue: \"True\"
      newvalue: \"False\"
";
        let message = rejection(
            parse_changes(rust_python).err(),
            "True was accepted for Rust",
        );
        assert_contains(&message, "invalid originalValue True");
    }

    #[test]
    fn an_expression_change_records_its_text() {
        let document = "\
changes:
  - type: expression-changed
    scope: \"src/main.rs:4\"
    details:
      new: 4
      oldtext: \"return None;\"
      newtext: \"return Ok(None);\"
";
        let changes = parse_changes(document).expect("expression");
        assert_eq!(changes[0].kind(), "expression-changed");
        assert_eq!(changes[0].covered(), None);
        let mut details = String::new();
        write_fields(&mut details, &changes[0]);
        assert_contains(&details, "originalText: \"return None;\"\n");
        assert_contains(&details, "updatedText: \"return Ok(None);\"\n");
        assert_omits(&details, "occurrence");
        assert_omits(&details, "position");

        let with_position = "\
changes:
  - type: expression-changed
    scope: \"src/main.rs:4\"
    details:
      new: 4
      oldtext: \"None\"
      newtext: \"Ok(None)\"
      occurrence: 1
      position: 11
";
        let changes = parse_changes(with_position).expect("old place fields");
        assert_eq!(changes[0].scope().as_str(), "src/main.rs:4");
        assert_eq!(changes[0].covered(), None);
        let mut details = String::new();
        write_fields(&mut details, &changes[0]);
        assert_omits(&details, "occurrence");
        assert_omits(&details, "position");

        let range = "\
changes:
  - type: expression-changed
    scope: \"src/main.rs:1-2\"
    details:
      new: 1
      oldtext: \"None\"
      newtext: \"Ok(None)\"
";
        let changes = parse_changes(range).expect("a line range");
        assert_eq!(changes[0].scope().as_str(), "src/main.rs:1-2");
        assert_eq!(changes[0].scope().start(), 1);
        assert_eq!(changes[0].scope().end(), 2);

        let directory = "\
changes:
  - type: expression-changed
    scope: \"src\"
    details:
      new: 1
      oldtext: \"None\"
      newtext: \"Ok(None)\"
";
        let changes = parse_changes(directory).expect("a directory scope");
        assert_eq!(changes[0].scope(), &Scope::directory("src"));

        let empty = "\
changes:
  - type: expression-changed
    scope: \"src/main.rs:1\"
    details:
      new: 1
      oldtext: \"\"
      newtext: \"Ok(\"
";
        let message = rejection(parse_changes(empty).err(), "empty old text was accepted");
        assert_contains(&message, "missing original text");
    }

    #[test]
    fn a_whitespace_span_records_where_it_starts() {
        let added = "\
changes:
  - type: whitespace-added
    scope: \"src/main.rs:2\"
    details:
      new: 4
      start: 0
      text: \"    \"
";
        let changes = parse_changes(added).expect("added");
        assert_eq!(changes[0].kind(), "whitespace-added");
        assert_eq!(changes[0].scope(), "src/main.rs:2");
        let mut details = String::new();
        write_fields(&mut details, &changes[0]);
        assert_contains(&details, "updated: 4\n");
        assert_contains(&details, "start: 0\n");
        assert_contains(&details, "text: \"    \"\n");

        let removed = "\
changes:
  - type: whitespace-removed
    scope: \"src/main.rs:3\"
    details:
      new: 3
      start: 4
      count: 2
";
        let changes = parse_changes(removed).expect("removed");
        assert_eq!(changes[0].kind(), "whitespace-removed");
        let mut details = String::new();
        write_fields(&mut details, &changes[0]);
        assert_contains(&details, "start: 4\n");
        assert_contains(&details, "count: 2\n");

        let tab = "\
changes:
  - type: whitespace-added
    scope: \"src/main.rs:1\"
    details:
      new: 1
      start: 3
      text: \"\\t\"
";
        let changes = parse_changes(tab).expect("tab");
        let mut details = String::new();
        write_fields(&mut details, &changes[0]);
        assert_contains(&details, "text: \"\\t\"\n");

        let code = "\
changes:
  - type: whitespace-added
    scope: \"src/main.rs:1\"
    details:
      new: 1
      start: 0
      text: \"let\"
";
        let message = rejection(parse_changes(code).err(), "code was accepted as whitespace");
        assert_contains(&message, "invalid text let");

        let blank = "\
changes:
  - type: whitespace-added
    scope: \"src/main.rs:1\"
    details:
      new: 1
      start: 0
      text: \"\"
";
        let message = rejection(parse_changes(blank).err(), "empty whitespace was accepted");
        assert_contains(&message, "invalid text");

        let empty = "\
changes:
  - type: whitespace-removed
    scope: \"src/main.rs:1\"
    details:
      new: 1
      start: 0
      count: 0
";
        let message = rejection(parse_changes(empty).err(), "a count of zero was accepted");
        assert_contains(&message, "invalid count 0");

        let range = "\
changes:
  - type: whitespace-added
    scope: \"src/main.rs:1-2\"
    details:
      new: 1
      start: 0
      text: \" \"
";
        let changes = parse_changes(range).expect("a line range");
        assert_eq!(changes[0].scope().as_str(), "src/main.rs:1-2");
        assert_eq!(changes[0].scope().start(), 1);
        assert_eq!(changes[0].scope().end(), 2);

        let file = "\
changes:
  - type: whitespace-removed
    scope: \"src/main.rs\"
    details:
      new: 1
      start: 0
      count: 1
";
        let changes = parse_changes(file).expect("a path scope");
        assert_eq!(changes[0].scope(), &Scope::directory("src/main.rs"));
    }

    #[test]
    fn a_named_block_records_its_category_and_name() {
        let document = "\
changes:
  - type: named-block-added
    scope: \"src/main.rs\"
    details:
      old: 1
      lines: +1
      new: 1
      text: \"fn fib() {}\"
      category: \"function\"
      name: \"fib\"
";
        let changes = parse_changes(document).expect("named block");
        let mut details = String::new();
        write_fields(&mut details, &changes[0]);
        assert_contains(&details, "category: \"function\"\n");
        assert_contains(&details, "name: \"fib\"\n");

        let missing_category = "\
changes:
  - type: named-block-added
    scope: \"src/main.rs\"
    details:
      old: 1
      lines: +1
      new: 1
      text: \"fn fib() {}\"
      name: \"fib\"
";
        let message = rejection(
            parse_changes(missing_category).err(),
            "missing category was accepted",
        );
        assert_eq!(message, "named-block-added src/main.rs is missing category");

        let unknown = "\
changes:
  - type: named-block-added
    scope: \"src/main.rs\"
    details:
      old: 1
      lines: +1
      new: 1
      text: \"fn fib() {}\"
      category: \"widget\"
      name: \"fib\"
";
        let message = rejection(
            parse_changes(unknown).err(),
            "unknown category was accepted",
        );
        assert_contains(&message, "invalid category widget");

        let missing_name = "\
changes:
  - type: named-block-added
    scope: \"src/main.rs\"
    details:
      old: 1
      lines: +1
      new: 1
      text: \"fn fib() {}\"
      category: \"function\"
";
        let message = rejection(
            parse_changes(missing_name).err(),
            "missing name was accepted",
        );
        assert_eq!(message, "named-block-added src/main.rs is missing name");
    }

    #[test]
    fn a_named_block_removal_records_its_category_and_name() {
        let document = "\
changes:
  - type: named-block-removed
    scope: \"src/main.rs[Count]\"
    details:
      old: 2
      lines: -1
      new: 2
      text: \"    fn step(&self) {}\"
      category: \"method\"
      name: \"step\"
";
        let changes = parse_changes(document).expect("named block");
        assert_eq!(changes[0].kind(), "named-block-removed");
        assert_eq!(changes[0].scope(), "src/main.rs[Count]");
        assert_eq!(changes[0].content().expect("content").file(), "src/main.rs");
        let mut details = String::new();
        write_fields(&mut details, &changes[0]);
        assert_contains(&details, "lines: -1\n");
        assert_contains(&details, "category: \"method\"\n");
        assert_contains(&details, "name: \"step\"\n");

        let positive = "\
changes:
  - type: named-block-removed
    scope: \"src/main.rs\"
    details:
      old: 1
      lines: +1
      new: 1
      text: \"fn fib() {}\"
      category: \"function\"
      name: \"fib\"
";
        let message = rejection(
            parse_changes(positive).err(),
            "a positive line count was accepted",
        );
        assert_contains(&message, "named-block-removed has invalid lines +1");
    }

    #[test]
    fn a_file_addition_can_be_scoped_to_its_directory() {
        let document = "\
changes:
  - type: file-added
    scope: \"src\"
    details:
      path: \"src/new.txt\"
      hash: \"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\"
      contents: \"hi\"
";
        let changes = parse_changes(document).expect("file added");
        assert_eq!(changes[0].scope(), &Scope::directory("src"));

        let whole_tree = "\
changes:
  - type: file-added
    scope: \".\"
    details:
      path: \"new.txt\"
      hash: \"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\"
      contents: \"hi\"
";
        let changes = parse_changes(whole_tree).expect("file added");
        assert_eq!(changes[0].scope(), &Scope::global());
    }

    fn preamble_error(document: &str) -> String {
        rejection(parse_preamble(document).err(), "the semdif was accepted")
    }

    fn opening(summary: &str, after: &str) -> String {
        format!(
            "\
header:
  timestamp: \"2020-01-01T00:00:00Z\"
  binary-encoding: \"base64\"
  semdiff: \"0.1.0\"
  extra: \"ignored\"
  hash: \"sha256\"
  text-encoding: \"utf-8\"
{summary}{after}"
        )
    }

    #[test]
    fn the_preamble_reads_the_header_and_the_summary() {
        let document = opening(
            "\
summary:
  lines-removed: 1
  files: 1
  changes: 2
  lines-added: 3
",
            "\
changes:
  - type: file-added
    scope: \".\"
    details:
      path: \"note.txt\"
",
        );
        let preamble = parse_preamble(&document).expect("preamble");
        assert_eq!(preamble.header.semdiff, "0.1.0");
        assert_eq!(preamble.header.timestamp, "2020-01-01T00:00:00Z");
        assert_eq!(preamble.header.hash, "sha256");
        assert_eq!(preamble.header.text_encoding, "utf-8");
        assert_eq!(preamble.header.binary_encoding, "base64");
        let summary = preamble.summary.expect("summary");
        assert_eq!(summary.changes, 2);
        assert_eq!(summary.files, 1);
        assert_eq!(summary.lines_added, 3);
        assert_eq!(summary.lines_removed, 1);
    }

    #[test]
    fn a_header_without_a_summary_is_a_preamble() {
        let preamble = parse_preamble(&opening("", "")).expect("header only");
        assert!(preamble.summary.is_none());

        let with_changes =
            parse_preamble(&opening("", "changes:\n  - type: file-added\n")).expect("changes");
        assert!(with_changes.summary.is_none());
    }

    #[test]
    fn a_semdif_without_a_header_is_rejected() {
        let message = preamble_error("");
        assert_eq!(message, "semdif is missing a header");

        let message = preamble_error("  semdiff: \"0.1.0\"\n");
        assert_eq!(message, "unexpected field in semdif: semdiff: \"0.1.0\"");

        let message = preamble_error("summary:\n  changes: 1\n");
        assert_eq!(message, "unexpected section in semdif: summary:");
    }

    #[test]
    fn a_header_field_must_be_present_and_unique() {
        let missing = "\
header:
  semdiff: \"0.1.0\"
  timestamp: \"2020-01-01T00:00:00Z\"
  hash: \"sha256\"
  text-encoding: \"utf-8\"
";
        let message = preamble_error(missing);
        assert_eq!(message, "header is missing binary-encoding");

        let duplicate = "\
header:
  semdiff: \"0.1.0\"
  semdiff: \"0.2.0\"
  timestamp: \"2020-01-01T00:00:00Z\"
  hash: \"sha256\"
  text-encoding: \"utf-8\"
  binary-encoding: \"base64\"
";
        let message = preamble_error(duplicate);
        assert_eq!(message, "header has duplicate semdiff");
    }

    #[test]
    fn a_broken_quote_on_an_unused_header_field_is_ignored() {
        let document = "\
header:
  semdiff: \"0.1.0\"
  timestamp: \"2020-01-01T00:00:00Z\"
  hash: \"sha256\"
  text-encoding: \"utf-8\"
  binary-encoding: \"base64\"
  note: \"abc
";
        let preamble = parse_preamble(document).expect("unused field");
        assert_eq!(preamble.header.semdiff, "0.1.0");
    }

    #[test]
    fn a_broken_quote_on_a_header_field_is_rejected() {
        let document = "\
header:
  semdiff: \"0.1.0
  timestamp: \"2020-01-01T00:00:00Z\"
  hash: \"sha256\"
  text-encoding: \"utf-8\"
  binary-encoding: \"base64\"
";
        let message = preamble_error(document);
        assert_eq!(message, "invalid quoted value: \"0.1.0");
    }

    #[test]
    fn a_broken_quote_on_a_change_line_is_rejected() {
        let document = "\
changes:
  - type: file-added
    scope: \".\"
    details:
      path: \"new.txt\"
      hash: \"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\"
      contents: \"hi\"
      note: \"abc
";
        let message = rejection(parse_changes(document).err(), "a broken quote was accepted");
        assert_eq!(message, "invalid quoted value: \"abc");
    }

    #[test]
    fn a_summary_count_must_be_a_non_negative_integer() {
        let document = opening(
            "\
summary:
  changes: +1
  files: 1
  lines-added: 0
  lines-removed: 0
",
            "",
        );
        let message = preamble_error(&document);
        assert_eq!(message, "summary has invalid changes +1");

        let missing = opening(
            "\
summary:
  files: 1
  lines-added: 0
  lines-removed: 0
",
            "",
        );
        let message = preamble_error(&missing);
        assert_eq!(message, "summary is missing changes");

        let huge = opening(
            "\
summary:
  changes: 999999999999999999999
  files: 1
  lines-added: 0
  lines-removed: 0
",
            "",
        );
        let message = preamble_error(&huge);
        assert_eq!(message, "summary has invalid changes 999999999999999999999");
    }

    #[test]
    fn a_section_after_the_summary_must_be_the_changes() {
        let document = opening(
            "\
summary:
  changes: 1
  files: 1
  lines-added: 0
  lines-removed: 0
notes:
  changes: 1
",
            "",
        );
        let message = preamble_error(&document);
        assert_eq!(message, "unexpected section in semdif: notes:");
    }

    #[test]
    fn a_failing_check_prints_the_record_it_was_given() {
        let record = "oldvalue: \"1a\"\n";
        assert_eq!(
            check_text(&|| assert_contains(record, "newvalue")),
            Some(record.to_string())
        );
        assert_eq!(check_text(&|| assert_contains(record, "oldvalue")), None);
        assert_eq!(
            check_text(&|| assert_omits(record, "oldvalue")),
            Some(record.to_string())
        );
        assert_eq!(check_text(&|| assert_omits(record, "missing")), None);

        let accepted = "the document was accepted";
        let document = "\
changes:
  - type: constant-changed
    scope: \"src/main.rs:2\"
    details:
      new: 2
      oldvalue: \"1\"
      newvalue: \"42\"
";
        assert_eq!(
            check_text(&|| {
                rejection(parse_changes(document).err(), accepted);
            }),
            Some(accepted.to_string())
        );
    }

    #[test]
    fn a_failed_read_is_the_filesystem_error() {
        let fs = MemoryFileSystem::new();
        let missing = "missing.semdiff";
        assert_eq!(
            read_document(&fs, missing).unwrap_err(),
            fs.read_text(Path::new(missing)).unwrap_err().to_string()
        );

        let bad = "bad.semdiff";
        fs.write(Path::new(bad), &[0xff]).unwrap();
        assert_eq!(
            read_document(&fs, bad).unwrap_err(),
            fs.read_text(Path::new(bad)).unwrap_err().to_string()
        );
    }
}
