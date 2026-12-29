//! Tests of recording an import move and merging those records.

use crate::filesystem::Tree;
#[test]
fn merges_import_moves_of_one_import_when_the_gap_does_not_import_it() {
    let tree = Tree::new();
    let before = "\
use old::path::Item;
let keep = 1;
use old::path::Item;
";
    let after = "\
use new::place::Item;
let keep = 1;
use new::place::Item;
";
    tree.write("left/src/main.rs", before);
    tree.write("right/src/main.rs", after);
    tree.write("edited/src/main.rs", before);

    let document = tree.compare("left", "right");

    assert!(document.contains(
        "  - type: import-moved\n    scope: \"src/main.rs:1-3\"\n    details:\n      originalPath: \"old::path::Item\"\n      updatedPath: \"new::place::Item\"\n"
    ), "{document}");
    assert!(!document.contains("scope: \"src/main.rs:1\""), "{document}");
    assert!(!document.contains("scope: \"src/main.rs:3\""), "{document}");

    tree.apply("edited", &document).unwrap();
    assert_eq!(tree.read("edited/src/main.rs"), after.as_bytes());
}

#[test]
fn keeps_import_moves_apart_when_an_import_of_that_name_stays() {
    let tree = Tree::new();
    let before = "\
use old::path::Item; // one
use old::path::Item; // two
use old::path::Item; // three
";
    let after = "\
use new::place::Item; // one
use old::path::Item; // two
use new::place::Item; // three
";
    tree.write("left/src/main.rs", before);
    tree.write("right/src/main.rs", after);
    tree.write("edited/src/main.rs", before);

    let document = tree.compare("left", "right");

    assert!(document.contains(
        "  - type: import-moved\n    scope: \"src/main.rs:1\"\n    details:\n      originalPath: \"old::path::Item\"\n      updated: 1\n      updatedPath: \"new::place::Item\"\n"
    ), "{document}");
    assert!(document.contains(
        "  - type: import-moved\n    scope: \"src/main.rs:3\"\n    details:\n      originalPath: \"old::path::Item\"\n      updated: 3\n      updatedPath: \"new::place::Item\"\n"
    ), "{document}");
    assert!(
        !document.contains("scope: \"src/main.rs:1-3\""),
        "{document}"
    );

    tree.apply("edited", &document).unwrap();
    assert_eq!(tree.read("edited/src/main.rs"), after.as_bytes());
}

#[test]
fn merges_import_moves_of_one_import_across_files_in_one_directory() {
    let tree = Tree::new();
    tree.write("left/src/a.rs", "use old::path::Item;\n");
    tree.write("right/src/a.rs", "use new::place::Item;\n");
    tree.write("edited/src/a.rs", "use old::path::Item;\n");
    tree.write("left/src/b.rs", "use old::path::Item;\n");
    tree.write("right/src/b.rs", "use new::place::Item;\n");
    tree.write("edited/src/b.rs", "use old::path::Item;\n");
    tree.write("left/tests/c.rs", "use old::path::Item;\n");
    tree.write("right/tests/c.rs", "use old::path::Item;\n");
    tree.write("edited/tests/c.rs", "use old::path::Item;\n");

    let document = tree.compare("left", "right");

    assert!(document.contains(
        "  - type: import-moved\n    scope: \"src\"\n    details:\n      originalPath: \"old::path::Item\"\n      updatedPath: \"new::place::Item\"\n"
    ), "{document}");
    assert!(!document.contains("scope: \"src/a.rs:"), "{document}");
    assert!(!document.contains("scope: \"src/b.rs:"), "{document}");

    tree.apply("edited", &document).unwrap();
    assert_eq!(tree.read("edited/src/a.rs"), b"use new::place::Item;\n");
    assert_eq!(tree.read("edited/src/b.rs"), b"use new::place::Item;\n");
    assert_eq!(tree.read("edited/tests/c.rs"), b"use old::path::Item;\n");
}

#[test]
fn keeps_file_import_moves_when_the_directory_still_imports_that_name() {
    let tree = Tree::new();
    tree.write("left/src/a.rs", "use old::path::Item;\n");
    tree.write("right/src/a.rs", "use new::place::Item;\n");
    tree.write("edited/src/a.rs", "use old::path::Item;\n");
    tree.write("left/src/b.rs", "use old::path::Item;\n");
    tree.write("right/src/b.rs", "use new::place::Item;\n");
    tree.write("edited/src/b.rs", "use old::path::Item;\n");
    tree.write("left/src/c.rs", "use old::path::Item;\n");
    tree.write("right/src/c.rs", "use old::path::Item;\n");
    tree.write("edited/src/c.rs", "use old::path::Item;\n");

    let document = tree.compare("left", "right");

    assert!(document.contains(
        "  - type: import-moved\n    scope: \"src/a.rs:1\"\n    details:\n      originalPath: \"old::path::Item\"\n      updated: 1\n      updatedPath: \"new::place::Item\"\n"
    ), "{document}");
    assert!(document.contains(
        "  - type: import-moved\n    scope: \"src/b.rs:1\"\n    details:\n      originalPath: \"old::path::Item\"\n      updated: 1\n      updatedPath: \"new::place::Item\"\n"
    ), "{document}");
    assert!(!document.contains("scope: \"src\""), "{document}");

    tree.apply("edited", &document).unwrap();
    assert_eq!(tree.read("edited/src/a.rs"), b"use new::place::Item;\n");
    assert_eq!(tree.read("edited/src/b.rs"), b"use new::place::Item;\n");
    assert_eq!(tree.read("edited/src/c.rs"), b"use old::path::Item;\n");
}

#[test]
fn keeps_an_added_files_import_when_the_directory_moves_that_import() {
    let tree = Tree::new();
    tree.write("left/src/a.rs", "use old::path::Item;\n");
    tree.write("right/src/a.rs", "use new::place::Item;\n");
    tree.write("edited/src/a.rs", "use old::path::Item;\n");
    tree.write("left/src/b.rs", "use old::path::Item;\n");
    tree.write("right/src/b.rs", "use new::place::Item;\n");
    tree.write("edited/src/b.rs", "use old::path::Item;\n");
    tree.write("right/src/c.rs", "use old::path::Item;\n");

    let document = tree.compare("left", "right");

    assert!(document.contains(
        "  - type: import-moved\n    scope: \"src\"\n    details:\n      originalPath: \"old::path::Item\"\n      updatedPath: \"new::place::Item\"\n"
    ), "{document}");
    assert!(document.contains("type: file-added"), "{document}");

    tree.apply("edited", &document).unwrap();
    assert_eq!(tree.read("edited/src/a.rs"), b"use new::place::Item;\n");
    assert_eq!(tree.read("edited/src/b.rs"), b"use new::place::Item;\n");
    assert_eq!(tree.read("edited/src/c.rs"), b"use old::path::Item;\n");
}
