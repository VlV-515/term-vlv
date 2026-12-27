//! Files of this Mac and of the servers with an open session, with the same operations.

use crate::connection;
use crate::error::{AppError, Result};
use russh_sftp::client::error::Error as SftpError;
use russh_sftp::client::{Config, SftpSession};
use russh_sftp::protocol::{FileAttributes, OpenFlags, StatusCode};
use serde::Serialize;
use std::collections::HashMap;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::sync::{Mutex, Notify};

/// What a preview reads at most.
const PREVIEW: usize = 256 * 1024;
const CHUNK: usize = 256 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Folder,
    File,
    Link,
    Other,
}

#[derive(Debug, Clone, Copy)]
struct Info {
    kind: Kind,
    size: u64,
    modified: u64,
    mode: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub name: String,
    pub kind: Kind,
    /// A folder, or a link to one.
    pub opens: bool,
    pub size: u64,
    /// Unix time.
    pub modified: u64,
    pub mode: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Listing {
    pub path: String,
    pub entries: Vec<Entry>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Preview {
    /// Nothing when it is not text.
    pub text: Option<String>,
    pub truncated: bool,
    pub size: u64,
}

fn from_io(error: std::io::Error) -> AppError {
    let code = match error.kind() {
        std::io::ErrorKind::NotFound => "missing",
        std::io::ErrorKind::PermissionDenied => "denied",
        std::io::ErrorKind::AlreadyExists => "exists",
        _ => "io",
    };
    AppError::new(code, error.to_string())
}

fn from_sftp(error: SftpError) -> AppError {
    match error {
        SftpError::Status(status) => {
            let code = match status.status_code {
                StatusCode::NoSuchFile => "missing",
                StatusCode::PermissionDenied => "denied",
                StatusCode::NoConnection | StatusCode::ConnectionLost => "disconnected",
                _ => "io",
            };
            AppError::new(code, status.error_message)
        }
        SftpError::IO(text) | SftpError::UnexpectedBehavior(text) => AppError::new("disconnected", text),
        SftpError::Timeout => AppError::new("timeout", ""),
        other => AppError::new("io", other.to_string()),
    }
}

/// The file channel of a pane. Dropping it ends its `ssh`, not the session of the terminal.
pub struct Remote {
    sftp: SftpSession,
    /// Name, user and address, to notice that the pane has another server now.
    server: String,
    process: std::sync::Mutex<tokio::process::Child>,
}

#[derive(Clone)]
pub enum Place {
    Mac,
    Server(Arc<Remote>),
}

pub fn join(folder: &str, name: &str) -> String {
    format!("{}/{name}", folder.trim_end_matches('/'))
}

fn valid_name(name: &str) -> Result<()> {
    if name.is_empty() || name == "." || name == ".." || name.contains(['/', '\0']) {
        return Err(AppError::new("bad_name", name));
    }
    Ok(())
}

fn info_of(attributes: &FileAttributes) -> Info {
    let kind = if attributes.is_symlink() {
        Kind::Link
    } else if attributes.is_dir() {
        Kind::Folder
    } else if attributes.is_regular() || attributes.permissions.is_none() {
        Kind::File
    } else {
        Kind::Other
    };
    Info {
        kind,
        size: attributes.size.unwrap_or(0),
        modified: attributes.mtime.unwrap_or(0).into(),
        mode: attributes.permissions.unwrap_or(0) & 0o7777,
    }
}

fn info_here(metadata: &std::fs::Metadata) -> Info {
    let kind = match metadata.file_type() {
        kind if kind.is_symlink() => Kind::Link,
        kind if kind.is_dir() => Kind::Folder,
        kind if kind.is_file() => Kind::File,
        _ => Kind::Other,
    };
    Info { kind, size: metadata.len(), modified: metadata.mtime().max(0) as u64, mode: metadata.mode() & 0o7777 }
}

fn mode_text(mode: u32) -> String {
    (0..9).rev().map(|bit| if mode & (1 << bit) == 0 { '-' } else { ['x', 'w', 'r'][bit % 3] }).collect()
}

impl Place {
    /// Opens the file channel of a pane with a session.
    pub async fn connect(sockets: &Path) -> Result<Place> {
        let gone = || AppError::new("disconnected", "");
        let number = connection::latest(sockets).ok_or_else(gone)?;
        let folder = sockets.to_path_buf();
        let server = crate::commands::blocking(move || Ok(connection::server(&folder, number))).await?.ok_or_else(gone)?.key();
        let mut process = connection::files_channel(sockets, number)?.spawn()?;
        let stream = tokio::io::join(process.stdout.take().unwrap(), process.stdin.take().unwrap());
        // A slow network can take long to accept what is already on its way.
        let config = Config { request_timeout_secs: 60, ..Config::default() };
        let opened = tokio::time::timeout(Duration::from_secs(15), SftpSession::new_with_config(stream, config)).await;
        let sftp = match opened {
            Ok(Ok(sftp)) => sftp,
            Ok(Err(error)) => return Err(AppError::new("no_files", error.to_string())),
            Err(_) => return Err(AppError::new("timeout", "")),
        };
        Ok(Place::Server(Arc::new(Remote { sftp, server, process: std::sync::Mutex::new(process) })))
    }

    fn alive(&self) -> bool {
        match self {
            Place::Mac => true,
            Place::Server(remote) => matches!(remote.process.lock().unwrap().try_wait(), Ok(None)),
        }
    }

    fn is(&self, server: &str) -> bool {
        matches!(self, Place::Server(remote) if remote.server == server)
    }

    fn same_channel(&self, other: &Place) -> bool {
        match (self, other) {
            (Place::Mac, Place::Mac) => true,
            (Place::Server(a), Place::Server(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }

    /// Whether `folder` of this place is also seen from the other. Two panes can have the same
    /// server, with the same name or not, and a server can be this Mac. Only a look can tell.
    async fn shares(&self, folder: &str, other: &Place) -> Result<bool> {
        if self.same_channel(other) {
            return Ok(true);
        }
        let mark = join(folder, &format!(".term-vlv-{}.mark", uuid::Uuid::new_v4().simple()));
        self.writer(&mark).await?.shutdown().await.map_err(from_io)?;
        let seen = other.info(&mark).await;
        self.delete_tree(&mark).await?;
        // Without an answer, nothing should be deleted.
        Ok(seen?.is_some())
    }

    /// The path without links.
    async fn real(&self, path: &str) -> Result<String> {
        match self {
            Place::Mac => Ok(tokio::fs::canonicalize(path).await.map_err(from_io)?.to_string_lossy().into_owned()),
            Place::Server(r) => Ok(r.sftp.canonicalize(path).await.map_err(from_sftp)?.to_string()),
        }
    }

    pub async fn home(&self) -> Result<String> {
        match self {
            Place::Mac => Ok(crate::commands::home().to_string_lossy().into_owned()),
            Place::Server(r) => Ok(r.sftp.canonicalize(".").await.map_err(from_sftp)?.to_string()),
        }
    }

    pub async fn list(&self, path: &str) -> Result<Listing> {
        let mut found = Vec::new();
        match self {
            Place::Mac => {
                let mut folder = tokio::fs::read_dir(path).await.map_err(from_io)?;
                while let Some(entry) = folder.next_entry().await.map_err(from_io)? {
                    // It can disappear in between.
                    if let Ok(metadata) = entry.metadata().await {
                        found.push((entry.file_name().to_string_lossy().into_owned(), info_here(&metadata)));
                    }
                }
            }
            Place::Server(r) => {
                for entry in r.sftp.read_dir(path).await.map_err(from_sftp)? {
                    found.push((entry.file_name().to_string(), info_of(&entry.metadata())));
                }
            }
        }
        let mut entries = Vec::with_capacity(found.len());
        for (name, info) in found {
            let opens = match info.kind {
                Kind::Folder => true,
                Kind::Link => self.leads_to_folder(&join(path, &name)).await,
                _ => false,
            };
            let Info { kind, size, modified, mode } = info;
            entries.push(Entry { name, kind, opens, size, modified, mode: mode_text(mode) });
        }
        Ok(Listing { path: path.into(), entries })
    }

    async fn leads_to_folder(&self, path: &str) -> bool {
        match self {
            Place::Mac => tokio::fs::metadata(path).await.is_ok_and(|m| m.is_dir()),
            Place::Server(r) => r.sftp.metadata(path).await.is_ok_and(|m| m.is_dir()),
        }
    }

    /// Nothing when it does not exist. Links are not followed.
    async fn info(&self, path: &str) -> Result<Option<Info>> {
        let found = match self {
            Place::Mac => tokio::fs::symlink_metadata(path).await.map(|m| info_here(&m)).map_err(from_io),
            Place::Server(r) => r.sftp.symlink_metadata(path).await.map(|m| info_of(&m)).map_err(from_sftp),
        };
        match found {
            Ok(info) => Ok(Some(info)),
            Err(error) if error.code == "missing" => Ok(None),
            Err(error) => Err(error),
        }
    }

    pub async fn existing(&self, folder: &str, names: &[String]) -> Result<Vec<String>> {
        let mut existing = Vec::new();
        for name in names {
            if self.info(&join(folder, name)).await?.is_some() {
                existing.push(name.clone());
            }
        }
        Ok(existing)
    }

    async fn must_be_free(&self, path: &str) -> Result<()> {
        match self.info(path).await? {
            Some(_) => Err(AppError::new("exists", path)),
            None => Ok(()),
        }
    }

    async fn make_folder(&self, path: &str) -> Result<()> {
        match self {
            Place::Mac => tokio::fs::create_dir(path).await.map_err(from_io),
            Place::Server(r) => r.sftp.create_dir(path).await.map_err(from_sftp),
        }
    }

    pub async fn make(&self, folder: &str, name: &str, is_folder: bool) -> Result<()> {
        valid_name(name)?;
        let path = join(folder, name);
        self.must_be_free(&path).await?;
        if is_folder {
            return self.make_folder(&path).await;
        }
        self.writer(&path).await?.shutdown().await.map_err(from_io)
    }

    /// Never replaces another file.
    pub async fn rename(&self, from: &str, to: &str) -> Result<()> {
        if from != to && from.eq_ignore_ascii_case(to) {
            // In a disk that ignores capitals `a` and `A` are the same file, and in others they
            // are two. With another name in between, both cases are clear.
            let between = format!("{from}.{}", uuid::Uuid::new_v4().simple());
            self.rename_now(from, &between).await?;
            let result = match self.must_be_free(to).await {
                Ok(()) => self.rename_now(&between, to).await,
                error => error,
            };
            if result.is_err() {
                let _ = self.rename_now(&between, from).await;
            }
            return result;
        }
        self.must_be_free(to).await?;
        self.rename_now(from, to).await
    }

    async fn rename_now(&self, from: &str, to: &str) -> Result<()> {
        match self {
            Place::Mac => tokio::fs::rename(from, to).await.map_err(from_io),
            Place::Server(r) => r.sftp.rename(from, to).await.map_err(from_sftp),
        }
    }

    pub async fn rename_in(&self, folder: &str, from: &str, to: &str) -> Result<()> {
        valid_name(from)?;
        valid_name(to)?;
        self.rename(&join(folder, from), &join(folder, to)).await
    }

    /// Creates a file that must not exist.
    async fn writer(&self, path: &str) -> Result<Box<dyn AsyncWrite + Send + Unpin>> {
        match self {
            Place::Mac => {
                let file = tokio::fs::OpenOptions::new().write(true).create_new(true).open(path).await;
                Ok(Box::new(file.map_err(from_io)?))
            }
            Place::Server(r) => {
                let flags = OpenFlags::WRITE | OpenFlags::CREATE | OpenFlags::EXCLUDE;
                Ok(Box::new(r.sftp.open_with_flags(path, flags).await.map_err(from_sftp)?))
            }
        }
    }

    async fn reader(&self, path: &str) -> Result<Box<dyn AsyncRead + Send + Unpin>> {
        match self {
            Place::Mac => Ok(Box::new(tokio::fs::File::open(path).await.map_err(from_io)?)),
            Place::Server(r) => Ok(Box::new(r.sftp.open(path).await.map_err(from_sftp)?)),
        }
    }

    async fn set_mode(&self, path: &str, mode: u32) -> Result<()> {
        match self {
            Place::Mac => {
                let mode = std::fs::Permissions::from_mode(mode);
                tokio::fs::set_permissions(path, mode).await.map_err(from_io)
            }
            Place::Server(r) => {
                let mode = FileAttributes { permissions: Some(mode), ..FileAttributes::empty() };
                r.sftp.set_metadata(path, mode).await.map_err(from_sftp)
            }
        }
    }

    async fn read_link(&self, path: &str) -> Result<String> {
        match self {
            Place::Mac => Ok(tokio::fs::read_link(path).await.map_err(from_io)?.to_string_lossy().into_owned()),
            Place::Server(r) => Ok(r.sftp.read_link(path).await.map_err(from_sftp)?.to_string()),
        }
    }

    async fn make_link(&self, path: &str, target: &str) -> Result<()> {
        match self {
            Place::Mac => tokio::fs::symlink(target, path).await.map_err(from_io),
            // OpenSSH reads the two paths in the opposite order of the standard.
            Place::Server(r) => r.sftp.symlink(target, path).await.map_err(from_sftp),
        }
    }

    async fn names(&self, folder: &str) -> Result<Vec<(String, Info)>> {
        match self {
            Place::Mac => {
                let mut names = Vec::new();
                let mut entries = tokio::fs::read_dir(folder).await.map_err(from_io)?;
                while let Some(entry) = entries.next_entry().await.map_err(from_io)? {
                    let info = info_here(&entry.metadata().await.map_err(from_io)?);
                    names.push((entry.file_name().to_string_lossy().into_owned(), info));
                }
                Ok(names)
            }
            Place::Server(r) => {
                let entries = r.sftp.read_dir(folder).await.map_err(from_sftp)?;
                Ok(entries.map(|e| (e.file_name().to_string(), info_of(&e.metadata()))).collect())
            }
        }
    }

    /// Deletes for good, without following links.
    async fn delete_tree(&self, path: &str) -> Result<()> {
        let Some(info) = self.info(path).await? else { return Err(AppError::new("missing", path)) };
        if info.kind != Kind::Folder {
            return match self {
                Place::Mac => tokio::fs::remove_file(path).await.map_err(from_io),
                Place::Server(r) => r.sftp.remove_file(path).await.map_err(from_sftp),
            };
        }
        if let Place::Mac = self {
            return tokio::fs::remove_dir_all(path).await.map_err(from_io);
        }
        for (name, _) in self.names(path).await? {
            Box::pin(self.delete_tree(&join(path, &name))).await?;
        }
        match self {
            Place::Mac => unreachable!(),
            Place::Server(r) => r.sftp.remove_dir(path).await.map_err(from_sftp),
        }
    }

    /// Files of this Mac go to the Trash. A server has none.
    pub async fn delete(&self, folder: &str, names: &[String]) -> Result<()> {
        for name in names {
            valid_name(name)?;
            let path = join(folder, name);
            match self {
                Place::Mac => trash(&path)?,
                Place::Server(_) => self.delete_tree(&path).await?,
            }
        }
        Ok(())
    }

    pub async fn preview(&self, path: &str) -> Result<Preview> {
        let size = match self {
            Place::Mac => tokio::fs::metadata(path).await.map(|m| info_here(&m)).map_err(from_io)?,
            Place::Server(r) => info_of(&r.sftp.metadata(path).await.map_err(from_sftp)?),
        };
        if size.kind != Kind::File {
            return Ok(Preview { text: None, truncated: false, size: 0 });
        }
        let mut bytes = Vec::new();
        self.reader(path).await?.take(PREVIEW as u64 + 1).read_to_end(&mut bytes).await.map_err(from_io)?;
        let truncated = bytes.len() > PREVIEW;
        bytes.truncate(PREVIEW);
        let text = match std::str::from_utf8(&bytes) {
            Ok(text) => Some(text),
            // The cut can fall in the middle of a letter.
            Err(e) if truncated && e.error_len().is_none() => std::str::from_utf8(&bytes[..e.valid_up_to()]).ok(),
            Err(_) => None,
        };
        let text = text.filter(|text| !text.contains('\0')).map(Into::into);
        Ok(Preview { text, truncated, size: size.size })
    }

    /// `name`, or `name copy`, `name copy 2`… when it is taken.
    async fn free_name(&self, folder: &str, name: &str) -> Result<String> {
        let (stem, extension) = match name.rfind('.') {
            Some(at) if at > 0 => name.split_at(at),
            _ => (name, ""),
        };
        let mut candidate = name.to_string();
        let mut number = 1;
        while self.info(&join(folder, &candidate)).await?.is_some() {
            candidate = match number {
                1 => format!("{stem} copy{extension}"),
                _ => format!("{stem} copy {number}{extension}"),
            };
            number += 1;
        }
        Ok(candidate)
    }
}

fn trash(path: &str) -> Result<()> {
    use objc2_foundation::{NSFileManager, NSString, NSURL};
    let url = NSURL::fileURLWithPath(&NSString::from_str(path));
    NSFileManager::defaultManager()
        .trashItemAtURL_resultingItemURL_error(&url, None)
        .map_err(|error| AppError::new("io", error.localizedDescription().to_string()))
}

/// Something to copy or move, and where to.
pub struct Job {
    pub from: Place,
    pub from_folder: String,
    pub names: Vec<String>,
    pub to: Place,
    pub to_folder: String,
    pub cut: bool,
    /// Replaces what has the same name; otherwise the new one gets another name.
    pub replace: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
pub struct Progress {
    pub done: u64,
    pub total: u64,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Outcome {
    /// Final names, in the destination.
    pub names: Vec<String>,
    /// Devices, sockets and pipes, which cannot be copied.
    pub skipped: u64,
}

struct Counter<'a> {
    progress: Progress,
    told: Instant,
    tell: &'a (dyn Fn(Progress) + Send + Sync),
    skipped: u64,
}

impl Counter<'_> {
    fn add(&mut self, bytes: u64) {
        self.progress.done += bytes;
        if self.told.elapsed() > Duration::from_millis(120) {
            self.told = Instant::now();
            (self.tell)(self.progress);
        }
    }
}

/// Runs a job. Everything is written with a temporary name, so nobody sees half a file, and
/// stopping it, or an error, leaves the destination as it was.
pub async fn run(job: &Job, stop: &Notify, tell: &(dyn Fn(Progress) + Send + Sync)) -> Result<Outcome> {
    let mut outcome = Outcome::default();
    let mut counter = Counter { progress: Progress::default(), told: Instant::now(), tell, skipped: 0 };
    for name in &job.names {
        valid_name(name)?;
    }
    let same = job.to.shares(&job.to_folder, &job.from).await?;
    let (from_real, to_real) = (job.from.real(&job.from_folder).await?, job.to.real(&job.to_folder).await?);
    for name in &job.names {
        let inside = join(&from_real, name);
        if same && (to_real == inside || to_real.starts_with(&format!("{inside}/"))) {
            return Err(AppError::new("inside", name));
        }
    }
    let same_folder = same && from_real == to_real;
    if same_folder && job.cut {
        return Ok(outcome);
    }
    for name in &job.names {
        let source = join(&job.from_folder, name);
        // A copy next to the original always gets another name.
        let replace = job.replace && !same_folder;
        let taken = job.to.info(&join(&job.to_folder, name)).await?.is_some();
        let final_name = if replace { name.clone() } else { job.to.free_name(&job.to_folder, name).await? };
        let target = join(&job.to_folder, &final_name);
        let mark = uuid::Uuid::new_v4().simple().to_string();
        let part = join(&job.to_folder, &format!(".term-vlv-{}.part", &mark[..12]));
        let old = join(&job.to_folder, &format!(".term-vlv-{}.old", &mark[..12]));

        let skipped = counter.skipped;
        let mut moved = false;
        if job.cut && same {
            // Another disk needs a copy.
            moved = job.from.rename(&source, &part).await.is_ok();
        }
        if !moved {
            let copy = async {
                counter.progress.total += measure(&job.from, &source).await?;
                copy_tree(&job.from, &source, &job.to, &part, &mut counter).await
            };
            let copied = tokio::select! {
                result = copy => result,
                _ = stop.notified() => Err(AppError::new("stopped", "")),
            };
            if let Err(error) = copied {
                let _ = tokio::time::timeout(Duration::from_secs(20), job.to.delete_tree(&part)).await;
                return Err(error);
            }
        }
        let placed = async {
            if replace && taken {
                job.to.rename(&target, &old).await?;
            }
            job.to.rename(&part, &target).await
        };
        if let Err(error) = placed.await {
            let _ = job.to.rename(&old, &target).await;
            if moved {
                let _ = job.from.rename(&part, &source).await;
            } else {
                let _ = job.to.delete_tree(&part).await;
            }
            return Err(error);
        }
        if replace && taken {
            job.to.delete_tree(&old).await?;
        }
        // What could not be copied would be lost.
        if job.cut && !moved && counter.skipped == skipped {
            job.from.delete_tree(&source).await?;
        }
        outcome.names.push(final_name);
    }
    (counter.tell)(counter.progress);
    outcome.skipped = counter.skipped;
    Ok(outcome)
}

async fn measure(place: &Place, path: &str) -> Result<u64> {
    let Some(info) = place.info(path).await? else { return Err(AppError::new("missing", path)) };
    match info.kind {
        Kind::File => Ok(info.size),
        Kind::Folder => {
            let mut total = 0;
            for (name, info) in place.names(path).await? {
                total += match info.kind {
                    Kind::Folder => Box::pin(measure(place, &join(path, &name))).await?,
                    Kind::File => info.size,
                    _ => 0,
                };
            }
            Ok(total)
        }
        _ => Ok(0),
    }
}

async fn copy_tree(from: &Place, source: &str, to: &Place, target: &str, counter: &mut Counter<'_>) -> Result<()> {
    let Some(info) = from.info(source).await? else { return Err(AppError::new("missing", source)) };
    match info.kind {
        Kind::Folder => {
            to.make_folder(target).await?;
            for (name, _) in from.names(source).await? {
                Box::pin(copy_tree(from, &join(source, &name), to, &join(target, &name), counter)).await?;
            }
            // At the end: a folder can be read-only.
            to.set_mode(target, info.mode | 0o700).await?;
        }
        Kind::Link => to.make_link(target, &from.read_link(source).await?).await?,
        Kind::File => {
            let mut reader = from.reader(source).await?;
            let mut writer = to.writer(target).await?;
            // Before the content: it can be private.
            to.set_mode(target, info.mode | 0o600).await?;
            let mut buffer = vec![0; CHUNK];
            loop {
                let count = reader.read(&mut buffer).await.map_err(from_io)?;
                if count == 0 {
                    break;
                }
                writer.write_all(&buffer[..count]).await.map_err(from_io)?;
                counter.add(count as u64);
            }
            // The last pieces can still fail.
            writer.shutdown().await.map_err(from_io)?;
            to.set_mode(target, info.mode).await?;
        }
        Kind::Other => counter.skipped += 1,
    }
    Ok(())
}

/// File channels that are open, and jobs that can be stopped.
#[derive(Default)]
pub struct Files {
    /// Each pane has its own lock, so a server that does not answer only stops its files.
    open: std::sync::Mutex<HashMap<String, Arc<Mutex<Option<Place>>>>>,
    jobs: std::sync::Mutex<HashMap<String, Arc<Notify>>>,
}

impl Files {
    /// This Mac, or the server of a pane. `server` is the one the person sees: if the pane is
    /// already in another, nothing must happen there.
    pub async fn place(&self, pane: Option<&str>, server: &str, sockets: Option<PathBuf>) -> Result<Place> {
        let Some(pane) = pane else { return Ok(Place::Mac) };
        let slot = self.open.lock().unwrap().entry(pane.into()).or_default().clone();
        let mut open = slot.lock().await;
        if let Some(place) = open.as_ref().filter(|place| place.alive() && place.is(server)) {
            return Ok(place.clone());
        }
        *open = None;
        let gone = || AppError::new("disconnected", "");
        let place = Place::connect(&sockets.ok_or_else(gone)?).await?;
        if !place.is(server) {
            return Err(gone());
        }
        *open = Some(place.clone());
        Ok(place)
    }

    pub async fn run(&self, id: &str, job: Job, tell: &(dyn Fn(Progress) + Send + Sync)) -> Result<Outcome> {
        let stop = Arc::new(Notify::new());
        self.jobs.lock().unwrap().insert(id.into(), stop.clone());
        let result = run(&job, &stop, tell).await;
        self.jobs.lock().unwrap().remove(id);
        result
    }

    pub fn stop(&self, id: &str) {
        if let Some(job) = self.jobs.lock().unwrap().get(id) {
            // Kept until the job looks, so it cannot be missed.
            job.notify_one();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{Pane, Server};
    use std::fs;
    use std::os::unix::fs::symlink;
    use std::sync::atomic::{AtomicU64, Ordering};

    fn job(from: &Place, from_folder: &Path, names: &[&str], to: &Place, to_folder: &Path) -> Job {
        Job {
            from: from.clone(),
            from_folder: from_folder.to_string_lossy().into_owned(),
            names: names.iter().map(|n| n.to_string()).collect(),
            to: to.clone(),
            to_folder: to_folder.to_string_lossy().into_owned(),
            cut: false,
            replace: false,
        }
    }

    async fn go(job: Job) -> Result<Vec<String>> {
        run(&job, &Notify::new(), &|_| {}).await.map(|o| o.names)
    }

    fn all(folder: &Path) -> Vec<String> {
        let mut names: Vec<_> =
            fs::read_dir(folder).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        names
    }

    /// The same checks for this Mac and for a server.
    async fn operations(place: &Place, root: &Path) {
        let path = root.to_string_lossy().into_owned();
        place.make(&path, "docs ñ", true).await.unwrap();
        place.make(&path, "a.txt", false).await.unwrap();
        assert_eq!(place.make(&path, "a.txt", false).await.unwrap_err().code, "exists");
        for bad in ["", "..", "a/b"] {
            assert_eq!(place.make(&path, bad, true).await.unwrap_err().code, "bad_name");
        }
        fs::write(root.join("a.txt"), "one").unwrap();
        fs::write(root.join("run.sh"), "#!/bin/sh\n").unwrap();
        fs::set_permissions(root.join("run.sh"), fs::Permissions::from_mode(0o750)).unwrap();
        symlink("docs ñ", root.join("link")).unwrap();
        symlink("nowhere", root.join("broken")).unwrap();

        let list = place.list(&path).await.unwrap().entries;
        let find = |name: &str| list.iter().find(|e| e.name == name).unwrap().clone();
        assert_eq!(list.len(), 5);
        assert_eq!((find("docs ñ").kind, find("docs ñ").opens), (Kind::Folder, true));
        assert_eq!((find("a.txt").kind, find("a.txt").size), (Kind::File, 3));
        assert_eq!((find("link").kind, find("link").opens), (Kind::Link, true));
        assert!(!find("broken").opens);
        assert_eq!(find("run.sh").mode, "rwxr-x---");
        assert!(find("a.txt").modified > 1_700_000_000);

        place.rename_in(&path, "a.txt", "b.txt").await.unwrap();
        assert_eq!(place.rename_in(&path, "b.txt", "run.sh").await.unwrap_err().code, "exists");
        place.rename_in(&path, "b.txt", "B.txt").await.unwrap();
        assert_eq!(place.preview(&join(&path, "B.txt")).await.unwrap().text.unwrap(), "one");
        assert_eq!(place.existing(&path, &["B.txt".into(), "no".into()]).await.unwrap(), ["B.txt"]);
        assert_eq!(place.list(&join(&path, "no")).await.unwrap_err().code, "missing");
        fs::write(root.join("raw"), [0, 159, 146, 150]).unwrap();
        assert!(place.preview(&join(&path, "raw")).await.unwrap().text.is_none());
        fs::write(root.join("long"), "ñ".repeat(PREVIEW)).unwrap();
        let long = place.preview(&join(&path, "long")).await.unwrap();
        assert!(long.truncated && long.text.unwrap().len() >= PREVIEW - 1);

        // Copies next to the original get another name; a folder keeps what it has inside.
        let inside = root.join("docs ñ");
        fs::write(inside.join("x"), "deep").unwrap();
        symlink("x", inside.join("to-x")).unwrap();
        assert_eq!(go(job(place, root, &["run.sh", "docs ñ"], place, root)).await.unwrap(), ["run copy.sh", "docs ñ copy"]);
        assert_eq!(go(job(place, root, &["run.sh"], place, root)).await.unwrap(), ["run copy 2.sh"]);
        assert_eq!(fs::metadata(root.join("run copy.sh")).unwrap().permissions().mode() & 0o777, 0o750);
        assert_eq!(fs::read_link(root.join("docs ñ copy/to-x")).unwrap(), Path::new("x"));
        assert_eq!(go(job(place, root, &["docs ñ"], place, &inside)).await.unwrap_err().code, "inside");

        // Move, with and without replacing.
        fs::write(root.join("x"), "new").unwrap();
        let cut = |replace| Job { cut: true, replace, ..job(place, root, &["x"], place, &inside) };
        assert_eq!(go(cut(true)).await.unwrap(), ["x"]);
        assert_eq!(fs::read_to_string(inside.join("x")).unwrap(), "new");
        assert!(!root.join("x").exists());
        fs::write(root.join("x"), "third").unwrap();
        assert_eq!(go(cut(false)).await.unwrap(), ["x copy"]);
        assert_eq!(all(&inside), ["to-x", "x", "x copy"]);
        // Replacing a whole folder leaves only the new one.
        let copy = root.join("docs ñ copy");
        fs::write(copy.join("only-here"), "").unwrap();
        fs::create_dir(root.join("into")).unwrap();
        go(job(place, root, &["docs ñ copy"], place, &root.join("into"))).await.unwrap();
        fs::remove_file(copy.join("only-here")).unwrap();
        go(Job { replace: true, ..job(place, root, &["docs ñ copy"], place, &root.join("into")) }).await.unwrap();
        assert_eq!(all(&root.join("into/docs ñ copy")), ["to-x", "x"]);
        assert_eq!(all(&root.join("into")), ["docs ñ copy"], "no temporary files");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn works_on_this_mac() {
        let dir = tempfile::tempdir().unwrap();
        operations(&Place::Mac, dir.path()).await;
        assert!(Place::Mac.home().await.unwrap().starts_with('/'));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn works_on_a_server_with_the_login_of_the_terminal() {
        let server = Server::start();
        let pane = Pane::open("/bin/zsh", "", None);
        let files = Files::default();
        assert_eq!(files.place(Some("p"), "", Some(pane.sockets())).await.err().unwrap().code, "disconnected");
        pane.connect(&server);
        let key = pane.status().unwrap().host.unwrap().key();
        let place = files.place(Some("p"), &key, Some(pane.sockets())).await.unwrap();
        assert!(files.place(Some("p"), &key, None).await.unwrap().same_channel(&place), "the channel is reused");
        let other = files.place(Some("p"), "ana@other", Some(pane.sockets())).await;
        assert_eq!(other.err().unwrap().code, "disconnected", "never the files of another server");
        let place = files.place(Some("p"), &key, Some(pane.sockets())).await.unwrap_or(place);
        assert!(place.home().await.unwrap().starts_with('/'));
        let root = server.path("files/work");
        fs::create_dir(&root).unwrap();
        operations(&place, &root).await;

        // Deleting never follows a link.
        fs::create_dir_all(server.path("files/keep")).unwrap();
        fs::write(server.path("files/keep/safe"), "").unwrap();
        symlink(server.path("files/keep"), root.join("docs ñ/outside")).unwrap();
        place.delete(&root.to_string_lossy(), &["docs ñ".into(), "into".into()]).await.unwrap();
        assert!(!root.join("docs ñ").exists() && server.path("files/keep/safe").exists());

        // The terminal still answers, and there was only one login.
        pane.send("echo still-$((1 + 1))");
        pane.wait_for("answer", || pane.text().contains("still-2"));
        assert_eq!(server.logins(), 1);

        // Without the session, the files say so soon.
        pane.send("exit");
        pane.wait_for("end", || pane.finished().len() == 1);
        let started = Instant::now();
        while place.alive() && started.elapsed() < Duration::from_secs(5) {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        assert_eq!(files.place(Some("p"), &key, Some(pane.sockets())).await.err().unwrap().code, "disconnected");
    }

    /// The same folder through two channels: replacing a file with itself must not lose it.
    #[tokio::test(flavor = "multi_thread")]
    async fn notices_that_two_places_are_the_same() {
        let server = Server::start();
        let pane = Pane::open("/bin/zsh", "", None);
        pane.connect(&server);
        let one = Place::connect(&pane.sockets()).await.unwrap();
        let two = Place::connect(&pane.sockets()).await.unwrap();
        let root = server.path("files/same");
        fs::create_dir_all(root.join("a/b")).unwrap();
        fs::write(root.join("x"), "only one").unwrap();
        symlink(&root, server.path("files/link")).unwrap();
        for (from, to) in [(&one, &two), (&one, &Place::Mac), (&Place::Mac, &one), (&one, &one)] {
            for folder in [root.clone(), server.path("files/link")] {
                go(Job { cut: true, replace: true, ..job(from, &root, &["x"], to, &folder) }).await.unwrap();
                assert_eq!(fs::read_to_string(root.join("x")).unwrap(), "only one");
                let inside = go(job(from, &root, &["a"], to, &folder.join("a/b"))).await;
                assert_eq!(inside.unwrap_err().code, "inside");
            }
        }
        assert_eq!(all(&root), ["a", "x"]);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn moving_keeps_what_cannot_be_copied() {
        let dir = tempfile::Builder::new().prefix("tv-").tempdir_in("/tmp").unwrap();
        let (from, to) = (dir.path().join("from"), dir.path().join("to"));
        fs::create_dir_all(from.join("work")).unwrap();
        fs::create_dir(&to).unwrap();
        fs::write(from.join("work/a"), "a").unwrap();
        let _socket = std::os::unix::net::UnixListener::bind(from.join("work/socket")).unwrap();
        // Without permission to rename, it has to copy, as between two disks.
        fs::set_permissions(&from, fs::Permissions::from_mode(0o500)).unwrap();
        let cut = Job { cut: true, ..job(&Place::Mac, &from, &["work"], &Place::Mac, &to) };
        let outcome = run(&cut, &Notify::new(), &|_| {}).await;
        fs::set_permissions(&from, fs::Permissions::from_mode(0o700)).unwrap();
        assert_eq!(outcome.unwrap().skipped, 1);
        assert_eq!(all(&from.join("work")), ["a", "socket"]);
        assert_eq!(all(&to.join("work")), ["a"]);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn sends_and_receives_with_progress_and_stops_clean() {
        let server = Server::start();
        let pane = Pane::open("/bin/zsh", "", None);
        pane.connect(&server);
        let place = Place::connect(&pane.sockets()).await.unwrap();
        let mac = tempfile::tempdir().unwrap();
        let data: Vec<u8> = (0..24 * 1024 * 1024u32).map(|n| (n.wrapping_mul(2654435761) >> 24) as u8).collect();
        fs::create_dir(mac.path().join("up")).unwrap();
        fs::write(mac.path().join("up/large.bin"), &data).unwrap();
        fs::write(mac.path().join("up/small.txt"), "hi").unwrap();

        let seen = AtomicU64::new(0);
        let total = data.len() as u64 + 2;
        let up = job(&Place::Mac, mac.path(), &["up"], &place, &server.path("files"));
        run(&up, &Notify::new(), &|p| {
            assert_eq!(p.total, total);
            seen.store(p.done, Ordering::Relaxed);
        })
        .await
        .unwrap();
        assert_eq!(seen.load(Ordering::Relaxed), total);
        assert!(fs::read(server.path("files/up/large.bin")).unwrap() == data);
        let back = mac.path().join("back");
        fs::create_dir(&back).unwrap();
        go(Job { cut: true, ..job(&place, &server.path("files"), &["up"], &Place::Mac, &back) }).await.unwrap();
        assert!(fs::read(back.join("up/large.bin")).unwrap() == data);
        assert!(!server.path("files/up").exists(), "it was moved");

        // Stopping leaves nothing behind.
        let files = Arc::new(Files::default());
        let (copy, before) = (files.clone(), all(&server.path("files")));
        let up = job(&Place::Mac, mac.path(), &["up"], &place, &server.path("files"));
        let task = tokio::spawn(async move { copy.run("j", up, &|_| {}).await });
        while files.jobs.lock().unwrap().is_empty() {
            tokio::task::yield_now().await;
        }
        files.stop("j");
        assert_eq!(task.await.unwrap().unwrap_err().code, "stopped");
        assert_eq!(all(&server.path("files")), before);
        // An error does not either.
        let missing = job(&Place::Mac, mac.path(), &["no"], &place, &server.path("files"));
        assert_eq!(go(missing).await.unwrap_err().code, "missing");
        assert_eq!(all(&server.path("files")), before);
    }
}
