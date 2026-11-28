use crate::error::Result;
use crate::model::{ArchiveEntry, ArchiveInfo, CreateSpec, Progress, ProgressPhase, SourceStats, TestReport};
use crate::util::{check_cancel, create_progress, emit_progress, entry_is_safe, walk_sources};
use chrono::{DateTime, Local, TimeZone};
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;
use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tauri::Emitter;
use tar::{Archive, Builder, Entry, Header};
use walkdir::WalkDir;

pub fn list_tar<P: AsRef<Path>>(path: P, _password: Option<&str>) -> Result<ArchiveInfo> {
    let file = File::open(&path)?;
    let path_str = path.as_ref().to_string_lossy().to_string();
    let name = path.as_ref().file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("archive")
        .to_string();
    let archive_size = std::fs::metadata(&path)?.len();

    let mut archive = Archive::new(BufReader::new(file));
    let mut entries = Vec::new();
    let mut total_size = 0u64;
    let mut total_packed = 0u64;
    let mut file_count = 0;
    let mut dir_count = 0;

    for (i, entry) in archive.entries()?.enumerate() {
        let mut entry = entry?;
        let name = entry.path()?.to_string_lossy().to_string().replace('\\', "/");

        if !entry_is_safe(&name) {
            continue;
        }

        let header = entry.header();
        let is_dir = header.entry_type().is_dir();
        let size = header.size()?;
        let packed = size; // TAR doesn't compress internally
        let method = "tar".to_string();

        let modified = header.mtime().ok().map(|t| t as i64 * 1000);

        entries.push(ArchiveEntry {
            index: i,
            name,
            is_dir,
            size,
            packed,
            modified,
            encrypted: false,
            method,
        });

        if is_dir {
            dir_count += 1;
        } else {
            file_count += 1;
            total_size += size;
            total_packed += size;
        }
    }

    Ok(ArchiveInfo {
        path: path_str,
        name,
        format: "TAR".to_string(),
        entries,
        total_size,
        total_packed,
        file_count,
        dir_count,
        encrypted: false,
        comment: None,
        solid: false,
        archive_size,
    })
}

pub fn list_tar_gz<P: AsRef<Path>>(path: P, _password: Option<&str>) -> Result<ArchiveInfo> {
    let file = File::open(&path)?;
    let gz = GzDecoder::new(BufReader::new(file));
    let path_str = path.as_ref().to_string_lossy().to_string();
    let name = path.as_ref().file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("archive")
        .to_string();
    let archive_size = std::fs::metadata(&path)?.len();

    let mut archive = Archive::new(gz);
    let mut entries = Vec::new();
    let mut total_size = 0u64;
    let mut total_packed = 0u64;
    let mut file_count = 0;
    let mut dir_count = 0;

    for (i, entry) in archive.entries()?.enumerate() {
        let mut entry = entry?;
        let name = entry.path()?.to_string_lossy().to_string().replace('\\', "/");

        if !entry_is_safe(&name) {
            continue;
        }

        let header = entry.header();
        let is_dir = header.entry_type().is_dir();
        let size = header.size()?;
        let packed = size;
        let method = "gzip".to_string();

        let modified = header.mtime().ok().map(|t| t as i64 * 1000);

        entries.push(ArchiveEntry {
            index: i,
            name,
            is_dir,
            size,
            packed,
            modified,
            encrypted: false,
            method,
        });

        if is_dir {
            dir_count += 1;
        } else {
            file_count += 1;
            total_size += size;
            total_packed += size;
        }
    }

    Ok(ArchiveInfo {
        path: path_str,
        name,
        format: "TAR.GZ".to_string(),
        entries,
        total_size,
        total_packed,
        file_count,
        dir_count,
        encrypted: false,
        comment: None,
        solid: false,
        archive_size,
    })
}

