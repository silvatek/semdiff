//! Tests of reading named blocks in source.

use crate::filesystem::Tree;
use std::path::Path;

#[test]
fn records_named_blocks_in_the_samples() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let rust = semdiff::compare_sources(
        &semdiff::StdFileSystem::new(),
        manifest.join("TestCode/v1/rust").to_str().unwrap(),
        manifest.join("TestCode/v2/rust").to_str().unwrap(),
    )
    .unwrap();
    let python = semdiff::compare_sources(
        &semdiff::StdFileSystem::new(),
        manifest.join("TestCode/v1/python").to_str().unwrap(),
        manifest.join("TestCode/v2/python").to_str().unwrap(),
    )
    .unwrap();

    assert!(rust.contains(
        "  - type: constant-changed\n    scope: \"src/main.rs:111\"\n    details:\n      originalValue: \"10\"\n      updated: 112\n      updatedValue: \"20\"\n"
    ), "{rust}");
    assert!(rust.contains(
        "  - type: named-block-added\n    scope: \"src/main.rs\"\n    details:\n      category: \"function\"\n      lines: +3\n      name: \"shifted\"\n      original: 78\n      text: \"fn shifted(n: u32) -> u64 {\\n    n + 1\\n}\"\n      updated: 79\n"
    ), "{rust}");
    assert!(rust.contains(
        "  - type: named-block-added\n    scope: \"src/main.rs\"\n    details:\n      category: \"structure\"\n      lines: +3\n      name: \"Step\"\n      original: 80\n      text: \"struct Step {\\n    by: u32,\\n}\"\n      updated: 84\n"
    ), "{rust}");
    assert!(rust.contains(
        "  - type: named-block-added\n    scope: \"src/main.rs[Count]\"\n    details:\n      category: \"method\"\n      lines: +3\n      name: \"step\"\n      original: 87\n      text: \"    fn step(&self) -> u32 {\\n        self.by\\n    }\"\n      updated: 94\n"
    ), "{rust}");
    assert!(python.contains(
        "  - type: constant-changed\n    scope: \"src/main.py:97\"\n    details:\n      originalValue: \"10\"\n      updated: 98\n      updatedValue: \"20\"\n"
    ), "{python}");
    assert!(python.contains(
        "  - type: named-block-added\n    scope: \"src/main.py\"\n    details:\n      category: \"function\"\n      lines: +2\n      name: \"shifted\"\n      original: 75\n      text: \"def shifted(n):\\n    return n + 1\"\n      updated: 76\n"
    ), "{python}");
    assert!(python.contains(
        "  - type: named-block-added\n    scope: \"src/main.py\"\n    details:\n      category: \"class\"\n      lines: +2\n      name: \"Step\"\n      original: 77\n      text: \"class Step:\\n    by = 1\"\n      updated: 80\n"
    ), "{python}");
    assert!(python.contains(
        "  - type: named-block-added\n    scope: \"src/main.py[Count]\"\n    details:\n      category: \"method\"\n      lines: +2\n      name: \"step\"\n      original: 81\n      text: \"    def step(self):\\n        return self.by\"\n      updated: 86\n"
    ), "{python}");
    assert!(rust.contains(
        "  - type: named-block-removed\n    scope: \"src/main.rs\"\n    details:\n      category: \"function\"\n      lines: -3\n      name: \"dropped\"\n      original: 90\n      text: \"fn dropped(n: u32) -> u64 {\\n    n - 1\\n}\"\n      updated: 100\n"
    ), "{rust}");
    assert!(rust.contains(
        "  - type: named-block-removed\n    scope: \"src/main.rs\"\n    details:\n      category: \"structure\"\n      lines: -3\n      name: \"Gone\"\n      original: 95\n      text: \"struct Gone {\\n    gone: u32,\\n}\"\n      updated: 102\n"
    ), "{rust}");
    assert!(rust.contains(
        "  - type: named-block-removed\n    scope: \"src/main.rs[Total]\"\n    details:\n      category: \"method\"\n      lines: -3\n      name: \"undo\"\n      original: 105\n      text: \"    fn undo(&self) -> u32 {\\n        self.left\\n    }\"\n      updated: 109\n"
    ), "{rust}");
    assert!(python.contains(
        "  - type: named-block-removed\n    scope: \"src/main.py\"\n    details:\n      category: \"function\"\n      lines: -2\n      name: \"dropped\"\n      original: 83\n      text: \"def dropped(n):\\n    return n - 1\"\n      updated: 90\n"
    ), "{python}");
    assert!(python.contains(
        "  - type: named-block-removed\n    scope: \"src/main.py\"\n    details:\n      category: \"class\"\n      lines: -2\n      name: \"Gone\"\n      original: 87\n      text: \"class Gone:\\n    gone = 2\"\n      updated: 92\n"
    ), "{python}");
    assert!(python.contains(
        "  - type: named-block-removed\n    scope: \"src/main.py[Total]\"\n    details:\n      category: \"method\"\n      lines: -2\n      name: \"undo\"\n      original: 93\n      text: \"    def undo(self):\\n        return self.left\"\n      updated: 96\n"
    ), "{python}");
    assert!(rust.contains(
        "  - type: named-block-added\n    scope: \"src/main.rs\"\n    details:\n      category: \"function\"\n      lines: +5\n      name: \"spaced\"\n      original: 114\n      text: \"fn spaced(n: u32) -> u64 {\\n    let value = n;\\n\\n    value + 1\\n}\"\n      updated: 115\n"
    ), "{rust}");
    assert!(rust.contains(
        "  - type: named-block-added\n    scope: \"src/main.rs\"\n    details:\n      category: \"function\"\n      lines: +5\n      name: \"noted\"\n      original: 115\n      text: \"fn noted(n: u32) -> u64 {\\n    let value = n;\\n    // note\\n    value + 1\\n}\"\n      updated: 121\n"
    ), "{rust}");
    assert!(rust.contains(
        "  - type: named-block-added\n    scope: \"src/main.rs\"\n    details:\n      category: \"function\"\n      lines: +3\n      name: \"outer\"\n      original: 116\n      text: \"fn outer() {\\n    fn inner() {}\\n}\"\n      updated: 127\n"
    ), "{rust}");
    assert!(rust.contains(
        "  - type: named-block-added\n    scope: \"src/main.rs\"\n    details:\n      category: \"function\"\n      lines: +1\n      name: \"one\"\n      original: 117\n      text: \"fn one() {}\"\n      updated: 131\n  - type: line-added\n    scope: \"src/main.rs\"\n    details:\n      isWhitespace: true\n      lines: +1\n      original: 117\n      text: \"\"\n      updated: 132\n  - type: named-block-added\n    scope: \"src/main.rs\"\n    details:\n      category: \"function\"\n      lines: +1\n      name: \"two\"\n      original: 117\n      text: \"fn two() {}\"\n      updated: 133\n"
    ), "{rust}");
    assert!(rust.contains(
        "  - type: named-block-added\n    scope: \"src/main.rs\"\n    details:\n      category: \"function\"\n      lines: +2\n      name: \"checked\"\n      original: 118\n      text: \"#[test]\\nfn checked() {}\"\n      updated: 135\n"
    ), "{rust}");
    assert!(rust.contains(
        "  - type: named-block-removed\n    scope: \"src/main.rs\"\n    details:\n      category: \"function\"\n      lines: -5\n      name: \"gapped\"\n      original: 119\n      text: \"fn gapped(n: u32) -> u64 {\\n    let value = n;\\n\\n    value - 1\\n}\"\n      updated: 138\n"
    ), "{rust}");
    assert!(rust.contains(
        "  - type: named-block-added\n    scope: \"src/main.rs\"\n    details:\n      category: \"function\"\n      lines: +3\n      name: \"derived\"\n      original: 133\n      text: \"#[derive(Debug)]\\n#[cfg(test)]\\nfn derived() {}\"\n      updated: 147\n"
    ), "{rust}");
    assert!(rust.contains(
        "  - type: named-block-removed\n    scope: \"src/main.rs\"\n    details:\n      category: \"function\"\n      lines: -2\n      name: \"retired\"\n      original: 134\n      text: \"#[ignore]\\nfn retired() {}\"\n      updated: 151\n"
    ), "{rust}");
    assert!(!rust.contains("name: \"inner\""), "{rust}");
    assert!(python.contains(
        "  - type: named-block-added\n    scope: \"src/main.py\"\n    details:\n      category: \"function\"\n      lines: +4\n      name: \"spaced\"\n      original: 100\n      text: \"def spaced(n):\\n    value = n\\n\\n    return value + 1\"\n      updated: 101\n"
    ), "{python}");
    assert!(python.contains(
        "  - type: named-block-added\n    scope: \"src/main.py\"\n    details:\n      category: \"function\"\n      lines: +4\n      name: \"noted\"\n      original: 101\n      text: \"def noted(n):\\n    value = n\\n    # note\\n    return value + 1\"\n      updated: 106\n"
    ), "{python}");
    assert!(python.contains(
        "  - type: named-block-added\n    scope: \"src/main.py\"\n    details:\n      category: \"function\"\n      lines: +4\n      name: \"outer\"\n      original: 102\n      text: \"def outer():\\n    def inner():\\n        return 1\\n    return 0\"\n      updated: 111\n"
    ), "{python}");
    assert!(python.contains(
        "  - type: named-block-added\n    scope: \"src/main.py\"\n    details:\n      category: \"function\"\n      lines: +2\n      name: \"one\"\n      original: 103\n      text: \"def one():\\n    return 1\"\n      updated: 116\n  - type: line-added\n    scope: \"src/main.py\"\n    details:\n      isWhitespace: true\n      lines: +1\n      original: 103\n      text: \"\"\n      updated: 118\n  - type: named-block-added\n    scope: \"src/main.py\"\n    details:\n      category: \"function\"\n      lines: +2\n      name: \"two\"\n      original: 103\n      text: \"def two():\\n    return 2\"\n      updated: 119\n"
    ), "{python}");
    assert!(python.contains(
        "  - type: named-block-added\n    scope: \"src/main.py\"\n    details:\n      category: \"function\"\n      lines: +3\n      name: \"marked\"\n      original: 104\n      text: \"@checked\\ndef marked():\\n    return 1\"\n      updated: 122\n"
    ), "{python}");
    assert!(python.contains(
        "  - type: named-block-removed\n    scope: \"src/main.py\"\n    details:\n      category: \"function\"\n      lines: -4\n      name: \"gapped\"\n      original: 105\n      text: \"def gapped(n):\\n    value = n\\n\\n    return value - 1\"\n      updated: 126\n"
    ), "{python}");
    assert!(python.contains(
        "  - type: named-block-added\n    scope: \"src/main.py\"\n    details:\n      category: \"function\"\n      lines: +3\n      name: \"wrapped\"\n      original: 117\n      text: \"@wrap(item)\\ndef wrapped():\\n    return 7\"\n      updated: 134\n"
    ), "{python}");
    assert!(python.contains(
        "  - type: named-block-removed\n    scope: \"src/main.py\"\n    details:\n      category: \"function\"\n      lines: -3\n      name: \"retired\"\n      original: 118\n      text: \"@retired\\ndef retired():\\n    return 9\"\n      updated: 138\n"
    ), "{python}");
    assert!(python.contains(
        "  - type: named-block-added\n    scope: \"src/main.py\"\n    details:\n      category: \"function\"\n      lines: +2\n      name: \"ready\"\n      original: 122\n      text: \"async def ready():\\n    return 7\"\n      updated: 139\n"
    ), "{python}");
    assert!(python.contains(
        "  - type: named-block-removed\n    scope: \"src/main.py\"\n    details:\n      category: \"function\"\n      lines: -2\n      name: \"paused\"\n      original: 123\n      text: \"async def paused():\\n    return 9\"\n      updated: 142\n"
    ), "{python}");
    assert!(python.contains(
        "  - type: named-block-added\n    scope: \"src/main.py[Holder]\"\n    details:\n      category: \"method\"\n      lines: +2\n      name: \"fetch\"\n      original: 128\n      text: \"    async def fetch(self):\\n        return 1\"\n      updated: 145\n"
    ), "{python}");
    assert!(python.contains(
        "  - type: named-block-added\n    scope: \"src/main.py\"\n    details:\n      category: \"function\"\n      lines: +3\n      name: \"fetched\"\n      original: 129\n      text: \"@wrap(item)\\nasync def fetched():\\n    return 7\"\n      updated: 148\n"
    ), "{python}");
    assert!(!python.contains("name: \"inner\""), "{python}");
}

