//! Tests of identifying and classifying a changed constant.

use crate::filesystem::Tree;

#[test]
fn records_an_integer_constant_change() {
    let tree = Tree::new();
    let before = "fn main() {\n    let n = 1;\n    let s = \"1\";\n    // 1\n}\n";
    let after = "fn main() {\n    let n = 42;\n    let s = \"2\";\n    // 2\n}\n";
    tree.write("left/src/main.rs", before);
    tree.write("right/src/main.rs", after);
    tree.write("edited/src/main.rs", before);

    let document = tree.compare("left", "right");

    assert!(document.contains(
        "  - type: constant-changed\n    scope: \"src/main.rs:2\"\n    details:\n      new: 2\n      oldvalue: \"1\"\n      newvalue: \"42\"\n"
    ));
    assert!(document.contains(
        "  - type: word-changed\n    scope: \"src/main.rs:3\"\n    details:\n      new: 3\n      originaltext: \"1\"\n      updatedtext: \"2\"\n      inString: true\n"
    ));
    assert!(document.contains(
        "  - type: word-changed\n    scope: \"src/main.rs:4\"\n    details:\n      new: 4\n      originaltext: \"1\"\n      updatedtext: \"2\"\n      inComment: true\n"
    ));

    tree.apply("edited", &document).unwrap();
    assert_eq!(tree.read("edited/src/main.rs"), after.as_bytes());
}

#[test]
fn records_a_boolean_constant_change() {
    let tree = Tree::new();
    let rust_before = "fn main() {\n    let n = true;\n    let s = \"true\";\n    // true\n}\n";
    let rust_after = "fn main() {\n    let n = false;\n    let s = \"false\";\n    // false\n}\n";
    let python_before = "flag = True\n";
    let python_after = "flag = False\n";
    let c_before = "int flag = true;\n";
    let c_after = "int flag = false;\n";
    tree.write("left/src/main.rs", rust_before);
    tree.write("right/src/main.rs", rust_after);
    tree.write("edited/src/main.rs", rust_before);
    tree.write("left/calc.py", python_before);
    tree.write("right/calc.py", python_after);
    tree.write("edited/calc.py", python_before);
    tree.write("left/src/main.c", c_before);
    tree.write("right/src/main.c", c_after);
    tree.write("edited/src/main.c", c_before);

    let document = tree.compare("left", "right");

    assert!(document.contains(
        "  - type: constant-changed\n    scope: \"src/main.rs:2\"\n    details:\n      new: 2\n      oldvalue: \"true\"\n      newvalue: \"false\"\n"
    ));
    assert!(document.contains(
        "  - type: word-changed\n    scope: \"src/main.rs:3\"\n    details:\n      new: 3\n      originaltext: \"true\"\n      updatedtext: \"false\"\n      inString: true\n"
    ));
    assert!(document.contains(
        "  - type: word-changed\n    scope: \"src/main.rs:4\"\n    details:\n      new: 4\n      originaltext: \"true\"\n      updatedtext: \"false\"\n      inComment: true\n"
    ));
    assert!(document.contains(
        "  - type: constant-changed\n    scope: \"calc.py:1\"\n    details:\n      new: 1\n      oldvalue: \"True\"\n      newvalue: \"False\"\n"
    ));
    assert!(document.contains(
        "  - type: identifier-renamed\n    scope: \"src/main.c:1\"\n    details:\n      new: 1\n      oldname: \"true\"\n      newname: \"false\"\n"
    ));

    tree.apply("edited", &document).unwrap();
    assert_eq!(tree.read("edited/src/main.rs"), rust_after.as_bytes());
    assert_eq!(tree.read("edited/calc.py"), python_after.as_bytes());
    assert_eq!(tree.read("edited/src/main.c"), c_after.as_bytes());
}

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
            "  - type: constant-changed\n    scope: \"src/main.rs:2(15-16)\"\n    details:\n      new: 2\n      oldvalue: \"1\"\n      newvalue: \"3\"\n"
        ),
        "{document}"
    );
    assert!(
        document.contains(
            "  - type: constant-changed\n    scope: \"src/main.rs:2(19-20)\"\n    details:\n      new: 2\n      oldvalue: \"2\"\n      newvalue: \"4\"\n"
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
