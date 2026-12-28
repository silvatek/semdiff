//! Tests of how apply carries out a file-level change.

use std::fs;
use std::path::Path;

use crate::filesystem::Tree;
use crate::main::run;

const HASH: &str = "0000000000000000000000000000000000000000000000000000000000000000";
const ADDED: &str = "3428719b7688c78a0cc8ba4b9e80b4e464c815fbccfd4b20695a15ffcefc22af";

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
        "  - type: file-added\n    scope: \".\"\n    details:\n      path: \"{path}\"\n      hash: \"{ADDED}\"\n      contents: \"added\\n\"\n"
    ))
}

/// A `file-changed` change for `path`.
fn changed(path: &str) -> String {
    semdif(&format!(
        "  - type: file-changed\n    scope: \"{path}\"\n    details:\n      contents: \"added\\n\"\n      hash: \"{ADDED}\"\n"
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
    assert!(
        message.contains("do not match the original hash"),
        "{message}"
    );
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
    assert!(
        message.contains("do not match the updated hash"),
        "{message}"
    );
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
        changed(outside),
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
        changed(outside),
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

const FOO: &str = "6d663149e0355063ef5ab998155caf69146714bec5bf09754549fcf9fc5661fd";
const FOO_KEPT: &str = "8b755e74cdc014656239865c4c39e424e39179cf835173628276796233517642";
const OLD_LINE: &str = "01d09d19c2139a46aebfb577780d123d7396e97201bc7ead210a2ebff8239dee";
const STORED_LINE: &str = "d5d52eb1da8d32a33d92da2151eccf790a297de64217094d16475a4962d1a0ed";
const OTHER_LINE: &str = "7e4fa2eb8c7ac089739d5defc4489fad68a100d92082ca35c6b40a4524821f87";

#[test]
fn writes_a_changed_file_once_and_leaves_a_path_scoped_identifier_rename_alone() {
    let tree = Tree::new();
    tree.write("edited/src/kept.rs", "fn foo() {}\n");
    tree.write("edited/src/other.rs", "fn foo() {}\n");
    tree.apply(
        "edited",
        &format!(
            "\
header:
  semdiff: \"0.1.0\"
  timestamp: \"2020-01-01T00:00:00Z\"
changes:
  - type: hash-check
    scope: \"src/kept.rs\"
    details:
      old: \"{FOO}\"
      new: \"{FOO_KEPT}\"
  - type: file-changed
    scope: \"src/kept.rs\"
    details:
      contents: \"fn foo() {{}}\\n// kept\\n\"
      hash: \"{FOO_KEPT}\"
  - type: line-modified
    scope: \"src/kept.rs\"
    details:
      old: 1
      lines: +0
      new: 1
      text: \"fn edited() {{}}\"
  - type: identifier-renamed
    scope: \"src\"
    details:
      newname: \"bar\"
      oldname: \"foo\"
"
        ),
    )
    .unwrap();

    assert_eq!(tree.read("edited/src/kept.rs"), b"fn foo() {}\n// kept\n");
    assert_eq!(tree.read("edited/src/other.rs"), b"fn bar() {}\n");
}

#[test]
fn writes_an_added_file_once_and_leaves_a_path_scoped_identifier_rename_alone() {
    let tree = Tree::new();
    tree.write("edited/src/other.rs", "fn foo() {}\n");
    tree.apply(
        "edited",
        &format!(
            "\
header:
  semdiff: \"0.1.0\"
  timestamp: \"2020-01-01T00:00:00Z\"
changes:
  - type: file-added
    scope: \".\"
    details:
      path: \"src/new.rs\"
      hash: \"{FOO}\"
      contents: \"fn foo() {{}}\\n\"
  - type: line-modified
    scope: \"src/new.rs\"
    details:
      old: 1
      lines: +0
      new: 1
      text: \"fn edited() {{}}\"
  - type: identifier-renamed
    scope: \"src\"
    details:
      newname: \"bar\"
      oldname: \"foo\"
"
        ),
    )
    .unwrap();

    assert_eq!(tree.read("edited/src/new.rs"), b"fn foo() {}\n");
    assert_eq!(tree.read("edited/src/other.rs"), b"fn bar() {}\n");
}

#[test]
fn rejects_a_changed_file_whose_hash_does_not_match_its_bytes() {
    let tree = Tree::new();
    tree.write("edited/note.txt", "old\n");
    let message = tree
        .apply(
            "edited",
            &format!(
                "\
header:
  semdiff: \"0.1.0\"
  timestamp: \"2020-01-01T00:00:00Z\"
changes:
  - type: file-changed
    scope: \"note.txt\"
    details:
      contents: \"stored\\n\"
      hash: \"{HASH}\"
"
            ),
        )
        .unwrap_err();

    assert!(message.contains("do not match the hash"), "{message}");
    assert_eq!(tree.read("edited/note.txt"), b"old\n");
}

#[test]
fn rejects_two_different_new_hashes_for_one_changed_file() {
    let tree = Tree::new();
    tree.write("edited/note.txt", "old\n");
    let message = tree
        .apply(
            "edited",
            &format!(
                "\
header:
  semdiff: \"0.1.0\"
  timestamp: \"2020-01-01T00:00:00Z\"
changes:
  - type: hash-check
    scope: \"note.txt\"
    details:
      old: \"{OLD_LINE}\"
      new: \"{HASH}\"
  - type: file-changed
    scope: \"note.txt\"
    details:
      contents: \"stored\\n\"
      hash: \"{STORED_LINE}\"
"
            ),
        )
        .unwrap_err();

    assert!(
        message.contains("edited/note.txt has two different updated hashes"),
        "{message}"
    );
    assert_eq!(tree.read("edited/note.txt"), b"old\n");
}

#[test]
fn ignore_hash_applies_two_different_new_hashes_for_one_file() {
    let root = std::env::temp_dir().join(format!(
        "semdiff-ignore-conflicting-hashes-{}",
        std::process::id()
    ));
    let source = root.join("edited");
    fs::create_dir_all(&source).unwrap();
    fs::write(source.join("note.txt"), "old\n").unwrap();
    let semdif = root.join("out.yml");
    fs::write(
        &semdif,
        format!(
            "\
header:
  semdiff: \"0.1.0\"
  timestamp: \"2020-01-01T00:00:00Z\"
changes:
  - type: file-changed
    scope: \"note.txt\"
    details:
      contents: \"stored\\n\"
      hash: \"{STORED_LINE}\"
  - type: file-changed
    scope: \"note.txt\"
    details:
      contents: \"other\\n\"
      hash: \"{OTHER_LINE}\"
"
        ),
    )
    .unwrap();

    let output = run(&[
        "apply",
        "--ignore-hash",
        semdif.to_str().unwrap(),
        source.to_str().unwrap(),
    ]);
    let stderr = String::from_utf8(output.stderr).expect("stderr was not utf-8");
    assert!(output.status.success(), "{stderr}");
    assert_eq!(fs::read(source.join("note.txt")).unwrap(), b"other\n");

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn rejects_two_different_new_hashes_from_two_changed_files() {
    let tree = Tree::new();
    tree.write("edited/note.txt", "old\n");
    let message = tree
        .apply(
            "edited",
            &format!(
                "\
header:
  semdiff: \"0.1.0\"
  timestamp: \"2020-01-01T00:00:00Z\"
changes:
  - type: file-changed
    scope: \"note.txt\"
    details:
      contents: \"stored\\n\"
      hash: \"{STORED_LINE}\"
  - type: file-changed
    scope: \"note.txt\"
    details:
      contents: \"other\\n\"
      hash: \"{OTHER_LINE}\"
"
            ),
        )
        .unwrap_err();

    assert!(
        message.contains("edited/note.txt has two different updated hashes"),
        "{message}"
    );
    assert_eq!(tree.read("edited/note.txt"), b"old\n");
}

#[test]
fn rejects_two_different_old_hashes_for_one_file() {
    let tree = Tree::new();
    tree.write("edited/note.txt", "old\n");
    let message = tree
        .apply(
            "edited",
            &format!(
                "\
header:
  semdiff: \"0.1.0\"
  timestamp: \"2020-01-01T00:00:00Z\"
changes:
  - type: file-deleted
    scope: \".\"
    details:
      path: \"note.txt\"
      hash: \"{OLD_LINE}\"
  - type: file-deleted
    scope: \".\"
    details:
      path: \"note.txt\"
      hash: \"{HASH}\"
"
            ),
        )
        .unwrap_err();

    assert!(
        message.contains("do not match the original hash"),
        "{message}"
    );
    assert_eq!(tree.read("edited/note.txt"), b"old\n");
}

#[test]
fn rejects_a_bad_old_hash_before_any_write() {
    let tree = Tree::new();
    tree.write("edited/note.txt", "old\n");
    let message = tree
        .apply(
            "edited",
            &format!(
                "\
header:
  semdiff: \"0.1.0\"
  timestamp: \"2020-01-01T00:00:00Z\"
changes:
  - type: file-added
    scope: \".\"
    details:
      path: \"extra.txt\"
      hash: \"{ADDED}\"
      contents: \"added\\n\"
  - type: file-deleted
    scope: \".\"
    details:
      path: \"note.txt\"
      hash: \"{HASH}\"
"
            ),
        )
        .unwrap_err();

    assert!(
        message.contains("do not match the original hash"),
        "{message}"
    );
    assert_eq!(tree.read("edited/note.txt"), b"old\n");
    assert!(!tree.exists("edited/extra.txt"));
}

fn changed_note() -> (Tree, String) {
    let tree = Tree::new();
    tree.write("left/note.txt", "old line\n");
    tree.write("right/note.txt", "He said \"hello\"\nNext line\n");
    tree.write("edited/note.txt", "old line\n");
    let document = tree.compare("left", "right");
    (tree, document)
}