#[test]
fn successive_functions_are_named_blocks_and_a_blank_inside_one_stays_inside() {
    let tree = Tree::new();
    tree.write("left/src/pair.rs", "fn kept() {}\n");
    tree.write(
        "right/src/pair.rs",
        "fn kept() {}\nfn one() {}\nfn two() {}\n",
    );
    tree.write("left/src/split.rs", "fn kept() {}\n");
    tree.write(
        "right/src/split.rs",
        "fn kept() {}\nfn added() {\n    let value = 1;\n\n    let more = 2;\n}\n",
    );
    tree.write("left/pair.py", "x = 0\n");
    tree.write(
        "right/pair.py",
        "x = 0\ndef one():\n    return 1\n\ndef two():\n    return 2\n",
    );

    let document = tree.compare("left", "right");

    assert!(
        document.contains(
            "type: named-block-added\n    scope: \"src/pair.rs\"\n    details:\n      category: \"function\"\n      lines: +1\n      name: \"one\"\n      original: 2\n      text: \"fn one() {}\"\n      updated: 2\n"
        ),
        "{document}"
    );
    assert!(
        document.contains(
            "type: named-block-added\n    scope: \"src/pair.rs\"\n    details:\n      category: \"function\"\n      lines: +1\n      name: \"two\"\n      original: 2\n      text: \"fn two() {}\"\n      updated: 3\n"
        ),
        "{document}"
    );
    assert!(
        document.contains(
            "type: named-block-added\n    scope: \"src/split.rs\"\n    details:\n      category: \"function\"\n      lines: +5\n      name: \"added\"\n      original: 2\n      text: \"fn added() {\\n    let value = 1;\\n\\n    let more = 2;\\n}\"\n      updated: 2\n"
        ),
        "{document}"
    );
    assert!(
        document.contains(
            "type: named-block-added\n    scope: \"pair.py\"\n    details:\n      category: \"function\"\n      lines: +2\n      name: \"one\"\n      original: 2\n      text: \"def one():\\n    return 1\"\n      updated: 2\n"
        ),
        "{document}"
    );
    assert!(
        document.contains(
            "type: named-block-added\n    scope: \"pair.py\"\n    details:\n      category: \"function\"\n      lines: +2\n      name: \"two\"\n      original: 2\n      text: \"def two():\\n    return 2\"\n      updated: 5\n"
        ),
        "{document}"
    );
}

