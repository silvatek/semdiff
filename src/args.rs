//! Interpreting argv into a command.

use std::env;
use std::path::Path;

use crate::filesystem::{Error, FileSystem, NodeKind, StdFileSystem};
use crate::Strings;

/// The path that means the standard stream.
///
/// A comparison writes the semdif to standard output. Apply reads the semdif
/// from standard input.
pub(crate) const STANDARD_STREAM: &str = "-";

/// The requested command.
pub(crate) enum Command {
    /// Print the full help.
    Help,
    /// Print the tool version.
    Version,
    Compare(Args),
    Apply {
        semdif: String,
        source: String,
        /// Apply an added, deleted, or renamed file even when its hash does not match.
        ignore_hash: bool,
        /// Paths to leave out of the filesystem walk, read from this file.
        ignore: Option<String>,
    },
    /// Write an HTML view of one semdif file.
    Html {
        /// The old source tree, when the page should read lines from it.
        old: Option<String>,
        /// The semdif to show. [`STANDARD_STREAM`] reads standard input.
        semdif: String,
        /// Where the HTML file is written. [`STANDARD_STREAM`] is standard output.
        output: String,
    },
}

pub(crate) struct Args {
    pub(crate) sources: Sources,
    pub(crate) output: String,
    /// Paths to leave out of the filesystem walk, read from this file.
    pub(crate) ignore: Option<String>,
    /// Classify each paired line from its changed spans.
    pub(crate) new_classifier: bool,
}

/// The two paths being compared.
///
/// Keeping them together lets comparison steps take one value instead of a pair of paths.
pub(crate) struct Sources {
    pub(crate) left: String,
    pub(crate) right: String,
}

/// The requested command.
///
/// `help`, `version`, `diff`, `apply`, and `html` are the first argument. `diff` may be
/// left out: the three paths are still a comparison. A comparison source may
/// be a file or a directory. Apply takes one directory, because a rename moves a file inside
/// that tree. An unusable invocation stops the command: code 2 for the wrong
/// arguments, and code 1 when a path is missing or the two comparison sources
/// are different kinds.
pub(crate) fn parse_args() -> Command {
    match parsed_args(env::args().skip(1)) {
        Ok(command) => command,
        Err(CliError::Usage) => {
            eprint!("{}", crate::help::USAGE);
            std::process::exit(2);
        }
        Err(CliError::NotSource(path)) => {
            eprintln!("not a file or directory: {path}");
            std::process::exit(1);
        }
        Err(CliError::NotDirectory(path)) => {
            eprintln!("not a directory: {path}");
            std::process::exit(1);
        }
        Err(CliError::NotFile(path)) => {
            eprintln!("not a file: {path}");
            std::process::exit(1);
        }
        Err(CliError::MixedSources) => {
            eprintln!("sources must both be files or both be directories");
            std::process::exit(1);
        }
        Err(CliError::Filesystem(error)) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
    }
}

enum CliError {
    Usage,
    NotSource(String),
    NotDirectory(String),
    NotFile(String),
    MixedSources,
    Filesystem(Error),
}

impl From<Error> for CliError {
    fn from(error: Error) -> Self {
        Self::Filesystem(error)
    }
}

/// The command described by the arguments.
///
/// `help` prints the full help. `version` prints the tool version. `diff`
/// compares two sources, and so does leaving that command out. `apply` edits
/// one directory from a semdif file. `--ignore-hash` still applies an added,
/// deleted, or renamed file when
/// its hash does not match. A missing source is rejected, and a file is not
/// compared with a directory, so the command is not attempted. An output or
/// semdif path of [`STANDARD_STREAM`] is the standard stream, not a file.
/// `--ignore=<file>` lists paths the filesystem walk leaves out.
/// `--newclassifier` classifies each paired line from its changed spans.
/// The command is the first argument, so a later path may use the same word.
fn parsed_args<I>(args: I) -> Result<Command, CliError>
where
    I: IntoIterator<Item = String>,
{
    let args: Strings = args.into_iter().collect();
    match args.first().map(String::as_str) {
        Some("help") => Ok(Command::Help),
        Some("version") => Ok(Command::Version),
        Some("html") => parse_html(args),
        Some("apply") => parse_apply(args),
        Some("diff") => parse_compare(args.into_iter().skip(1).collect()),
        _ => parse_compare(args),
    }
}

/// A comparison: an optional `--ignore=<file>`, an optional `--newclassifier`,
/// then the two sources and the output.
///
/// `diff` selects this command, and so does leaving the command out. A missing
/// source is rejected, and a file is not compared with a directory. A second
/// `--newclassifier` is rejected.
fn parse_compare(args: Strings) -> Result<Command, CliError> {
    let ignore = ignore_file(&args)?;
    let mut new_classifier = false;
    let mut paths = Vec::new();
    for arg in args {
        if arg.starts_with("--ignore=") {
            continue;
        }
        if arg == "--newclassifier" {
            if new_classifier {
                return Err(CliError::Usage);
            }
            new_classifier = true;
            continue;
        }
        if arg.starts_with('-') && arg != STANDARD_STREAM {
            return Err(CliError::Usage);
        }
        paths.push(arg);
    }
    if paths.len() != 3 {
        return Err(CliError::Usage);
    }
    let left = paths[0].clone();
    let right = paths[1].clone();
    let output = paths[2].clone();
    require_source(&left)?;
    require_source(&right)?;
    require_same_kind(&left, &right)?;
    Ok(Command::Compare(Args {
        sources: Sources { left, right },
        output,
        ignore,
        new_classifier,
    }))
}

