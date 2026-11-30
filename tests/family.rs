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
        "  - type: constant-changed\n    scope: \"src/main.rs:111\"\n    details:\n      new: 112\n      oldvalue: \"10\"\n      newvalue: \"20\"\n      occurrence: 1\n"
    ), "{rust}");
    assert!(rust.contains(
        "  - type: named-block-added\n    scope: \"src/main.rs\"\n    details:\n      old: 78\n      lines: +3\n      new: 79\n      text: \"fn shifted(n: u32) -> u64 {\\n    n + 1\\n}\"\n      category: \"function\"\n      name: \"shifted\"\n"
    ), "{rust}");
    assert!(rust.contains(
        "  - type: named-block-added\n    scope: \"src/main.rs\"\n    details:\n      old: 80\n      lines: +3\n      new: 84\n      text: \"struct Step {\\n    by: u32,\\n}\"\n      category: \"structure\"\n      name: \"Step\"\n"
    ), "{rust}");
    assert!(rust.contains(
        "  - type: named-block-added\n    scope: \"src/main.rs[Count]\"\n    details:\n      old: 87\n      lines: +3\n      new: 94\n      text: \"    fn step(&self) -> u32 {\\n        self.by\\n    }\"\n      category: \"method\"\n      name: \"step\"\n"
    ), "{rust}");
    assert!(python.contains(
        "  - type: constant-changed\n    scope: \"src/main.py:97\"\n    details:\n      new: 98\n      oldvalue: \"10\"\n      newvalue: \"20\"\n      occurrence: 1\n"
    ), "{python}");
    assert!(python.contains(
        "  - type: named-block-added\n    scope: \"src/main.py\"\n    details:\n      old: 75\n      lines: +2\n      new: 76\n      text: \"def shifted(n):\\n    return n + 1\"\n      category: \"function\"\n      name: \"shifted\"\n"
    ), "{python}");
    assert!(python.contains(
        "  - type: named-block-added\n    scope: \"src/main.py\"\n    details:\n      old: 77\n      lines: +2\n      new: 80\n      text: \"class Step:\\n    by = 1\"\n      category: \"class\"\n      name: \"Step\"\n"
    ), "{python}");
    assert!(python.contains(
        "  - type: named-block-added\n    scope: \"src/main.py[Count]\"\n    details:\n      old: 81\n      lines: +2\n      new: 86\n      text: \"    def step(self):\\n        return self.by\"\n      category: \"method\"\n      name: \"step\"\n"
    ), "{python}");
    assert!(rust.contains(
        "  - type: named-block-removed\n    scope: \"src/main.rs\"\n    details:\n      old: 90\n      lines: -3\n      new: 100\n      text: \"fn dropped(n: u32) -> u64 {\\n    n - 1\\n}\"\n      category: \"function\"\n      name: \"dropped\"\n"
    ), "{rust}");
    assert!(rust.contains(
        "  - type: named-block-removed\n    scope: \"src/main.rs\"\n    details:\n      old: 95\n      lines: -3\n      new: 102\n      text: \"struct Gone {\\n    gone: u32,\\n}\"\n      category: \"structure\"\n      name: \"Gone\"\n"
    ), "{rust}");
    assert!(rust.contains(
        "  - type: named-block-removed\n    scope: \"src/main.rs[Total]\"\n    details:\n      old: 105\n      lines: -3\n      new: 109\n      text: \"    fn undo(&self) -> u32 {\\n        self.left\\n    }\"\n      category: \"method\"\n      name: \"undo\"\n"
    ), "{rust}");
    assert!(python.contains(
        "  - type: named-block-removed\n    scope: \"src/main.py\"\n    details:\n      old: 83\n      lines: -2\n      new: 90\n      text: \"def dropped(n):\\n    return n - 1\"\n      category: \"function\"\n      name: \"dropped\"\n"
    ), "{python}");
    assert!(python.contains(
        "  - type: named-block-removed\n    scope: \"src/main.py\"\n    details:\n      old: 87\n      lines: -2\n      new: 92\n      text: \"class Gone:\\n    gone = 2\"\n      category: \"class\"\n      name: \"Gone\"\n"
    ), "{python}");
    assert!(python.contains(
        "  - type: named-block-removed\n    scope: \"src/main.py[Total]\"\n    details:\n      old: 93\n      lines: -2\n      new: 96\n      text: \"    def undo(self):\\n        return self.left\"\n      category: \"method\"\n      name: \"undo\"\n"
    ), "{python}");
    assert!(rust.contains(
        "  - type: named-block-added\n    scope: \"src/main.rs\"\n    details:\n      old: 114\n      lines: +5\n      new: 115\n      text: \"fn spaced(n: u32) -> u64 {\\n    let value = n;\\n\\n    value + 1\\n}\"\n      category: \"function\"\n      name: \"spaced\"\n"
    ), "{rust}");
    assert!(rust.contains(
        "  - type: named-block-added\n    scope: \"src/main.rs\"\n    details:\n      old: 115\n      lines: +5\n      new: 121\n      text: \"fn noted(n: u32) -> u64 {\\n    let value = n;\\n    // note\\n    value + 1\\n}\"\n      category: \"function\"\n      name: \"noted\"\n"
    ), "{rust}");
    assert!(rust.contains(
        "  - type: named-block-added\n    scope: \"src/main.rs\"\n    details:\n      old: 116\n      lines: +3\n      new: 127\n      text: \"fn outer() {\\n    fn inner() {}\\n}\"\n      category: \"function\"\n      name: \"outer\"\n"
    ), "{rust}");
    assert!(rust.contains(
        "  - type: named-block-added\n    scope: \"src/main.rs\"\n    details:\n      old: 117\n      lines: +1\n      new: 131\n      text: \"fn one() {}\"\n      category: \"function\"\n      name: \"one\"\n  - type: line-added\n    scope: \"src/main.rs\"\n    details:\n      old: 117\n      lines: +1\n      new: 132\n      text: \"\"\n      isWhitespace: true\n  - type: named-block-added\n    scope: \"src/main.rs\"\n    details:\n      old: 117\n      lines: +1\n      new: 133\n      text: \"fn two() {}\"\n      category: \"function\"\n      name: \"two\"\n"
    ), "{rust}");
    assert!(rust.contains(
        "  - type: named-block-added\n    scope: \"src/main.rs\"\n    details:\n      old: 118\n      lines: +2\n      new: 135\n      text: \"#[test]\\nfn checked() {}\"\n      category: \"function\"\n      name: \"checked\"\n"
    ), "{rust}");
    assert!(rust.contains(
        "  - type: named-block-removed\n    scope: \"src/main.rs\"\n    details:\n      old: 119\n      lines: -5\n      new: 138\n      text: \"fn gapped(n: u32) -> u64 {\\n    let value = n;\\n\\n    value - 1\\n}\"\n      category: \"function\"\n      name: \"gapped\"\n"
    ), "{rust}");
    assert!(rust.contains(
        "  - type: named-block-added\n    scope: \"src/main.rs\"\n    details:\n      old: 133\n      lines: +3\n      new: 147\n      text: \"#[derive(Debug)]\\n#[cfg(test)]\\nfn derived() {}\"\n      category: \"function\"\n      name: \"derived\"\n"
    ), "{rust}");
    assert!(rust.contains(
        "  - type: named-block-removed\n    scope: \"src/main.rs\"\n    details:\n      old: 134\n      lines: -2\n      new: 151\n      text: \"#[ignore]\\nfn retired() {}\"\n      category: \"function\"\n      name: \"retired\"\n"
    ), "{rust}");
    assert!(!rust.contains("name: \"inner\""), "{rust}");
    assert!(python.contains(
        "  - type: named-block-added\n    scope: \"src/main.py\"\n    details:\n      old: 100\n      lines: +4\n      new: 101\n      text: \"def spaced(n):\\n    value = n\\n\\n    return value + 1\"\n      category: \"function\"\n      name: \"spaced\"\n"
    ), "{python}");
    assert!(python.contains(
        "  - type: named-block-added\n    scope: \"src/main.py\"\n    details:\n      old: 101\n      lines: +4\n      new: 106\n      text: \"def noted(n):\\n    value = n\\n    # note\\n    return value + 1\"\n      category: \"function\"\n      name: \"noted\"\n"
    ), "{python}");
    assert!(python.contains(
        "  - type: named-block-added\n    scope: \"src/main.py\"\n    details:\n      old: 102\n      lines: +4\n      new: 111\n      text: \"def outer():\\n    def inner():\\n        return 1\\n    return 0\"\n      category: \"function\"\n      name: \"outer\"\n"
    ), "{python}");
    assert!(python.contains(
        "  - type: named-block-added\n    scope: \"src/main.py\"\n    details:\n      old: 103\n      lines: +2\n      new: 116\n      text: \"def one():\\n    return 1\"\n      category: \"function\"\n      name: \"one\"\n  - type: line-added\n    scope: \"src/main.py\"\n    details:\n      old: 103\n      lines: +1\n      new: 118\n      text: \"\"\n      isWhitespace: true\n  - type: named-block-added\n    scope: \"src/main.py\"\n    details:\n      old: 103\n      lines: +2\n      new: 119\n      text: \"def two():\\n    return 2\"\n      category: \"function\"\n      name: \"two\"\n"
    ), "{python}");
    assert!(python.contains(
        "  - type: named-block-added\n    scope: \"src/main.py\"\n    details:\n      old: 104\n      lines: +3\n      new: 122\n      text: \"@checked\\ndef marked():\\n    return 1\"\n      category: \"function\"\n      name: \"marked\"\n"
    ), "{python}");
    assert!(python.contains(
        "  - type: named-block-removed\n    scope: \"src/main.py\"\n    details:\n      old: 105\n      lines: -4\n      new: 126\n      text: \"def gapped(n):\\n    value = n\\n\\n    return value - 1\"\n      category: \"function\"\n      name: \"gapped\"\n"
    ), "{python}");
    assert!(python.contains(
        "  - type: named-block-added\n    scope: \"src/main.py\"\n    details:\n      old: 117\n      lines: +3\n      new: 134\n      text: \"@wrap(item)\\ndef wrapped():\\n    return 7\"\n      category: \"function\"\n      name: \"wrapped\"\n"
    ), "{python}");
    assert!(python.contains(
        "  - type: named-block-removed\n    scope: \"src/main.py\"\n    details:\n      old: 118\n      lines: -3\n      new: 138\n      text: \"@retired\\ndef retired():\\n    return 9\"\n      category: \"function\"\n      name: \"retired\"\n"
    ), "{python}");
    assert!(python.contains(
        "  - type: named-block-added\n    scope: \"src/main.py\"\n    details:\n      old: 122\n      lines: +2\n      new: 139\n      text: \"async def ready():\\n    return 7\"\n      category: \"function\"\n      name: \"ready\"\n"
    ), "{python}");
    assert!(python.contains(
        "  - type: named-block-removed\n    scope: \"src/main.py\"\n    details:\n      old: 123\n      lines: -2\n      new: 142\n      text: \"async def paused():\\n    return 9\"\n      category: \"function\"\n      name: \"paused\"\n"
    ), "{python}");
    assert!(python.contains(
        "  - type: named-block-added\n    scope: \"src/main.py[Holder]\"\n    details:\n      old: 128\n      lines: +2\n      new: 145\n      text: \"    async def fetch(self):\\n        return 1\"\n      category: \"method\"\n      name: \"fetch\"\n"
    ), "{python}");
    assert!(python.contains(
        "  - type: named-block-added\n    scope: \"src/main.py\"\n    details:\n      old: 129\n      lines: +3\n      new: 148\n      text: \"@wrap(item)\\nasync def fetched():\\n    return 7\"\n      category: \"function\"\n      name: \"fetched\"\n"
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
            "type: named-block-added\n    scope: \"src/pair.rs\"\n    details:\n      old: 2\n      lines: +1\n      new: 2\n      text: \"fn one() {}\"\n      category: \"function\"\n      name: \"one\"\n"
        ),
        "{document}"
    );
    assert!(
        document.contains(
            "type: named-block-added\n    scope: \"src/pair.rs\"\n    details:\n      old: 2\n      lines: +1\n      new: 3\n      text: \"fn two() {}\"\n      category: \"function\"\n      name: \"two\"\n"
        ),
        "{document}"
    );
    assert!(
        document.contains(
            "type: named-block-added\n    scope: \"src/split.rs\"\n    details:\n      old: 2\n      lines: +5\n      new: 2\n      text: \"fn added() {\\n    let value = 1;\\n\\n    let more = 2;\\n}\"\n      category: \"function\"\n      name: \"added\"\n"
        ),
        "{document}"
    );
    assert!(
        document.contains(
            "type: named-block-added\n    scope: \"pair.py\"\n    details:\n      old: 2\n      lines: +2\n      new: 2\n      text: \"def one():\\n    return 1\"\n      category: \"function\"\n      name: \"one\"\n"
        ),
        "{document}"
    );
    assert!(
        document.contains(
            "type: named-block-added\n    scope: \"pair.py\"\n    details:\n      old: 2\n      lines: +2\n      new: 5\n      text: \"def two():\\n    return 2\"\n      category: \"function\"\n      name: \"two\"\n"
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
            "type: named-block-added\n    scope: \"src/types.rs[Foo]\"\n    details:\n      old: 2\n      lines: +1\n      new: 2\n      text: \"    fn added() {}\"\n      category: \"method\"\n      name: \"added\"\n"
        ),
        "{document}"
    );
    assert!(
        document.contains(
            "type: named-block-added\n    scope: \"src/nested.rs\"\n    details:\n      old: 2\n      lines: +1\n      new: 2\n      text: \"    fn added() {}\"\n      category: \"function\"\n      name: \"added\"\n"
        ),
        "{document}"
    );
    assert!(
        document.contains(
            "type: named-block-added\n    scope: \"types.py[Foo]\"\n    details:\n      old: 3\n      lines: +2\n      new: 3\n      text: \"    def added(self):\\n        return 1\"\n      category: \"method\"\n      name: \"added\"\n"
        ),
        "{document}"
    );
    assert!(
        document.contains(
            "type: named-block-added\n    scope: \"nested.py\"\n    details:\n      old: 2\n      lines: +2\n      new: 2\n      text: \"    def added():\\n        return 1\"\n      category: \"function\"\n      name: \"added\"\n"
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
        "  - type: named-block-added\n    scope: \"src/add.rs\"\n    details:\n      old: 2\n      lines: +3\n      new: 2\n      text: \"fn added() {\\n    let value = 1;\\n}\"\n      category: \"function\"\n      name: \"added\"\n"
    ), "{document}");
    assert!(
        !document.contains("type: line-added\n    scope: \"src/add.rs\""),
        "{document}"
    );
    assert!(document.contains(
        "  - type: line-added\n    scope: \"src/note.rs\"\n    details:\n      old: 2\n      lines: +1\n      new: 2\n      text: \"let value = 1;\"\n"
    ), "{document}");
    assert!(document.contains(
        "  - type: named-block-added\n    scope: \"calc.py\"\n    details:\n      old: 3\n      lines: +2\n      new: 3\n      text: \"def added():\\n    return 2\"\n      category: \"function\"\n      name: \"added\"\n"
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
        "  - type: named-block-removed\n    scope: \"src/drop.rs\"\n    details:\n      old: 2\n      lines: -3\n      new: 2\n      text: \"fn dropped() {\\n    let value = 1;\\n}\"\n      category: \"function\"\n      name: \"dropped\"\n"
    ), "{document}");
    assert!(
        !document.contains("type: line-removed\n    scope: \"src/drop.rs\""),
        "{document}"
    );
    assert!(document.contains(
        "  - type: line-removed\n    scope: \"src/note.rs\"\n    details:\n      old: 2\n      lines: -1\n      new: 2\n      text: \"let value = 1;\"\n"
    ), "{document}");
    assert!(document.contains(
        "  - type: named-block-removed\n    scope: \"calc.py\"\n    details:\n      old: 3\n      lines: -2\n      new: 3\n      text: \"def dropped():\\n    return 2\"\n      category: \"function\"\n      name: \"dropped\"\n"
    ), "{document}");
    assert!(document.contains(
        "  - type: named-block-removed\n    scope: \"src/types.rs[Foo]\"\n    details:\n      old: 2\n      lines: -1\n      new: 2\n      text: \"    fn dropped() {}\"\n      category: \"method\"\n      name: \"dropped\"\n"
    ), "{document}");
    assert!(document.contains(
        "  - type: named-block-removed\n    scope: \"types.py[Foo]\"\n    details:\n      old: 3\n      lines: -2\n      new: 3\n      text: \"    def dropped(self):\\n        return 1\"\n      category: \"method\"\n      name: \"dropped\"\n"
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
        "  - type: named-block-added\n    scope: \"added.py\"\n    details:\n      old: 2\n      lines: +2\n      new: 2\n      text: \"async def ready():\\n    return 7\"\n      category: \"function\"\n      name: \"ready\"\n"
    ), "{document}");
    assert!(document.contains(
        "  - type: named-block-removed\n    scope: \"dropped.py\"\n    details:\n      old: 2\n      lines: -2\n      new: 2\n      text: \"async def paused():\\n    return 9\"\n      category: \"function\"\n      name: \"paused\"\n"
    ), "{document}");
    assert!(document.contains(
        "  - type: named-block-added\n    scope: \"types.py[Foo]\"\n    details:\n      old: 3\n      lines: +2\n      new: 3\n      text: \"    async def fetch(self):\\n        return 1\"\n      category: \"method\"\n      name: \"fetch\"\n"
    ), "{document}");
    assert!(document.contains(
        "  - type: named-block-added\n    scope: \"nested.py\"\n    details:\n      old: 3\n      lines: +2\n      new: 3\n      text: \"        async def inner():\\n            return 1\"\n      category: \"function\"\n      name: \"inner\"\n"
    ), "{document}");
    assert!(
        !document.contains("scope: \"nested.py[Foo]\""),
        "{document}"
    );
    assert!(document.contains(
        "  - type: named-block-added\n    scope: \"decorated.py\"\n    details:\n      old: 2\n      lines: +3\n      new: 2\n      text: \"@wrap(item)\\nasync def wrapped():\\n    return 7\"\n      category: \"function\"\n      name: \"wrapped\"\n"
    ), "{document}");
    assert!(document.contains(
        "  - type: line-added\n    scope: \"plain.py\"\n    details:\n      old: 2\n      lines: +4\n      new: 2\n      text: \"async for item in source:\\n    read(item)\\nasync with closing():\\n    pass\"\n"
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
