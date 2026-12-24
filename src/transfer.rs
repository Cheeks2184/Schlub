//! Operator file grants and the host side of transfers (S4c).
//!
//! Everything a `file` request may touch on the host is fixed when the operator
//! starts Schlub, never by a request (docs/s4c.md, docs/security.md#files-and-artifacts):
//!
//! * `--upload NAME=PATH` grants one file for upload under a short name. At
//!   launch the file must be a regular file reached without a symlink, no
//!   larger than the transfer limit; its device, inode, size and SHA-256 are
//!   recorded. Each upload copies it into the session's private data root and
//!   checks the copy against that record, so a file swapped or edited after
//!   launch is refused instead of sent.
//! * `--download-dir DIR` names the one folder `collect` may write to. It is
//!   opened once at launch (`O_DIRECTORY | O_NOFOLLOW`) and every later write
//!   goes through that descriptor, so renaming or replacing the path afterwards
//!   cannot redirect a write. Without it, downloads are refused and nothing is
//!   printed.
//! * `--transfer-max-bytes N` bounds each file; `--grant-ttl SECS` ends every
//!   grant that long after launch.
//!
//! A request names granted files by grant name and transfers by opaque handle.
//! No host path is ever returned: results carry a file's name inside the
//! operator's folder, its size and digest.
//!
//! **Writes are all-or-nothing.** `collect` writes into an unnamed file
//! (`O_TMPFILE`) in the destination, checks its digest, and only then gives it
//! a name with `linkat`, which never replaces an existing entry. A crash or a
//! failed check leaves nothing behind in the folder, so a partial file is never
//! released. The launch check refuses a folder whose filesystem cannot do this.

use std::ffi::CString;
use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::limits;
use crate::protocol::request::valid_grant_name;

/// One file the operator granted for upload.
#[derive(Debug)]
pub struct UploadGrant {
    pub name: String,
    /// Operator-only: never shown to a page or an agent.
    path: PathBuf,
    /// The file name the page receives (the source's own name, made safe).
    pub file_name: String,
    pub bytes: u64,
    pub sha256: String,
    dev: u64,
    ino: u64,
}

/// The operator's one destination folder, held open.
#[derive(Debug)]
pub struct Destination {
    dir: OwnedFd,
}

/// The operator's transfer grants for this process.
#[derive(Debug)]
pub struct Grants {
    pub uploads: Vec<UploadGrant>,
    pub destination: Option<Destination>,
    pub max_bytes: u64,
    pub started: Instant,
    pub ttl: Option<Duration>,
    /// The sites (ASCII origins) that may take part in a transfer: receive an
    /// upload, start a kept download, be printed (S5, [`Grants::bind_sites`]).
    pub sites: Vec<String>,
}

impl Default for Grants {
    fn default() -> Self {
        Grants {
            uploads: Vec::new(),
            destination: None,
            max_bytes: limits::DEFAULT_TRANSFER_BYTES,
            started: Instant::now(),
            ttl: None,
            sites: Vec::new(),
        }
    }
}

/// The transfer options as given on the command line, before checking.
#[derive(Debug, Default, Clone)]
pub struct GrantFlags {
    pub uploads: Vec<String>,
    pub download_dir: Option<String>,
    pub max_bytes: Option<String>,
    pub ttl: Option<String>,
    /// `--transfer-origin`, repeatable (S5).
    pub sites: Vec<String>,
}

impl GrantFlags {
    pub fn is_empty(&self) -> bool {
        self.uploads.is_empty() && self.download_dir.is_none() && self.max_bytes.is_none() && self.ttl.is_none() && self.sites.is_empty()
    }
}