pub fn list_tar_bz2<P: AsRef<Path>>(path: P, _password: Option<&str>) -> Result<ArchiveInfo> {
    let file = File::open(&path)?;
    let bz2 = bzip2::read::BzDecoder::new(BufReader::new(file));
    let path_str = path.as_ref().to_string_lossy().to_string();
    let name = path.as_ref().file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("archive")
        .to_string();
    let archive_size = std::fs::metadata(&path)?.len();

    let mut archive = Archive::new(bz2);
    let mut entries = Vec::new();
    let mut total_size = 0u64;
    let mut total_packed = 0u64;
    let mut file_count = 0;
    let mut dir_count = 0;

    for (i, entry) in archive.entries()?.enumerate() {
        let mut entry = entry?;
        let name = entry.path()?.to_string_lossy().to_string().replace('\\', "/");

        if !entry_is_safe(&name) {
            continue;
        }

        let header = entry.header();
        let is_dir = header.entry_type().is_dir();
        let size = header.size()?;
        let packed = size;
        let method = "bzip2".to_string();

        let modified = header.mtime().ok().map(|t| t as i64 * 1000);

        entries.push(ArchiveEntry {
            index: i,
            name,
            is_dir,
            size,
            packed,
            modified,
            encrypted: false,
            method,
        });

        if is_dir {
            dir_count += 1;
        } else {
            file_count += 1;
            total_size += size;
            total_packed += size;
        }
    }

    Ok(ArchiveInfo {
        path: path_str,
        name,
        format: "TAR.BZ2".to_string(),
        entries,
        total_size,
        total_packed,
        file_count,
        dir_count,
        encrypted: false,
        comment: None,
        solid: false,
        archive_size,
    })
}

fn extract_tar_internal<R: Read>(
    mut archive: Archive<R>,
    dest: &Path,
    entry_indices: Option<&[usize]>,
    overwrite: bool,
    app_handle: Option<&tauri::AppHandle>,
    op_name: &str,
    total_bytes: u64,
) -> Result<()> {
    let indices: Vec<usize> = if let Some(ids) = entry_indices {
        ids.to_vec()
    } else {
        // Collect all indices
        let entries: Vec<_> = archive.entries()?.filter_map(|e| e.ok()).collect();
        (0..entries.len()).collect()
    };

    let total_entries = indices.len();
    let mut processed = 0;
    let mut processed_bytes = 0u64;

    if let Some(app) = app_handle {
        let prog = create_progress(op_name, ProgressPhase::Start, 0, total_entries, "", 0, total_bytes);
        let _ = emit_progress(app, prog);
    }

    // Re-open archive for actual extraction
    // We need to re-read since we consumed it above
    // For simplicity, we'll process in one pass

    let mut all_entries: Vec<_> = archive.entries()?.filter_map(|e| e.ok()).collect();

    for &idx in &indices {
        check_cancel()?;
        if idx >= all_entries.len() {
            continue;
        }
        let mut entry = all_entries[idx].by_ref();
        let name = entry.path()?.to_string_lossy().to_string().replace('\\', "/");

        if !entry_is_safe(&name) {
            continue;
        }

        let out_path = dest.join(&name);

        if let Some(app) = app_handle {
            let prog = create_progress(op_name, ProgressPhase::Progress, processed, total_entries, &name, processed_bytes, total_bytes);
            let _ = emit_progress(app, prog);
        }

        let header = entry.header();
        let is_dir = header.entry_type().is_dir();
        let size = header.size()?;

        if is_dir {
            std::fs::create_dir_all(&out_path)?;
        } else {
            if out_path.exists() && !overwrite {
                processed += 1;
                processed_bytes += size;
                continue;
            }

            if let Some(parent) = out_path.parent() {
                std::fs::create_dir_all(parent)?;
            }

            let mut outfile = File::create(&out_path)?;
            std::io::copy(&mut entry, &mut outfile)?;
            processed_bytes += size;
        }

        // Set file time
        if let Ok(mtime) = entry.header().mtime() {
            if let Some(dt) = DateTime::from_timestamp(mtime as i64, 0) {
                let ft = filetime::FileTime::from_system_time(dt.into());
                let _ = filetime::set_file_times(&out_path, ft, ft);
            }
        }

        processed += 1;

        if let Some(app) = app_handle {
            let prog = create_progress(op_name, ProgressPhase::Progress, processed, total_entries, &name, processed_bytes, total_bytes);
            let _ = emit_progress(app, prog);
        }
    }

    if let Some(app) = app_handle {
        let prog = create_progress(op_name, ProgressPhase::Done, total_entries, total_entries, "", total_bytes, total_bytes);
        let _ = emit_progress(app, prog);
    }

    Ok(())
}