#[test]
fn records_a_method_added_inside_a_type() {
    let tree = Tree::new();
    tree.write("left/src/types.rs", "impl Foo {\n}\n");
    tree.write("right/src/types.rs", "impl Foo {\n    fn added() {}\n}\n");
    tree.write(
        "left/src/nested.rs",
        "fn outer() {\n    let value = 1;\n}\n",
    );
    tree.write(
        "right/src/nested.rs",
        "fn outer() {\n    fn added() {}\n    let value = 1;\n}\n",
    );
    tree.write("left/types.py", "class Foo:\n    x = 1\n");
    tree.write(
        "right/types.py",
        "class Foo:\n    x = 1\n    def added(self):\n        return 1\n",
    );
    tree.write("left/nested.py", "def outer():\n    return 0\n");
    tree.write(
        "right/nested.py",
        "def outer():\n    def added():\n        return 1\n    return 0\n",
    );

    let document = tree.compare("left", "right");

    assert!(
        document.contains(
            "type: named-block-added\n    scope: \"src/types.rs[Foo]\"\n    details:\n      category: \"method\"\n      lines: +1\n      name: \"added\"\n      original: 2\n      text: \"    fn added() {}\"\n      updated: 2\n"
        ),
        "{document}"
    );
    assert!(
        document.contains(
            "type: named-block-added\n    scope: \"src/nested.rs\"\n    details:\n      category: \"function\"\n      lines: +1\n      name: \"added\"\n      original: 2\n      text: \"    fn added() {}\"\n      updated: 2\n"
        ),
        "{document}"
    );
    assert!(
        document.contains(
            "type: named-block-added\n    scope: \"types.py[Foo]\"\n    details:\n      category: \"method\"\n      lines: +2\n      name: \"added\"\n      original: 3\n      text: \"    def added(self):\\n        return 1\"\n      updated: 3\n"
        ),
        "{document}"
    );
    assert!(
        document.contains(
            "type: named-block-added\n    scope: \"nested.py\"\n    details:\n      category: \"function\"\n      lines: +2\n      name: \"added\"\n      original: 2\n      text: \"    def added():\\n        return 1\"\n      updated: 2\n"
        ),
        "{document}"
    );
}