impl Grants {
    /// Check and record the operator's grants. Every problem is a launch error
    /// naming the flag; nothing is silently dropped.
    pub fn from_flags(f: &GrantFlags) -> Result<Grants, String> {
        let max_bytes = match &f.max_bytes {
            None => limits::DEFAULT_TRANSFER_BYTES,
            Some(v) => match v.parse::<u64>() {
                Ok(n) if (1..=limits::MAX_TRANSFER_BYTES).contains(&n) => n,
                _ => return Err(format!("--transfer-max-bytes must be a whole number from 1 to {}", limits::MAX_TRANSFER_BYTES)),
            },
        };
        let ttl = match &f.ttl {
            None => None,
            Some(v) => match v.parse::<u64>() {
                Ok(n) if (1..=7 * 24 * 3600).contains(&n) => Some(Duration::from_secs(n)),
                _ => return Err("--grant-ttl must be a number of seconds from 1 to 604800".into()),
            },
        };
        if f.uploads.len() > limits::MAX_UPLOAD_GRANTS {
            return Err(format!("at most {} --upload grants", limits::MAX_UPLOAD_GRANTS));
        }
        let mut uploads: Vec<UploadGrant> = Vec::new();
        for spec in &f.uploads {
            let (name, path) = spec.split_once('=').ok_or("--upload takes NAME=PATH")?;
            if !valid_grant_name(name) {
                return Err(format!("--upload {name}: names use a-z, 0-9, '.', '_' and '-' (start with a letter or digit, at most 64)"));
            }
            if uploads.iter().any(|u| u.name == name) {
                return Err(format!("--upload {name} given twice"));
            }
            uploads.push(UploadGrant::check(name, Path::new(path), max_bytes).map_err(|e| format!("--upload {name}: {e}"))?);
        }
        let destination =
            f.download_dir.as_deref().map(|d| Destination::open(Path::new(d)).map_err(|e| format!("--download-dir: {e}"))).transpose()?;
        Ok(Grants { uploads, destination, max_bytes, started: Instant::now(), ttl, sites: Vec::new() })
    }

    /// Bind the grants to sites (S5, least privilege). `named` are the
    /// `--transfer-origin` values; each must be allowed as a page or frame
    /// origin, because only a document can receive or start a transfer.
    /// Without any, a session that allows exactly one such origin binds to it;
    /// a session that allows several must name them, so a file meant for one
    /// site is never offered to every site the session can reach.
    pub fn bind_sites(&mut self, policy: &crate::policy::OriginPolicy, named: &[String]) -> Result<(), String> {
        use crate::policy::{Access, OriginPolicy};
        if !self.any() {
            return if named.is_empty() { Ok(()) } else { Err("--transfer-origin needs a file grant (--upload or --download-dir)".into()) };
        }
        let documents: Vec<String> = policy.origins_at(Access::Page).into_iter().chain(policy.origins_at(Access::Frame)).collect();
        let mut sites = Vec::new();
        for n in named {
            let o = OriginPolicy::parse_grant(n).map_err(|e| format!("--transfer-origin {e}"))?.ascii_serialization();
            if !documents.contains(&o) {
                return Err(format!(
                    "--transfer-origin {o}: allow it as a page or frame origin first (only a page can send or receive a file)"
                ));
            }
            if !sites.contains(&o) {
                sites.push(o);
            }
        }
        if sites.is_empty() {
            match documents.len() {
                0 | 1 => sites = documents,
                _ => {
                    return Err(format!(
                        "this session allows {} sites; name the ones that may send or receive files with --transfer-origin (docs/file-grants.md#sites)",
                        documents.len()
                    ));
                }
            }
        }
        sites.sort();
        self.sites = sites;
        Ok(())
    }

    /// Whether the document at `url` may take part in a transfer.
    pub fn site_allowed(&self, url: &str) -> bool {
        self.sites.iter().any(|s| *s == crate::policy::origin_of(url))
    }

    /// Whether any file grant exists (the `file` tool is then offered).
    pub fn any(&self) -> bool {
        !self.uploads.is_empty() || self.destination.is_some()
    }

    /// Whether the grants have run out (`--grant-ttl`).
    pub fn expired(&self) -> bool {
        self.ttl.is_some_and(|t| self.started.elapsed() >= t)
    }

    /// Downloads, printing and collecting need the destination folder.
    pub fn downloads(&self) -> bool {
        self.destination.is_some() && !self.expired()
    }

    pub fn upload(&self, name: &str) -> Option<&UploadGrant> {
        self.uploads.iter().find(|u| u.name == name)
    }

