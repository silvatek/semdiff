//! Tests of a line-level record, including how such records combine and how apply
//! carries one out.

use semdiff::{Change, ChangeList};
use sha2::{Digest, Sha256};

use crate::filesystem::Tree;

/// The SHA-256 hex of these bytes.
fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

/// The changes of `kind` on `path`, in list order.
fn changes_on<'a>(changes: &'a ChangeList, kind: &str, path: &str) -> Vec<&'a dyn Change> {
    changes
        .into_iter()
        .filter(|change| change.kind() == kind && change.scope().path() == path)
        .collect()
}

#[test]
fn replays_a_modification_a_removal_and_an_addition() {
    let tree = Tree::new();
    let before = "same\nold\ngone\ntail\n";
    let after = "same\nnew\ntail\nextra\n";
    tree.write("left/edit.txt", before);
    tree.write("right/edit.txt", after);
    tree.write("edited/edit.txt", before);

    let changes = tree.compare_changes("left", "right");

    assert_eq!(changes.len(), 4);
    assert_eq!(changes[0].kind(), "hash-check");
    assert_eq!(changes[0].scope(), "edit.txt");
    let original_hash = sha256_hex(before.as_bytes());
    let updated_hash = sha256_hex(after.as_bytes());
    assert_eq!(changes[0].original_hash(), Some(original_hash.as_str()));
    assert_eq!(changes[0].updated_hash(), Some(updated_hash.as_str()));

    assert_eq!(changes[1].kind(), "line-modified");
    assert_eq!(changes[1].scope(), "edit.txt");
    let modified = changes[1].line_edit().expect("line edit");
    assert_eq!(modified.position(), (2, 2));
    assert_eq!(modified.text(), Some("new"));

    assert_eq!(changes[2].kind(), "line-removed");
    assert_eq!(changes[2].scope(), "edit.txt");
    let removed = changes[2].line_edit().expect("line edit");
    assert_eq!(removed.position(), (3, 3));
    assert_eq!(removed.text(), Some("gone"));
    assert_eq!(changes[2].lines_removed(), 1);

    assert_eq!(changes[3].kind(), "line-added");
    assert_eq!(changes[3].scope(), "edit.txt");
    let added = changes[3].line_edit().expect("line edit");
    assert_eq!(added.position(), (5, 4));
    assert_eq!(added.text(), Some("extra"));
    assert_eq!(changes[3].lines_added(), 1);

    let document = tree.compare("left", "right");
    tree.apply("edited", &document).unwrap();
    assert_eq!(tree.read("edited/edit.txt"), after.as_bytes());
}

#[test]
fn merges_adjacent_removed_lines_into_one_span() {
    let tree = Tree::new();
    tree.write("left/span.txt", "keep\none\ntwo\nthree\ntail\n");
    tree.write("right/span.txt", "keep\ntail\n");
    tree.write("edited/span.txt", "keep\none\ntwo\nthree\ntail\n");
    tree.write("left/gap.txt", "keep\none\nmid\ntwo\ntail\n");
    tree.write("right/gap.txt", "keep\nmid\ntail\n");
    tree.write("edited/gap.txt", "keep\none\nmid\ntwo\ntail\n");

    let changes = tree.compare_changes("left", "right");

    let span = changes_on(&changes, "line-removed", "span.txt");
    assert_eq!(span.len(), 1);
    let merged = span[0].line_edit().expect("line edit");
    assert_eq!(merged.position(), (2, 2));
    assert_eq!(merged.text(), Some("one\ntwo\nthree"));
    assert_eq!(span[0].lines_removed(), 3);

    let gap = changes_on(&changes, "line-removed", "gap.txt");
    assert_eq!(gap.len(), 2);
    let first = gap[0].line_edit().expect("line edit");
    assert_eq!(first.position(), (2, 2));
    assert_eq!(first.text(), Some("one"));
    let second = gap[1].line_edit().expect("line edit");
    assert_eq!(second.position(), (4, 3));
    assert_eq!(second.text(), Some("two"));

    let document = tree.compare("left", "right");
    tree.apply("edited", &document).unwrap();
    assert_eq!(tree.read("edited/span.txt"), b"keep\ntail\n");
    assert_eq!(tree.read("edited/gap.txt"), b"keep\nmid\ntail\n");
}

