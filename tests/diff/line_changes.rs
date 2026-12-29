//! Tests of identifying and classifying changes at the line level.

use crate::filesystem::Tree;

#[test]
fn records_line_changes_for_a_pair_whose_contents_differ() {
    let tree = Tree::new();
    let same = "unchanged\n";
    let before = "old line\n";
    let after = "He said \"hello\"\nNext line\n";
    let removed = "keep\ngone\n";
    let kept = "keep\n";
    let binary = b"\x00\xff";
    tree.write("left/same.txt", same);
    tree.write("right/same.txt", same);
    tree.write("edited/same.txt", same);
    tree.write("left/note.txt", before);
    tree.write("right/note.txt", after);
    tree.write("edited/note.txt", before);
    tree.write("left/drop.txt", removed);
    tree.write("right/drop.txt", kept);
    tree.write("edited/drop.txt", removed);
    tree.write("left/data.bin", b"old");
    tree.write("right/data.bin", binary);
    tree.write("edited/data.bin", b"old");

    let document = tree.compare("left", "right");

    assert!(!document.contains("same.txt"), "{document}");
    assert!(document.contains(
        "  - type: hash-check\n    scope: \"drop.txt\"\n    details:\n      original: \"3282251a9b2bf054b863c3712910d292ff2f0c57d0fb16bb43c50157b20cce56\"\n      updated: \"f660a7996deacfbc7560e4240054a8ad82eb02fe25a95064257e07084bcacb85\"\n  - type: line-removed\n    scope: \"drop.txt\"\n    details:\n      lines: -1\n      original: 2\n      text: \"gone\"\n      updated: 2\n"
    ));
    assert!(document.contains(
        "  - type: hash-check\n    scope: \"note.txt\"\n    details:\n      original: \"9e9894bfcaf8d63b9898e90db0fe05f5a0388d45bcf60a0a208ad31153072142\"\n      updated: \"f77de5e87174686ce6fca0e3d03893b38dc6020febaa55578a8b20b289b5c362\"\n"
    ));
    assert!(document.contains(
        "  - type: hash-check\n    scope: \"data.bin\"\n    details:\n      original: \"cba06b5736faf67e54b07b561eae94395e774c517a7d910a54369e1263ccfbd4\"\n      updated: \"06eb7d6a69ee19e5fbdf749018d3d2abfa04bcbd1365db312eb86dc7169389b8\"\n"
    ));
    assert!(document.contains(
        "  - type: line-modified\n    scope: \"note.txt\"\n    details:\n      lines: +0\n      original: 1\n      text: \"He said \\\"hello\\\"\"\n      updated: 1\n  - type: line-added\n    scope: \"note.txt\"\n    details:\n      lines: +1\n      original: 2\n      text: \"Next line\"\n      updated: 2\n"
    ));
    assert!(document.contains("scope: \"data.bin\""));
    assert!(document.contains("encoding: \"base64\""));
    assert!(document.contains("type: file-changed"));
    assert!(!document.as_bytes().contains(&0xff));

    tree.apply("edited", &document).unwrap();
    assert_eq!(tree.read("edited/same.txt"), same.as_bytes());
    assert_eq!(tree.read("edited/note.txt"), after.as_bytes());
    assert_eq!(tree.read("edited/drop.txt"), kept.as_bytes());
    assert_eq!(tree.read("edited/data.bin"), binary);
}
#[test]
fn flags_a_line_that_opens_with_the_dialect_line_comment() {
    let tree = Tree::new();
    let rust_before = "fn main() {\n    let kept = 1;\n}\n// gone\n";
    let rust_after = "// header\nfn main() {\n    // note\n    let kept = 1;\n    /* block */\n}\n";
    let attr_before = "fn main() {}\n";
    let attr_after = "#[allow(dead_code)]\nfn main() {}\n";
    let python_before = "x = 1\n";
    let python_after = "# note\nx = 1\n";
    let note_before = "hello\n";
    let note_after = "// note\nhello\n";
    tree.write("left/src/main.rs", rust_before);
    tree.write("right/src/main.rs", rust_after);
    tree.write("edited/src/main.rs", rust_before);
    tree.write("left/src/attr.rs", attr_before);
    tree.write("right/src/attr.rs", attr_after);
    tree.write("edited/src/attr.rs", attr_before);
    tree.write("left/calc.py", python_before);
    tree.write("right/calc.py", python_after);
    tree.write("edited/calc.py", python_before);
    tree.write("left/notes.txt", note_before);
    tree.write("right/notes.txt", note_after);
    tree.write("edited/notes.txt", note_before);

    let document = tree.compare("left", "right");

    assert!(document.contains(
        "  - type: line-added\n    scope: \"src/main.rs\"\n    details:\n      isComment: true\n      lines: +1\n      original: 1\n      text: \"// header\"\n      updated: 1\n"
    ));
    assert!(document.contains(
        "  - type: line-added\n    scope: \"src/main.rs\"\n    details:\n      isComment: true\n      lines: +1\n      original: 2\n      text: \"    // note\"\n      updated: 3\n"
    ));
    assert!(document.contains(
        "  - type: line-removed\n    scope: \"src/main.rs\"\n    details:\n      isComment: true\n      lines: -1\n      original: 4\n      text: \"// gone\"\n      updated: 7\n"
    ));
    assert!(document.contains(
        "  - type: line-added\n    scope: \"src/main.rs\"\n    details:\n      lines: +1\n      original: 3\n      text: \"    /* block */\"\n      updated: 5\n"
    ));
    assert!(!document.contains("/* block */\"\n      isComment:"));
    assert!(document.contains(
        "  - type: line-added\n    scope: \"src/attr.rs\"\n    details:\n      lines: +1\n      original: 1\n      text: \"#[allow(dead_code)]\"\n      updated: 1\n"
    ));
    assert!(!document.contains("#[allow(dead_code)]\"\n      isComment:"));
    assert!(document.contains(
        "  - type: line-added\n    scope: \"calc.py\"\n    details:\n      isComment: true\n      lines: +1\n      original: 1\n      text: \"# note\"\n      updated: 1\n"
    ));
    assert!(document.contains(
        "  - type: line-added\n    scope: \"notes.txt\"\n    details:\n      lines: +1\n      original: 1\n      text: \"// note\"\n      updated: 1\n"
    ));
    assert!(!document.contains("type: line-added\n    scope: \"notes.txt\"\n    details:\n      lines: +1\n      original: 1\n      text: \"// note\"\n      updated: 1\n      isComment:"));

    tree.apply("edited", &document).unwrap();
    assert_eq!(tree.read("edited/src/main.rs"), rust_after.as_bytes());
    assert_eq!(tree.read("edited/src/attr.rs"), attr_after.as_bytes());
    assert_eq!(tree.read("edited/calc.py"), python_after.as_bytes());
    assert_eq!(tree.read("edited/notes.txt"), note_after.as_bytes());
}
#[test]
fn a_new_method_keeps_its_own_closing_brace() {
    let tree = Tree::new();
    let before = "\
impl FileRenamed {
    fn apply(&self) -> Result<(), String> {
        fs.rename_file()
    }
}
";
    let after = "\
impl FileRenamed {
    fn apply(&self) -> Result<(), String> {
        fs.rename_file()
    }

    fn changed_file(&self) -> Option<&str> {
        Some(&self.to)
    }
}
";
    tree.write("left/src/shared.rs", before);
    tree.write("right/src/shared.rs", after);
    tree.write("edited/src/shared.rs", before);

    let document = tree.compare("left", "right");

    assert!(document.contains(
        "  - type: line-added\n    scope: \"src/shared.rs\"\n    details:\n      isWhitespace: true\n      lines: +1\n      original: 5\n      text: \"\"\n      updated: 5\n"
    ), "{document}");
    assert!(document.contains(
        "  - type: named-block-added\n    scope: \"src/shared.rs[FileRenamed]\"\n    details:\n      category: \"method\"\n      lines: +3\n      name: \"changed_file\"\n      original: 5\n      text: \"    fn changed_file(&self) -> Option<&str> {\\n        Some(&self.to)\\n    }\"\n      updated: 6\n"
    ), "{document}");
    assert!(!document.contains(
        "type: line-added\n    scope: \"src/shared.rs\"\n    details:\n      lines: +1\n      original: 5\n      updated: 4\n      text: \"    }\""
    ), "{document}");

    tree.apply("edited", &document).unwrap();
    assert_eq!(tree.read("edited/src/shared.rs"), after.as_bytes());
}

