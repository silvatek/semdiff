//! Tests of identifying and classifying a changed constant.

use crate::filesystem::Tree;
#[test]
fn repeated_constants_name_their_characters() {
    let tree = Tree::new();
    let before = "fn main() {\n    let café = 1 + 2;\n    let n = 1 + x;\n    let only = 7;\n}\n";
    let after = "fn main() {\n    let café = 3 + 4;\n    let n = 2 + y;\n    let only = 8;\n}\n";
    tree.write("left/src/main.rs", before);
    tree.write("right/src/main.rs", after);
    tree.write("edited/src/main.rs", before);

    let document = tree.compare("left", "right");

    assert!(
        document.contains(
            "  - type: constant-changed\n    scope: \"src/main.rs:2(15-16)\"\n    details:\n      originalValue: \"1\"\n      updated: 2\n      updatedValue: \"3\"\n"
        ),
        "{document}"
    );
    assert!(
        document.contains(
            "  - type: constant-changed\n    scope: \"src/main.rs:2(19-20)\"\n    details:\n      originalValue: \"2\"\n      updated: 2\n      updatedValue: \"4\"\n"
        ),
        "{document}"
    );
    assert!(
        document.contains("type: constant-changed\n    scope: \"src/main.rs:3\"\n"),
        "{document}"
    );
    assert!(
        document.contains("type: identifier-renamed\n    scope: \"src/main.rs:3\"\n"),
        "{document}"
    );
    assert!(
        document.contains("type: constant-changed\n    scope: \"src/main.rs:4\"\n"),
        "{document}"
    );
    assert!(!document.contains("src/main.rs:3("), "{document}");
    assert!(!document.contains("src/main.rs:4("), "{document}");

    tree.apply("edited", &document).unwrap();
    assert_eq!(tree.read("edited/src/main.rs"), after.as_bytes());
}
