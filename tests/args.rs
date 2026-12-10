//! Tests of interpreting argv.

use crate::main::run;
use std::fs;

#[test]
fn prints_help_when_asked() {
    let output = run(&["help"]);
    let stdout = String::from_utf8(output.stdout).expect("stdout was not utf-8");
    let stderr = String::from_utf8(output.stderr).expect("stderr was not utf-8");

    assert!(output.status.success());
    assert!(stderr.is_empty());
    assert!(stdout.starts_with(
        "\
Compare two sources and write a semdif. apply replays a semdif onto a directory.
A semdif is a list of differences, with semantic context where available.
"
    ));
    assert!(stdout.contains("\nArguments\n"));
    assert!(stdout.contains("\nLimitations\n"));
    assert!(stdout.contains("--newclassifier"));
}

#[test]
fn help_leaves_the_other_arguments_unused() {
    let output = run(&["help", "apply", "missing"]);
    let stdout = String::from_utf8(output.stdout).expect("stdout was not utf-8");

    assert!(output.status.success());
    assert!(stdout.contains("\nArguments\n"));
}

#[test]
fn requires_an_output_path() {
    let output = run(&[]);
    let stderr = String::from_utf8(output.stderr).expect("stderr was not utf-8");

    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        stderr,
        "\
Compare two sources and write a semdif. apply replays a semdif onto a directory.
A semdif is a list of differences, with semantic context where available.

Usage: semdiff [diff] [--ignore=<file>] [--newclassifier] <left> <right> <output>
       semdiff apply [--ignore=<file>] [--ignore-hash] <semdif> <directory>
       semdiff html [<old>] <semdif> <output>
       semdiff help
       semdiff version

An output path of - writes the semdif to standard output, and the listing to standard error.
A semdif path of - reads the semdif from standard input.
With html, an output path of - writes the HTML file to standard output.
An optional <old> before the semdif is the old source directory.
help writes a full description to standard output.
version writes the tool version to standard output.
"
    );
}

#[test]
fn rejects_the_dashed_command_names() {
    for args in [vec!["--help"], vec!["--apply"], vec!["--html"]] {
        let output = run(&args);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
    }
}

#[test]
fn the_command_is_the_first_argument() {
    let later_help = run(&["apply", "help", "missing"]);
    let stderr = String::from_utf8(later_help.stderr).expect("stderr was not utf-8");
    assert_eq!(later_help.status.code(), Some(1));
    assert_eq!(stderr, "not a file: help\n");

    let later_html = run(&["left", "html", "out.html"]);
    let stderr = String::from_utf8(later_html.stderr).expect("stderr was not utf-8");
    assert_eq!(later_html.status.code(), Some(1));
    assert_eq!(stderr, "not a file or directory: left\n");

    let later_diff = run(&["left", "diff", "out.yml"]);
    let stderr = String::from_utf8(later_diff.stderr).expect("stderr was not utf-8");
    assert_eq!(later_diff.status.code(), Some(1));
    assert_eq!(stderr, "not a file or directory: left\n");

    let later_version = run(&["left", "version", "out.yml"]);
    let stderr = String::from_utf8(later_version.stderr).expect("stderr was not utf-8");
    assert_eq!(later_version.status.code(), Some(1));
    assert_eq!(stderr, "not a file or directory: left\n");
}

#[test]
fn prints_the_version_and_exits() {
    let version = format!("{}\n", env!("CARGO_PKG_VERSION"));

    let output = run(&["version"]);
    let stdout = String::from_utf8(output.stdout).expect("stdout was not utf-8");
    let stderr = String::from_utf8(output.stderr).expect("stderr was not utf-8");
    assert!(output.status.success());
    assert!(stderr.is_empty());
    assert_eq!(stdout, version);

    let unused = run(&["version", "extra"]);
    let stdout = String::from_utf8(unused.stdout).expect("stdout was not utf-8");
    let stderr = String::from_utf8(unused.stderr).expect("stderr was not utf-8");
    assert!(unused.status.success());
    assert!(stderr.is_empty());
    assert_eq!(stdout, version);
}

