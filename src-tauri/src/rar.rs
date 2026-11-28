use crate::error::Result;
use crate::model::{ArchiveEntry, ArchiveInfo, CreateSpec, Progress, ProgressPhase, TestReport};
use crate::util::{check_cancel, create_progress, emit_progress, entry_is_safe, find_winrar, walk_sources};
use chrono::{DateTime, Local, TimeZone};
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use tauri::Emitter;
use unrar::{Archive, List, OpenArchive, Process};

fn file_header_to_entry(header: &unrar::FileHeader, index: usize) -> ArchiveEntry {
    let modified = crate::model::dos_time_to_unix_ms(header.file_time);
    ArchiveEntry {
        index,
        name: header.filename.to_string_lossy().to_string().replace('\\', "/"),
        is_dir: header.is_directory(),
        size: header.unpacked_size,
        packed: header.unpacked_size, // RAR doesn't expose packed size easily in list mode
        modified,
        encrypted: header.is_encrypted(),
        method: format!("RAR{}", header.method),
    }
}

pub fn list_rar<P: AsRef<Path>>(path: P, password: Option<&str>) -> Result<ArchiveInfo> {
    let archive = if let Some(pw) = password {
        Archive::with_password(&path, pw)
    } else {
        Archive::new(&path)
    };

    let path_str = path.as_ref().to_string_lossy().to_string();
    let name = path.as_ref().file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("archive")
        .to_string();
    let archive_size = std::fs::metadata(&path)?.len();

    let mut open_archive = archive.open_for_listing()?;
    let mut entries = Vec::new();
    let mut total_size = 0u64;
    let mut total_packed = 0u64;
    let mut file_count = 0;
    let mut dir_count = 0;
    let mut encrypted = false;
    let mut solid = false;
    let mut comment = None;

    // Check archive properties
    if let Ok(Some(first_header)) = open_archive.read_header() {
        // Archive-level properties
        if let Ok(vol_info) = open_archive.volume_info() {
            // Check if solid
        }
    }

    let mut index = 0;
    while let Ok(Some(header)) = open_archive.read_header() {
        if !entry_is_safe(&header.filename.to_string_lossy()) {
            open_archive = header.skip()?;
            continue;
        }

        let is_dir = header.is_directory();
        let is_encrypted = header.is_encrypted();

        let ae = file_header_to_entry(&header, index);

        if is_dir {
            dir_count += 1;
        } else {
            file_count += 1;
            total_size += header.unpacked_size;
            total_packed += header.unpacked_size; // Approximate
        }

        if is_encrypted {
            encrypted = true;
        }

        entries.push(ae);
        index += 1;
        open_archive = header.skip()?;
    }

    // Check solid flag
    if let Ok(open_archive2) = Archive::new(&path).open_for_listing() {
        solid = open_archive2.is_solid();
    }

    Ok(ArchiveInfo {
        path: path_str,
        name,
        format: "RAR".to_string(),
        entries,
        total_size,
        total_packed,
        file_count,
        dir_count,
        encrypted,
        comment,
        solid,
        archive_size,
    })
}

pub fn extract_rar<P: AsRef<Path>, D: AsRef<Path>>(
    path: P,
    dest: D,
    entry_indices: Option<&[usize]>,
    password: Option<&str>,
    overwrite: bool,
    app_handle: Option<&tauri::AppHandle>,
) -> Result<()> {
    let archive = if let Some(pw) = password {
        Archive::with_password(&path, pw)
    } else {
        Archive::new(&path)
    };

    let dest = dest.as_ref();
    let mut open_archive = archive.open_for_processing()?;
    let dest_str = dest.to_string_lossy().to_string();

    // First pass: count entries and total bytes
    let mut count_archive = Archive::new(&path).open_for_listing()?;
    let mut total_entries = 0;
    let mut total_bytes = 0u64;
    while let Ok(Some(header)) = count_archive.read_header() {
        if entry_indices.is_none() || entry_indices.as_ref().unwrap().contains(&total_entries) {
            if !header.is_directory() {
                total_bytes += header.unpacked_size;
            }
            total_entries += 1;
        }
        count_archive = header.skip()?;
    }

    let indices: Vec<usize> = if let Some(ids) = entry_indices {
        ids.to_vec()
    } else {
        (0..total_entries).collect()
    };

    let mut processed = 0;
    let mut processed_bytes = 0u64;

    if let Some(app) = app_handle {
        let prog = create_progress("extract", ProgressPhase::Start, 0, indices.len(), "", 0, total_bytes);
        let _ = emit_progress(app, prog);
    }

    let mut index = 0;
    while let Ok(Some(header)) = open_archive.read_header() {
        if !indices.contains(&index) {
            open_archive = header.skip()?;
            index += 1;
            continue;
        }

        let name = header.filename.to_string_lossy().to_string().replace('\\', "/");

        if !entry_is_safe(&name) {
            open_archive = header.skip()?;
            index += 1;
            continue;
        }

        let out_path = dest.join(&name);

        if let Some(app) = app_handle {
            let prog = create_progress("extract", ProgressPhase::Progress, processed, indices.len(), &name, processed_bytes, total_bytes);
            let _ = emit_progress(app, prog);
        }

        if header.is_directory() {
            std::fs::create_dir_all(&out_path)?;
        } else {
            if out_path.exists() && !overwrite {
                processed += 1;
                processed_bytes += header.unpacked_size;
                open_archive = header.skip()?;
                index += 1;
                continue;
            }

            if let Some(parent) = out_path.parent() {
                std::fs::create_dir_all(parent)?;
            }

            // Extract to specific file
            open_archive = header.extract_to(&out_path)?;
            processed_bytes += header.unpacked_size;
        }

        // Set file time
        if let Some(ms) = crate::model::dos_time_to_unix_ms(header.file_time) {
            if let Some(local) = DateTime::from_timestamp_millis(ms) {
                let ft = filetime::FileTime::from_system_time(local.into());
                let _ = filetime::set_file_times(&out_path, ft, ft);
            }
        }

        processed += 1;

        if let Some(app) = app_handle {
            let prog = create_progress("extract", ProgressPhase::Progress, processed, indices.len(), &name, processed_bytes, total_bytes);
            let _ = emit_progress(app, prog);
        }

        index += 1;
    }

    if let Some(app) = app_handle {
        let prog = create_progress("extract", ProgressPhase::Done, indices.len(), indices.len(), "", total_bytes, total_bytes);
        let _ = emit_progress(app, prog);
    }

    Ok(())
}

