//! Tests of how the Go sample is classified.

use std::path::Path;

#[test]
fn classifies_the_go_sample() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let go = semdiff::compare_sources(
        &semdiff::StdFileSystem::new(),
        manifest.join("TestCode/v1/go").to_str().unwrap(),
        manifest.join("TestCode/v2/go").to_str().unwrap(),
    )
    .unwrap();

    assert!(go.contains(
        "  - type: identifier-renamed\n    scope: \"src\"\n    details:\n      oldname: \"fibonacci\"\n      newname: \"fib\"\n"
    ), "{go}");
    assert!(go.contains(
        "  - type: line-added\n    scope: \"src/main.go\"\n    details:\n      old: 26\n      lines: +1\n      new: 26\n      text: \"// Print Fibonacci numbers.\"\n      isComment: true\n"
    ), "{go}");
    assert!(go.contains(
        "  - type: word-changed\n    scope: \"src/main.go:50\"\n    details:\n      new: 50\n      originaltext: \"zero\"\n      updatedtext: \"one\"\n      inComment: true\n"
    ), "{go}");
    assert!(go.contains(
        "  - type: word-changed\n    scope: \"src/main.go:59\"\n    details:\n      new: 59\n      originaltext: \"Old\"\n      updatedtext: \"New\"\n      inComment: true\n"
    ), "{go}");
    assert!(go.contains(
        "  - type: word-changed\n    scope: \"src/main.go:60\"\n    details:\n      new: 60\n      originaltext: \"Old\"\n      updatedtext: \"New\"\n      inComment: true\n"
    ), "{go}");
    assert!(go.contains(
        "  - type: whitespace-added\n    scope: \"src/main.go:66\"\n    details:\n      new: 66\n      start: 0\n      text: \"    \"\n"
    ), "{go}");
    assert!(go.contains(
        "  - type: whitespace-added\n    scope: \"src/main.go:70\"\n    details:\n      new: 70\n      start: 18\n      text: \" \"\n"
    ), "{go}");
    assert!(go.contains(
        "  - type: whitespace-added\n    scope: \"src/main.go:73\"\n    details:\n      new: 73\n      start: 0\n      text: \"    \"\n"
    ), "{go}");
    assert!(go.contains(
        "  - type: whitespace-removed\n    scope: \"src/main.go:77\"\n    details:\n      new: 77\n      start: 0\n      count: 4\n"
    ), "{go}");
    assert!(go.contains(
        "  - type: line-added\n    scope: \"src/main.go\"\n    details:\n      old: 81\n      lines: +1\n      new: 81\n      text: \"\"\n      isWhitespace: true\n"
    ), "{go}");
    assert!(go.contains(
        "  - type: constant-changed\n    scope: \"src/main.go:111\"\n    details:\n      new: 112\n      oldvalue: \"10\"\n      newvalue: \"20\"\n"
    ), "{go}");
    assert!(go.contains(
        "  - type: named-block-added\n    scope: \"src/main.go\"\n    details:\n      old: 82\n      lines: +3\n      new: 83\n      text: \"func shifted(n int) int {\\n    return n + 1\\n}\"\n      category: \"function\"\n      name: \"shifted\"\n"
    ), "{go}");
    assert!(go.contains(
        "  - type: named-block-added\n    scope: \"src/main.go\"\n    details:\n      old: 84\n      lines: +3\n      new: 88\n      text: \"type Step struct {\\n    by int\\n}\"\n      category: \"structure\"\n      name: \"Step\"\n"
    ), "{go}");
    assert!(go.contains(
        "  - type: named-block-added\n    scope: \"src/main.go[Count]\"\n    details:\n      old: 90\n      lines: +3\n      new: 97\n      text: \"func (count Count) step() int {\\n    return count.by\\n}\"\n      category: \"method\"\n      name: \"step\"\n"
    ), "{go}");
    assert!(go.contains(
        "  - type: named-block-removed\n    scope: \"src/main.go\"\n    details:\n      old: 92\n      lines: -3\n      new: 102\n      text: \"func dropped(n int) int {\\n    return n - 1\\n}\"\n      category: \"function\"\n      name: \"dropped\"\n"
    ), "{go}");
    assert!(go.contains(
        "  - type: named-block-removed\n    scope: \"src/main.go\"\n    details:\n      old: 97\n      lines: -3\n      new: 104\n      text: \"type Gone struct {\\n    gone int\\n}\"\n      category: \"structure\"\n      name: \"Gone\"\n"
    ), "{go}");
    assert!(go.contains(
        "  - type: named-block-removed\n    scope: \"src/main.go[Total]\"\n    details:\n      old: 106\n      lines: -3\n      new: 110\n      text: \"func (total Total) undo() int {\\n    return total.left\\n}\"\n      category: \"method\"\n      name: \"undo\"\n"
    ), "{go}");
    assert!(go.contains(
        "  - type: named-block-added\n    scope: \"src/main.go\"\n    details:\n      old: 114\n      lines: +5\n      new: 115\n      text: \"func spaced(n int) int {\\n    value := n\\n\\n    return value + 1\\n}\"\n      category: \"function\"\n      name: \"spaced\"\n"
    ), "{go}");
    assert!(go.contains(
        "  - type: named-block-added\n    scope: \"src/main.go\"\n    details:\n      old: 115\n      lines: +5\n      new: 121\n      text: \"func noted(n int) int {\\n    value := n\\n    // note\\n    return value + 1\\n}\"\n      category: \"function\"\n      name: \"noted\"\n"
    ), "{go}");
    assert!(go.contains(
        "  - type: named-block-added\n    scope: \"src/main.go\"\n    details:\n      old: 116\n      lines: +6\n      new: 127\n      text: \"func outer() int {\\n    type Inner struct {\\n        value int\\n    }\\n    return 0\\n}\"\n      category: \"function\"\n      name: \"outer\"\n"
    ), "{go}");
    assert!(go.contains(
        "  - type: named-block-added\n    scope: \"src/main.go\"\n    details:\n      old: 117\n      lines: +3\n      new: 134\n      text: \"func one() int {\\n    return 1\\n}\"\n      category: \"function\"\n      name: \"one\"\n  - type: line-added\n    scope: \"src/main.go\"\n    details:\n      old: 117\n      lines: +1\n      new: 137\n      text: \"\"\n      isWhitespace: true\n  - type: named-block-added\n    scope: \"src/main.go\"\n    details:\n      old: 117\n      lines: +3\n      new: 138\n      text: \"func two() int {\\n    return 2\\n}\"\n      category: \"function\"\n      name: \"two\"\n"
    ), "{go}");
    assert!(go.contains(
        "  - type: named-block-removed\n    scope: \"src/main.go\"\n    details:\n      old: 119\n      lines: -5\n      new: 143\n      text: \"func gapped(n int) int {\\n    value := n\\n\\n    return value - 1\\n}\"\n      category: \"function\"\n      name: \"gapped\"\n"
    ), "{go}");
    assert!(go.contains(
        "  - type: import-moved\n    scope: \"src/main.go:126\"\n    details:\n      new: 145\n      oldPath: \"old/pkg/item\"\n      newPath: \"new/place/item\"\n"
    ), "{go}");
    assert!(go.contains(
        "  - type: expression-changed\n    scope: \"src/main.go:130\"\n    details:\n      new: 149\n      oldtext: \"item\"\n      newtext: \"item + \\\"!\\\"\"\n"
    ), "{go}");
    assert!(!go.contains("name: \"Inner\""), "{go}");
}
