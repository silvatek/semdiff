//! Tests of recording a whitespace addition or removal.

use crate::filesystem::Tree;

#[test]
fn records_a_whitespace_span_when_it_is_the_only_edit() {
    let tree = Tree::new();
    tree.write("left/src/indent.rs", "fn main() {\nlet value = 1;\n}\n");
    tree.write(
        "right/src/indent.rs",
        "fn main() {\n    let value = 1;\n}\n",
    );
    tree.write("edited/src/indent.rs", "fn main() {\nlet value = 1;\n}\n");
    tree.write("left/src/inside.rs", "let value = 1;\n");
    tree.write("right/src/inside.rs", "let  value = 1;\n");
    tree.write("edited/src/inside.rs", "let value = 1;\n");
    tree.write("left/src/tab.rs", "let value = 1;\n");
    tree.write("right/src/tab.rs", "let \tvalue = 1;\n");
    tree.write("edited/src/tab.rs", "let value = 1;\n");
    tree.write("left/src/cafe.rs", "let café = 1;\n");
    tree.write("right/src/cafe.rs", "let café  = 1;\n");
    tree.write("edited/src/cafe.rs", "let café = 1;\n");
    tree.write("left/src/quote.rs", "let name = \"a b\";\n");
    tree.write("right/src/quote.rs", "let name = \"a  b\";\n");
    tree.write("edited/src/quote.rs", "let name = \"a b\";\n");
    tree.write(
        "left/src/outdent.rs",
        "fn main() {\n    let value = 1;\n}\n",
    );
    tree.write("right/src/outdent.rs", "fn main() {\nlet value = 1;\n}\n");
    tree.write(
        "edited/src/outdent.rs",
        "fn main() {\n    let value = 1;\n}\n",
    );
    tree.write("left/src/untab.rs", "\tlet value = 1;\n");
    tree.write("right/src/untab.rs", "let value = 1;\n");
    tree.write("edited/src/untab.rs", "\tlet value = 1;\n");
    tree.write("left/indent.py", "def main():\n    x = 1\n");
    tree.write("right/indent.py", "def main():\n        x = 1\n");
    tree.write("edited/indent.py", "def main():\n    x = 1\n");
    tree.write("left/notes.txt", "hello\n");
    tree.write("right/notes.txt", "hello \n");
    tree.write("edited/notes.txt", "hello\n");
    tree.write("left/src/blank.rs", "fn main() {\n    \n}\n");
    tree.write("right/src/blank.rs", "fn main() {\n\t\n}\n");
    tree.write("edited/src/blank.rs", "fn main() {\n    \n}\n");
    tree.write("left/src/both.rs", "let value = 1;\n");
    tree.write("right/src/both.rs", "  let value = 1; \n");
    tree.write("edited/src/both.rs", "let value = 1;\n");
    tree.write("left/src/mixed.rs", "let value = 1;\n");
    tree.write("right/src/mixed.rs", "    let value = 2;\n");
    tree.write("edited/src/mixed.rs", "let value = 1;\n");

    let document = tree.compare("left", "right");

    assert!(document.contains(
        "  - type: whitespace-added\n    scope: \"src/indent.rs:2\"\n    details:\n      new: 2\n      start: 0\n      text: \"    \"\n"
    ), "{document}");
    assert!(document.contains(
        "  - type: whitespace-added\n    scope: \"src/inside.rs:1\"\n    details:\n      new: 1\n      start: 3\n      text: \" \"\n"
    ), "{document}");
    assert!(document.contains(
        "  - type: whitespace-added\n    scope: \"src/tab.rs:1\"\n    details:\n      new: 1\n      start: 4\n      text: \"\\t\"\n"
    ), "{document}");
    assert!(document.contains(
        "  - type: whitespace-added\n    scope: \"src/cafe.rs:1\"\n    details:\n      new: 1\n      start: 8\n      text: \" \"\n"
    ), "{document}");
    assert!(document.contains(
        "  - type: line-modified\n    scope: \"src/quote.rs\"\n    details:\n      old: 1\n      lines: +0\n      new: 1\n      text: \"let name = \\\"a  b\\\";\"\n"
    ), "{document}");
    assert!(document.contains(
        "  - type: whitespace-removed\n    scope: \"src/outdent.rs:2\"\n    details:\n      new: 2\n      start: 0\n      count: 4\n"
    ), "{document}");
    assert!(document.contains(
        "  - type: whitespace-removed\n    scope: \"src/untab.rs:1\"\n    details:\n      new: 1\n      start: 0\n      count: 1\n"
    ), "{document}");
    assert!(document.contains(
        "  - type: whitespace-added\n    scope: \"indent.py:2\"\n    details:\n      new: 2\n      start: 0\n      text: \"    \"\n"
    ), "{document}");
    assert!(document.contains(
        "  - type: line-modified\n    scope: \"notes.txt\"\n    details:\n      old: 1\n      lines: +0\n      new: 1\n      text: \"hello \"\n"
    ), "{document}");
    assert!(document.contains(
        "  - type: line-modified\n    scope: \"src/blank.rs\"\n    details:\n      old: 2\n      lines: +0\n      new: 2\n      text: \"\\t\"\n      isWhitespace: true\n"
    ), "{document}");
    assert!(document.contains(
        "  - type: whitespace-added\n    scope: \"src/both.rs:1\"\n    details:\n      new: 1\n      start: 0\n      text: \"  \"\n"
    ), "{document}");
    assert!(document.contains(
        "  - type: whitespace-added\n    scope: \"src/both.rs:1\"\n    details:\n      new: 1\n      start: 14\n      text: \" \"\n"
    ), "{document}");
    assert!(document.contains(
        "  - type: whitespace-added\n    scope: \"src/mixed.rs:1\"\n    details:\n      new: 1\n      start: 0\n      text: \"    \"\n"
    ), "{document}");
    assert!(
        document.contains("type: constant-changed\n    scope: \"src/mixed.rs:1\"\n"),
        "{document}"
    );

    tree.apply("edited", &document).unwrap();
    assert_eq!(
        tree.read("edited/src/indent.rs"),
        b"fn main() {\n    let value = 1;\n}\n"
    );
    assert_eq!(tree.read("edited/src/inside.rs"), b"let  value = 1;\n");
    assert_eq!(tree.read("edited/src/tab.rs"), b"let \tvalue = 1;\n");
    assert_eq!(
        tree.read("edited/src/cafe.rs"),
        "let café  = 1;\n".as_bytes()
    );
    assert_eq!(tree.read("edited/src/quote.rs"), b"let name = \"a  b\";\n");
    assert_eq!(
        tree.read("edited/src/outdent.rs"),
        b"fn main() {\nlet value = 1;\n}\n"
    );
    assert_eq!(tree.read("edited/src/untab.rs"), b"let value = 1;\n");
    assert_eq!(
        tree.read("edited/indent.py"),
        b"def main():\n        x = 1\n"
    );
    assert_eq!(tree.read("edited/notes.txt"), b"hello \n");
    assert_eq!(tree.read("edited/src/blank.rs"), b"fn main() {\n\t\n}\n");
    assert_eq!(tree.read("edited/src/both.rs"), b"  let value = 1; \n");
    assert_eq!(tree.read("edited/src/mixed.rs"), b"    let value = 2;\n");
}
