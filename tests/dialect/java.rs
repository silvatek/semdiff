//! Tests of how the Java sample is classified.

use std::path::Path;

#[test]
fn classifies_the_java_sample() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let java = semdiff::compare_sources(
        &semdiff::StdFileSystem::new(),
        manifest.join("TestCode/v1/java").to_str().unwrap(),
        manifest.join("TestCode/v2/java").to_str().unwrap(),
    )
    .unwrap();

    assert!(java.contains(
        "  - type: identifier-renamed\n    scope: \"src\"\n    details:\n      oldname: \"fibonacci\"\n      newname: \"fib\"\n"
    ), "{java}");
    assert!(java.contains(
        "  - type: line-added\n    scope: \"src/Main.java\"\n    details:\n      old: 19\n      lines: +1\n      new: 19\n      text: \"    // Print Fibonacci numbers.\"\n      isComment: true\n"
    ), "{java}");
    assert!(java.contains(
        "  - type: word-changed\n    scope: \"src/Main.java:47\"\n    details:\n      new: 47\n      originaltext: \"zero\"\n      updatedtext: \"one\"\n      inComment: true\n"
    ), "{java}");
    assert!(java.contains(
        "  - type: word-changed\n    scope: \"src/Main.java:56\"\n    details:\n      new: 56\n      originaltext: \"Old\"\n      updatedtext: \"New\"\n      inComment: true\n"
    ), "{java}");
    assert!(java.contains(
        "  - type: word-changed\n    scope: \"src/Main.java:57\"\n    details:\n      new: 57\n      originaltext: \"Old\"\n      updatedtext: \"New\"\n      inComment: true\n"
    ), "{java}");
    assert!(java.contains(
        "  - type: whitespace-added\n    scope: \"src/Main.java:63\"\n    details:\n      new: 63\n      start: 0\n      text: \"    \"\n"
    ), "{java}");
    assert!(java.contains(
        "  - type: whitespace-added\n    scope: \"src/Main.java:67\"\n    details:\n      new: 67\n      start: 28\n      text: \" \"\n"
    ), "{java}");
    assert!(java.contains(
        "  - type: whitespace-added\n    scope: \"src/Main.java:70\"\n    details:\n      new: 70\n      start: 0\n      text: \"    \"\n"
    ), "{java}");
    assert!(java.contains(
        "  - type: whitespace-removed\n    scope: \"src/Main.java:74\"\n    details:\n      new: 74\n      start: 0\n      count: 4\n"
    ), "{java}");
    assert!(java.contains(
        "  - type: line-added\n    scope: \"src/Main.java\"\n    details:\n      old: 78\n      lines: +1\n      new: 78\n      text: \"\"\n      isWhitespace: true\n"
    ), "{java}");
    assert!(java.contains(
        "  - type: constant-changed\n    scope: \"src/Main.java:106\"\n    details:\n      new: 107\n      oldvalue: \"10\"\n      newvalue: \"20\"\n"
    ), "{java}");
    assert!(java.contains(
        "  - type: named-block-added\n    scope: \"src/Main.java[Main]\"\n    details:\n      old: 79\n      lines: +3\n      new: 80\n      text: \"    static int shifted(int n) {\\n        return n + 1;\\n    }\"\n      category: \"method\"\n      name: \"shifted\"\n"
    ), "{java}");
    assert!(java.contains(
        "  - type: named-block-added\n    scope: \"src/Main.java\"\n    details:\n      old: 81\n      lines: +3\n      new: 85\n      text: \"    static class Step {\\n        int by = 1;\\n    }\"\n      category: \"class\"\n      name: \"Step\"\n"
    ), "{java}");
    assert!(java.contains(
        "  - type: named-block-added\n    scope: \"src/Main.java[Count]\"\n    details:\n      old: 85\n      lines: +3\n      new: 92\n      text: \"        int step() {\\n            return this.by;\\n        }\"\n      category: \"method\"\n      name: \"step\"\n"
    ), "{java}");
    assert!(java.contains(
        "  - type: named-block-removed\n    scope: \"src/Main.java[Main]\"\n    details:\n      old: 88\n      lines: -3\n      new: 98\n      text: \"    static int dropped(int n) {\\n        return n - 1;\\n    }\"\n      category: \"method\"\n      name: \"dropped\"\n"
    ), "{java}");
    assert!(java.contains(
        "  - type: named-block-removed\n    scope: \"src/Main.java\"\n    details:\n      old: 93\n      lines: -3\n      new: 100\n      text: \"    static class Gone {\\n        int gone = 2;\\n    }\"\n      category: \"class\"\n      name: \"Gone\"\n"
    ), "{java}");
    assert!(java.contains(
        "  - type: named-block-removed\n    scope: \"src/Main.java[Total]\"\n    details:\n      old: 100\n      lines: -3\n      new: 104\n      text: \"        int undo() {\\n            return this.left;\\n        }\"\n      category: \"method\"\n      name: \"undo\"\n"
    ), "{java}");
    assert!(java.contains(
        "  - type: named-block-added\n    scope: \"src/Main.java[Main]\"\n    details:\n      old: 109\n      lines: +5\n      new: 110\n      text: \"    static int spaced(int n) {\\n        int value = n;\\n\\n        return value + 1;\\n    }\"\n      category: \"method\"\n      name: \"spaced\"\n"
    ), "{java}");
    assert!(java.contains(
        "  - type: named-block-added\n    scope: \"src/Main.java[Main]\"\n    details:\n      old: 110\n      lines: +5\n      new: 116\n      text: \"    static int noted(int n) {\\n        int value = n;\\n        // note\\n        return value + 1;\\n    }\"\n      category: \"method\"\n      name: \"noted\"\n"
    ), "{java}");
    assert!(java.contains(
        "  - type: named-block-added\n    scope: \"src/Main.java[Main]\"\n    details:\n      old: 111\n      lines: +8\n      new: 122\n      text: \"    static int outer() {\\n        class Inner {\\n            int value() {\\n                return 1;\\n            }\\n        }\\n        return 0;\\n    }\"\n      category: \"method\"\n      name: \"outer\"\n"
    ), "{java}");
    assert!(java.contains(
        "  - type: named-block-added\n    scope: \"src/Main.java[Main]\"\n    details:\n      old: 112\n      lines: +3\n      new: 131\n      text: \"    static int one() {\\n        return 1;\\n    }\"\n      category: \"method\"\n      name: \"one\"\n  - type: line-added\n    scope: \"src/Main.java\"\n    details:\n      old: 112\n      lines: +1\n      new: 134\n      text: \"\"\n      isWhitespace: true\n  - type: named-block-added\n    scope: \"src/Main.java[Main]\"\n    details:\n      old: 112\n      lines: +3\n      new: 135\n      text: \"    static int two() {\\n        return 2;\\n    }\"\n      category: \"method\"\n      name: \"two\"\n"
    ), "{java}");
    assert!(java.contains(
        "  - type: named-block-added\n    scope: \"src/Main.java[Main]\"\n    details:\n      old: 113\n      lines: +4\n      new: 139\n      text: \"    @checked\\n    static int marked() {\\n        return 1;\\n    }\"\n      category: \"method\"\n      name: \"marked\"\n"
    ), "{java}");
    assert!(java.contains(
        "  - type: named-block-removed\n    scope: \"src/Main.java[Main]\"\n    details:\n      old: 114\n      lines: -5\n      new: 144\n      text: \"    static int gapped(int n) {\\n        int value = n;\\n\\n        return value - 1;\\n    }\"\n      category: \"method\"\n      name: \"gapped\"\n"
    ), "{java}");
    assert!(java.contains(
        "  - type: import-moved\n    scope: \"src/Main.java:121\"\n    details:\n      new: 146\n      oldPath: \"old.pkg.Item\"\n      newPath: \"new.place.Item\"\n"
    ), "{java}");
    assert!(java.contains(
        "  - type: expression-changed\n    scope: \"src/Main.java:125\"\n    details:\n      new: 150\n      oldtext: \"item\"\n      newtext: \"item.trim()\"\n"
    ), "{java}");
    assert!(java.contains(
        "  - type: named-block-added\n    scope: \"src/Main.java[Main]\"\n    details:\n      old: 128\n      lines: +4\n      new: 153\n      text: \"    @wrap(item)\\n    static int wrapped() {\\n        return 7;\\n    }\"\n      category: \"method\"\n      name: \"wrapped\"\n"
    ), "{java}");
    assert!(java.contains(
        "  - type: named-block-removed\n    scope: \"src/Main.java[Main]\"\n    details:\n      old: 129\n      lines: -4\n      new: 158\n      text: \"    @retired\\n    static int retired() {\\n        return 9;\\n    }\"\n      category: \"method\"\n      name: \"retired\"\n"
    ), "{java}");
    assert!(!java.contains("name: \"Inner\""), "{java}");
    assert!(!java.contains("name: \"value\""), "{java}");
}
