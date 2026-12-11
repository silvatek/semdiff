//! Tests of how the JavaScript sample is classified.

use std::path::Path;

#[test]
fn classifies_the_javascript_sample() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let javascript = semdiff::compare_sources(
        &semdiff::StdFileSystem::new(),
        manifest.join("TestCode/v1/javascript").to_str().unwrap(),
        manifest.join("TestCode/v2/javascript").to_str().unwrap(),
    )
    .unwrap();

    assert!(javascript.contains(
        "  - type: identifier-renamed\n    scope: \"src\"\n    details:\n      oldname: \"fibonacci\"\n      newname: \"fib\"\n"
    ), "{javascript}");
    assert!(javascript.contains(
        "  - type: line-added\n    scope: \"src/main.js\"\n    details:\n      old: 18\n      lines: +1\n      new: 18\n      text: \"// Print Fibonacci numbers.\"\n      isComment: true\n"
    ), "{javascript}");
    assert!(javascript.contains(
        "  - type: word-changed\n    scope: \"src/main.js:38\"\n    details:\n      new: 38\n      originaltext: \"zero\"\n      updatedtext: \"one\"\n      inComment: true\n"
    ), "{javascript}");
    assert!(javascript.contains(
        "  - type: word-changed\n    scope: \"src/main.js:47\"\n    details:\n      new: 47\n      originaltext: \"Old\"\n      updatedtext: \"New\"\n      inComment: true\n"
    ), "{javascript}");
    assert!(javascript.contains(
        "  - type: word-changed\n    scope: \"src/main.js:48\"\n    details:\n      new: 48\n      originaltext: \"Old\"\n      updatedtext: \"New\"\n      inComment: true\n"
    ), "{javascript}");
    assert!(javascript.contains(
        "  - type: whitespace-added\n    scope: \"src/main.js:57\"\n    details:\n      new: 57\n      start: 0\n      text: \"    \"\n"
    ), "{javascript}");
    assert!(javascript.contains(
        "  - type: whitespace-added\n    scope: \"src/main.js:61\"\n    details:\n      new: 61\n      start: 19\n      text: \" \"\n"
    ), "{javascript}");
    assert!(javascript.contains(
        "  - type: whitespace-added\n    scope: \"src/main.js:64\"\n    details:\n      new: 64\n      start: 0\n      text: \"    \"\n"
    ), "{javascript}");
    assert!(javascript.contains(
        "  - type: whitespace-removed\n    scope: \"src/main.js:68\"\n    details:\n      new: 68\n      start: 0\n      count: 4\n"
    ), "{javascript}");
    assert!(javascript.contains(
        "  - type: line-added\n    scope: \"src/main.js\"\n    details:\n      old: 72\n      lines: +1\n      new: 72\n      text: \"\"\n      isWhitespace: true\n"
    ), "{javascript}");
    assert!(javascript.contains(
        "  - type: constant-changed\n    scope: \"src/main.js:100\"\n    details:\n      new: 101\n      oldvalue: \"10\"\n      newvalue: \"20\"\n"
    ), "{javascript}");
    assert!(javascript.contains(
        "  - type: named-block-added\n    scope: \"src/main.js\"\n    details:\n      old: 73\n      lines: +3\n      new: 74\n      text: \"function shifted(n) {\\n    return n + 1;\\n}\"\n      category: \"function\"\n      name: \"shifted\"\n"
    ), "{javascript}");
    assert!(javascript.contains(
        "  - type: named-block-added\n    scope: \"src/main.js\"\n    details:\n      old: 75\n      lines: +3\n      new: 79\n      text: \"class Step {\\n    by = 1;\\n}\"\n      category: \"class\"\n      name: \"Step\"\n"
    ), "{javascript}");
    assert!(javascript.contains(
        "  - type: named-block-added\n    scope: \"src/main.js[Count]\"\n    details:\n      old: 79\n      lines: +3\n      new: 86\n      text: \"    step() {\\n        return this.by;\\n    }\"\n      category: \"method\"\n      name: \"step\"\n"
    ), "{javascript}");
    assert!(javascript.contains(
        "  - type: named-block-removed\n    scope: \"src/main.js\"\n    details:\n      old: 82\n      lines: -3\n      new: 92\n      text: \"function dropped(n) {\\n    return n - 1;\\n}\"\n      category: \"function\"\n      name: \"dropped\"\n"
    ), "{javascript}");
    assert!(javascript.contains(
        "  - type: named-block-removed\n    scope: \"src/main.js\"\n    details:\n      old: 87\n      lines: -3\n      new: 94\n      text: \"class Gone {\\n    gone = 2;\\n}\"\n      category: \"class\"\n      name: \"Gone\"\n"
    ), "{javascript}");
    assert!(javascript.contains(
        "  - type: named-block-removed\n    scope: \"src/main.js[Total]\"\n    details:\n      old: 94\n      lines: -3\n      new: 98\n      text: \"    undo() {\\n        return this.left;\\n    }\"\n      category: \"method\"\n      name: \"undo\"\n"
    ), "{javascript}");
    assert!(javascript.contains(
        "  - type: named-block-added\n    scope: \"src/main.js\"\n    details:\n      old: 103\n      lines: +5\n      new: 104\n      text: \"function spaced(n) {\\n    const value = n;\\n\\n    return value + 1;\\n}\"\n      category: \"function\"\n      name: \"spaced\"\n"
    ), "{javascript}");
    assert!(javascript.contains(
        "  - type: named-block-added\n    scope: \"src/main.js\"\n    details:\n      old: 104\n      lines: +5\n      new: 110\n      text: \"function noted(n) {\\n    const value = n;\\n    // note\\n    return value + 1;\\n}\"\n      category: \"function\"\n      name: \"noted\"\n"
    ), "{javascript}");
    assert!(javascript.contains(
        "  - type: named-block-added\n    scope: \"src/main.js\"\n    details:\n      old: 105\n      lines: +6\n      new: 116\n      text: \"function outer() {\\n    function inner() {\\n        return 1;\\n    }\\n    return 0;\\n}\"\n      category: \"function\"\n      name: \"outer\"\n"
    ), "{javascript}");
    assert!(javascript.contains(
        "  - type: named-block-added\n    scope: \"src/main.js\"\n    details:\n      old: 106\n      lines: +1\n      new: 123\n      text: \"function one() { return 1; }\"\n      category: \"function\"\n      name: \"one\"\n  - type: line-added\n    scope: \"src/main.js\"\n    details:\n      old: 106\n      lines: +1\n      new: 124\n      text: \"\"\n      isWhitespace: true\n  - type: named-block-added\n    scope: \"src/main.js\"\n    details:\n      old: 106\n      lines: +1\n      new: 125\n      text: \"function two() { return 2; }\"\n      category: \"function\"\n      name: \"two\"\n"
    ), "{javascript}");
    assert!(javascript.contains(
        "  - type: named-block-added\n    scope: \"src/main.js\"\n    details:\n      old: 107\n      lines: +4\n      new: 127\n      text: \"@checked\\nfunction marked() {\\n    return 1;\\n}\"\n      category: \"function\"\n      name: \"marked\"\n"
    ), "{javascript}");
    assert!(javascript.contains(
        "  - type: named-block-removed\n    scope: \"src/main.js\"\n    details:\n      old: 108\n      lines: -5\n      new: 132\n      text: \"function gapped(n) {\\n    const value = n;\\n\\n    return value - 1;\\n}\"\n      category: \"function\"\n      name: \"gapped\"\n"
    ), "{javascript}");
    assert!(javascript.contains(
        "  - type: named-block-added\n    scope: \"src/main.js\"\n    details:\n      old: 122\n      lines: +2\n      new: 141\n      text: \"@wrap(item)\\nfunction wrapped() { return 7; }\"\n      category: \"function\"\n      name: \"wrapped\"\n"
    ), "{javascript}");
    assert!(javascript.contains(
        "  - type: named-block-removed\n    scope: \"src/main.js\"\n    details:\n      old: 123\n      lines: -2\n      new: 144\n      text: \"@retired\\nfunction retired() { return 9; }\"\n      category: \"function\"\n      name: \"retired\"\n"
    ), "{javascript}");
    assert!(!javascript.contains("name: \"inner\""), "{javascript}");
}
