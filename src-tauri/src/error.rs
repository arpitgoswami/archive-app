use std::path::PathBuf;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum ArchiveError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("ZIP error: {0}")]
    Zip(#[from] zip::result::ZipError),

    #[error("TAR error: {0}")]
    Tar(#[from] tar::Error),

    #[error("7z error: {0}")]
    SevenZ(#[from] sevenz_rust2::Error),

    #[error("RAR error: {0}")]
    Rar(#[from] unrar::error::UnrarError),

    #[error("flate2 error: {0}")]
    Flate2(#[from] flate2::Error),

    #[error("bzip2 error: {0}")]
    Bzip2(#[from] bzip2::Error),

    #[error("Walkdir error: {0}")]
    Walkdir(#[from] walkdir::Error),

    #[error("Invalid path: {0}")]
    InvalidPath(PathBuf),

    #[error("Path traversal attempt: {0}")]
    PathTraversal(String),

    #[error("Archive is encrypted; password required")]
    PasswordRequired,

    #[error("Incorrect password")]
    IncorrectPassword,

    #[error("Unsupported format: {0}")]
    UnsupportedFormat(String),

    #[error("Unsupported operation: {0}")]
    UnsupportedOperation(String),

    #[error("Archive is corrupt: {0}")]
    Corrupt(String),

    #[error("Operation cancelled")]
    Cancelled,

    #[error("WinRAR not found; install WinRAR to create RAR archives")]
    WinRarNotFound,

    #[error("WinRAR execution failed: {0}")]
    WinRarExecution(String),

    #[error("7z creation cannot encrypt (library limitation)")]
    SevenZNoEncryption,

    #[error("RAR creation requires external WinRAR")]
    RarRequiresWinRar,

    #[error("Single-file compression (gz/bz2) cannot contain multiple entries")]
    SingleFileOnly,

    #[error("Empty archive or no entries to process")]
    EmptyArchive,

    #[error("Archive too large: {0} bytes exceeds limit")]
    ArchiveTooLarge(u64),

    #[error("Entry not found: {0}")]
    EntryNotFound(String),

    #[error("Failed to set file time: {0}")]
    FileTimeError(String),

    #[error("Other: {0}")]
    Other(String),
}

pub type Result<T> = std::result::Result<T, ArchiveError>;