#[test]
fn records_an_added_rust_function_as_a_named_block() {
    let tree = Tree::new();
    tree.write("left/src/add.rs", "fn kept() {}\n");
    tree.write(
        "right/src/add.rs",
        "fn kept() {}\nfn added() {\n    let value = 1;\n}\n",
    );
    tree.write("edited/src/add.rs", "fn kept() {}\n");
    tree.write("left/src/note.rs", "fn kept() {}\n");
    tree.write("right/src/note.rs", "fn kept() {}\nlet value = 1;\n");
    tree.write("edited/src/note.rs", "fn kept() {}\n");
    tree.write("left/calc.py", "def kept():\n    return 1\n");
    tree.write(
        "right/calc.py",
        "def kept():\n    return 1\ndef added():\n    return 2\n",
    );
    tree.write("edited/calc.py", "def kept():\n    return 1\n");

    let document = tree.compare("left", "right");

    assert!(document.contains(
        "  - type: named-block-added\n    scope: \"src/add.rs\"\n    details:\n      category: \"function\"\n      lines: +3\n      name: \"added\"\n      original: 2\n      text: \"fn added() {\\n    let value = 1;\\n}\"\n      updated: 2\n"
    ), "{document}");
    assert!(
        !document.contains("type: line-added\n    scope: \"src/add.rs\""),
        "{document}"
    );
    assert!(document.contains(
        "  - type: line-added\n    scope: \"src/note.rs\"\n    details:\n      lines: +1\n      original: 2\n      text: \"let value = 1;\"\n      updated: 2\n"
    ), "{document}");
    assert!(document.contains(
        "  - type: named-block-added\n    scope: \"calc.py\"\n    details:\n      category: \"function\"\n      lines: +2\n      name: \"added\"\n      original: 3\n      text: \"def added():\\n    return 2\"\n      updated: 3\n"
    ), "{document}");
    assert!(
        !document.contains("type: line-added\n    scope: \"calc.py\""),
        "{document}"
    );

    tree.apply("edited", &document).unwrap();
    assert_eq!(
        tree.read("edited/src/add.rs"),
        b"fn kept() {}\nfn added() {\n    let value = 1;\n}\n"
    );
    assert_eq!(
        tree.read("edited/src/note.rs"),
        b"fn kept() {}\nlet value = 1;\n"
    );
    assert_eq!(
        tree.read("edited/calc.py"),
        b"def kept():\n    return 1\ndef added():\n    return 2\n"
    );
}