#[test]
fn merges_adjacent_additions_and_modifications() {
    let tree = Tree::new();
    tree.write("left/added.txt", "keep\ntail\n");
    tree.write("right/added.txt", "keep\none\ntwo\nthree\ntail\n");
    tree.write("edited/added.txt", "keep\ntail\n");
    tree.write("left/changed.txt", "keep\nold1\nold2\ntail\n");
    tree.write("right/changed.txt", "keep\nnew1\nnew2\ntail\n");
    tree.write("edited/changed.txt", "keep\nold1\nold2\ntail\n");
    tree.write("left/split-added.txt", "keep\nmid\ntail\n");
    tree.write("right/split-added.txt", "keep\none\nmid\ntwo\ntail\n");
    tree.write("edited/split-added.txt", "keep\nmid\ntail\n");
    tree.write("left/split-changed.txt", "keep\nold1\nmid\nold2\ntail\n");
    tree.write("right/split-changed.txt", "keep\nnew1\nmid\nnew2\ntail\n");
    tree.write("edited/split-changed.txt", "keep\nold1\nmid\nold2\ntail\n");

    let changes = tree.compare_changes("left", "right");

    let added = changes_on(&changes, "line-added", "added.txt");
    assert_eq!(added.len(), 1);
    let merged_added = added[0].line_edit().expect("line edit");
    assert_eq!(merged_added.position(), (2, 2));
    assert_eq!(merged_added.text(), Some("one\ntwo\nthree"));
    assert_eq!(added[0].lines_added(), 3);

    let changed = changes_on(&changes, "line-modified", "changed.txt");
    assert_eq!(changed.len(), 1);
    let merged_changed = changed[0].line_edit().expect("line edit");
    assert_eq!(merged_changed.position(), (2, 2));
    assert_eq!(merged_changed.text(), Some("new1\nnew2"));

    let split_added = changes_on(&changes, "line-added", "split-added.txt");
    assert_eq!(split_added.len(), 2);
    let split_first = split_added[0].line_edit().expect("line edit");
    assert_eq!(split_first.position(), (2, 2));
    assert_eq!(split_first.text(), Some("one"));
    let split_second = split_added[1].line_edit().expect("line edit");
    assert_eq!(split_second.position(), (3, 4));
    assert_eq!(split_second.text(), Some("two"));

    let split_changed = changes_on(&changes, "line-modified", "split-changed.txt");
    assert_eq!(split_changed.len(), 2);
    let changed_first = split_changed[0].line_edit().expect("line edit");
    assert_eq!(changed_first.position(), (2, 2));
    assert_eq!(changed_first.text(), Some("new1"));
    let changed_second = split_changed[1].line_edit().expect("line edit");
    assert_eq!(changed_second.position(), (4, 4));
    assert_eq!(changed_second.text(), Some("new2"));

    let document = tree.compare("left", "right");
    tree.apply("edited", &document).unwrap();
    assert_eq!(
        tree.read("edited/added.txt"),
        b"keep\none\ntwo\nthree\ntail\n"
    );
    assert_eq!(tree.read("edited/changed.txt"), b"keep\nnew1\nnew2\ntail\n");
    assert_eq!(
        tree.read("edited/split-added.txt"),
        b"keep\none\nmid\ntwo\ntail\n"
    );
    assert_eq!(
        tree.read("edited/split-changed.txt"),
        b"keep\nnew1\nmid\nnew2\ntail\n"
    );
}
#[test]
fn applies_a_line_addition_marked_as_a_comment() {
    let tree = Tree::new();
    tree.write("edited/src/main.rs", "fn main() {}\n");

    tree.apply(
        "edited",
        "\
header:
  semdiff: \"0.1.0\"
  timestamp: \"2020-01-01T00:00:00Z\"
changes:
  - type: line-added
    scope: \"src/main.rs\"
    details:
      isComment: true
      lines: +1
      original: 1
      text: \"// note\"
      updated: 1
",
    )
    .unwrap();

    assert_eq!(tree.read("edited/src/main.rs"), b"// note\nfn main() {}\n");
}