    /// What `describe` and `session info` show: names, sizes and digests,
    /// never paths.
    pub fn to_json(&self) -> Value {
        let mut v = json!({
            "uploads": self.uploads.iter().map(|u| json!({"name": u.name, "fileName": u.file_name, "bytes": u.bytes, "sha256": u.sha256})).collect::<Vec<_>>(),
            "downloads": self.downloads(),
            "maxBytes": self.max_bytes,
            "sites": self.sites,
        });
        if let Some(t) = self.ttl {
            let left = t.saturating_sub(self.started.elapsed());
            v["expiresInS"] = json!(left.as_secs());
            v["expired"] = json!(left.is_zero());
        }
        v
    }
}

impl UploadGrant {
    fn check(name: &str, path: &Path, max: u64) -> Result<UploadGrant, String> {
        let f = open_regular(path).map_err(|e| format!("{e}"))?;
        let m = f.metadata().map_err(|e| e.to_string())?;
        if m.len() > max {
            return Err(format!("the file is {} bytes, over the transfer limit of {max}", m.len()));
        }
        let (bytes, sha256) = digest_reader(&f, max)?;
        let raw = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        Ok(UploadGrant {
            name: name.to_string(),
            path: path.to_path_buf(),
            file_name: safe_name(&raw).unwrap_or_else(|| name.to_string()),
            bytes,
            sha256,
            dev: m.dev(),
            ino: m.ino(),
        })
    }

    /// Copy the granted file to `to` (a new file, mode 0600) and prove the copy
    /// is the file approved at launch: same device and inode, and the bytes
    /// written hash to the recorded digest. On any mismatch the copy is removed.
    pub fn stage(&self, to: &Path) -> Result<(), StageError> {
        let src = open_regular(&self.path).map_err(|_| StageError::Changed("it can no longer be opened as the same regular file"))?;
        let m = src.metadata().map_err(|_| StageError::Changed("it can no longer be read"))?;
        if m.dev() != self.dev || m.ino() != self.ino {
            return Err(StageError::Changed("a different file is now at its path"));
        }
        if m.len() != self.bytes {
            return Err(StageError::Changed("its size changed"));
        }
        let out = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
            .open(to)
            .map_err(|e| StageError::Io(e.to_string()))?;
        let r = copy_hashing(&src, &out, self.bytes, &|| false);
        let ok = matches!(&r, Ok((n, h)) if *n == self.bytes && *h == self.sha256);
        if !ok {
            drop(out);
            let _ = std::fs::remove_file(to);
            return Err(match r {
                Err(e) => StageError::Io(e.into()),
                Ok(_) => StageError::Changed("its content changed"),
            });
        }
        Ok(())
    }
}

/// Why a granted file could not be staged.
#[derive(Debug)]
pub enum StageError {
    /// The file differs from what the operator approved (agent-safe reason).
    Changed(&'static str),
    Io(String),
}

impl Destination {
    fn open(path: &Path) -> Result<Destination, String> {
        let c = CString::new(path.as_os_str().as_bytes()).map_err(|_| "the path contains a NUL byte".to_string())?;
        // SAFETY: `c` is a valid NUL-terminated string; open has no other preconditions.
        let fd = unsafe { libc::open(c.as_ptr(), libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC) };
        if fd < 0 {
            let e = std::io::Error::last_os_error();
            return Err(match e.raw_os_error() {
                Some(libc::ELOOP) => "the path is a symlink; give the real folder".into(),
                Some(libc::ENOTDIR) => "not a folder".into(),
                _ => format!("cannot open it: {e}"),
            });
        }
        // SAFETY: `fd` was just returned by open and is owned by nobody else.
        let dir = unsafe { OwnedFd::from_raw_fd(fd) };
        let mut st = std::mem::MaybeUninit::<libc::stat>::uninit();
        // SAFETY: `dir` is an open descriptor and `st` has room for one stat.
        if unsafe { libc::fstat(dir.as_raw_fd(), st.as_mut_ptr()) } != 0 {
            return Err(format!("cannot inspect it: {}", std::io::Error::last_os_error()));
        }
        // SAFETY: fstat succeeded, so `st` is initialized.
        let st = unsafe { st.assume_init() };
        // SAFETY: geteuid has no preconditions.
        if st.st_uid != unsafe { libc::geteuid() } {
            return Err("the folder must belong to the user running Schlub".into());
        }
        let d = Destination { dir };
        // Prove now that all-or-nothing writes work here (module comment), so a
        // later collect never falls back to a visible partial file.
        d.probe().map_err(|e| format!("files cannot be written all-or-nothing in this folder ({e}); choose a folder on a local disk"))?;
        Ok(d)
    }