#[test]
fn a_deleted_function_keeps_its_own_closing_brace() {
    let tree = Tree::new();
    let before = "\
fn keep(&self) -> i32 {
    1
}

fn dropped(&self) -> i32 {
    2
}
";
    let after = "\
fn keep(&self) -> i32 {
    1
}
";
    tree.write("left/src/dropped.rs", before);
    tree.write("right/src/dropped.rs", after);
    tree.write("edited/src/dropped.rs", before);

    let document = tree.compare("left", "right");

    assert!(document.contains(
        "  - type: line-removed\n    scope: \"src/dropped.rs\"\n    details:\n      isWhitespace: true\n      lines: -1\n      original: 4\n      text: \"\"\n      updated: 4\n"
    ), "{document}");
    assert!(document.contains(
        "  - type: named-block-removed\n    scope: \"src/dropped.rs\"\n    details:\n      category: \"function\"\n      lines: -3\n      name: \"dropped\"\n      original: 5\n      text: \"fn dropped(&self) -> i32 {\\n    2\\n}\"\n      updated: 4\n"
    ), "{document}");

    tree.apply("edited", &document).unwrap();
    assert_eq!(tree.read("edited/src/dropped.rs"), after.as_bytes());
}

#[test]
fn an_edit_above_a_new_function_keeps_both() {
    let tree = Tree::new();
    let before = "\
fn keep(&self) -> i32 {
    1
}
";
    let after = "\
fn keep(&self) -> i32 {
    3
}