pub fn create_rar(spec: &CreateSpec, app_handle: Option<&tauri::AppHandle>) -> Result<String> {
    let winrar = find_winrar().ok_or(crate::error::ArchiveError::WinRarNotFound)?;
    let output_path = PathBuf::from(&spec.output);

    if output_path.exists() && !spec.overwrite {
        return Err(crate::error::ArchiveError::Other("Output file exists".to_string()));
    }

    // Build file list
    let files = walk_sources(&spec.sources)?;
    if files.is_empty() {
        return Err(crate::error::ArchiveError::EmptyArchive);
    }

    // Create a temporary file list
    let temp_list = output_path.with_extension("rar.files");
    let mut list_content = String::new();
    for (src, _) in &files {
        list_content.push_str(&format!("\"{}\"\n", src));
    }
    std::fs::write(&temp_list, list_content)?;

    // Build WinRAR command
    let mut args = vec!["a", "-r"]; // add, recursive

    // Compression level (0-5)
    let level = spec.level.min(5);
    args.push(&format!("-m{}", level));

    // Password
    if let Some(pw) = &spec.password {
        args.push(&format!("-hp{}", pw));
    }

    // Overwrite
    if spec.overwrite {
        args.push("-y");
    } else {
        args.push("-n"); // Don't overwrite
    }

    // Output file
    args.push(output_path.to_str().unwrap());

    // File list
    args.push(format!("@{}", temp_list.to_str().unwrap()).as_str());

    if let Some(app) = app_handle {
        let prog = create_progress("create", ProgressPhase::Start, 0, files.len(), "Running WinRAR...", 0, 1);
        let _ = emit_progress(app, prog);
    }

    let output = Command::new(&winrar)
        .args(&args)
        .output()
        .map_err(|e| crate::error::ArchiveError::WinRarExecution(e.to_string()))?;

    let _ = std::fs::remove_file(&temp_list);

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(crate::error::ArchiveError::WinRarExecution(stderr.to_string()));
    }

    if let Some(app) = app_handle {
        let prog = create_progress("create", ProgressPhase::Done, files.len(), files.len(), "", 1, 1);
        let _ = emit_progress(app, prog);
    }

    Ok(spec.output.clone())
}

pub fn test_rar<P: AsRef<Path>>(path: P, password: Option<&str>) -> Result<TestReport> {
    let archive = if let Some(pw) = password {
        Archive::with_password(&path, pw)
    } else {
        Archive::new(&path)
    };

    let mut open_archive = archive.open_for_processing()?;
    let mut errors = Vec::new();
    let mut ok = true;
    let mut entries = 0;

    while let Ok(Some(header)) = open_archive.read_header() {
        let name = header.filename.to_string_lossy().to_string();
        entries += 1;

        if header.is_directory() {
            open_archive = header.skip()?;
            continue;
        }

        // Test extract (no output)
        match header.test() {
            Ok(next) => open_archive = next,
            Err(e) => {
                ok = false;
                errors.push(format!("{}: {}", name, e));
                // Try to continue
                if let Ok(next) = header.skip() {
                    open_archive = next;
                } else {
                    break;
                }
            }
        }
    }

    Ok(TestReport { entries, ok, errors })
}

pub fn has_winrar() -> bool {
    find_winrar().is_some()
}