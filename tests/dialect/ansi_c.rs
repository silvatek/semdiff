//! Tests of how the ANSI C sample is classified.

use std::path::Path;

#[test]
fn classifies_the_c_sample() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let c = semdiff::compare_sources(
        &semdiff::StdFileSystem::new(),
        manifest.join("TestCode/v1/c").to_str().unwrap(),
        manifest.join("TestCode/v2/c").to_str().unwrap(),
    )
    .unwrap();

    assert!(c.contains(
        "  - type: identifier-renamed\n    scope: \"src\"\n    details:\n      oldname: \"fibonacci\"\n      newname: \"fib\"\n"
    ), "{c}");
    assert!(c.contains(
        "  - type: line-added\n    scope: \"src/main.c\"\n    details:\n      old: 28\n      lines: +1\n      new: 28\n      text: \"// Print Fibonacci numbers.\"\n      isComment: true\n"
    ), "{c}");
    assert!(c.contains(
        "  - type: word-changed\n    scope: \"src/main.c:50\"\n    details:\n      new: 50\n      originaltext: \"zero\"\n      updatedtext: \"one\"\n      inComment: true\n"
    ), "{c}");
    assert!(c.contains(
        "  - type: word-changed\n    scope: \"src/main.c:59\"\n    details:\n      new: 59\n      originaltext: \"Old\"\n      updatedtext: \"New\"\n      inComment: true\n"
    ), "{c}");
    assert!(c.contains(
        "  - type: word-changed\n    scope: \"src/main.c:60\"\n    details:\n      new: 60\n      originaltext: \"Old\"\n      updatedtext: \"New\"\n      inComment: true\n"
    ), "{c}");
    assert!(c.contains(
        "  - type: whitespace-added\n    scope: \"src/main.c:66\"\n    details:\n      new: 66\n      start: 0\n      text: \"    \"\n"
    ), "{c}");
    assert!(c.contains(
        "  - type: whitespace-added\n    scope: \"src/main.c:70\"\n    details:\n      new: 70\n      start: 17\n      text: \" \"\n"
    ), "{c}");
    assert!(c.contains(
        "  - type: whitespace-added\n    scope: \"src/main.c:73\"\n    details:\n      new: 73\n      start: 0\n      text: \"    \"\n"
    ), "{c}");
    assert!(c.contains(
        "  - type: whitespace-removed\n    scope: \"src/main.c:77\"\n    details:\n      new: 77\n      start: 0\n      count: 4\n"
    ), "{c}");
    assert!(c.contains(
        "  - type: line-added\n    scope: \"src/main.c\"\n    details:\n      old: 81\n      lines: +1\n      new: 81\n      text: \"\"\n      isWhitespace: true\n"
    ), "{c}");
    assert!(c.contains(
        "  - type: constant-changed\n    scope: \"src/main.c:96\"\n    details:\n      new: 97\n      oldvalue: \"10\"\n      newvalue: \"20\"\n"
    ), "{c}");
    assert!(c.contains(
        "  - type: named-block-added\n    scope: \"src/main.c\"\n    details:\n      old: 82\n      lines: +3\n      new: 83\n      text: \"int shifted(int n) {\\n    return n + 1;\\n}\"\n      category: \"function\"\n      name: \"shifted\"\n"
    ), "{c}");
    assert!(c.contains(
        "  - type: named-block-added\n    scope: \"src/main.c\"\n    details:\n      old: 84\n      lines: +3\n      new: 88\n      text: \"struct Step {\\n    int by;\\n};\"\n      category: \"structure\"\n      name: \"Step\"\n"
    ), "{c}");
    assert!(c.contains(
        "  - type: named-block-removed\n    scope: \"src/main.c\"\n    details:\n      old: 86\n      lines: -3\n      new: 93\n      text: \"int dropped(int n) {\\n    return n - 1;\\n}\"\n      category: \"function\"\n      name: \"dropped\"\n"
    ), "{c}");
    assert!(c.contains(
        "  - type: named-block-removed\n    scope: \"src/main.c\"\n    details:\n      old: 91\n      lines: -3\n      new: 95\n      text: \"struct Gone {\\n    int gone;\\n};\"\n      category: \"structure\"\n      name: \"Gone\"\n"
    ), "{c}");
    assert!(c.contains(
        "  - type: named-block-added\n    scope: \"src/main.c\"\n    details:\n      old: 99\n      lines: +5\n      new: 100\n      text: \"int spaced(int n) {\\n    int value = n;\\n\\n    return value + 1;\\n}\"\n      category: \"function\"\n      name: \"spaced\"\n"
    ), "{c}");
    assert!(c.contains(
        "  - type: named-block-added\n    scope: \"src/main.c\"\n    details:\n      old: 100\n      lines: +5\n      new: 106\n      text: \"int noted(int n) {\\n    int value = n;\\n    // note\\n    return value + 1;\\n}\"\n      category: \"function\"\n      name: \"noted\"\n"
    ), "{c}");
    assert!(c.contains(
        "  - type: named-block-added\n    scope: \"src/main.c\"\n    details:\n      old: 101\n      lines: +1\n      new: 112\n      text: \"int one(void) { return 1; }\"\n      category: \"function\"\n      name: \"one\"\n  - type: line-added\n    scope: \"src/main.c\"\n    details:\n      old: 101\n      lines: +1\n      new: 113\n      text: \"\"\n      isWhitespace: true\n  - type: named-block-added\n    scope: \"src/main.c\"\n    details:\n      old: 101\n      lines: +1\n      new: 114\n      text: \"int two(void) { return 2; }\"\n      category: \"function\"\n      name: \"two\"\n"
    ), "{c}");
    assert!(c.contains(
        "  - type: named-block-removed\n    scope: \"src/main.c\"\n    details:\n      old: 102\n      lines: -5\n      new: 116\n      text: \"int gapped(int n) {\\n    int value = n;\\n\\n    return value - 1;\\n}\"\n      category: \"function\"\n      name: \"gapped\"\n"
    ), "{c}");
    assert!(c.contains(
        "  - type: named-block-added\n    scope: \"src/main.c\"\n    details:\n      old: 108\n      lines: +1\n      new: 117\n      text: \"static struct Held { int held; };\"\n      category: \"structure\"\n      name: \"Held\"\n"
    ), "{c}");
    assert!(c.contains(
        "  - type: named-block-removed\n    scope: \"src/main.c\"\n    details:\n      old: 109\n      lines: -1\n      new: 119\n      text: \"extern struct Away { int away; };\"\n      category: \"structure\"\n      name: \"Away\"\n"
    ), "{c}");
    assert!(c.contains(
        "  - type: named-block-added\n    scope: \"src/main.c\"\n    details:\n      old: 111\n      lines: +1\n      new: 120\n      text: \"struct Plain { int plain; }\"\n      category: \"structure\"\n      name: \"Plain\"\n"
    ), "{c}");
    assert!(c.contains(
        "  - type: named-block-added\n    scope: \"src/main.c\"\n    details:\n      old: 112\n      lines: +1\n      new: 122\n      text: \"int closed(void) { return 1; };\"\n      category: \"function\"\n      name: \"closed\"\n"
    ), "{c}");
}
