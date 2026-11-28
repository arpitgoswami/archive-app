use crate::error::Result;
use crate::model::{ArchiveEntry, ArchiveInfo, Format, Progress, ProgressPhase};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::Emitter;
use tokio::sync::Mutex;

pub struct CancelState(pub Mutex<bool>);

static CANCEL_FLAG: AtomicBool = AtomicBool::new(false);

pub fn set_cancel(cancel: bool) {
    CANCEL_FLAG.store(cancel, Ordering::SeqCst);
}

pub fn is_cancelled() -> bool {
    CANCEL_FLAG.load(Ordering::SeqCst)
}

pub fn reset_cancel() {
    CANCEL_FLAG.store(false, Ordering::SeqCst);
}

pub fn check_cancel() -> Result<()> {
    if is_cancelled() {
        Err(crate::error::ArchiveError::Cancelled)
    } else {
        Ok(())
    }
}

pub fn emit_progress<R: tauri::Runtime>(app: &tauri::AppHandle<R>, progress: Progress) -> Result<()> {
    app.emit("archive-progress", &progress).map_err(|e| crate::error::ArchiveError::Other(e.to_string()))
}

pub fn create_progress(op: &str, phase: ProgressPhase, current: usize, total: usize, file: &str, bytes: u64, total_bytes: u64) -> Progress {
    let percent = if total_bytes > 0 {
        ((bytes as f64 / total_bytes as f64) * 100.0).min(100.0) as u8
    } else if total > 0 {
        ((current as f64 / total as f64) * 100.0).min(100.0) as u8
    } else {
        0
    };
    Progress {
        op: op.to_string(),
        phase,
        current,
        total,
        file: file.to_string(),
        bytes,
        total_bytes,
        percent,
    }
}

pub fn walk_sources(sources: &[String]) -> Result<Vec<(PathBuf, String)>> {
    use walkdir::WalkDir;
    let mut files = Vec::new();
    for src in sources {
        let path = PathBuf::from(src);
        if path.is_file() {
            let name = path.file_name()
                .and_then(|n| n.to_str())
                .ok_or_else(|| crate::error::ArchiveError::InvalidPath(path.clone()))?
                .to_string();
            files.push((path, name));
        } else if path.is_dir() {
            let base = path.clone();
            for entry in WalkDir::new(&path).into_iter().filter_map(|e| e.ok()) {
                if entry.file_type().is_file() {
                    let rel = entry.path().strip_prefix(&base).unwrap();
                    let name = rel.to_string_lossy().to_string().replace('\\', "/");
                    files.push((entry.path().to_path_buf(), name));
                }
            }
        }
    }
    Ok(files)
}

pub fn compute_stats(sources: &[String]) -> Result<crate::model::SourceStats> {
    use walkdir::WalkDir;
    let mut files = 0;
    let mut dirs = 0;
    let mut bytes = 0u64;
    for src in sources {
        let path = PathBuf::from(src);
        if path.is_file() {
            files += 1;
            bytes += std::fs::metadata(&path)?.len();
        } else if path.is_dir() {
            for entry in WalkDir::new(&path).into_iter().filter_map(|e| e.ok()) {
                if entry.file_type().is_file() {
                    files += 1;
                    bytes += entry.metadata()?.len();
                } else if entry.file_type().is_dir() {
                    dirs += 1;
                }
            }
        }
    }
    Ok(crate::model::SourceStats { files, dirs, bytes })
}

pub fn find_winrar() -> Option<PathBuf> {
    // Check common WinRAR installation paths
    let candidates = [
        r"C:\Program Files\WinRAR\rar.exe",
        r"C:\Program Files (x86)\WinRAR\rar.exe",
    ];
    for c in candidates {
        let p = PathBuf::from(c);
        if p.exists() {
            return Some(p);
        }
    }
    // Also check PATH
    if let Ok(output) = std::process::Command::new("where").arg("rar.exe").output() {
        if output.status.success() {
            let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
            let p = PathBuf::from(path.lines().next().unwrap_or(""));
            if p.exists() {
                return Some(p);
            }
        }
    }
    None
}

pub fn format_bytes(bytes: u64) -> String {
    const UNITS: &[&str] = &["B", "KB", "MB", "GB", "TB"];
    let mut size = bytes as f64;
    let mut unit = 0;
    while size >= 1024.0 && unit < UNITS.len() - 1 {
        size /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{} {}", bytes, UNITS[unit])
    } else {
        format!("{:.1} {}", size, UNITS[unit])
    }
}

pub fn format_ratio(packed: u64, original: u64) -> String {
    if original == 0 {
        "0%".to_string()
    } else {
        let ratio = (packed as f64 / original as f64) * 100.0;
        format!("{:.0}%", ratio)
    }
}

pub fn entry_is_safe(entry_name: &str) -> bool {
    let path = Path::new(entry_name);
    // Check for path traversal
    for comp in path.components() {
        if matches!(comp, std::path::Component::ParentDir) {
            return false;
        }
    }
    // Check for absolute paths
    if path.is_absolute() {
        return false;
    }
    // Check for null bytes
    if entry_name.contains('\0') {
        return false;
    }
    true
}