pub fn extract_tar<P: AsRef<Path>, D: AsRef<Path>>(
    path: P,
    dest: D,
    entry_indices: Option<&[usize]>,
    _password: Option<&str>,
    overwrite: bool,
    app_handle: Option<&tauri::AppHandle>,
) -> Result<()> {
    let file = File::open(&path)?;
    let archive = Archive::new(BufReader::new(file));
    let dest = dest.as_ref();

    let total_bytes = if let Some(ids) = entry_indices {
        let file2 = File::open(&path)?;
        let mut archive2 = Archive::new(BufReader::new(file2));
        let entries: Vec<_> = archive2.entries()?.filter_map(|e| e.ok()).collect();
        ids.iter().filter_map(|&i| entries.get(i)).map(|e| e.header().size().unwrap_or(0)).sum()
    } else {
        std::fs::metadata(&path)?.len()
    };

    extract_tar_internal(archive, dest, entry_indices, overwrite, app_handle, "extract", total_bytes)
}

pub fn extract_tar_gz<P: AsRef<Path>, D: AsRef<Path>>(
    path: P,
    dest: D,
    entry_indices: Option<&[usize]>,
    _password: Option<&str>,
    overwrite: bool,
    app_handle: Option<&tauri::AppHandle>,
) -> Result<()> {
    let file = File::open(&path)?;
    let gz = GzDecoder::new(BufReader::new(file));
    let archive = Archive::new(gz);
    let dest = dest.as_ref();

    let total_bytes = std::fs::metadata(&path)?.len();

    extract_tar_internal(archive, dest, entry_indices, overwrite, app_handle, "extract", total_bytes)
}

pub fn extract_tar_bz2<P: AsRef<Path>, D: AsRef<Path>>(
    path: P,
    dest: D,
    entry_indices: Option<&[usize]>,
    _password: Option<&str>,
    overwrite: bool,
    app_handle: Option<&tauri::AppHandle>,
) -> Result<()> {
    let file = File::open(&path)?;
    let bz2 = bzip2::read::BzDecoder::new(BufReader::new(file));
    let archive = Archive::new(bz2);
    let dest = dest.as_ref();

    let total_bytes = std::fs::metadata(&path)?.len();

    extract_tar_internal(archive, dest, entry_indices, overwrite, app_handle, "extract", total_bytes)
}

fn create_tar_internal<W: Write>(
    spec: &CreateSpec,
    writer: Builder<W>,
    app_handle: Option<&tauri::AppHandle>,
    op_name: &str,
) -> Result<String> {
    let files = walk_sources(&spec.sources)?;
    let total_files = files.len();
    let total_bytes: u64 = files.iter().map(|(p, _)| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0)).sum();

    let mut processed = 0;
    let mut processed_bytes = 0u64;

    let mut writer = writer;

    if let Some(app) = app_handle {
        let prog = create_progress(op_name, ProgressPhase::Start, 0, total_files, "", 0, total_bytes);
        let _ = emit_progress(app, prog);
    }

    for (src_path, arc_name) in files {
        check_cancel()?;

        if let Some(app) = app_handle {
            let prog = create_progress(op_name, ProgressPhase::Progress, processed, total_files, &arc_name, processed_bytes, total_bytes);
            let _ = emit_progress(app, prog);
        }

        let meta = std::fs::metadata(&src_path)?;
        let is_dir = meta.is_dir();
        let size = meta.len();

        let mut header = Header::new_gnu();
        header.set_path(&arc_name)?;
        header.set_size(size);
        header.set_mode(if is_dir { 0o755 } else { 0o644 });

        if let Ok(modified) = meta.modified() {
            let secs = modified.duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs();
            header.set_mtime(secs);
        }

        if is_dir {
            header.set_entry_type(tar::EntryType::Directory);
            writer.append(&header, std::io::empty())?;
        } else {
            header.set_entry_type(tar::EntryType::Regular);
            let mut src_file = File::open(&src_path)?;
            writer.append(&header, &mut src_file)?;
        }

        processed += 1;
        processed_bytes += size;

        if let Some(app) = app_handle {
            let prog = create_progress(op_name, ProgressPhase::Progress, processed, total_files, &arc_name, processed_bytes, total_bytes);
            let _ = emit_progress(app, prog);
        }
    }

    writer.finish()?;

    if let Some(app) = app_handle {
        let prog = create_progress(op_name, ProgressPhase::Done, total_files, total_files, "", total_bytes, total_bytes);
        let _ = emit_progress(app, prog);
    }

    Ok(spec.output.clone())
}