#[test]
fn diff_is_an_optional_command() {
    let root = std::env::temp_dir().join(format!("semdiff-diff-command-{}", std::process::id()));
    let left = root.join("left");
    let right = root.join("right");
    fs::create_dir_all(&left).unwrap();
    fs::create_dir_all(&right).unwrap();
    fs::write(left.join("note.txt"), "old\n").unwrap();
    fs::write(right.join("note.txt"), "new\n").unwrap();
    let plain = root.join("plain.yml");
    let named = root.join("named.yml");
    let left = left.to_str().unwrap();
    let right = right.to_str().unwrap();
    let plain_arg = plain.to_str().unwrap();
    let named_arg = named.to_str().unwrap();

    let without = run(&[left, right, plain_arg]);
    let with = run(&["diff", left, right, named_arg]);
    let without_stderr = String::from_utf8(without.stderr).expect("stderr was not utf-8");
    let with_stderr = String::from_utf8(with.stderr).expect("stderr was not utf-8");
    assert!(without.status.success(), "{without_stderr}");
    assert!(with.status.success(), "{with_stderr}");
    assert_eq!(
        without_timestamp(&fs::read_to_string(&plain).unwrap()),
        without_timestamp(&fs::read_to_string(&named).unwrap())
    );

    let alone = run(&["diff"]);
    assert_eq!(alone.status.code(), Some(2));

    let hash = run(&["diff", "--ignore-hash", left, right, named_arg]);
    assert_eq!(hash.status.code(), Some(2));

    let _ = fs::remove_dir_all(root);
}

/// The semdif body, without the clock line a second run would change.
fn without_timestamp(document: &str) -> String {
    document
        .lines()
        .filter(|line| !line.trim_start().starts_with("timestamp:"))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn rejects_a_missing_source() {
    let output = run(&["missing-left", "missing-right", "out.yml"]);
    let stderr = String::from_utf8(output.stderr).expect("stderr was not utf-8");

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stderr, "not a file or directory: missing-left\n");
}

