//! The public entries and the module list.

// The coverage attribute is nightly-only. Marked code stays out of the coverage report.
#![cfg_attr(coverage_nightly, feature(coverage_attribute))]

pub mod apply;
mod args;
pub mod change;
mod dialect;
mod diff;
mod family;
mod filesystem;
mod help;
mod html;
pub mod semdif;

pub use apply::apply;
pub use apply::LinePlan;
pub use change::{
    Change, ChangeList, ChangeListIter, ChangeType, Content, ContentChangeContext, Digest,
    FileMoved, IdentifierRename, ImportMove, LineEdit, LineStart, NamedBlock, Scope,
};
pub use filesystem::{Error, FileSystem, MemoryFileSystem, NodeKind, StdFileSystem};
pub use semdif::SemdifFields;

pub(crate) use args::Sources;

use std::process::ExitCode;

/// An owned list of strings.
///
/// The list is built or stored as this type. A function that only reads it
/// borrows the list as `&[String]`.
pub type Strings = Vec<String>;

/// Compares two sources, or applies a semdif file to one directory.
///
/// Argument errors stop the command before a comparison or edit starts.
pub fn run() -> ExitCode {
    match args::parse_args() {
        args::Command::Help => {
            help::print_help();
            ExitCode::SUCCESS
        }
        args::Command::Version => {
            print_version();
            ExitCode::SUCCESS
        }
        args::Command::Compare(args) => {
            let fs = match filesystem_for(args.ignore.as_deref()) {
                Ok(fs) => fs,
                Err(message) => {
                    eprintln!("{message}");
                    return ExitCode::from(1);
                }
            };
            match diff::find_differences(&fs, &args.sources) {
                Ok(differences) => {
                    semdif::write_output(&fs, &args.output, &args.sources, &differences)
                }
                Err(message) => {
                    eprintln!("{message}");
                    ExitCode::from(1)
                }
            }
        }
        args::Command::Apply {
            semdif,
            source,
            ignore_hash,
            ignore,
        } => {
            let fs = match filesystem_for(ignore.as_deref()) {
                Ok(fs) => fs,
                Err(message) => {
                    eprintln!("{message}");
                    return ExitCode::from(1);
                }
            };
            match apply::apply(&fs, &semdif, &source, ignore_hash) {
                Ok(()) => ExitCode::SUCCESS,
                Err(message) => {
                    eprintln!("{message}");
                    ExitCode::from(1)
                }
            }
        }
        args::Command::Html {
            original,
            semdif,
            output,
        } => html::write_view(&StdFileSystem::new(), original.as_deref(), &semdif, &output),
    }
}

/// Writes the tool version to standard output.
///
/// `version` reports the package version and does nothing else.
fn print_version() {
    println!("{}", env!("CARGO_PKG_VERSION"));
    let _ = std::io::Write::flush(&mut std::io::stdout());
}

/// The filesystem for this command.
///
/// Without an ignore file, nothing is left out. The file's paths are the
/// filesystem's ignore list.
fn filesystem_for(ignore: Option<&str>) -> Result<StdFileSystem, String> {
    let Some(path) = ignore else {
        return Ok(StdFileSystem::new());
    };
    let text =
        std::fs::read_to_string(path).map_err(|error| format!("cannot read {path}: {error}"))?;
    Ok(StdFileSystem::with_ignores(filesystem::ignore_entries(
        &text,
    )))
}

/// The changes recorded by comparing `left` with `right`.
pub fn compare_changes(fs: &dyn FileSystem, left: &str, right: &str) -> Result<ChangeList, String> {
    let sources = Sources {
        left: left.to_string(),
        right: right.to_string(),
    };
    Ok(diff::find_differences(fs, &sources)?.changes)
}

/// The semdif text for `left` compared with `right`.
pub fn compare_sources(fs: &dyn FileSystem, left: &str, right: &str) -> Result<String, String> {
    Ok(semdif::document(&compare_changes(fs, left, right)?))
}