#[test]
fn applies_a_line_addition_marked_as_whitespace() {
    let tree = Tree::new();
    tree.write("edited/src/main.rs", "fn main() {}\n");
    tree.write("edited/src/lib.rs", "fn lib() {}\n");

    tree.apply(
        "edited",
        "\
header:
  semdiff: \"0.1.0\"
  timestamp: \"2020-01-01T00:00:00Z\"
changes:
  - type: line-added
    scope: \"src/main.rs\"
    details:
      isWhitespace: true
      lines: +1
      original: 1
      text: \"    \"
      updated: 1
  - type: line-added
    scope: \"src/lib.rs\"
    details:
      isComment: true
      isWhitespace: true
      lines: +1
      original: 1
      text: \"// note\"
      updated: 1
",
    )
    .unwrap();

    assert_eq!(tree.read("edited/src/main.rs"), b"    \nfn main() {}\n");
    assert_eq!(tree.read("edited/src/lib.rs"), b"// note\nfn lib() {}\n");
}

#[test]
fn a_comment_does_not_merge_with_an_adjacent_code_edit() {
    let tree = Tree::new();
    let before = "middle\n// old comment\nlet value = 1;\n// gone\nlet removed = 1;\ntail\n";
    let after = "// one\n// two\nmiddle\n// new comment here\nlet total = 2;\ntail\n";
    tree.write("left/src/merge.rs", before);
    tree.write("right/src/merge.rs", after);
    tree.write("edited/src/merge.rs", before);

    let changes = tree.compare_changes("left", "right");

    let added = changes_on(&changes, "line-added", "src/merge.rs");
    assert_eq!(added.len(), 1);
    let added_line = added[0].line_edit().expect("line edit");
    assert!(added_line.is_comment());
    assert_eq!(added_line.position(), (1, 1));
    assert_eq!(added_line.text(), Some("// one\n// two"));
    assert_eq!(added[0].lines_added(), 2);

    let modified = changes_on(&changes, "line-modified", "src/merge.rs");
    assert_eq!(modified.len(), 1);
    let modified_line = modified[0].line_edit().expect("line edit");
    assert!(modified_line.is_comment());
    assert_eq!(modified_line.position(), (2, 4));
    assert_eq!(modified_line.text(), Some("// new comment here"));

    let renamed = changes_on(&changes, "identifier-renamed", "src/merge.rs");
    assert_eq!(renamed.len(), 1);
    assert_eq!(renamed[0].scope(), "src/merge.rs:3");
    let rename = renamed[0].identifier_rename().expect("rename");
    assert_eq!(rename.original_name, "value");
    assert_eq!(rename.updated_name, "total");
    assert!(!renamed[0].line_edit().expect("line edit").is_comment());

    let constant = changes_on(&changes, "constant-changed", "src/merge.rs");
    assert_eq!(constant.len(), 1);
    assert_eq!(constant[0].scope(), "src/merge.rs:3");
    assert_eq!(constant[0].replaced_text(), Some(("1", "2")));

    let removed = changes_on(&changes, "line-removed", "src/merge.rs");
    assert_eq!(removed.len(), 2);
    let comment_removed = removed[0].line_edit().expect("line edit");
    assert!(comment_removed.is_comment());
    assert_eq!(comment_removed.position(), (4, 6));
    assert_eq!(comment_removed.text(), Some("// gone"));
    let code_removed = removed[1].line_edit().expect("line edit");
    assert!(!code_removed.is_comment());
    assert_eq!(code_removed.position(), (5, 6));
    assert_eq!(code_removed.text(), Some("let removed = 1;"));

    let document = tree.compare("left", "right");
    tree.apply("edited", &document).unwrap();
    assert_eq!(tree.read("edited/src/merge.rs"), after.as_bytes());
}

#[test]
fn a_blank_line_inside_a_python_function_joins_the_block() {
    let tree = Tree::new();
    let before = "x = 0\n";
    let after = "\
x = 0
def added():
    return 1

    return 2
";
    tree.write("left/calc.py", before);
    tree.write("right/calc.py", after);
    tree.write("edited/calc.py", before);

    let changes = tree.compare_changes("left", "right");

    let blocks = changes_on(&changes, "named-block-added", "calc.py");
    assert_eq!(blocks.len(), 1);
    assert_eq!(blocks[0].scope(), "calc.py");
    let block = blocks[0].named_block().expect("named block");
    assert_eq!(block.category, "function");
    assert_eq!(block.name, "added");
    assert_eq!(blocks[0].lines_added(), 4);
    let line = blocks[0].line_edit().expect("line edit");
    assert_eq!(line.position(), (2, 2));
    assert_eq!(
        line.text(),
        Some("def added():\n    return 1\n\n    return 2")
    );

    let document = tree.compare("left", "right");
    tree.apply("edited", &document).unwrap();
    assert_eq!(tree.read("edited/calc.py"), after.as_bytes());
}
