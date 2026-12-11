//! Interacting with the filesystem (real or mocked), including walking directory
//! trees.
//!
//! The command uses [`StdFileSystem`]. A test that only cares which bytes are
//! at which path uses [`MemoryFileSystem`] and never touches the disk. The
//! round trip against the sample tree stays on [`StdFileSystem`].

use std::collections::BTreeMap;
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::Strings;

/// A file or a directory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeKind {
    File,
    Directory,
}

/// The filesystem operation that failed.
///
/// Each variant carries the sentence or fragment that failure prints. A read,
/// write, or similar names the path it used. A rename names the original path
/// and the updated path. A path check names the path that cannot be used.
#[derive(Debug)]
pub(crate) enum Operation {
    /// Reading a path failed.
    Read(&'static str),
    /// Writing a path failed.
    Write(&'static str),
    /// Deleting a file failed.
    Delete(&'static str),
    /// Moving a file from the original path to the updated path failed.
    Rename(&'static str),
    /// Creating a directory failed.
    Create(&'static str),
    /// Removing a directory failed.
    Remove(&'static str),
    /// Hashing a file failed.
    Hash(&'static str),
    /// The path has no file name to record.
    Name(&'static str),
    /// The walked path is not under the root.
    Relativize(&'static str),
    /// The change path leaves the source directory.
    Outside(&'static str),
}

impl Operation {
    pub(crate) const READ: Self = Self::Read("cannot read");
    pub(crate) const WRITE: Self = Self::Write("cannot write");
    pub(crate) const DELETE: Self = Self::Delete("cannot delete");
    pub(crate) const RENAME: Self = Self::Rename("cannot rename");
    pub(crate) const CREATE: Self = Self::Create("cannot create");
    pub(crate) const REMOVE: Self = Self::Remove("cannot remove");
    pub(crate) const HASH: Self = Self::Hash("cannot hash");
    pub(crate) const NAME: Self = Self::Name("cannot name");
    pub(crate) const RELATIVIZE: Self = Self::Relativize("cannot relativize");
    pub(crate) const OUTSIDE: Self =
        Self::Outside("change path must stay inside the source directory");

    /// The sentence or fragment this operation prints.
    fn text(&self) -> &'static str {
        match self {
            Self::Read(text)
            | Self::Write(text)
            | Self::Delete(text)
            | Self::Rename(text)
            | Self::Create(text)
            | Self::Remove(text)
            | Self::Hash(text)
            | Self::Name(text)
            | Self::Relativize(text)
            | Self::Outside(text) => text,
        }
    }
}

/// The path or paths a filesystem failure names.
///
/// A rename names the original path and the updated path. A change path that
/// leaves the source keeps the relative string.
#[derive(Debug)]
pub(crate) enum Paths {
    /// One path.
    One(PathBuf),
    /// The original path and the updated path.
    Rename { original: PathBuf, updated: PathBuf },
    /// The change path that leaves the source, as given.
    Relative(String),
}

/// A filesystem operation that failed.
///
/// The command prints one sentence and stops. The operation and its path are
/// the failure. An operating-system error is kept when the operation has one.
#[derive(Debug)]
pub struct Error {
    operation: Operation,
    paths: Paths,
    source: Option<io::Error>,
}

impl Error {
    /// Records a failed operation.
    ///
    /// `source` is the operating-system error. A path check has none.
    pub(crate) fn new(operation: Operation, paths: Paths, source: Option<io::Error>) -> Self {
        Self {
            operation,
            paths,
            source,
        }
    }
}

/// A filesystem failure for one path, or for the original path and the updated path.
///
/// The cause is included when the operation has one. A change path that leaves
/// the source keeps the relative string.
macro_rules! failed {
    (Read, $path:expr, $source:expr) => {
        failed!(@path $crate::filesystem::Operation::READ, $path, Some($source))
    };
    (Write, $path:expr, $source:expr) => {
        failed!(@path $crate::filesystem::Operation::WRITE, $path, Some($source))
    };
    (Delete, $path:expr, $source:expr) => {
        failed!(@path $crate::filesystem::Operation::DELETE, $path, Some($source))
    };
    (Create, $path:expr, $source:expr) => {
        failed!(@path $crate::filesystem::Operation::CREATE, $path, Some($source))
    };
    (Remove, $path:expr, $source:expr) => {
        failed!(@path $crate::filesystem::Operation::REMOVE, $path, Some($source))
    };
    (Hash, $path:expr, $source:expr) => {
        failed!(@path $crate::filesystem::Operation::HASH, $path, Some($source))
    };
    (Name, $path:expr) => {
        failed!(@path $crate::filesystem::Operation::NAME, $path, None)
    };
    (Relativize, $path:expr) => {
        failed!(@path $crate::filesystem::Operation::RELATIVIZE, $path, None)
    };
    (Rename, $original:expr, $updated:expr, $source:expr) => {
        failed!(
            @new
            $crate::filesystem::Operation::RENAME,
            $crate::filesystem::Paths::Rename {
                original: ($original).to_path_buf(),
                updated: ($updated).to_path_buf(),
            },
            Some($source)
        )
    };
    (Outside, $relative:expr) => {
        failed!(
            @new
            $crate::filesystem::Operation::OUTSIDE,
            $crate::filesystem::Paths::Relative(($relative).to_string()),
            None
        )
    };
    (@path $operation:expr, $path:expr, $source:expr) => {
        failed!(
            @new
            $operation,
            $crate::filesystem::Paths::One(($path).to_path_buf()),
            $source
        )
    };
    (@new $operation:expr, $paths:expr, $source:expr) => {
        $crate::filesystem::Error::new($operation, $paths, $source)
    };
}

pub(crate) use failed;

impl std::fmt::Display for Error {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let text = self.operation.text();
        match (&self.operation, &self.paths, &self.source) {
            (
                Operation::Read(_)
                | Operation::Write(_)
                | Operation::Delete(_)
                | Operation::Create(_)
                | Operation::Remove(_)
                | Operation::Hash(_),
                Paths::One(path),
                Some(source),
            ) => write!(formatter, "{text} {}: {source}", path.display()),
            (Operation::Name(_) | Operation::Relativize(_), Paths::One(path), _) => {
                write!(formatter, "{text} {}", path.display())
            }
            (Operation::Rename(_), Paths::Rename { original, updated }, Some(source)) => write!(
                formatter,
                "{text} {} to {}: {source}",
                original.display(),
                updated.display()
            ),
            (Operation::Outside(_), Paths::Relative(relative), _) => {
                write!(formatter, "{text}: {relative}")
            }
            _ => formatter.write_str(text),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.source
            .as_ref()
            .map(|source| source as &(dyn std::error::Error + 'static))
    }
}

impl From<Error> for String {
    fn from(error: Error) -> Self {
        error.to_string()
    }
}

/// The operations compare and apply perform on a tree.
///
/// `kind` is `Ok(None)` when the path is absent. `is_file` and `is_dir` return
/// a `kind` error instead of treating it as absence. `read` drains
/// [`FileSystem::open`] and reports the filesystem failure. `read_text` decodes
/// a file as UTF-8 and returns the underlying error.
/// [`FileSystem::ignores`] lists relative paths a source walk leaves out. An
/// entry matches that path and everything under it. `create_dir` creates
/// missing parents. `remove_dir` removes an empty directory and fails when the
/// directory still contains something. `rename` moves a file. The edit methods
/// reject a path that leaves the source. `write_file` and `rename_file` create
/// the destination's parent and leave the source root alone.
pub trait FileSystem {
    fn kind(&self, path: &Path) -> io::Result<Option<NodeKind>>;

    fn read_dir(&self, path: &Path) -> io::Result<Vec<(String, NodeKind)>>;

    fn open(&self, path: &Path) -> io::Result<Box<dyn Read>>;

    fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()>;

    fn create_dir(&self, path: &Path) -> io::Result<()>;

    fn remove_file(&self, path: &Path) -> io::Result<()>;

    fn remove_dir(&self, path: &Path) -> io::Result<()>;

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()>;

    /// Relative paths a source walk leaves out.
    ///
    /// An entry uses `/`. It matches that path and everything under it.
    /// `kind`, `read`, `write`, and the edit methods still see the path.
    fn ignores(&self) -> &[String];

    /// The whole contents of a file.
    fn read(&self, path: &Path) -> Result<Vec<u8>, Error> {
        let mut file = self
            .open(path)
            .map_err(|source| failed!(Read, path, source))?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)
            .map_err(|source| failed!(Read, path, source))?;
        Ok(bytes)
    }

    /// The SHA-256 of a file, read in chunks through [`FileSystem::open`].
    fn hash(&self, path: &Path) -> Result<[u8; 32], Error> {
        let mut file = self
            .open(path)
            .map_err(|source| failed!(Hash, path, source))?;
        let mut hasher = Sha256::new();
        let mut buffer = [0_u8; HASH_BUFFER_SIZE];
        loop {
            let count = file
                .read(&mut buffer)
                .map_err(|source| failed!(Hash, path, source))?;
            if count == 0 {
                break;
            }
            hasher.update(&buffer[..count]);
        }
        Ok(hasher.finalize().into())
    }

    /// Whether `kind` reports a file.
    ///
    /// Absence is `Ok(false)`. A `kind` error is returned with `path`.
    fn is_file(&self, path: &Path) -> Result<bool, Error> {
        match self.kind(path) {
            Ok(kind) => Ok(kind == Some(NodeKind::File)),
            Err(source) => Err(failed!(Read, path, source)),
        }
    }

    /// Whether `kind` reports a directory.
    ///
    /// Absence is `Ok(false)`. A `kind` error is returned with `path`.
    fn is_dir(&self, path: &Path) -> Result<bool, Error> {
        match self.kind(path) {
            Ok(kind) => Ok(kind == Some(NodeKind::Directory)),
            Err(source) => Err(failed!(Read, path, source)),
        }
    }

    /// Whether a source-relative path is covered by [`FileSystem::ignores`].
    fn is_ignored(&self, relative: &str) -> bool {
        self.ignores().iter().any(|ignore| {
            relative == ignore
                || relative
                    .strip_prefix(ignore.as_str())
                    .is_some_and(|rest| rest.starts_with('/'))
        })
    }

    /// The directory from which a source's relative paths are read.
    ///
    /// A single file and a directory tree can then be read in the same way.
    /// A `kind` error is the same error [`FileSystem::is_file`] returns.
    fn source_base<'a>(&self, path: &'a Path) -> Result<&'a Path, Error> {
        if self.is_file(path)? {
            Ok(path
                .parent()
                .filter(|parent| !parent.as_os_str().is_empty())
                .unwrap_or(Path::new(".")))
        } else {
            Ok(path)
        }
    }

    /// The files that belong to a source.
    ///
    /// A directory contributes the files under it, and a file contributes itself.
    /// A path on [`FileSystem::ignores`] is omitted, along with everything under it.
    fn collect_files(&self, root: &Path) -> Result<Strings, Error> {
        if self.is_file(root)? {
            let name = root.file_name().ok_or_else(|| failed!(Name, root))?;
            return Ok(vec![name.to_string_lossy().into_owned()]);
        }
        let mut files = Vec::new();
        visit_files(self, root, root, &mut files)?;
        Ok(files)
    }

    /// The directories that belong to a source.
    ///
    /// Empty directories are part of the tree even though they contain no files.
    /// A path on [`FileSystem::ignores`] is omitted, along with everything under it.
    fn collect_directories(&self, root: &Path) -> Result<Strings, Error> {
        if self.is_file(root)? {
            return Ok(Vec::new());
        }
        let mut directories = Vec::new();
        visit_directories(self, root, root, &mut directories)?;
        Ok(directories)
    }

    /// Writes one file in the source directory.
    ///
    /// An added file is created. A changed file is replaced with the recorded bytes.
    fn write_file(&self, root: &Path, relative: &str, contents: &[u8]) -> Result<(), Error> {
        let path = path_inside(root, relative)?;
        create_parent(self, root, &path)?;
        self.write(&path, contents)
            .map_err(|source| failed!(Write, path, source))
    }

    /// Removes one file from the source directory.
    ///
    /// The semdif records the path relative to that directory.
    fn delete_file(&self, root: &Path, relative: &str) -> Result<(), Error> {
        let path = path_inside(root, relative)?;
        self.remove_file(&path)
            .map_err(|source| failed!(Delete, path, source))
    }

    /// Moves one file inside the source directory.
    ///
    /// The semdif records the old and new paths relative to that directory.
    fn rename_file(&self, root: &Path, from: &str, to: &str) -> Result<(), Error> {
        let from_path = path_inside(root, from)?;
        let to_path = path_inside(root, to)?;
        create_parent(self, root, &to_path)?;
        self.rename(&from_path, &to_path)
            .map_err(|source| failed!(Rename, from_path, to_path, source))
    }

    /// Creates one directory in the source.
    ///
    /// The semdif records an empty directory that exists only on the other side.
    fn add_directory(&self, root: &Path, relative: &str) -> Result<(), Error> {
        let path = path_inside(root, relative)?;
        self.create_dir(&path)
            .map_err(|source| failed!(Create, path, source))
    }

    /// Removes one empty directory from the source.
    ///
    /// Files inside it have already been moved or deleted. A directory that still
    /// holds something is left in place and reported.
    fn remove_directory(&self, root: &Path, relative: &str) -> Result<(), Error> {
        let path = path_inside(root, relative)?;
        self.remove_dir(&path)
            .map_err(|source| failed!(Remove, path, source))
    }

    /// The whole contents of a file, decoded as UTF-8.
    ///
    /// A failure is the underlying error.
    fn read_text(&self, path: &Path) -> io::Result<String> {
        let mut file = self.open(path)?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        String::from_utf8(bytes).map_err(|_| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "stream did not contain valid UTF-8",
            )
        })
    }
}

const HASH_BUFFER_SIZE: usize = 8 * 1024;

/// The operating system's files.
///
/// A new filesystem ignores nothing. [`StdFileSystem::with_ignores`] sets the paths a
/// source walk leaves out.
pub struct StdFileSystem {
    ignores: Strings,
}

impl Default for StdFileSystem {
    /// A filesystem that ignores nothing.
    fn default() -> Self {
        Self::new()
    }
}

impl StdFileSystem {
    pub fn new() -> Self {
        Self::with_ignores(std::iter::empty::<String>())
    }

    pub fn with_ignores(ignores: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            ignores: ignore_list(ignores),
        }
    }
}

impl FileSystem for StdFileSystem {
    fn ignores(&self) -> &[String] {
        &self.ignores
    }

    fn kind(&self, path: &Path) -> io::Result<Option<NodeKind>> {
        match std::fs::metadata(path) {
            Ok(metadata) if metadata.is_dir() => Ok(Some(NodeKind::Directory)),
            Ok(metadata) if metadata.is_file() => Ok(Some(NodeKind::File)),
            Ok(_) => Ok(None),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }

    fn read_dir(&self, path: &Path) -> io::Result<Vec<(String, NodeKind)>> {
        let mut found = Vec::new();
        for entry in std::fs::read_dir(path)? {
            let entry = entry?;
            let Some(kind) = self.kind(&entry.path())? else {
                continue;
            };
            found.push((entry.file_name().to_string_lossy().into_owned(), kind));
        }
        Ok(found)
    }

    fn open(&self, path: &Path) -> io::Result<Box<dyn Read>> {
        Ok(Box::new(std::fs::File::open(path)?))
    }

    fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        std::fs::write(path, bytes)
    }

    fn create_dir(&self, path: &Path) -> io::Result<()> {
        std::fs::create_dir_all(path)
    }

    fn remove_file(&self, path: &Path) -> io::Result<()> {
        std::fs::remove_file(path)
    }

    fn remove_dir(&self, path: &Path) -> io::Result<()> {
        std::fs::remove_dir(path)
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        std::fs::rename(from, to)
    }
}

/// A tree held in memory.
///
/// Paths are a sequence of names. A leading slash does not start a second tree.
pub struct MemoryFileSystem {
    root: std::cell::RefCell<Node>,
    ignores: Strings,
}

enum Node {
    File(Vec<u8>),
    Dir(BTreeMap<String, Node>),
}

impl Default for MemoryFileSystem {
    /// A tree that ignores nothing.
    fn default() -> Self {
        Self::new()
    }
}

impl MemoryFileSystem {
    /// A tree that ignores nothing.
    pub fn new() -> Self {
        Self::with_ignores(std::iter::empty::<String>())
    }

    pub fn with_ignores(ignores: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            root: std::cell::RefCell::new(Node::Dir(BTreeMap::new())),
            ignores: ignore_list(ignores),
        }
    }
}

impl FileSystem for MemoryFileSystem {
    fn ignores(&self) -> &[String] {
        &self.ignores
    }

    fn kind(&self, path: &Path) -> io::Result<Option<NodeKind>> {
        let parts = components(path);
        let root = self.root.borrow();
        Ok(walk(&root, &parts).map(Node::kind))
    }

    fn read_dir(&self, path: &Path) -> io::Result<Vec<(String, NodeKind)>> {
        let parts = components(path);
        let root = self.root.borrow();
        let node = require(walk(&root, &parts))?;
        match node {
            Node::Dir(children) => Ok(children
                .iter()
                .map(|(name, child)| (name.clone(), child.kind()))
                .collect()),
            Node::File(_) => Err(not_dir()),
        }
    }

    fn open(&self, path: &Path) -> io::Result<Box<dyn Read>> {
        let parts = components(path);
        let root = self.root.borrow();
        let node = require(walk(&root, &parts))?;
        match node {
            Node::File(bytes) => Ok(Box::new(std::io::Cursor::new(bytes.clone()))),
            Node::Dir(_) => Err(not_file()),
        }
    }

    fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        let parts = components(path);
        let (parent, name) = split_name(&parts)?;
        let mut root = self.root.borrow_mut();
        let directory = require_mut(walk_mut(&mut root, parent))?;
        match directory {
            Node::Dir(children) => {
                if let Some(Node::Dir(_)) = children.get(name) {
                    return Err(not_file());
                }
                children.insert(name.to_string(), Node::File(bytes.to_vec()));
                Ok(())
            }
            Node::File(_) => Err(not_dir()),
        }
    }

    fn create_dir(&self, path: &Path) -> io::Result<()> {
        let parts = components(path);
        let mut root = self.root.borrow_mut();
        ensure_dir(&mut root, &parts)
    }

    fn remove_file(&self, path: &Path) -> io::Result<()> {
        let parts = components(path);
        let (parent, name) = split_name(&parts)?;
        let mut root = self.root.borrow_mut();
        let directory = require_mut(walk_mut(&mut root, parent))?;
        match directory {
            Node::Dir(children) => match children.get(name) {
                Some(Node::File(_)) => {
                    children.remove(name);
                    Ok(())
                }
                Some(Node::Dir(_)) => Err(not_file()),
                None => Err(missing()),
            },
            Node::File(_) => Err(not_dir()),
        }
    }

    fn remove_dir(&self, path: &Path) -> io::Result<()> {
        let parts = components(path);
        let (parent, name) = split_name(&parts)?;
        let mut root = self.root.borrow_mut();
        let directory = require_mut(walk_mut(&mut root, parent))?;
        match directory {
            Node::Dir(children) => match children.get(name) {
                Some(Node::Dir(nested)) if nested.is_empty() => {
                    children.remove(name);
                    Ok(())
                }
                Some(Node::Dir(_)) => Err(io::Error::new(
                    io::ErrorKind::DirectoryNotEmpty,
                    "directory not empty",
                )),
                Some(Node::File(_)) => Err(not_dir()),
                None => Err(missing()),
            },
            Node::File(_) => Err(not_dir()),
        }
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        let bytes = {
            let from_parts = components(from);
            let root = self.root.borrow();
            let node = require(walk(&root, &from_parts))?;
            match node {
                Node::File(bytes) => bytes.clone(),
                Node::Dir(_) => return Err(not_file()),
            }
        };
        {
            let to_parts = components(to);
            let (parent, name) = split_name(&to_parts)?;
            let root = self.root.borrow();
            match require(walk(&root, parent))? {
                Node::Dir(children) => {
                    if matches!(children.get(name), Some(Node::Dir(_))) {
                        return Err(not_file());
                    }
                }
                Node::File(_) => return Err(not_dir()),
            }
        }
        self.remove_file(from)?;
        self.write(to, &bytes)
    }
}

impl Node {
    fn kind(&self) -> NodeKind {
        match self {
            Node::File(_) => NodeKind::File,
            Node::Dir(_) => NodeKind::Directory,
        }
    }
}

/// The paths listed in an ignore file.
///
/// Each line is one relative path. A blank line is skipped.
pub(crate) fn ignore_entries(text: &str) -> Strings {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect()
}

fn ignore_list(ignores: impl IntoIterator<Item = impl Into<String>>) -> Strings {
    ignores
        .into_iter()
        .map(|entry| entry.into().replace('\\', "/"))
        .collect()
}

fn visit_files(
    fs: &(impl FileSystem + ?Sized),
    root: &Path,
    dir: &Path,
    files: &mut Strings,
) -> Result<(), Error> {
    let entries = fs
        .read_dir(dir)
        .map_err(|source| failed!(Read, dir, source))?;
    for (name, kind) in entries {
        let path = dir.join(&name);
        let relative = relative_to(root, &path)?;
        if fs.is_ignored(&relative) {
            continue;
        }
        match kind {
            NodeKind::Directory => visit_files(fs, root, &path, files)?,
            NodeKind::File => files.push(relative),
        }
    }
    Ok(())
}

fn visit_directories(
    fs: &(impl FileSystem + ?Sized),
    root: &Path,
    dir: &Path,
    directories: &mut Strings,
) -> Result<(), Error> {
    let entries = fs
        .read_dir(dir)
        .map_err(|source| failed!(Read, dir, source))?;
    for (name, kind) in entries {
        if kind != NodeKind::Directory {
            continue;
        }
        let path = dir.join(&name);
        let relative = relative_to(root, &path)?;
        if fs.is_ignored(&relative) {
            continue;
        }
        directories.push(relative);
        visit_directories(fs, root, &path, directories)?;
    }
    Ok(())
}

fn relative_to(root: &Path, path: &Path) -> Result<String, Error> {
    let relative = path
        .strip_prefix(root)
        .map_err(|_| failed!(Relativize, path))?;
    Ok(relative.to_string_lossy().replace('\\', "/"))
}

fn create_parent(fs: &(impl FileSystem + ?Sized), root: &Path, path: &Path) -> Result<(), Error> {
    if let Some(parent) = path.parent() {
        if parent != root && !parent.as_os_str().is_empty() {
            fs.create_dir(parent)
                .map_err(|source| failed!(Create, parent, source))?;
        }
    }
    Ok(())
}

/// A path that stays inside the source directory.
///
/// Change paths come from the semdif file, so a path that leaves the directory is rejected.
pub(crate) fn path_inside(root: &Path, relative: &str) -> Result<PathBuf, Error> {
    let path = Path::new(relative);
    if relative.is_empty()
        || path.is_absolute()
        || path
            .components()
            .any(|component| matches!(component, Component::ParentDir))
    {
        return Err(failed!(Outside, relative));
    }
    Ok(root.join(path))
}

fn components(path: &Path) -> Strings {
    let mut parts = Vec::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => parts.push(part.to_string_lossy().into_owned()),
            Component::ParentDir => {
                parts.pop();
            }
            Component::CurDir | Component::RootDir | Component::Prefix(_) => {}
        }
    }
    parts
}

fn split_name(parts: &[String]) -> io::Result<(&[String], &str)> {
    match parts.split_last() {
        Some((name, parent)) => Ok((parent, name)),
        None => Err(io::Error::new(io::ErrorKind::InvalidInput, "path is empty")),
    }
}

fn walk<'a>(node: &'a Node, parts: &[String]) -> Option<&'a Node> {
    let mut current = node;
    for part in parts {
        match current {
            Node::Dir(children) => current = children.get(part)?,
            Node::File(_) => return None,
        }
    }
    Some(current)
}