    fn probe(&self) -> std::io::Result<()> {
        let f = self.unnamed()?;
        drop(f);
        // /proc must be mounted for the final link (see `publish`).
        std::fs::metadata("/proc/self/fd").map(|_| ())
    }

    /// An unnamed, private file in the destination (`O_TMPFILE`): it has no
    /// name until `publish` gives it one, and disappears if Schlub stops first.
    fn unnamed(&self) -> std::io::Result<File> {
        // SAFETY: the directory descriptor is open; the path is a static C string.
        let fd = unsafe {
            libc::openat(self.dir.as_raw_fd(), c".".as_ptr(), libc::O_TMPFILE | libc::O_WRONLY | libc::O_CLOEXEC, 0o600 as libc::c_uint)
        };
        if fd < 0 {
            return Err(std::io::Error::last_os_error());
        }
        // SAFETY: `fd` was just returned by openat and is owned by nobody else.
        Ok(unsafe { File::from_raw_fd(fd) })
    }

    /// Give the unnamed file `name` in the destination. Never replaces an
    /// existing entry (`linkat` fails with EEXIST instead).
    fn publish(&self, f: &File, name: &str) -> std::io::Result<()> {
        let from = CString::new(format!("/proc/self/fd/{}", f.as_raw_fd())).expect("no NUL in a number");
        let to = CString::new(name).map_err(|_| std::io::Error::from(std::io::ErrorKind::InvalidInput))?;
        // SAFETY: both strings are NUL-terminated; the descriptors are open.
        let r = unsafe { libc::linkat(libc::AT_FDCWD, from.as_ptr(), self.dir.as_raw_fd(), to.as_ptr(), libc::AT_SYMLINK_FOLLOW) };
        if r != 0 {
            return Err(std::io::Error::last_os_error());
        }
        // Make the new name durable before reporting it. If that fails, take
        // the name back, so a reported copy is never one a crash could lose.
        // SAFETY: the directory descriptor is open.
        if unsafe { libc::fsync(self.dir.as_raw_fd()) } != 0 {
            let e = std::io::Error::last_os_error();
            // SAFETY: as above; `to` is NUL-terminated.
            unsafe { libc::unlinkat(self.dir.as_raw_fd(), to.as_ptr(), 0) };
            return Err(e);
        }
        Ok(())
    }

