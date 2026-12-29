//! Tests of identifying and classifying a renamed name.

use crate::filesystem::Tree;
#[test]
fn a_rename_inside_a_function_stays_a_rename() {
    let tree = Tree::new();
    let before = "\
fn apply(&self) -> Result<(), String> {
    fs.rename_file(source, &self.from, &self.to)
}
";
    let after = "\
fn apply(&self) -> Result<(), String> {
    fs.rename_file(source, &self.from, &self.dest)
}
";
    tree.write("left/src/rename.rs", before);
    tree.write("right/src/rename.rs", after);
    tree.write("edited/src/rename.rs", before);

    let document = tree.compare("left", "right");

    assert!(document.contains(
        "  - type: identifier-renamed\n    scope: \"src/rename.rs:2\"\n    details:\n      originalName: \"to\"\n      updated: 2\n      updatedName: \"dest\"\n"
    ), "{document}");
    assert!(
        !document.contains("type: named-block\n    scope: \"src/rename.rs\""),
        "{document}"
    );

    tree.apply("edited", &document).unwrap();
    assert_eq!(tree.read("edited/src/rename.rs"), after.as_bytes());
}