fn walk_mut<'a>(node: &'a mut Node, parts: &[String]) -> Option<&'a mut Node> {
    let mut current = node;
    for part in parts {
        match current {
            Node::Dir(children) => current = children.get_mut(part)?,
            Node::File(_) => return None,
        }
    }
    Some(current)
}

fn require(node: Option<&Node>) -> io::Result<&Node> {
    node.ok_or_else(missing)
}

fn require_mut(node: Option<&mut Node>) -> io::Result<&mut Node> {
    node.ok_or_else(missing)
}

fn ensure_dir(node: &mut Node, parts: &[String]) -> io::Result<()> {
    if parts.is_empty() {
        return match node {
            Node::Dir(_) => Ok(()),
            Node::File(_) => Err(not_dir()),
        };
    }
    match node {
        Node::File(_) => Err(not_dir()),
        Node::Dir(children) => {
            let child = children
                .entry(parts[0].clone())
                .or_insert_with(|| Node::Dir(BTreeMap::new()));
            ensure_dir(child, &parts[1..])
        }
    }
}

fn missing() -> io::Error {
    io::Error::new(io::ErrorKind::NotFound, "not found")
}

fn not_dir() -> io::Error {
    io::Error::new(io::ErrorKind::NotADirectory, "not a directory")
}