    /// Copy `src` (a quarantined file of `bytes` bytes with digest `sha256`)
    /// into the destination as `name`, or as `name (1)` ... when that exists.
    /// The copy is checked before it gets a name. Returns the name used.
    ///
    /// `stop` is polled between chunks and once more immediately before the
    /// file is given a name: the caller sets it when the request's deadline
    /// passes or the request is cancelled. The copy is an unnamed file until
    /// it is published, so stopping at any point before that leaves nothing
    /// in the folder; once a name is taken the copy is complete and kept.
    pub fn collect(&self, src: &Path, bytes: u64, sha256: &str, name: &str, stop: &dyn Fn() -> bool) -> Result<String, CollectError> {
        let input = open_regular(src).map_err(|_| CollectError::Changed)?;
        let out = self.unnamed().map_err(|e| CollectError::Io(e.to_string()))?;
        match copy_hashing(&input, &out, bytes, stop) {
            Ok((n, h)) if n == bytes && h == sha256 => {}
            Ok(_) => return Err(CollectError::Changed),
            Err(CopyError::Stopped) => return Err(CollectError::Stopped),
            Err(CopyError::Other(e)) => return Err(CollectError::Io(e)),
        }
        out.sync_all().map_err(|e| CollectError::Io(e.to_string()))?;
        // The name itself, then "name (1).ext" ... like the browser's own
        // download shelf, so the numbering looks familiar to the operator.
        for n in 0..=limits::MAX_NAME_SUFFIX {
            let candidate = if n == 0 { name.to_string() } else { numbered(name, n) };
            if stop() {
                return Err(CollectError::Stopped);
            }
            match self.publish(&out, &candidate) {
                Ok(()) => return Ok(candidate),
                Err(e) if e.raw_os_error() == Some(libc::EEXIST) => continue,
                Err(e) => return Err(CollectError::Io(e.to_string())),
            }
        }
        Err(CollectError::NameTaken)
    }
}

/// Why `collect` wrote nothing.
#[derive(Debug)]
pub enum CollectError {
    /// The quarantined file no longer matches its record.
    Changed,
    /// Every numbered variant of the name is taken.
    NameTaken,
    /// The caller's stop signal (deadline or cancellation) fired first.
    Stopped,
    Io(String),
}

/// `report.pdf` -> `report (1).pdf`; names without an extension get the
/// number at the end.
fn numbered(name: &str, n: u32) -> String {
    match name.rfind('.') {
        Some(i) if i > 0 => format!("{} ({n}){}", &name[..i], &name[i..]),
        _ => format!("{name} ({n})"),
    }
}

/// Open a regular file without following a final symlink.
fn open_regular(path: &Path) -> std::io::Result<File> {
    let f = std::fs::OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC | libc::O_NONBLOCK).open(path).map_err(
        |e| match e.raw_os_error() {
            Some(libc::ELOOP) => std::io::Error::other("it is a symlink; give the real file"),
            _ => e,
        },
    )?;
    if !f.metadata()?.is_file() {
        return Err(std::io::Error::other("not a regular file"));
    }
    Ok(f)
}

/// SHA-256 of a whole reader, refusing more than `max` bytes.
fn digest_reader(mut r: impl Read, max: u64) -> Result<(u64, String), String> {
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    let mut n: u64 = 0;
    loop {
        let k = r.read(&mut buf).map_err(|e| e.to_string())?;
        if k == 0 {
            break;
        }
        n += k as u64;
        if n > max {
            return Err(format!("more than {max} bytes"));
        }
        h.update(&buf[..k]);
    }
    Ok((n, hex(&h.finalize())))
}

/// Why `copy_hashing` stopped early.
enum CopyError {
    Stopped,
    Other(String),
}

impl From<CopyError> for String {
    fn from(e: CopyError) -> String {
        match e {
            CopyError::Stopped => "stopped".to_string(),
            CopyError::Other(s) => s,
        }
    }
}

/// Copy at most `max + 1` bytes from `src` to `dst`, hashing what was written.
/// `stop` is checked before each 64 KiB chunk so a long copy can be abandoned.
fn copy_hashing(mut src: &File, mut dst: &File, max: u64, stop: &dyn Fn() -> bool) -> Result<(u64, String), CopyError> {
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    let mut n: u64 = 0;
    loop {
        if stop() {
            return Err(CopyError::Stopped);
        }
        let k = src.read(&mut buf).map_err(|e| CopyError::Other(e.to_string()))?;
        if k == 0 {
            break;
        }
        n += k as u64;
        if n > max {
            return Err(CopyError::Other(format!("more than {max} bytes")));
        }
        dst.write_all(&buf[..k]).map_err(|e| CopyError::Other(e.to_string()))?;
        h.update(&buf[..k]);
    }
    Ok((n, hex(&h.finalize())))
}

/// SHA-256 and length of a file Schlub controls (quarantine), bounded.
pub fn digest_file(path: &Path, max: u64) -> Result<(u64, String), String> {
    let f = open_regular(path).map_err(|e| e.to_string())?;
    digest_reader(&f, max)
}

/// SHA-256 of bytes in memory, as lowercase hex.
pub fn digest_bytes(b: &[u8]) -> String {
    hex(&Sha256::digest(b))
}

