//! Tests of a line-level record, including how such records combine and how apply
//! carries one out.

use crate::filesystem::Tree;

#[test]
fn replays_a_modification_a_removal_and_an_addition() {
    let tree = Tree::new();
    let before = "same\nold\ngone\ntail\n";
    let after = "same\nnew\ntail\nextra\n";
    tree.write("left/edit.txt", before);
    tree.write("right/edit.txt", after);
    tree.write("edited/edit.txt", before);

    let document = tree.compare("left", "right");

    assert_eq!(
        document.split_once("changes:\n").expect("changes list").1,
        "  - type: hash-check\n    scope: \"edit.txt\"\n    details:\n      original: \"38a0e71cdc417583a6f82094581552227c96aaa4dbb897edece3f69a71d31464\"\n      updated: \"21f14a6d40bb2fcf5c54176224f1ae9cfb50dad1e6561d62c2cadff3bd848ca2\"\n  - type: line-modified\n    scope: \"edit.txt\"\n    details:\n      lines: +0\n      original: 2\n      text: \"new\"\n      updated: 2\n  - type: line-removed\n    scope: \"edit.txt\"\n    details:\n      lines: -1\n      original: 3\n      text: \"gone\"\n      updated: 3\n  - type: line-added\n    scope: \"edit.txt\"\n    details:\n      lines: +1\n      original: 5\n      text: \"extra\"\n      updated: 4\n"
    );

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

    let document = tree.compare("left", "right");

    assert!(document.contains(
        "  - type: line-removed\n    scope: \"span.txt\"\n    details:\n      lines: -3\n      original: 2\n      text: \"one\\ntwo\\nthree\"\n      updated: 2\n"
    ));
    assert!(document.contains(
        "  - type: line-removed\n    scope: \"gap.txt\"\n    details:\n      lines: -1\n      original: 2\n      text: \"one\"\n      updated: 2\n"
    ));
    assert!(document.contains(
        "  - type: line-removed\n    scope: \"gap.txt\"\n    details:\n      lines: -1\n      original: 4\n      text: \"two\"\n      updated: 3\n"
    ));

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

    let document = tree.compare("left", "right");

    assert!(document.contains(
        "  - type: line-added\n    scope: \"added.txt\"\n    details:\n      lines: +3\n      original: 2\n      text: \"one\\ntwo\\nthree\"\n      updated: 2\n"
    ));
    assert!(document.contains(
        "  - type: line-modified\n    scope: \"changed.txt\"\n    details:\n      lines: +0\n      original: 2\n      text: \"new1\\nnew2\"\n      updated: 2\n"
    ));
    assert!(document.contains(
        "  - type: line-added\n    scope: \"split-added.txt\"\n    details:\n      lines: +1\n      original: 2\n      text: \"one\"\n      updated: 2\n"
    ));
    assert!(document.contains(
        "  - type: line-added\n    scope: \"split-added.txt\"\n    details:\n      lines: +1\n      original: 3\n      text: \"two\"\n      updated: 4\n"
    ));
    assert!(document.contains(
        "  - type: line-modified\n    scope: \"split-changed.txt\"\n    details:\n      lines: +0\n      original: 2\n      text: \"new1\"\n      updated: 2\n"
    ));
    assert!(document.contains(
        "  - type: line-modified\n    scope: \"split-changed.txt\"\n    details:\n      lines: +0\n      original: 4\n      text: \"new2\"\n      updated: 4\n"
    ));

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

    let document = tree.compare("left", "right");

    assert!(document.contains(
        "  - type: line-added\n    scope: \"src/merge.rs\"\n    details:\n      isComment: true\n      lines: +2\n      original: 1\n      text: \"// one\\n// two\"\n      updated: 1\n"
    ));
    assert!(document.contains(
        "  - type: line-modified\n    scope: \"src/merge.rs\"\n    details:\n      isComment: true\n      lines: +0\n      original: 2\n      text: \"// new comment here\"\n      updated: 4\n"
    ));
    assert!(document.contains(
        "  - type: identifier-renamed\n    scope: \"src/merge.rs:3\"\n    details:\n      originalName: \"value\"\n      updated: 5\n      updatedName: \"total\"\n"
    ));
    assert!(document.contains(
        "  - type: constant-changed\n    scope: \"src/merge.rs:3\"\n    details:\n      originalValue: \"1\"\n      updated: 5\n      updatedValue: \"2\"\n"
    ));
    assert!(!document
        .contains("originalName: \"value\"\n      updatedName: \"total\"\n      isComment:"));
    assert!(document.contains(
        "  - type: line-removed\n    scope: \"src/merge.rs\"\n    details:\n      isComment: true\n      lines: -1\n      original: 4\n      text: \"// gone\"\n      updated: 6\n"
    ));
    assert!(document.contains(
        "  - type: line-removed\n    scope: \"src/merge.rs\"\n    details:\n      lines: -1\n      original: 5\n      text: \"let removed = 1;\"\n      updated: 6\n"
    ));
    assert!(!document.contains("let removed = 1;\"\n      isComment:"));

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

    let document = tree.compare("left", "right");

    assert!(document.contains(
        "  - type: named-block-added\n    scope: \"calc.py\"\n    details:\n      category: \"function\"\n      lines: +4\n      name: \"added\"\n      original: 2\n      text: \"def added():\\n    return 1\\n\\n    return 2\"\n      updated: 2\n"
    ), "{document}");

    tree.apply("edited", &document).unwrap();
    assert_eq!(tree.read("edited/calc.py"), after.as_bytes());
}