pub fn create_tar(spec: &CreateSpec, app_handle: Option<&tauri::AppHandle>) -> Result<String> {
    let output_path = PathBuf::from(&spec.output);
    if output_path.exists() && !spec.overwrite {
        return Err(crate::error::ArchiveError::Other("Output file exists".to_string()));
    }
    let file = File::create(&output_path)?;
    let writer = Builder::new(file);
    create_tar_internal(spec, writer, app_handle, "create")
}

pub fn create_tar_gz(spec: &CreateSpec, app_handle: Option<&tauri::AppHandle>) -> Result<String> {
    let output_path = PathBuf::from(&spec.output);
    if output_path.exists() && !spec.overwrite {
        return Err(crate::error::ArchiveError::Other("Output file exists".to_string()));
    }
    let file = File::create(&output_path)?;
    let gz = GzEncoder::new(file, Compression::new(spec.level.min(9) as u32));
    let writer = Builder::new(gz);
    create_tar_internal(spec, writer, app_handle, "create")
}

pub fn create_tar_bz2(spec: &CreateSpec, app_handle: Option<&tauri::AppHandle>) -> Result<String> {
    let output_path = PathBuf::from(&spec.output);
    if output_path.exists() && !spec.overwrite {
        return Err(crate::error::ArchiveError::Other("Output file exists".to_string()));
    }
    let file = File::create(&output_path)?;
    let bz2 = bzip2::write::BzEncoder::new(file, bzip2::Compression::new(spec.level.min(9) as u32));
    let writer = Builder::new(bz2);
    create_tar_internal(spec, writer, app_handle, "create")
}

pub fn test_tar<P: AsRef<Path>>(path: P, _password: Option<&str>) -> Result<TestReport> {
    let file = File::open(&path)?;
    let mut archive = Archive::new(BufReader::new(file));
    let mut errors = Vec::new();
    let mut ok = true;
    let mut entries = 0;

    for entry in archive.entries()? {
        let mut entry = entry?;
        let name = entry.path()?.to_string_lossy().to_string();
        entries += 1;

        let mut buf = vec![0u8; 8192];
        loop {
            match entry.read(&mut buf) {
                Ok(0) => break,
                Ok(_) => {}
                Err(e) => {
                    ok = false;
                    errors.push(format!("{}: {}", name, e));
                    break;
                }
            }
        }
    }

    Ok(TestReport { entries, ok, errors })
}

pub fn test_tar_gz<P: AsRef<Path>>(path: P, _password: Option<&str>) -> Result<TestReport> {
    let file = File::open(&path)?;
    let gz = GzDecoder::new(BufReader::new(file));
    let mut archive = Archive::new(gz);
    let mut errors = Vec::new();
    let mut ok = true;
    let mut entries = 0;

    for entry in archive.entries()? {
        let mut entry = entry?;
        let name = entry.path()?.to_string_lossy().to_string();
        entries += 1;

        let mut buf = vec![0u8; 8192];
        loop {
            match entry.read(&mut buf) {
                Ok(0) => break,
                Ok(_) => {}
                Err(e) => {
                    ok = false;
                    errors.push(format!("{}: {}", name, e));
                    break;
                }
            }
        }
    }

    Ok(TestReport { entries, ok, errors })
}

pub fn test_tar_bz2<P: AsRef<Path>>(path: P, _password: Option<&str>) -> Result<TestReport> {
    let file = File::open(&path)?;
    let bz2 = bzip2::read::BzDecoder::new(BufReader::new(file));
    let mut archive = Archive::new(bz2);
    let mut errors = Vec::new();
    let mut ok = true;
    let mut entries = 0;

    for entry in archive.entries()? {
        let mut entry = entry?;
        let name = entry.path()?.to_string_lossy().to_string();
        entries += 1;

        let mut buf = vec![0u8; 8192];
        loop {
            match entry.read(&mut buf) {
                Ok(0) => break,
                Ok(_) => {}
                Err(e) => {
                    ok = false;
                    errors.push(format!("{}: {}", name, e));
                    break;
                }
            }
        }
    }

    Ok(TestReport { entries, ok, errors })
}