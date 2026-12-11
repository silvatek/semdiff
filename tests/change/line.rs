//! Tests of a line-level record, including how such records combine and how apply
//! carries one out.

use crate::filesystem::Tree;
use std::path::Path;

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
        "  - type: file-changed\n    scope: \"edit.txt\"\n    details:\n      old: \"38a0e71cdc417583a6f82094581552227c96aaa4dbb897edece3f69a71d31464\"\n      new: \"21f14a6d40bb2fcf5c54176224f1ae9cfb50dad1e6561d62c2cadff3bd848ca2\"\n  - type: line-modified\n    scope: \"edit.txt\"\n    details:\n      old: 2\n      lines: +0\n      new: 2\n      text: \"new\"\n  - type: line-removed\n    scope: \"edit.txt\"\n    details:\n      old: 3\n      lines: -1\n      new: 3\n      text: \"gone\"\n  - type: line-added\n    scope: \"edit.txt\"\n    details:\n      old: 5\n      lines: +1\n      new: 4\n      text: \"extra\"\n"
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
        "  - type: line-removed\n    scope: \"span.txt\"\n    details:\n      old: 2\n      lines: -3\n      new: 2\n      text: \"one\\ntwo\\nthree\"\n"
    ));
    assert!(document.contains(
        "  - type: line-removed\n    scope: \"gap.txt\"\n    details:\n      old: 2\n      lines: -1\n      new: 2\n      text: \"one\"\n"
    ));
    assert!(document.contains(
        "  - type: line-removed\n    scope: \"gap.txt\"\n    details:\n      old: 4\n      lines: -1\n      new: 3\n      text: \"two\"\n"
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
        "  - type: line-added\n    scope: \"added.txt\"\n    details:\n      old: 2\n      lines: +3\n      new: 2\n      text: \"one\\ntwo\\nthree\"\n"
    ));
    assert!(document.contains(
        "  - type: line-modified\n    scope: \"changed.txt\"\n    details:\n      old: 2\n      lines: +0\n      new: 2\n      text: \"new1\\nnew2\"\n"
    ));
    assert!(document.contains(
        "  - type: line-added\n    scope: \"split-added.txt\"\n    details:\n      old: 2\n      lines: +1\n      new: 2\n      text: \"one\"\n"
    ));
    assert!(document.contains(
        "  - type: line-added\n    scope: \"split-added.txt\"\n    details:\n      old: 3\n      lines: +1\n      new: 4\n      text: \"two\"\n"
    ));
    assert!(document.contains(
        "  - type: line-modified\n    scope: \"split-changed.txt\"\n    details:\n      old: 2\n      lines: +0\n      new: 2\n      text: \"new1\"\n"
    ));
    assert!(document.contains(
        "  - type: line-modified\n    scope: \"split-changed.txt\"\n    details:\n      old: 4\n      lines: +0\n      new: 4\n      text: \"new2\"\n"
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
fn merges_the_adjacent_removals_in_the_rust_sample() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let document = semdiff::compare_sources(
        &semdiff::StdFileSystem::new(),
        manifest.join("TestCode/v1/rust").to_str().unwrap(),
        manifest.join("TestCode/v2/rust").to_str().unwrap(),
    )
    .unwrap();

    assert!(document.contains(
        "  - type: line-removed\n    scope: \"src/main.rs\"\n    details:\n      old: 43\n      lines: -1\n      new: 44\n      text: \"// This single line is deleted.\"\n      isComment: true\n"
    ));
    assert!(document.contains(
        "  - type: line-removed\n    scope: \"src/main.rs\"\n    details:\n      old: 49\n      lines: -2\n      new: 49\n      text: \"// This deleted line is first.\\n// This deleted line is second.\"\n      isComment: true\n"
    ));
    assert!(document.contains(
        "  - type: line-added\n    scope: \"src/main.rs\"\n    details:\n      old: 18\n      lines: +1\n      new: 18\n      text: \"// Print Fibonacci numbers.\"\n      isComment: true\n"
    ));
    assert!(document.contains(
        "  - type: line-added\n    scope: \"src/main.rs\"\n    details:\n      old: 53\n      lines: +2\n      new: 51\n      text: \"// This added line is first.\\n// This added line is second.\"\n      isComment: true\n"
    ));
    assert!(document.contains(
        "  - type: identifier-renamed\n    scope: \"src/main.rs:1-25\"\n    details:\n      oldname: \"fibonacci\"\n      newname: \"fib\"\n"
    ));
    assert!(document.contains(
        "  - type: import-moved\n    scope: \"src/main.rs:31\"\n    details:\n      new: 32\n      oldPath: \"super::fibonacci\"\n      newPath: \"super::fib\"\n"
    ));
    assert!(document.contains(
        "  - type: identifier-renamed\n    scope: \"src/main.rs:35-38\"\n    details:\n      oldname: \"fibonacci\"\n      newname: \"fib\"\n"
    ));
    assert!(document.contains(
        "  - type: identifier-renamed\n    scope: \"src/report.rs:3\"\n    details:\n      new: 3\n      oldname: \"fibonacci\"\n      newname: \"fib\"\n"
    ));
    assert!(
        !document.contains("scope: \"src/main.rs:1-38\""),
        "{document}"
    );
    assert!(!document.contains("scope: \"src\"\n"), "{document}");
    assert!(document.contains(
        "  - type: word-changed\n    scope: \"src/main.rs:46\"\n    details:\n      new: 46\n      originaltext: \"zero\"\n      updatedtext: \"one\"\n      inComment: true\n"
    ));
    assert!(document.contains(
        "  - type: word-changed\n    scope: \"src/main.rs:55\"\n    details:\n      new: 55\n      originaltext: \"Old\"\n      updatedtext: \"New\"\n      inComment: true\n"
    ));
    assert!(document.contains(
        "  - type: word-changed\n    scope: \"src/main.rs:56\"\n    details:\n      new: 56\n      originaltext: \"Old\"\n      updatedtext: \"New\"\n      inComment: true\n"
    ));
    assert!(
        !document.contains("scope: \"src/main.rs:25\""),
        "{document}"
    );
    assert!(!document.contains("old: 50\n"), "{document}");
    assert!(!document.contains("new: 52\n"), "{document}");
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
      old: 1
      lines: +1
      new: 1
      text: \"// note\"
      isComment: true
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
      old: 1
      lines: +1
      new: 1
      text: \"    \"
      isWhitespace: true
  - type: line-added
    scope: \"src/lib.rs\"
    details:
      old: 1
      lines: +1
      new: 1
      text: \"// note\"
      isComment: true
      isWhitespace: true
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
        "  - type: line-added\n    scope: \"src/merge.rs\"\n    details:\n      old: 1\n      lines: +2\n      new: 1\n      text: \"// one\\n// two\"\n      isComment: true\n"
    ));
    assert!(document.contains(
        "  - type: line-modified\n    scope: \"src/merge.rs\"\n    details:\n      old: 2\n      lines: +0\n      new: 4\n      text: \"// new comment here\"\n      isComment: true\n"
    ));
    assert!(document.contains(
        "  - type: identifier-renamed\n    scope: \"src/merge.rs:3\"\n    details:\n      new: 5\n      oldname: \"value\"\n      newname: \"total\"\n"
    ));
    assert!(document.contains(
        "  - type: constant-changed\n    scope: \"src/merge.rs:3\"\n    details:\n      new: 5\n      oldvalue: \"1\"\n      newvalue: \"2\"\n"
    ));
    assert!(!document.contains("oldname: \"value\"\n      newname: \"total\"\n      isComment:"));
    assert!(document.contains(
        "  - type: line-removed\n    scope: \"src/merge.rs\"\n    details:\n      old: 4\n      lines: -1\n      new: 6\n      text: \"// gone\"\n      isComment: true\n"
    ));
    assert!(document.contains(
        "  - type: line-removed\n    scope: \"src/merge.rs\"\n    details:\n      old: 5\n      lines: -1\n      new: 6\n      text: \"let removed = 1;\"\n"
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
        "  - type: named-block-added\n    scope: \"calc.py\"\n    details:\n      old: 2\n      lines: +4\n      new: 2\n      text: \"def added():\\n    return 1\\n\\n    return 2\"\n      category: \"function\"\n      name: \"added\"\n"
    ), "{document}");

    tree.apply("edited", &document).unwrap();
    assert_eq!(tree.read("edited/calc.py"), after.as_bytes());
}