#[test]
fn rejects_a_file_compared_with_a_directory() {
    let root = std::env::temp_dir().join(format!("semdiff-mixed-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let file = root.join("quote.txt");
    fs::write(&file, "Brevity is the soul of wit.\n").unwrap();

    let file = file.to_str().unwrap();
    let directory = root.to_str().unwrap();
    let output = run(&[file, directory, "out.yml"]);
    let stderr = String::from_utf8(output.stderr).expect("stderr was not utf-8");

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr,
        "sources must both be files or both be directories\n"
    );

    let _ = fs::remove_dir_all(root);
}

#[test]
fn rejects_apply_to_a_file() {
    let root = std::env::temp_dir().join(format!("semdiff-apply-file-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let file = root.join("quote.txt");
    let semdif = root.join("out.yml");
    fs::write(&file, "Brevity is the soul of wit.\n").unwrap();
    fs::write(&semdif, "header:\n  semdiff: \"0.1.0\"\n").unwrap();

    let file = file.to_str().unwrap();
    let semdif = semdif.to_str().unwrap();
    let output = run(&["apply", semdif, file]);
    let stderr = String::from_utf8(output.stderr).expect("stderr was not utf-8");

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stderr, format!("not a directory: {file}\n"));

    let _ = fs::remove_dir_all(root);
}

#[test]
fn rejects_a_missing_semdif_file() {
    let root = std::env::temp_dir().join(format!("semdiff-apply-missing-{}", std::process::id()));
    let source = root.join("source");
    fs::create_dir_all(&source).unwrap();
    let semdif = root.join("missing.yml");

    let source = source.to_str().unwrap();
    let semdif_arg = semdif.to_str().unwrap();
    let output = run(&["apply", semdif_arg, source]);
    let stderr = String::from_utf8(output.stderr).expect("stderr was not utf-8");

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stderr, format!("not a file: {}\n", semdif.display()));

    let _ = fs::remove_dir_all(root);
}

#[test]
fn rejects_ignore_hash_without_apply() {
    let output = run(&["--ignore-hash", "left", "right", "out.yml"]);
    let stderr = String::from_utf8(output.stderr).expect("stderr was not utf-8");

    assert_eq!(output.status.code(), Some(2));
    assert!(stderr.contains("--ignore-hash"), "{stderr}");
}

#[test]
fn ignore_hash_still_applies_when_a_tree_hash_does_not_match() {
    let root = std::env::temp_dir().join(format!("semdiff-ignore-hash-{}", std::process::id()));
    let source = root.join("source");
    fs::create_dir_all(&source).unwrap();
    fs::write(source.join("notes.txt"), "left only\n").unwrap();
    fs::write(source.join("quote.txt"), "Brevity is the soul of wit.\n").unwrap();
    let semdif = root.join("out.yml");
    fs::write(
        &semdif,
        "\
header:
  semdiff: \"0.1.0\"
  timestamp: \"2020-01-01T00:00:00Z\"
changes:
  - type: file-deleted
    scope: \".\"
    details:
      path: \"notes.txt\"
      hash: \"0000000000000000000000000000000000000000000000000000000000000000\"
  - type: file-renamed
    scope: \".\"
    details:
      from: \"quote.txt\"
      to: \"quotation.txt\"
      hash: \"0000000000000000000000000000000000000000000000000000000000000000\"
  - type: file-added
    scope: \".\"
    details:
      path: \"other.txt\"
      hash: \"0000000000000000000000000000000000000000000000000000000000000000\"
      contents: \"right only\\n\"
",
    )
    .unwrap();

    let semdif = semdif.to_str().unwrap();
    let source_arg = source.to_str().unwrap();
    let rejected = run(&["apply", semdif, source_arg]);
    let stderr = String::from_utf8(rejected.stderr).expect("stderr was not utf-8");
    assert_eq!(rejected.status.code(), Some(1));
    assert!(stderr.contains("do not match the hash"), "{stderr}");
    assert_eq!(fs::read(source.join("notes.txt")).unwrap(), b"left only\n");
    assert!(source.join("quote.txt").is_file());
    assert!(!source.join("other.txt").exists());

    let applied = run(&["apply", "--ignore-hash", semdif, source_arg]);
    let stderr = String::from_utf8(applied.stderr).expect("stderr was not utf-8");
    assert!(applied.status.success(), "{stderr}");
    assert!(!source.join("notes.txt").exists());
    assert!(!source.join("quote.txt").exists());
    assert_eq!(
        fs::read(source.join("quotation.txt")).unwrap(),
        b"Brevity is the soul of wit.\n"
    );
    assert_eq!(fs::read(source.join("other.txt")).unwrap(), b"right only\n");

    let _ = fs::remove_dir_all(root);
}

#[test]
fn an_ignore_file_hides_those_paths_from_compare_and_apply() {
    let root = std::env::temp_dir().join(format!("semdiff-ignore-file-{}", std::process::id()));
    let left = root.join("left");
    let right = root.join("right");
    let edited = root.join("edited");
    fs::create_dir_all(left.join("src/target")).unwrap();
    fs::create_dir_all(right.join("src/target")).unwrap();
    fs::create_dir_all(edited.join("src/target")).unwrap();
    fs::create_dir_all(left.join("target")).unwrap();
    fs::create_dir_all(right.join("target")).unwrap();
    fs::create_dir_all(edited.join("target")).unwrap();
    fs::write(left.join("src/main.rs"), "old\n").unwrap();
    fs::write(right.join("src/main.rs"), "new\n").unwrap();
    fs::write(edited.join("src/main.rs"), "old\n").unwrap();
    fs::write(left.join("src/target/lib.rs"), "old\n").unwrap();
    fs::write(right.join("src/target/lib.rs"), "new\n").unwrap();
    fs::write(edited.join("src/target/lib.rs"), "old\n").unwrap();
    fs::write(left.join("target/skip.txt"), "old\n").unwrap();
    fs::write(right.join("target/skip.txt"), "new\n").unwrap();
    fs::write(edited.join("target/skip.txt"), "old\n").unwrap();
    fs::write(left.join("build.txt"), "old\n").unwrap();
    fs::write(right.join("build.txt"), "new\n").unwrap();
    fs::write(edited.join("build.txt"), "old\n").unwrap();
    let ignore = root.join("ignore.txt");
    fs::write(&ignore, "target\n\nbuild.txt\n").unwrap();

    let output_path = root.join("out.yml");
    let left_arg = left.to_str().unwrap();
    let right_arg = right.to_str().unwrap();
    let output_arg = output_path.to_str().unwrap();
    let ignore_arg = format!("--ignore={}", ignore.display());
    let compared = run(&[&ignore_arg, left_arg, right_arg, output_arg]);
    let stderr = String::from_utf8(compared.stderr).expect("stderr was not utf-8");
    let stdout = String::from_utf8(compared.stdout).expect("stdout was not utf-8");
    assert!(compared.status.success(), "{stderr}");
    let document = fs::read_to_string(&output_path).unwrap();
    assert!(!document.contains("target/skip.txt"), "{document}");
    assert!(!document.contains("build.txt"), "{document}");
    assert!(document.contains("src/main.rs"), "{document}");
    assert!(document.contains("src/target/lib.rs"), "{document}");
    assert!(!stdout.contains("target/skip.txt"), "{stdout}");
    assert!(stdout.contains("src/target/lib.rs"), "{stdout}");

    let edited_arg = edited.to_str().unwrap();
    let applied = run(&["apply", &ignore_arg, output_arg, edited_arg]);
    let stderr = String::from_utf8(applied.stderr).expect("stderr was not utf-8");
    assert!(applied.status.success(), "{stderr}");
    assert_eq!(fs::read(edited.join("src/main.rs")).unwrap(), b"new\n");
    assert_eq!(
        fs::read(edited.join("src/target/lib.rs")).unwrap(),
        b"new\n"
    );
    assert_eq!(fs::read(edited.join("target/skip.txt")).unwrap(), b"old\n");
    assert_eq!(fs::read(edited.join("build.txt")).unwrap(), b"old\n");

    let missing = run(&["--ignore=missing-ignore", left_arg, right_arg, output_arg]);
    let stderr = String::from_utf8(missing.stderr).expect("stderr was not utf-8");
    assert_eq!(missing.status.code(), Some(1));
    assert_eq!(stderr, "not a file: missing-ignore\n");

    let repeated = run(&[&ignore_arg, &ignore_arg, left_arg, right_arg, output_arg]);
    assert_eq!(repeated.status.code(), Some(2));

    let empty = run(&["--ignore=", left_arg, right_arg, output_arg]);
    assert_eq!(empty.status.code(), Some(2));

    let _ = fs::remove_dir_all(root);
}

#[test]
fn newclassifier_classifies_a_paired_line_from_its_spans() {
    let root = std::env::temp_dir().join(format!("semdiff-newclassifier-{}", std::process::id()));
    let left = root.join("left");
    let right = root.join("right");
    let edited = root.join("edited");
    fs::create_dir_all(&left).unwrap();
    fs::create_dir_all(&right).unwrap();
    fs::create_dir_all(&edited).unwrap();
    fs::write(left.join("main.c"), "#include <stdio.h>\n").unwrap();
    fs::write(right.join("main.c"), "#include <stdlib.h>\n").unwrap();
    fs::write(edited.join("main.c"), "#include <stdio.h>\n").unwrap();
    let left_arg = left.to_str().unwrap();
    let right_arg = right.to_str().unwrap();
    let edited_arg = edited.to_str().unwrap();
    let without_path = root.join("without.yml");
    let with_path = root.join("with.yml");
    let without_arg = without_path.to_str().unwrap();
    let with_arg = with_path.to_str().unwrap();

    let without = run(&[left_arg, right_arg, without_arg]);
    let without_stderr = String::from_utf8(without.stderr).expect("stderr was not utf-8");
    assert!(without.status.success(), "{without_stderr}");
    let with = run(&["diff", "--newclassifier", left_arg, right_arg, with_arg]);
    let with_stderr = String::from_utf8(with.stderr).expect("stderr was not utf-8");
    assert!(with.status.success(), "{with_stderr}");

    let old_document = fs::read_to_string(&without_path).unwrap();
    let new_document = fs::read_to_string(&with_path).unwrap();
    assert!(old_document.contains(
        "  - type: identifier-renamed\n    scope: \"main.c:1\"\n    details:\n      new: 1\n      oldname: \"stdio\"\n      newname: \"stdlib\"\n"
    ), "{old_document}");
    assert!(!old_document.contains("import-moved"), "{old_document}");
    assert!(new_document.contains(
        "  - type: import-moved\n    scope: \"main.c:1\"\n    details:\n      new: 1\n      oldPath: \"stdio.h\"\n      newPath: \"stdlib.h\"\n"
    ), "{new_document}");
    assert!(
        !new_document.contains("identifier-renamed"),
        "{new_document}"
    );

    let applied = run(&["apply", with_arg, edited_arg]);
    let stderr = String::from_utf8(applied.stderr).expect("stderr was not utf-8");
    assert!(applied.status.success(), "{stderr}");
    assert_eq!(
        fs::read(edited.join("main.c")).unwrap(),
        b"#include <stdlib.h>\n"
    );

    let repeated = run(&[
        "--newclassifier",
        "--newclassifier",
        left_arg,
        right_arg,
        with_arg,
    ]);
    assert_eq!(repeated.status.code(), Some(2));
    let on_apply = run(&["apply", "--newclassifier", with_arg, edited_arg]);
    assert_eq!(on_apply.status.code(), Some(2));
    let on_html = run(&["html", "--newclassifier", with_arg, "out.html"]);
    assert_eq!(on_html.status.code(), Some(2));

    let _ = fs::remove_dir_all(root);
}