#[test]
fn records_a_removed_named_block() {
    let tree = Tree::new();
    tree.write(
        "left/src/drop.rs",
        "fn kept() {}\nfn dropped() {\n    let value = 1;\n}\n",
    );
    tree.write("right/src/drop.rs", "fn kept() {}\n");
    tree.write(
        "edited/src/drop.rs",
        "fn kept() {}\nfn dropped() {\n    let value = 1;\n}\n",
    );
    tree.write("left/src/note.rs", "fn kept() {}\nlet value = 1;\n");
    tree.write("right/src/note.rs", "fn kept() {}\n");
    tree.write("edited/src/note.rs", "fn kept() {}\nlet value = 1;\n");
    tree.write(
        "left/calc.py",
        "def kept():\n    return 1\ndef dropped():\n    return 2\n",
    );
    tree.write("right/calc.py", "def kept():\n    return 1\n");
    tree.write(
        "edited/calc.py",
        "def kept():\n    return 1\ndef dropped():\n    return 2\n",
    );
    tree.write("left/src/types.rs", "impl Foo {\n    fn dropped() {}\n}\n");
    tree.write("right/src/types.rs", "impl Foo {\n}\n");
    tree.write(
        "edited/src/types.rs",
        "impl Foo {\n    fn dropped() {}\n}\n",
    );
    tree.write(
        "left/types.py",
        "class Foo:\n    x = 1\n    def dropped(self):\n        return 1\n",
    );
    tree.write("right/types.py", "class Foo:\n    x = 1\n");
    tree.write(
        "edited/types.py",
        "class Foo:\n    x = 1\n    def dropped(self):\n        return 1\n",
    );

    let document = tree.compare("left", "right");

    assert!(document.contains(
        "  - type: named-block-removed\n    scope: \"src/drop.rs\"\n    details:\n      category: \"function\"\n      lines: -3\n      name: \"dropped\"\n      original: 2\n      text: \"fn dropped() {\\n    let value = 1;\\n}\"\n      updated: 2\n"
    ), "{document}");
    assert!(
        !document.contains("type: line-removed\n    scope: \"src/drop.rs\""),
        "{document}"
    );
    assert!(document.contains(
        "  - type: line-removed\n    scope: \"src/note.rs\"\n    details:\n      lines: -1\n      original: 2\n      text: \"let value = 1;\"\n      updated: 2\n"
    ), "{document}");
    assert!(document.contains(
        "  - type: named-block-removed\n    scope: \"calc.py\"\n    details:\n      category: \"function\"\n      lines: -2\n      name: \"dropped\"\n      original: 3\n      text: \"def dropped():\\n    return 2\"\n      updated: 3\n"
    ), "{document}");
    assert!(document.contains(
        "  - type: named-block-removed\n    scope: \"src/types.rs[Foo]\"\n    details:\n      category: \"method\"\n      lines: -1\n      name: \"dropped\"\n      original: 2\n      text: \"    fn dropped() {}\"\n      updated: 2\n"
    ), "{document}");
    assert!(document.contains(
        "  - type: named-block-removed\n    scope: \"types.py[Foo]\"\n    details:\n      category: \"method\"\n      lines: -2\n      name: \"dropped\"\n      original: 3\n      text: \"    def dropped(self):\\n        return 1\"\n      updated: 3\n"
    ), "{document}");

    tree.apply("edited", &document).unwrap();
    assert_eq!(tree.read("edited/src/drop.rs"), b"fn kept() {}\n");
    assert_eq!(tree.read("edited/src/note.rs"), b"fn kept() {}\n");
    assert_eq!(tree.read("edited/calc.py"), b"def kept():\n    return 1\n");
    assert_eq!(tree.read("edited/src/types.rs"), b"impl Foo {\n}\n");
    assert_eq!(tree.read("edited/types.py"), b"class Foo:\n    x = 1\n");
}