fn added(&self) -> i32 {
    2
}
";
    tree.write("left/src/edited.rs", before);
    tree.write("right/src/edited.rs", after);
    tree.write("edited/src/edited.rs", before);

    let document = tree.compare("left", "right");

    assert!(document.contains(
        "  - type: constant-changed\n    scope: \"src/edited.rs:2\"\n    details:\n      originalValue: \"1\"\n      updated: 2\n      updatedValue: \"3\"\n"
    ), "{document}");
    assert!(document.contains(
        "  - type: line-added\n    scope: \"src/edited.rs\"\n    details:\n      isWhitespace: true\n      lines: +1\n      original: 4\n      text: \"\"\n      updated: 4\n"
    ), "{document}");
    assert!(document.contains(
        "  - type: named-block-added\n    scope: \"src/edited.rs\"\n    details:\n      category: \"function\"\n      lines: +3\n      name: \"added\"\n      original: 4\n      text: \"fn added(&self) -> i32 {\\n    2\\n}\"\n      updated: 5\n"
    ), "{document}");

    tree.apply("edited", &document).unwrap();
    assert_eq!(tree.read("edited/src/edited.rs"), after.as_bytes());
}

#[test]
fn an_attribute_joins_the_added_function() {
    let tree = Tree::new();
    let before = "fn keep() {}\n";
    let after = "\
fn keep() {}

#[test]
fn added() {}
";
    tree.write("left/src/attr.rs", before);
    tree.write("right/src/attr.rs", after);
    tree.write("edited/src/attr.rs", before);

    let document = tree.compare("left", "right");

    assert!(document.contains(
        "  - type: line-added\n    scope: \"src/attr.rs\"\n    details:\n      isWhitespace: true\n      lines: +1\n      original: 2\n      text: \"\"\n      updated: 2\n"
    ), "{document}");
    assert!(document.contains(
        "  - type: named-block-added\n    scope: \"src/attr.rs\"\n    details:\n      category: \"function\"\n      lines: +2\n      name: \"added\"\n      original: 2\n      text: \"#[test]\\nfn added() {}\"\n      updated: 3\n"
    ), "{document}");
    assert!(!document.contains("text: \"#[test]\"\n"), "{document}");

    tree.apply("edited", &document).unwrap();
    assert_eq!(tree.read("edited/src/attr.rs"), after.as_bytes());
}
