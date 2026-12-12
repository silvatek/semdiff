//! Tests of how apply carries out a file-level change.

use std::fs;
use std::path::Path;

use crate::filesystem::Tree;
use crate::main::run;

const HASH: &str = "0000000000000000000000000000000000000000000000000000000000000000";

/// A semdif holding one change record.
fn semdif(change: &str) -> String {
    format!(
        "\
header:
  semdiff: \"0.1.0\"
  timestamp: \"2020-01-01T00:00:00Z\"
changes:
{change}"
    )
}

/// A `file-renamed` change from `from` to `to`.
fn renamed(from: &str, to: &str) -> String {
    semdif(&format!(
        "  - type: file-renamed\n    scope: \".\"\n    details:\n      from: \"{from}\"\n      to: \"{to}\"\n      hash: \"{HASH}\"\n"
    ))
}

/// A `file-moved` change from `from` to `to`.
fn moved(from: &str, to: &str) -> String {
    semdif(&format!(
        "  - type: file-moved\n    scope: \".\"\n    details:\n      from: \"{from}\"\n      to: \"{to}\"\n      hash: \"{HASH}\"\n"
    ))
}

/// A `file-deleted` change for `path`.
fn deleted(path: &str) -> String {
    semdif(&format!(
        "  - type: file-deleted\n    scope: \".\"\n    details:\n      path: \"{path}\"\n      hash: \"{HASH}\"\n"
    ))
}

/// A `file-added` change for `path`.
fn added(path: &str) -> String {
    semdif(&format!(
        "  - type: file-added\n    scope: \".\"\n    details:\n      path: \"{path}\"\n      hash: \"{HASH}\"\n      contents: \"added\\n\"\n"
    ))
}

#[test]
fn rejects_a_file_whose_old_hash_does_not_match() {
    let (tree, document) = changed_note();
    let document = document.replacen(
        "9e9894bfcaf8d63b9898e90db0fe05f5a0388d45bcf60a0a208ad31153072142",
        &"0".repeat(64),
        1,
    );
    let message = tree.apply("edited", &document).unwrap_err();
    assert!(message.contains("do not match the old hash"), "{message}");
    assert_eq!(tree.read("edited/note.txt"), b"old line\n");
}

#[test]
fn rejects_a_file_whose_new_hash_does_not_match() {
    let (tree, document) = changed_note();
    let document = document.replacen(
        "f77de5e87174686ce6fca0e3d03893b38dc6020febaa55578a8b20b289b5c362",
        &"f".repeat(64),
        1,
    );
    let message = tree.apply("edited", &document).unwrap_err();
    assert!(message.contains("do not match the new hash"), "{message}");
    assert_eq!(tree.read("edited/note.txt"), b"old line\n");
}

#[test]
fn rejects_a_path_that_leaves_the_source() {
    let outside = "../out";
    let message = format!("cannot access path outside source directory {outside}");
    let documents = [
        renamed(outside, "quotation.txt"),
        moved(outside, "new/note.txt"),
        deleted(outside),
        added(outside),
    ];
    for document in documents {
        let tree = Tree::new();
        tree.write("source/kept.txt", "kept\n");
        let error = tree.apply("source", &document).unwrap_err();
        assert_eq!(error, message);
        assert_eq!(tree.read("source/kept.txt"), b"kept\n");
        assert!(!tree.exists("source/quotation.txt"));
        assert!(!tree.exists("source/new/note.txt"));
        assert!(!tree.exists("source/out"));
    }
}

#[test]
fn rejects_a_file_that_cannot_be_read() {
    let message = "cannot read source/missing.txt: not found";
    let documents = [
        renamed("missing.txt", "quotation.txt"),
        moved("missing.txt", "new/note.txt"),
        deleted("missing.txt"),
    ];
    for document in documents {
        let tree = Tree::new();
        tree.write("source/kept.txt", "kept\n");
        let error = tree.apply("source", &document).unwrap_err();
        assert_eq!(error, message);
        assert_eq!(tree.read("source/kept.txt"), b"kept\n");
        assert!(!tree.exists("source/quotation.txt"));
        assert!(!tree.exists("source/new/note.txt"));
    }
}

#[test]
fn rejects_an_edit_that_fails_when_the_hash_check_is_skipped() {
    let root = std::env::temp_dir().join(format!("semdiff-file-apply-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let outside = "../out";
    let message = format!("cannot access path outside source directory {outside}\n");
    let documents = [
        renamed(outside, "quotation.txt"),
        moved(outside, "new/note.txt"),
        deleted(outside),
    ];
    for document in documents {
        let stderr = apply_ignoring_hash(&root, &document, |source| {
            fs::write(source.join("kept.txt"), "kept\n").unwrap();
        });
        assert_eq!(stderr, message);
        let source = root.join("source");
        assert_eq!(fs::read(source.join("kept.txt")).unwrap(), b"kept\n");
        assert!(!source.join("quotation.txt").exists());
        assert!(!source.join("new").exists());
        assert!(!root.join("out").exists());
        let _ = fs::remove_dir_all(&source);
    }

    let stderr = apply_ignoring_hash(&root, &added("blocked/child.txt"), |source| {
        fs::write(source.join("blocked"), "kept\n").unwrap();
    });
    let source = root.join("source");
    let blocked = source.join("blocked");
    assert_eq!(
        stderr,
        format!(
            "cannot create {}: File exists (os error 17)\n",
            blocked.display()
        )
    );
    assert!(!source.join("blocked").join("child.txt").exists());
    assert_eq!(fs::read(&blocked).unwrap(), b"kept\n");

    let _ = fs::remove_dir_all(&root);
}

/// Applies `document` to a fresh source with `--ignore-hash`.
///
/// `prepare` fills that source. The command's stderr is the result.
fn apply_ignoring_hash(root: &Path, document: &str, prepare: impl FnOnce(&Path)) -> String {
    let source = root.join("source");
    let _ = fs::remove_dir_all(&source);
    fs::create_dir_all(&source).unwrap();
    prepare(&source);
    let semdif = root.join("out.yml");
    fs::write(&semdif, document).unwrap();
    let semdif = semdif.to_str().unwrap();
    let source_arg = source.to_str().unwrap();
    let output = run(&["apply", "--ignore-hash", semdif, source_arg]);
    let stderr = String::from_utf8(output.stderr).expect("stderr was not utf-8");
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    stderr
}

fn changed_note() -> (Tree, String) {
    let tree = Tree::new();
    tree.write("left/note.txt", "old line\n");
    tree.write("right/note.txt", "He said \"hello\"\nNext line\n");
    tree.write("edited/note.txt", "old line\n");
    let document = tree.compare("left", "right");
    (tree, document)
}