#[test]
fn records_an_async_def_as_a_named_block() {
    let tree = Tree::new();
    tree.write("left/added.py", "x = 1\n");
    tree.write(
        "right/added.py",
        "x = 1\nasync def ready():\n    return 7\n",
    );
    tree.write("edited/added.py", "x = 1\n");
    tree.write(
        "left/dropped.py",
        "x = 1\nasync def paused():\n    return 9\n",
    );
    tree.write("right/dropped.py", "x = 1\n");
    tree.write(
        "edited/dropped.py",
        "x = 1\nasync def paused():\n    return 9\n",
    );
    tree.write("left/types.py", "class Foo:\n    x = 1\n");
    tree.write(
        "right/types.py",
        "class Foo:\n    x = 1\n    async def fetch(self):\n        return 1\n",
    );
    tree.write("edited/types.py", "class Foo:\n    x = 1\n");
    tree.write(
        "left/nested.py",
        "class Foo:\n    async def outer(self):\n        return 0\n",
    );
    tree.write(
        "right/nested.py",
        "class Foo:\n    async def outer(self):\n        async def inner():\n            return 1\n        return 0\n",
    );
    tree.write(
        "edited/nested.py",
        "class Foo:\n    async def outer(self):\n        return 0\n",
    );
    tree.write("left/decorated.py", "x = 1\n");
    tree.write(
        "right/decorated.py",
        "x = 1\n@wrap(item)\nasync def wrapped():\n    return 7\n",
    );
    tree.write("edited/decorated.py", "x = 1\n");
    tree.write("left/plain.py", "x = 1\n");
    tree.write(
        "right/plain.py",
        "x = 1\nasync for item in source:\n    read(item)\nasync with closing():\n    pass\n",
    );
    tree.write("edited/plain.py", "x = 1\n");

    let document = tree.compare("left", "right");

    assert!(document.contains(
        "  - type: named-block-added\n    scope: \"added.py\"\n    details:\n      category: \"function\"\n      lines: +2\n      name: \"ready\"\n      original: 2\n      text: \"async def ready():\\n    return 7\"\n      updated: 2\n"
    ), "{document}");
    assert!(document.contains(
        "  - type: named-block-removed\n    scope: \"dropped.py\"\n    details:\n      category: \"function\"\n      lines: -2\n      name: \"paused\"\n      original: 2\n      text: \"async def paused():\\n    return 9\"\n      updated: 2\n"
    ), "{document}");
    assert!(document.contains(
        "  - type: named-block-added\n    scope: \"types.py[Foo]\"\n    details:\n      category: \"method\"\n      lines: +2\n      name: \"fetch\"\n      original: 3\n      text: \"    async def fetch(self):\\n        return 1\"\n      updated: 3\n"
    ), "{document}");
    assert!(document.contains(
        "  - type: named-block-added\n    scope: \"nested.py\"\n    details:\n      category: \"function\"\n      lines: +2\n      name: \"inner\"\n      original: 3\n      text: \"        async def inner():\\n            return 1\"\n      updated: 3\n"
    ), "{document}");
    assert!(
        !document.contains("scope: \"nested.py[Foo]\""),
        "{document}"
    );
    assert!(document.contains(
        "  - type: named-block-added\n    scope: \"decorated.py\"\n    details:\n      category: \"function\"\n      lines: +3\n      name: \"wrapped\"\n      original: 2\n      text: \"@wrap(item)\\nasync def wrapped():\\n    return 7\"\n      updated: 2\n"
    ), "{document}");
    assert!(document.contains(
        "  - type: line-added\n    scope: \"plain.py\"\n    details:\n      lines: +4\n      original: 2\n      text: \"async for item in source:\\n    read(item)\\nasync with closing():\\n    pass\"\n      updated: 2\n"
    ), "{document}");
    assert!(
        !document.contains("type: named-block-added\n    scope: \"plain.py\""),
        "{document}"
    );

    tree.apply("edited", &document).unwrap();
    assert_eq!(
        tree.read("edited/added.py"),
        b"x = 1\nasync def ready():\n    return 7\n"
    );
    assert_eq!(tree.read("edited/dropped.py"), b"x = 1\n");
}
