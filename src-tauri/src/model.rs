use crate::error::Result;
use chrono::{DateTime, Local, TimeZone, Timelike};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveEntry {
    pub index: usize,
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
    pub packed: u64,
    pub modified: Option<i64>, // Unix timestamp in milliseconds
    pub encrypted: bool,
    pub method: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveInfo {
    pub path: String,
    pub name: String,
    pub format: String,
    pub entries: Vec<ArchiveEntry>,
    pub total_size: u64,
    pub total_packed: u64,
    pub file_count: usize,
    pub dir_count: usize,
    pub encrypted: bool,
    pub comment: Option<String>,
    pub solid: bool,
    pub archive_size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceStats {
    pub files: usize,
    pub dirs: usize,
    pub bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateSpec {
    pub sources: Vec<String>,
    pub output: String,
    pub format: String,
    pub level: u8,
    pub password: Option<String>,
    pub overwrite: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TestReport {
    pub entries: usize,
    pub ok: bool,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub op: String,
    pub phase: ProgressPhase,
    pub current: usize,
    pub total: usize,
    pub file: String,
    pub bytes: u64,
    pub total_bytes: u64,
    pub percent: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ProgressPhase {
    Start,
    Progress,
    Done,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Zip,
    SevenZ,
    Rar,
    Tar,
    TarGz,
    TarBz2,
    Gz,
    Bz2,
}

impl Format {
    pub fn from_str(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "zip" => Some(Self::Zip),
            "7z" => Some(Self::SevenZ),
            "rar" => Some(Self::Rar),
            "tar" => Some(Self::Tar),
            "tar.gz" | "tgz" => Some(Self::TarGz),
            "tar.bz2" | "tbz2" | "tbz" => Some(Self::TarBz2),
            "gz" => Some(Self::Gz),
            "bz2" => Some(Self::Bz2),
            _ => None,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Zip => "zip",
            Self::SevenZ => "7z",
            Self::Rar => "rar",
            Self::Tar => "tar",
            Self::TarGz => "tar.gz",
            Self::TarBz2 => "tar.bz2",
            Self::Gz => "gz",
            Self::Bz2 => "bz2",
        }
    }

    pub fn extensions(&self) -> &'static [&'static str] {
        match self {
            Self::Zip => &["zip"],
            Self::SevenZ => &["7z"],
            Self::Rar => &["rar"],
            Self::Tar => &["tar"],
            Self::TarGz => &["tar.gz", "tgz"],
            Self::TarBz2 => &["tar.bz2", "tbz2", "tbz"],
            Self::Gz => &["gz"],
            Self::Bz2 => &["bz2"],
        }
    }

    pub fn can_create(&self) -> bool {
        matches!(
            self,
            Self::Zip | Self::SevenZ | Self::Tar | Self::TarGz | Self::TarBz2 | Self::Gz | Self::Bz2
        )
    }

    pub fn can_encrypt(&self) -> bool {
        matches!(self, Self::Zip)
    }

    pub fn requires_external(&self) -> bool {
        matches!(self, Self::Rar)
    }

    pub fn is_solid_by_default(&self) -> bool {
        matches!(self, Self::SevenZ)
    }

    pub fn is_single_file(&self) -> bool {
        matches!(self, Self::Gz | Self::Bz2)
    }
}

pub fn detect_format(path: &Path) -> Option<Format> {
    let path_str = path.to_string_lossy().to_lowercase();
    for fmt in [
        Format::TarGz,
        Format::TarBz2,
        Format::Zip,
        Format::SevenZ,
        Format::Rar,
        Format::Tar,
        Format::Gz,
        Format::Bz2,
    ] {
        for ext in fmt.extensions() {
            if path_str.ends_with(ext) {
                return Some(fmt);
            }
        }
    }
    None
}

pub fn dos_time_to_unix_ms(dos_time: u32) -> Option<i64> {
    if dos_time == 0 {
        return None;
    }
    let day = (dos_time >> 16) & 0x1FF;
    let month = (dos_time >> 21) & 0xF;
    let year = ((dos_time >> 25) & 0x7F) + 1980;
    let hour = (dos_time >> 11) & 0x1F;
    let minute = (dos_time >> 5) & 0x3F;
    let second = (dos_time & 0x1F) * 2;

    if year < 1980 || year > 2107 || month == 0 || month > 12 || day == 0 || day > 31 {
        return None;
    }

    let naive = chrono::NaiveDate::from_ymd_opt(year as i32, month as u32, day as u32)?
        .and_hms_opt(hour as u32, minute as u32, second as u32)?;

    Local.from_local_datetime(&naive)
        .single()
        .map(|dt| dt.timestamp_millis())
}

pub fn file_time_to_unix_ms(file_time: u64) -> Option<i64> {
    // Windows FILETIME is 100-nanosecond intervals since Jan 1, 1601
    if file_time == 0 {
        return None;
    }
    const UNIX_EPOCH_AS_FILETIME: u64 = 116444736000000000;
    if file_time < UNIX_EPOCH_AS_FILETIME {
        return None;
    }
    let unix_100ns = file_time - UNIX_EPOCH_AS_FILETIME;
    let millis = (unix_100ns / 10000) as i64;
    Some(millis)
}

pub fn nt_time_to_unix_ms(nt_time: sevenz_rust2::NtTime) -> Option<i64> {
    let raw: u64 = nt_time.into();
    if raw == 0 {
        return None;
    }
    file_time_to_unix_ms(raw)
}

pub fn normalize_path(path: &Path) -> PathBuf {
    let mut components = path.components().peekable();
    let mut result = PathBuf::new();
    while let Some(comp) = components.next() {
        match comp {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                if !result.as_os_str().is_empty() {
                    result.pop();
                }
            }
            std::path::Component::Normal(name) => {
                result.push(name);
            }
            std::path::Component::RootDir => {
                result.push(std::path::Component::RootDir);
            }
            std::path::Component::Prefix(_) => {
                result.push(comp);
            }
        }
    }
    result
}

pub fn check_path_traversal(base: &Path, target: &Path) -> Result<PathBuf> {
    let base = std::fs::canonicalize(base)?;
    let target = std::fs::canonicalize(target)?;
    if target.starts_with(&base) {
        Ok(target)
    } else {
        Err(crate::error::ArchiveError::PathTraversal(
            format!("Path traversal attempt: {:?} escapes {:?}", target, base),
        ))
    }
}

pub fn is_archive_path(path: &Path) -> bool {
    if let Some(_fmt) = detect_format(path) {
        true
    } else {
        false
    }
}