/// Incremental SHA-256 for data that arrives in pieces (a print stream), so
/// the whole file never has to be held in memory to fingerprint it.
#[derive(Default)]
pub struct Hasher(Sha256);

impl std::fmt::Debug for Hasher {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Hasher")
    }
}

impl Hasher {
    pub fn update(&mut self, b: &[u8]) {
        self.0.update(b);
    }

    pub fn finish(self) -> String {
        hex(&self.0.finalize())
    }
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// A file name that is safe in one folder: no separators, NUL or control
/// characters, no leading dot (hidden or `..`), no trailing dots or spaces, at
/// most 200 bytes. Returns `None` when nothing usable is left.
/// Characters that change how a name looks without being seen: line and
/// paragraph separators, zero-width characters, and bidirectional controls
/// (so `payroll\u{202E}fdp.exe` cannot pose as `payrollexe.pdf`).
fn invisible(c: char) -> bool {
    matches!(c,
        '\u{00AD}' | '\u{061C}' | '\u{180E}' | '\u{200B}'..='\u{200F}' | '\u{2028}'..='\u{202E}' | '\u{2060}'..='\u{2064}'
            | '\u{2066}'..='\u{206F}' | '\u{FEFF}' | '\u{FFF9}'..='\u{FFFB}')
}

pub fn safe_name(raw: &str) -> Option<String> {
    let mut s: String = raw.chars().map(|c| if c == '/' || c == '\\' || c.is_control() || invisible(c) { '_' } else { c }).collect();
    s = s.trim().trim_start_matches('.').trim_end_matches(['.', ' ']).to_string();
    // Keep the extension when shortening.
    if s.len() > 200 {
        let ext = s.rfind('.').filter(|&i| s.len() - i <= 16).map(|i| s[i..].to_string()).unwrap_or_default();
        let mut end = 200 - ext.len();
        while !s.is_char_boundary(end) {
            end -= 1;
        }
        s = format!("{}{ext}", &s[..end]);
    }
    (!s.is_empty() && s != "." && s != "..").then_some(s)
}

/// What a file's first bytes say it is. Only kinds whose signatures are
/// unambiguous; everything else is `unknown`, never guessed.
pub fn sniff(head: &[u8]) -> &'static str {
    let starts = |p: &[u8]| head.starts_with(p);
    if starts(b"%PDF-") {
        "pdf"
    } else if starts(b"\x89PNG\r\n\x1a\n") {
        "png"
    } else if starts(b"\xff\xd8\xff") {
        "jpeg"
    } else if starts(b"GIF87a") || starts(b"GIF89a") {
        "gif"
    } else if starts(b"PK\x03\x04") || starts(b"PK\x05\x06") {
        "zip"
    } else if starts(b"\x1f\x8b") {
        "gzip"
    } else if starts(b"\x7fELF") || starts(b"MZ") {
        // Linux (ELF) or Windows (PE) programs.
        "executable"
    } else if starts(b"#!") {
        "script"
    } else {
        "unknown"
    }
}

/// The kind a file name's extension promises, for the extensions that name
/// one of the sniffed kinds or a plain-text format.
fn kind_of_extension(name: &str) -> Option<&'static str> {
    let ext = name.rsplit_once('.')?.1.to_ascii_lowercase();
    Some(match ext.as_str() {
        "pdf" => "pdf",
        "png" => "png",
        "jpg" | "jpeg" => "jpeg",
        "gif" => "gif",
        "zip" | "docx" | "xlsx" | "pptx" | "odt" | "ods" | "odp" | "epub" | "jar" => "zip",
        "gz" | "tgz" => "gzip",
        "txt" | "csv" | "tsv" | "json" | "md" | "html" | "htm" | "xml" | "ics" => "text",
        _ => return None,
    })
}

