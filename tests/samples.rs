//! The samples, taken together, produce every change record.

use std::path::Path;

#[test]
fn the_samples_include_every_change_type() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut found = String::new();
    for sample in [
        "TestCode/rust/main",
        "TestCode/python/main",
        "TestCode/javascript/main",
        "TestCode/c/main",
        "TestCode/text",
    ] {
        let root = manifest.join(sample);
        found.push_str(
            &semdiff::compare_sources(
                &semdiff::StdFileSystem::new(),
                root.join("v1").to_str().unwrap(),
                root.join("v2").to_str().unwrap(),
            )
            .unwrap(),
        );
    }
    for kind in [
        "directory-added",
        "directory-deleted",
        "file-added",
        "file-deleted",
        "file-renamed",
        "file-moved",
        "file-changed",
        "line-added",
        "line-removed",
        "line-modified",
        "named-block-added",
        "named-block-removed",
        "identifier-renamed",
        "constant-changed",
        "expression-changed",
        "import-moved",
        "whitespace-added",
        "whitespace-removed",
    ] {
        assert!(found.contains(&format!("type: {kind}\n")), "missing {kind}");
    }
}