fn not_file() -> io::Error {
    io::Error::new(io::ErrorKind::Other, "not a file")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_keeps_its_bytes_and_an_empty_directory_can_be_removed() {
        let fs = MemoryFileSystem::new();
        fs.create_dir(Path::new("left/nested")).unwrap();
        fs.write(Path::new("left/nested/note.txt"), b"hello")
            .unwrap();
        assert_eq!(
            fs.read(Path::new("left/nested/note.txt")).unwrap(),
            b"hello"
        );
        assert_eq!(
            fs.kind(Path::new("left/nested")).unwrap(),
            Some(NodeKind::Directory)
        );
        assert!(fs.remove_dir(Path::new("left/nested")).is_err());
        fs.remove_file(Path::new("left/nested/note.txt")).unwrap();
        fs.remove_dir(Path::new("left/nested")).unwrap();
        assert_eq!(fs.kind(Path::new("left/nested")).unwrap(), None);
    }

    #[test]
    fn rename_moves_a_file_and_open_reads_past_one_chunk() {
        let fs = MemoryFileSystem::new();
        let mut bytes = vec![1_u8; 9_000];
        bytes[8_500] = 7;
        fs.create_dir(Path::new("src")).unwrap();
        fs.write(Path::new("src/old.bin"), &bytes).unwrap();
        fs.create_dir(Path::new("dst")).unwrap();
        fs.rename(Path::new("src/old.bin"), Path::new("dst/new.bin"))
            .unwrap();
        let mut file = fs.open(Path::new("dst/new.bin")).unwrap();
        let mut buffer = [0_u8; 8 * 1024];
        let first = file.read(&mut buffer).unwrap();
        let mut rest = Vec::new();
        file.read_to_end(&mut rest).unwrap();
        assert_eq!(first, 8 * 1024);
        assert_eq!(rest.len(), 9_000 - 8 * 1024);
        assert_eq!(rest[8_500 - 8 * 1024], 7);
    }

    #[test]
    fn an_ignore_path_covers_that_path_and_its_children() {
        let fs = MemoryFileSystem::with_ignores(["target"]);
        assert!(fs.is_ignored("target"));
        assert!(fs.is_ignored("target/skip.txt"));
        assert!(!fs.is_ignored("src/target"));
        assert!(!fs.is_ignored("src/target/lib.rs"));
        assert!(!fs.is_ignored("targeting"));
        let open = MemoryFileSystem::new();
        assert!(open.ignores().is_empty());
        assert!(!open.is_ignored("target"));
        assert!(!open.is_ignored("target/skip.txt"));
    }

    #[test]
    fn ignore_entries_keep_each_path_and_skip_blank_lines() {
        let entries = ignore_entries("target\n\n  build.txt \n");
        assert_eq!(entries, vec!["target".to_string(), "build.txt".to_string()]);
        let fs = MemoryFileSystem::with_ignores(entries);
        assert!(fs.is_ignored("target/skip.txt"));
        assert!(fs.is_ignored("build.txt"));
        assert!(!fs.is_ignored("src/main.rs"));
    }

    /// A filesystem whose `kind` always fails.
    ///
    /// `collect_files` must report that failure. Falling through to `read_dir`
    /// would name a different operation.
    struct Unreadable;

    impl FileSystem for Unreadable {
        fn kind(&self, _path: &Path) -> io::Result<Option<NodeKind>> {
            Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "permission denied",
            ))
        }

        fn read_dir(&self, path: &Path) -> io::Result<Vec<(String, NodeKind)>> {
            Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!("read_dir {}", path.display()),
            ))
        }

        fn open(&self, _path: &Path) -> io::Result<Box<dyn Read>> {
            Err(io::Error::new(io::ErrorKind::Other, "unused"))
        }

        fn write(&self, _path: &Path, _bytes: &[u8]) -> io::Result<()> {
            Err(io::Error::new(io::ErrorKind::Other, "unused"))
        }

        fn create_dir(&self, _path: &Path) -> io::Result<()> {
            Err(io::Error::new(io::ErrorKind::Other, "unused"))
        }

        fn remove_file(&self, _path: &Path) -> io::Result<()> {
            Err(io::Error::new(io::ErrorKind::Other, "unused"))
        }

        fn remove_dir(&self, _path: &Path) -> io::Result<()> {
            Err(io::Error::new(io::ErrorKind::Other, "unused"))
        }

        fn rename(&self, _from: &Path, _to: &Path) -> io::Result<()> {
            Err(io::Error::new(io::ErrorKind::Other, "unused"))
        }

        fn ignores(&self) -> &[String] {
            &[]
        }
    }

    #[test]
    fn a_root_that_cannot_be_stated_reports_that_error() {
        let fs = Unreadable;
        let error = fs.collect_files(Path::new("secret")).unwrap_err();
        assert_eq!(error.to_string(), "cannot read secret: permission denied");
        assert_eq!(
            std::error::Error::source(&error).unwrap().to_string(),
            "permission denied"
        );
        assert_eq!(
            fs.is_dir(Path::new("secret")).unwrap_err().to_string(),
            "cannot read secret: permission denied"
        );
        assert_eq!(
            fs.source_base(Path::new("secret")).unwrap_err().to_string(),
            "cannot read secret: permission denied"
        );
    }

    #[test]
    fn an_edit_that_leaves_the_source_is_rejected() {
        let fs = MemoryFileSystem::new();
        let root = Path::new("src");
        let message = "change path must stay inside the source directory: ../out";
        assert_eq!(stopped(fs.write_file(root, "../out", b"x")), message);
        assert_eq!(stopped(fs.delete_file(root, "../out")), message);
        assert_eq!(stopped(fs.rename_file(root, "a", "../out")), message);
        assert_eq!(stopped(fs.rename_file(root, "../out", "a")), message);
        assert_eq!(stopped(fs.add_directory(root, "../out")), message);
        assert_eq!(stopped(fs.remove_directory(root, "../out")), message);
        assert_eq!(
            stopped(fs.write_file(root, "", b"x")),
            "change path must stay inside the source directory: "
        );
        let absolute = std::env::temp_dir();
        let absolute = absolute.to_str().expect("temporary directory");
        assert_eq!(
            stopped(fs.write_file(root, absolute, b"x")),
            format!("change path must stay inside the source directory: {absolute}")
        );
        assert!(
            std::error::Error::source(&fs.write_file(root, "../out", b"x").unwrap_err()).is_none()
        );
    }

    #[test]
    fn a_failed_edit_names_the_operation_and_leaves_the_tree() {
        let fs = MemoryFileSystem::new();
        let root = Path::new("src");
        fs.create_dir(root).unwrap();
        fs.write(Path::new("src/note"), b"hello").unwrap();
        fs.create_dir(Path::new("src/empty")).unwrap();
        fs.create_dir(Path::new("src/full")).unwrap();
        fs.write(Path::new("src/full/child"), b"x").unwrap();

        assert_eq!(
            stopped(fs.write_file(root, "empty", b"next")),
            format!("cannot write {}: not a file", root.join("empty").display())
        );
        assert_eq!(
            stopped(fs.write_file(root, "note/child", b"next")),
            format!(
                "cannot create {}: not a directory",
                root.join("note").display()
            )
        );
        assert_eq!(
            stopped(fs.delete_file(root, "missing")),
            format!(
                "cannot delete {}: not found",
                root.join("missing").display()
            )
        );
        assert_eq!(
            stopped(fs.delete_file(root, "empty")),
            format!("cannot delete {}: not a file", root.join("empty").display())
        );
        assert_eq!(
            stopped(fs.rename_file(root, "missing", "other")),
            format!(
                "cannot rename {} to {}: not found",
                root.join("missing").display(),
                root.join("other").display()
            )
        );
        assert_eq!(
            stopped(fs.rename_file(root, "empty", "moved")),
            format!(
                "cannot rename {} to {}: not a file",
                root.join("empty").display(),
                root.join("moved").display()
            )
        );
        assert_eq!(
            stopped(fs.rename_file(root, "note", "empty")),
            format!(
                "cannot rename {} to {}: not a file",
                root.join("note").display(),
                root.join("empty").display()
            )
        );
        assert_eq!(
            stopped(fs.add_directory(root, "note")),
            format!(
                "cannot create {}: not a directory",
                root.join("note").display()
            )
        );
        assert_eq!(
            stopped(fs.remove_directory(root, "full")),
            format!(
                "cannot remove {}: directory not empty",
                root.join("full").display()
            )
        );
        assert_eq!(
            stopped(fs.remove_directory(root, "missing")),
            format!(
                "cannot remove {}: not found",
                root.join("missing").display()
            )
        );
        assert_eq!(
            stopped(fs.remove_directory(root, "note")),
            format!(
                "cannot remove {}: not a directory",
                root.join("note").display()
            )
        );
        assert_eq!(fs.read(Path::new("src/note")).unwrap(), b"hello");
        assert_eq!(
            fs.kind(Path::new("src/empty")).unwrap(),
            Some(NodeKind::Directory)
        );
        assert_eq!(fs.read(Path::new("src/full/child")).unwrap(), b"x");
    }

    #[test]
    fn a_missing_directory_cannot_be_listed() {
        let fs = MemoryFileSystem::new();
        let missing = Path::new("missing");
        let message = format!("cannot read {}: not found", missing.display());
        assert_eq!(stopped(fs.collect_files(missing)), message);
        assert_eq!(stopped(fs.collect_directories(missing)), message);
    }

    #[test]
    fn a_file_without_a_name_cannot_be_listed() {
        let fs = MemoryFileSystem::new();
        fs.write(Path::new("note"), b"x").unwrap();
        let path = Path::new("note/child/..");
        assert_eq!(
            stopped(fs.collect_files(path)),
            format!("cannot name {}", path.display())
        );
    }

    #[test]
    fn a_walk_entry_outside_the_root_cannot_be_named() {
        let outside = std::env::temp_dir();
        let fs = ListsAbsolute {
            entry: outside.to_string_lossy().into_owned(),
        };
        assert_eq!(
            stopped(fs.collect_files(Path::new("root"))),
            format!("cannot relativize {}", outside.display())
        );
    }

    #[test]
    fn a_missing_file_cannot_be_read_or_hashed() {
        let fs = MemoryFileSystem::new();
        let missing = Path::new("src/note");
        assert_eq!(
            fs.read(missing).unwrap_err().to_string(),
            format!("cannot read {}: not found", missing.display())
        );
        assert_eq!(
            fs.hash(missing).unwrap_err().to_string(),
            format!("cannot hash {}: not found", missing.display())
        );
        assert_eq!(fs.read_text(missing).unwrap_err().to_string(), "not found");
    }

    #[test]
    fn bytes_that_are_not_text_cannot_be_read_as_text() {
        let fs = MemoryFileSystem::new();
        fs.write(Path::new("note"), &[0xff, 0xfe]).unwrap();
        assert_eq!(
            fs.read_text(Path::new("note")).unwrap_err().to_string(),
            "stream did not contain valid UTF-8"
        );
    }

    #[test]
    fn a_file_and_a_directory_cannot_stand_in_for_each_other() {
        let fs = MemoryFileSystem::new();
        fs.write(Path::new("note"), b"x").unwrap();
        fs.create_dir(Path::new("dir")).unwrap();
        match fs.open(Path::new("dir")) {
            Ok(_) => panic!("a directory was opened as a file"),
            Err(error) => assert_eq!(error.to_string(), "not a file"),
        }
        assert_eq!(
            fs.read_dir(Path::new("note")).unwrap_err().to_string(),
            "not a directory"
        );
        assert_eq!(
            fs.remove_file(Path::new("dir")).unwrap_err().to_string(),
            "not a file"
        );
        assert_eq!(
            fs.remove_dir(Path::new("note")).unwrap_err().to_string(),
            "not a directory"
        );
        assert_eq!(
            fs.rename(Path::new("dir"), Path::new("other"))
                .unwrap_err()
                .to_string(),
            "not a file"
        );
        assert_eq!(
            fs.write(Path::new(""), b"x").unwrap_err().to_string(),
            "path is empty"
        );
        assert_eq!(
            fs.write(Path::new("missing/child"), b"x")
                .unwrap_err()
                .to_string(),
            "not found"
        );
        assert_eq!(fs.read(Path::new("note")).unwrap(), b"x");
        assert_eq!(fs.kind(Path::new("other")).unwrap(), None);
        assert_eq!(fs.kind(Path::new("missing")).unwrap(), None);
    }

    /// The sentence a failed filesystem operation returns to its caller.
    fn stopped<T>(result: Result<T, Error>) -> String {
        match result {
            Ok(_) => panic!("the edit should have failed"),
            Err(error) => String::from(error),
        }
    }

    /// A directory listing that names a path outside the walk root.
    ///
    /// The walk rejects that entry. Recording it would claim a path that was not
    /// under the root.
    struct ListsAbsolute {
        entry: String,
    }

    impl FileSystem for ListsAbsolute {
        fn kind(&self, path: &Path) -> io::Result<Option<NodeKind>> {
            if path == Path::new("root") {
                Ok(Some(NodeKind::Directory))
            } else {
                Ok(None)
            }
        }

        fn read_dir(&self, path: &Path) -> io::Result<Vec<(String, NodeKind)>> {
            if path == Path::new("root") {
                Ok(vec![(self.entry.clone(), NodeKind::File)])
            } else {
                Ok(Vec::new())
            }
        }

        fn open(&self, path: &Path) -> io::Result<Box<dyn Read>> {
            Err(io::Error::other(format!("open {}", path.display())))
        }

        fn write(&self, path: &Path, _bytes: &[u8]) -> io::Result<()> {
            Err(io::Error::other(format!("write {}", path.display())))
        }

        fn create_dir(&self, path: &Path) -> io::Result<()> {
            Err(io::Error::other(format!("create {}", path.display())))
        }

        fn remove_file(&self, path: &Path) -> io::Result<()> {
            Err(io::Error::other(format!("delete {}", path.display())))
        }

        fn remove_dir(&self, path: &Path) -> io::Result<()> {
            Err(io::Error::other(format!("remove {}", path.display())))
        }

        fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
            Err(io::Error::other(format!(
                "rename {} {}",
                from.display(),
                to.display()
            )))
        }

        fn ignores(&self) -> &[String] {
            &[]
        }
    }
}
