//! Tests of recording an expression change.

use crate::filesystem::Tree;

#[test]
fn records_an_expression_for_each_dialect() {
    let tree = Tree::new();
    tree.write(
        "left/src/scope.rs",
        "fn main() {\n    let path = \"src/main.rs\".to_string();\n}\n",
    );
    tree.write(
        "right/src/scope.rs",
        "fn main() {\n    let path = Scope::file(\"src/main.rs\");\n}\n",
    );
    tree.write(
        "edited/src/scope.rs",
        "fn main() {\n    let path = \"src/main.rs\".to_string();\n}\n",
    );
    tree.write("left/src/call.rs", "fn main() {\n    return None;\n}\n");
    tree.write(
        "right/src/call.rs",
        "fn main() {\n    return Ok(None);\n}\n",
    );
    tree.write("edited/src/call.rs", "fn main() {\n    return None;\n}\n");
    tree.write(
        "left/src/names.rs",
        "fn main() {\n    path.to_string()\n}\n",
    );
    tree.write("right/src/names.rs", "fn main() {\n    file.clone()\n}\n");
    tree.write(
        "edited/src/names.rs",
        "fn main() {\n    path.to_string()\n}\n",
    );
    tree.write("left/app.py", "def main():\n    value = item\n");
    tree.write("right/app.py", "def main():\n    value = item.strip()\n");
    tree.write("edited/app.py", "def main():\n    value = item\n");
    tree.write(
        "left/src/app.js",
        "function main() {\n    value = item;\n}\n",
    );
    tree.write(
        "right/src/app.js",
        "function main() {\n    value = item.trim();\n}\n",
    );
    tree.write(
        "edited/src/app.js",
        "function main() {\n    value = item;\n}\n",
    );
    tree.write(
        "left/src/main.c",
        "void main(void) {\n    value = item;\n}\n",
    );
    tree.write(
        "right/src/main.c",
        "void main(void) {\n    value = item + 1;\n}\n",
    );
    tree.write(
        "edited/src/main.c",
        "void main(void) {\n    value = item;\n}\n",
    );
    tree.write("left/indent.py", "def main():\n    x = 1\n");
    tree.write("right/indent.py", "def main():\n        x = 1\n");
    tree.write("edited/indent.py", "def main():\n    x = 1\n");

    let document = tree.compare("left", "right");

    assert!(
        document.contains("type: expression-changed\n    scope: \"src/scope.rs:2\"\n"),
        "{document}"
    );
    assert!(document.contains(
        "  - type: expression-changed\n    scope: \"src/call.rs:2(10-11)\"\n    details:\n      new: 2\n      oldtext: \" \"\n      newtext: \" Ok(\"\n      occurrence: 5\n      position: 10\n"
    ), "{document}");
    assert!(document.contains(
        "  - type: expression-changed\n    scope: \"src/call.rs:2(15-16)\"\n    details:\n      new: 2\n      oldtext: \";\"\n      newtext: \");\"\n      occurrence: 1\n      position: 15\n"
    ), "{document}");
    assert!(document.contains(
        "  - type: identifier-renamed\n    scope: \"src/names.rs:2(4-8)\"\n    details:\n      new: 2\n      oldname: \"path\"\n      newname: \"file\"\n"
    ), "{document}");
    assert!(document.contains(
        "  - type: identifier-renamed\n    scope: \"src/names.rs:2(9-18)\"\n    details:\n      new: 2\n      oldname: \"to_string\"\n      newname: \"clone\"\n"
    ), "{document}");
    assert!(
        document.contains("type: expression-changed\n    scope: \"app.py:2\"\n"),
        "{document}"
    );
    assert!(
        document.contains("type: expression-changed\n    scope: \"src/app.js:2\"\n"),
        "{document}"
    );
    assert!(
        document.contains("type: expression-changed\n    scope: \"src/main.c:2\"\n"),
        "{document}"
    );
    assert!(document.contains(
        "  - type: whitespace-added\n    scope: \"indent.py:2\"\n    details:\n      new: 2\n      start: 4\n      text: \"    \"\n"
    ), "{document}");
    assert!(
        !document.contains("scope: \"indent.py:2\"\n    details:\n      new: 2\n      oldtext:"),
        "{document}"
    );

    tree.apply("edited", &document).unwrap();
    assert_eq!(
        tree.read("edited/src/scope.rs"),
        b"fn main() {\n    let path = Scope::file(\"src/main.rs\");\n}\n"
    );
    assert_eq!(
        tree.read("edited/src/call.rs"),
        b"fn main() {\n    return Ok(None);\n}\n"
    );
    assert_eq!(
        tree.read("edited/src/names.rs"),
        b"fn main() {\n    file.clone()\n}\n"
    );
    assert_eq!(
        tree.read("edited/app.py"),
        b"def main():\n    value = item.strip()\n"
    );
    assert_eq!(
        tree.read("edited/src/app.js"),
        b"function main() {\n    value = item.trim();\n}\n"
    );
    assert_eq!(
        tree.read("edited/src/main.c"),
        b"void main(void) {\n    value = item + 1;\n}\n"
    );
    assert_eq!(
        tree.read("edited/indent.py"),
        b"def main():\n        x = 1\n"
    );
}
