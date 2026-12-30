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
    tree.apply("edited", &document).unwrap();
    assert_eq!(tree.read("edited/calc.py"), after.as_bytes());
}
