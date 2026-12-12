//! Tests of replaying a semdif onto one tree.

use crate::filesystem::Tree;

#[test]
fn applies_a_rename_inside_a_directory() {
    let tree = Tree::new();
    let quote = "Brevity is the soul of wit.\n";
    let source = "fn fibonacci() {}\n";
    tree.write("left/quote.txt", quote);
    tree.write("right/notes/quotation.txt", quote);
    tree.write("left/src/main.rs", source);
    tree.write("right/src/main.rs", source);
    tree.write("edited/quote.txt", quote);
    tree.write("edited/src/main.rs", source);

    let document = tree.compare("left", "right");
    tree.apply("edited", &document).unwrap();

    assert!(!tree.exists("edited/quote.txt"));
    assert_eq!(tree.read("edited/notes/quotation.txt"), quote.as_bytes());
    assert_eq!(tree.read("edited/src/main.rs"), source.as_bytes());
}

/// Applies `document` to one file and returns the error.
///
/// The file is left as `contents`. Apply reports the conflict and writes nothing.
fn rejected(contents: &str, document: &str) -> String {
    let tree = Tree::new();
    tree.write("edited/note.txt", contents);
    let message = tree.apply("edited", document).unwrap_err();
    assert_eq!(tree.read("edited/note.txt"), contents.as_bytes());
    message
}

#[test]
fn two_modifications_of_one_line_are_rejected() {
    let message = rejected(
        "keep\n",
        "\
header:
  semdiff: \"0.1.0\"
  timestamp: \"2020-01-01T00:00:00Z\"
changes:
  - type: line-modified
    scope: \"note.txt\"
    details:
      old: 1
      lines: +0
      new: 1
      text: \"one\"
  - type: line-modified
    scope: \"note.txt\"
    details:
      old: 1
      lines: +0
      new: 1
      text: \"two\"
",
    );

    assert_eq!(
        message,
        "line 1 is modified more than once in edited/note.txt"
    );
}

#[test]
fn two_removals_of_one_line_are_rejected() {
    let message = rejected(
        "keep\n",
        "\
header:
  semdiff: \"0.1.0\"
  timestamp: \"2020-01-01T00:00:00Z\"
changes:
  - type: line-removed
    scope: \"note.txt\"
    details:
      old: 1
      lines: -1
      new: 1
      text: \"keep\"
  - type: line-removed
    scope: \"note.txt\"
    details:
      old: 1
      lines: -1
      new: 1
      text: \"keep\"
",
    );

    assert_eq!(
        message,
        "line 1 is removed more than once in edited/note.txt"
    );
}

#[test]
fn a_modified_and_removed_line_is_rejected() {
    let message = rejected(
        "keep\n",
        "\
header:
  semdiff: \"0.1.0\"
  timestamp: \"2020-01-01T00:00:00Z\"
changes:
  - type: line-modified
    scope: \"note.txt\"
    details:
      old: 1
      lines: +0
      new: 1
      text: \"changed\"
  - type: line-removed
    scope: \"note.txt\"
    details:
      old: 1
      lines: -1
      new: 1
      text: \"keep\"
",
    );

    assert_eq!(
        message,
        "line 1 is both modified and removed in edited/note.txt"
    );
}

#[test]
fn a_line_past_the_file_is_rejected() {
    let message = rejected(
        "keep\n",
        "\
header:
  semdiff: \"0.1.0\"
  timestamp: \"2020-01-01T00:00:00Z\"
changes:
  - type: line-modified
    scope: \"note.txt\"
    details:
      old: 2
      lines: +0
      new: 2
      text: \"extra\"
",
    );

    assert_eq!(
        message,
        "line 2 is outside edited/note.txt which has 1 lines"
    );
}

#[test]
fn an_insert_past_the_last_line_is_rejected() {
    let message = rejected(
        "keep\n",
        "\
header:
  semdiff: \"0.1.0\"
  timestamp: \"2020-01-01T00:00:00Z\"
changes:
  - type: line-added
    scope: \"note.txt\"
    details:
      old: 3
      lines: +1
      new: 3
      text: \"extra\"
",
    );

    assert_eq!(
        message,
        "cannot insert before line 3 in edited/note.txt: file has 1 lines"
    );
}

#[test]
fn a_substitution_on_a_modified_line_is_rejected() {
    let message = rejected(
        "keep\n",
        "\
header:
  semdiff: \"0.1.0\"
  timestamp: \"2020-01-01T00:00:00Z\"
changes:
  - type: word-changed
    scope: \"note.txt:1\"
    details:
      new: 1
      originaltext: \"keep\"
      updatedtext: \"drop\"
  - type: line-modified
    scope: \"note.txt\"
    details:
      old: 1
      lines: +0
      new: 1
      text: \"gone\"
",
    );

    assert_eq!(
        message,
        "line 1 is modified more than once in edited/note.txt"
    );
}

#[test]
fn a_substitution_on_a_removed_line_is_rejected() {
    let message = rejected(
        "keep\n",
        "\
header:
  semdiff: \"0.1.0\"
  timestamp: \"2020-01-01T00:00:00Z\"
changes:
  - type: word-changed
    scope: \"note.txt:1\"
    details:
      new: 1
      originaltext: \"keep\"
      updatedtext: \"drop\"
  - type: line-removed
    scope: \"note.txt\"
    details:
      old: 1
      lines: -1
      new: 1
      text: \"keep\"
",
    );

    assert_eq!(
        message,
        "line 1 is modified more than once in edited/note.txt"
    );
}

#[test]
fn overlapping_substitutions_are_rejected() {
    let message = rejected(
        "abcdef\n",
        "\
header:
  semdiff: \"0.1.0\"
  timestamp: \"2020-01-01T00:00:00Z\"
changes:
  - type: expression-changed
    scope: \"note.txt:1(0-4)\"
    details:
      new: 1
      oldtext: \"abcd\"
      newtext: \"W\"
  - type: expression-changed
    scope: \"note.txt:1(2-6)\"
    details:
      new: 1
      oldtext: \"cdef\"
      newtext: \"Z\"
",
    );

    assert_eq!(message, "line 1 has overlapping edits in edited/note.txt");
}