/// The path from one `--ignore=<file>`, when the command has one.
///
/// The file lists relative paths to leave out, one per line. A missing file is
/// rejected. An empty name, or a second ignore file, is rejected.
fn ignore_file(args: &[String]) -> Result<Option<String>, CliError> {
    let mut found = None;
    for arg in args {
        let Some(path) = arg.strip_prefix("--ignore=") else {
            continue;
        };
        if path.is_empty() || found.is_some() {
            return Err(CliError::Usage);
        }
        if !is_file(path)? {
            return Err(CliError::NotFile(path.to_string()));
        }
        found = Some(path.to_string());
    }
    Ok(found)
}

/// `html`, an optional old source, the semdif to show, and the HTML file.
///
/// The command is the first argument. Two paths are the semdif and the HTML
/// file. Three paths put the old source directory first: lines of an identifier
/// rename, a constant change, and an expression change are read from that tree.
/// A semdif path of [`STANDARD_STREAM`] is read from standard input, so that
/// path need not exist. An output path of [`STANDARD_STREAM`] is standard output.
fn parse_html(args: Strings) -> Result<Command, CliError> {
    let mut paths = Vec::new();
    for arg in args.into_iter().skip(1) {
        match arg.as_str() {
            STANDARD_STREAM => paths.push(STANDARD_STREAM.to_string()),
            other if other.starts_with('-') => return Err(CliError::Usage),
            other => paths.push(other.to_string()),
        }
    }
    if paths.len() != 2 && paths.len() != 3 {
        return Err(CliError::Usage);
    }
    let old = if paths.len() == 3 {
        Some(paths.remove(0))
    } else {
        None
    };
    let semdif = paths.remove(0);
    let output = paths.remove(0);
    if let Some(old) = &old {
        if !is_dir(old)? {
            return Err(CliError::NotDirectory(old.clone()));
        }
    }
    if semdif != STANDARD_STREAM && !is_file(&semdif)? {
        return Err(CliError::NotFile(semdif));
    }
    Ok(Command::Html {
        old,
        semdif,
        output,
    })
}

/// `apply`, with an optional `--ignore-hash`, and the semdif and directory.
///
/// The command is the first argument. A second `--ignore-hash` is rejected.
/// A semdif path of [`STANDARD_STREAM`] is read from standard input, so that
/// path need not exist. `--ignore=<file>` is the same list a comparison uses.
fn parse_apply(args: Strings) -> Result<Command, CliError> {
    let ignore = ignore_file(&args)?;
    let mut ignore_hash = false;
    let mut paths = Vec::new();
    for arg in args.into_iter().skip(1) {
        match arg.as_str() {
            "--ignore-hash" => {
                if ignore_hash {
                    return Err(CliError::Usage);
                }
                ignore_hash = true;
            }
            other if other.starts_with("--ignore=") => {}
            STANDARD_STREAM => paths.push(STANDARD_STREAM.to_string()),
            other if other.starts_with('-') => return Err(CliError::Usage),
            other => paths.push(other.to_string()),
        }
    }
    if paths.len() != 2 {
        return Err(CliError::Usage);
    }
    let semdif = paths.remove(0);
    let source = paths.remove(0);
    if semdif != STANDARD_STREAM && !is_file(&semdif)? {
        return Err(CliError::NotFile(semdif));
    }
    if !is_dir(&source)? {
        return Err(CliError::NotDirectory(source));
    }
    Ok(Command::Apply {
        semdif,
        source,
        ignore_hash,
        ignore,
    })
}

/// Confirms that a source path is a file or a directory.
///
/// A missing path cannot be compared.
fn require_source(path: &str) -> Result<(), CliError> {
    match kind_of(path)? {
        Some(_) => Ok(()),
        None => Err(CliError::NotSource(path.to_string())),
    }
}

/// Confirms that both sources are files or both are directories.
///
/// A file and a directory are different comparison units, so they are not paired.
fn require_same_kind(left: &str, right: &str) -> Result<(), CliError> {
    if is_dir(left)? == is_dir(right)? {
        Ok(())
    } else {
        Err(CliError::MixedSources)
    }
}

/// Whether `path` is a file. A missing path is not.
fn is_file(path: &str) -> Result<bool, Error> {
    StdFileSystem::new().is_file(Path::new(path))
}

/// Whether `path` is a directory. A missing path is not.
fn is_dir(path: &str) -> Result<bool, Error> {
    StdFileSystem::new().is_dir(Path::new(path))
}

/// The file or directory at `path`, or none when the path is absent.
fn kind_of(path: &str) -> Result<Option<NodeKind>, Error> {
    StdFileSystem::new()
        .kind(Path::new(path))
        .map_err(|source| Error::read(Path::new(path), source))
}