/// Whether a name would misrepresent the content: its extension promises one
/// kind and the bytes are recognizably another (a program named `invoice.pdf`).
/// Unknown content under a text extension is allowed; recognized binary
/// content is not.
pub fn name_conflict(name: &str, kind: &str) -> Option<String> {
    let promised = kind_of_extension(name)?;
    let ok = match (promised, kind) {
        (p, k) if p == k => true,
        (_, "unknown") => true,
        ("text", "script") => true,
        _ => false,
    };
    (!ok).then(|| format!("the name says {promised} but the content is {kind}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("schlub-transfer-test-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn digests_match_known_vectors() {
        assert_eq!(digest_bytes(b""), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(digest_bytes(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }

    #[test]
    fn names_are_made_safe() {
        assert_eq!(safe_name("../../etc/evil name.txt").as_deref(), Some("_.._etc_evil name.txt"));
        assert_eq!(safe_name(".hidden").as_deref(), Some("hidden"));
        assert_eq!(safe_name("..").as_deref(), None);
        assert_eq!(safe_name("a\nb\u{0}c").as_deref(), Some("a_b_c"));
        assert_eq!(safe_name("report. . ").as_deref(), Some("report"));
        // Bidirectional and zero-width characters cannot disguise a name.
        assert_eq!(safe_name("payroll\u{202E}fdp.exe").as_deref(), Some("payroll_fdp.exe"));
        assert_eq!(safe_name("in\u{200B}voice\u{FEFF}.pdf").as_deref(), Some("in_voice_.pdf"));
        let long = format!("{}.pdf", "x".repeat(300));
        let s = safe_name(&long).unwrap();
        assert!(s.len() <= 200 && s.ends_with(".pdf"));
        assert_eq!(numbered("report.pdf", 2), "report (2).pdf");
        assert_eq!(numbered("README", 3), "README (3)");
        assert_eq!(numbered(".profile", 2), ".profile (2)");
    }

    #[test]
    fn content_and_names_must_agree() {
        assert_eq!(sniff(b"%PDF-1.4\n"), "pdf");
        assert_eq!(sniff(b"\x7fELF\x02"), "executable");
        assert!(name_conflict("invoice.pdf", "executable").is_some());
        assert!(name_conflict("notes.txt", "executable").is_some());
        assert!(name_conflict("invoice.pdf", "pdf").is_none());
        assert!(name_conflict("data.bin", "executable").is_none());
        assert!(name_conflict("notes.txt", "unknown").is_none());
        assert!(name_conflict("report.docx", "zip").is_none());
    }

    #[test]
    fn grants_refuse_symlinks_and_oversized_files_and_record_digests() {
        let d = temp_dir("grants");
        std::fs::write(d.join("a.txt"), b"abc").unwrap();
        std::os::unix::fs::symlink(d.join("a.txt"), d.join("link.txt")).unwrap();
        let ok =
            Grants::from_flags(&GrantFlags { uploads: vec![format!("a={}", d.join("a.txt").display())], ..Default::default() }).unwrap();
        assert_eq!(ok.uploads[0].sha256, digest_bytes(b"abc"));
        assert_eq!(ok.uploads[0].file_name, "a.txt");
        let e = Grants::from_flags(&GrantFlags { uploads: vec![format!("a={}", d.join("link.txt").display())], ..Default::default() })
            .unwrap_err();
        assert!(e.contains("symlink"), "{e}");
        let e = Grants::from_flags(&GrantFlags {
            uploads: vec![format!("a={}", d.join("a.txt").display())],
            max_bytes: Some("2".into()),
            ..Default::default()
        })
        .unwrap_err();
        assert!(e.contains("over the transfer limit"), "{e}");
        assert!(
            Grants::from_flags(&GrantFlags { uploads: vec![format!("A={}", d.join("a.txt").display())], ..Default::default() }).is_err()
        );
        assert!(
            Grants::from_flags(&GrantFlags { download_dir: Some(d.join("link.txt").display().to_string()), ..Default::default() }).is_err()
        );
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn staging_refuses_a_changed_file() {
        let d = temp_dir("stage");
        std::fs::write(d.join("a.txt"), b"abc").unwrap();
        let g =
            Grants::from_flags(&GrantFlags { uploads: vec![format!("a={}", d.join("a.txt").display())], ..Default::default() }).unwrap();
        g.uploads[0].stage(&d.join("copy1")).unwrap();
        assert_eq!(std::fs::read(d.join("copy1")).unwrap(), b"abc");
        // Same size, different bytes: refused and no copy left.
        std::fs::write(d.join("a.txt"), b"abd").unwrap();
        assert!(matches!(g.uploads[0].stage(&d.join("copy2")), Err(StageError::Changed(_))));
        assert!(!d.join("copy2").exists());
        // A different file at the path (made while the first still exists, so
        // its inode differs), even with the approved bytes: refused.
        std::fs::write(d.join("a.txt"), b"abc").unwrap();
        g.uploads[0].stage(&d.join("copy2b")).unwrap();
        std::fs::write(d.join("b.txt"), b"abc").unwrap();
        std::fs::rename(d.join("b.txt"), d.join("a.txt")).unwrap();
        assert!(matches!(g.uploads[0].stage(&d.join("copy3")), Err(StageError::Changed(_))));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn collect_never_replaces_and_never_leaves_partial_files() {
        let d = temp_dir("collect");
        let dest = d.join("out");
        std::fs::create_dir(&dest).unwrap();
        std::fs::write(d.join("q"), b"hello").unwrap();
        let g = Grants::from_flags(&GrantFlags { download_dir: Some(dest.display().to_string()), ..Default::default() }).unwrap();
        let dst = g.destination.as_ref().unwrap();
        let sha = digest_bytes(b"hello");
        assert_eq!(dst.collect(&d.join("q"), 5, &sha, "r.txt", &|| false).unwrap(), "r.txt");
        assert_eq!(dst.collect(&d.join("q"), 5, &sha, "r.txt", &|| false).unwrap(), "r (1).txt");
        // A symlink planted at the next name is not followed or replaced.
        std::os::unix::fs::symlink("/etc/passwd", dest.join("r (2).txt")).unwrap();
        assert_eq!(dst.collect(&d.join("q"), 5, &sha, "r.txt", &|| false).unwrap(), "r (3).txt");
        assert_eq!(std::fs::read(dest.join("r (3).txt")).unwrap(), b"hello");
        // A digest mismatch writes nothing.
        assert!(matches!(dst.collect(&d.join("q"), 5, &digest_bytes(b"other"), "x.txt", &|| false), Err(CollectError::Changed)));
        // Renaming the folder after launch does not redirect writes.
        std::fs::rename(&dest, d.join("moved")).unwrap();
        std::fs::create_dir(&dest).unwrap();
        assert_eq!(dst.collect(&d.join("q"), 5, &sha, "y.txt", &|| false).unwrap(), "y.txt");
        assert!(d.join("moved/y.txt").exists() && !dest.join("y.txt").exists());
        let mut names: Vec<String> =
            std::fs::read_dir(d.join("moved")).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        assert_eq!(names, ["r (1).txt", "r (2).txt", "r (3).txt", "r.txt", "y.txt"]);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_stopped_collect_leaves_nothing() {
        let d = temp_dir("collect-stop");
        let dest = d.join("out");
        std::fs::create_dir(&dest).unwrap();
        // Several chunks, so the copy loop checks the stop more than once.
        let body = vec![7u8; 300 * 1024];
        std::fs::write(d.join("q"), &body).unwrap();
        let g = Grants::from_flags(&GrantFlags { download_dir: Some(dest.display().to_string()), ..Default::default() }).unwrap();
        let dst = g.destination.as_ref().unwrap();
        let sha = digest_bytes(&body);
        let len = body.len() as u64;
        // Stopped before the first chunk, part way, and just before naming.
        for stop_after in [0, 2, 6] {
            let calls = std::cell::Cell::new(0);
            let stop = || {
                calls.set(calls.get() + 1);
                calls.get() > stop_after
            };
            assert!(matches!(dst.collect(&d.join("q"), len, &sha, "s.bin", &stop), Err(CollectError::Stopped)), "{stop_after}");
            assert!(std::fs::read_dir(&dest).unwrap().next().is_none(), "nothing left after stop at {stop_after}");
        }
        assert_eq!(dst.collect(&d.join("q"), len, &sha, "s.bin", &|| false).unwrap(), "s.bin");
        std::fs::remove_dir_all(&d).unwrap();
    }
}
