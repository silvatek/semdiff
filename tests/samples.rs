//! The samples, taken together, produce every change record.

use std::path::Path;

#[test]
fn the_samples_include_every_change_type() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut found = String::new();
    for dialect in ["rust", "python", "javascript", "c", "java", "go", "text"] {
        found.push_str(
            &semdiff::compare_sources(
                &semdiff::StdFileSystem::new(),
                manifest
                    .join(format!("TestCode/v1/{dialect}"))
                    .to_str()
                    .unwrap(),
                manifest
                    .join(format!("TestCode/v2/{dialect}"))
                    .to_str()
                    .unwrap(),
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
