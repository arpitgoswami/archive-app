use crate::error::Result;
use crate::model::{ArchiveEntry, ArchiveInfo, CreateSpec, Progress, ProgressPhase, TestReport};
use crate::util::{check_cancel, create_progress, emit_progress, entry_is_safe, walk_sources};
use chrono::{DateTime, Local, TimeZone};
use sevenz_rust2::{ArchiveEntry as SevenzEntry, ArchiveReader, ArchiveWriter, Password};
use std::fs::File;
use std::io::{BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tauri::Emitter;

fn sevenz_entry_to_entry(entry: &SevenzEntry, index: usize) -> ArchiveEntry {
    let modified = crate::model::nt_time_to_unix_ms(entry.last_modified_date);
    ArchiveEntry {
        index,
        name: entry.name.clone(),
        is_dir: entry.is_directory,
        size: entry.size,
        packed: entry.compressed_size,
        modified,
        encrypted: entry.has_crc && entry.crc > 0, // Approximate - 7z doesn't expose encryption directly in entry
        method: "LZMA2".to_string(),
    }
}

pub fn list_sevenz<P: AsRef<Path>>(path: P, password: Option<&str>) -> Result<ArchiveInfo> {
    let pwd = password.map(|p| Password::new(p)).unwrap_or(Password::empty());
    let reader = ArchiveReader::open(&path, pwd)?;
    let path_str = path.as_ref().to_string_lossy().to_string();
    let name = path.as_ref().file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("archive")
        .to_string();
    let archive_size = std::fs::metadata(&path)?.len();

    let archive = reader.archive();
    let mut entries = Vec::new();
    let mut total_size = 0u64;
    let mut total_packed = 0u64;
    let mut file_count = 0;
    let mut dir_count = 0;
    let mut encrypted = false;

    for (i, entry) in archive.files.iter().enumerate() {
        if !entry_is_safe(&entry.name) {
            continue;
        }

        let is_dir = entry.is_directory;
        let size = entry.size;
        let packed = entry.compressed_size;

        let ae = sevenz_entry_to_entry(entry, i);

        if is_dir {
            dir_count += 1;
        } else {
            file_count += 1;
            total_size += size;
            total_packed += packed;
        }

        if entry.has_crc && entry.crc > 0 {
            encrypted = true;
        }

        entries.push(ae);
    }

    Ok(ArchiveInfo {
        path: path_str,
        name,
        format: "7Z".to_string(),
        entries,
        total_size,
        total_packed,
        file_count,
        dir_count,
        encrypted,
        comment: None,
        solid: archive.files.iter().any(|e| e.has_stream && !e.is_directory),
        archive_size,
    })
}

pub fn extract_sevenz<P: AsRef<Path>, D: AsRef<Path>>(
    path: P,
    dest: D,
    entry_indices: Option<&[usize]>,
    password: Option<&str>,
    overwrite: bool,
    app_handle: Option<&tauri::AppHandle>,
) -> Result<()> {
    let pwd = password.map(|p| Password::new(p)).unwrap_or(Password::empty());
    let mut reader = ArchiveReader::open(&path, pwd)?;
    let dest = dest.as_ref();

    let archive = reader.archive();
    // Collect entry info we need before the loop to avoid borrow conflicts
    let entry_infos: Vec<_> = archive.files.iter().map(|e| {
        (e.name.clone(), e.is_directory, e.size, e.has_last_modified_date, e.last_modified_date.clone())
    }).collect();

    let indices: Vec<usize> = if let Some(ids) = entry_indices {
        ids.to_vec()
    } else {
        (0..entry_infos.len()).collect()
    };

    let total_entries = indices.len();
    let total_bytes: u64 = indices.iter().filter_map(|&i| entry_infos.get(i)).filter(|e| !e.1).map(|e| e.2).sum();
    let mut processed = 0;
    let mut processed_bytes = 0u64;

    if let Some(app) = app_handle {
        let prog = create_progress("extract", ProgressPhase::Start, 0, total_entries, "", 0, total_bytes);
        let _ = emit_progress(app, prog);
    }

    for &idx in &indices {
        check_cancel()?;
        if idx >= entry_infos.len() {
            continue;
        }
        let (name, is_dir, size, has_last_modified_date, last_modified_date) = &entry_infos[idx];
        let name = name.clone();

        if !entry_is_safe(&name) {
            continue;
        }

        let out_path = dest.join(&name);

        if let Some(app) = app_handle {
            let prog = create_progress("extract", ProgressPhase::Progress, processed, total_entries, &name, processed_bytes, total_bytes);
            let _ = emit_progress(app, prog);
        }

        if *is_dir {
            std::fs::create_dir_all(&out_path)?;
        } else {
            if out_path.exists() && !overwrite {
                processed += 1;
                processed_bytes += *size;
                continue;
            }

            if let Some(parent) = out_path.parent() {
                std::fs::create_dir_all(parent)?;
            }

            let mut outfile = File::create(&out_path)?;
            reader.for_each_entries(|e, reader| {
                if e.name == name {
                    std::io::copy(reader, &mut outfile)?;
                    Ok(false) // Stop after this entry
                } else {
                    Ok(true)
                }
            })?;
            processed_bytes += *size;
        }

        // Set file time
        if *has_last_modified_date {
            let nt_raw: u64 = (*last_modified_date).into();
            if nt_raw > 0 {
                if let Some(dt) = crate::model::nt_time_to_unix_ms(*last_modified_date) {
                    if let Some(local) = DateTime::from_timestamp_millis(dt) {
                        let ft = filetime::FileTime::from_system_time(local.into());
                        let _ = filetime::set_file_times(&out_path, ft, ft);
                    }
                }
            }
        }

        processed += 1;

        if let Some(app) = app_handle {
            let prog = create_progress("extract", ProgressPhase::Progress, processed, total_entries, &name, processed_bytes, total_bytes);
            let _ = emit_progress(app, prog);
        }
    }

    if let Some(app) = app_handle {
        let prog = create_progress("extract", ProgressPhase::Done, total_entries, total_entries, "", total_bytes, total_bytes);
        let _ = emit_progress(app, prog);
    }

    Ok(())
}

pub fn create_sevenz(
    spec: &CreateSpec,
    app_handle: Option<&tauri::AppHandle>,
) -> Result<String> {
    let output_path = PathBuf::from(&spec.output);
    if output_path.exists() && !spec.overwrite {
        return Err(crate::error::ArchiveError::Other("Output file exists".to_string()));
    }

    if spec.password.is_some() {
        return Err(crate::error::ArchiveError::SevenZNoEncryption);
    }

    let files = walk_sources(&spec.sources)?;
    let total_files = files.len();
    let total_bytes: u64 = files.iter().map(|(p, _)| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0)).sum();

    let mut processed = 0;
    let mut processed_bytes = 0u64;

    let mut writer = ArchiveWriter::create(&output_path)?;

    if let Some(app) = app_handle {
        let prog = create_progress("create", ProgressPhase::Start, 0, total_files, "", 0, total_bytes);
        let _ = emit_progress(app, prog);
    }

    for (src_path, arc_name) in files {
        check_cancel()?;

        if let Some(app) = app_handle {
            let prog = create_progress("create", ProgressPhase::Progress, processed, total_files, &arc_name, processed_bytes, total_bytes);
            let _ = emit_progress(app, prog);
        }

        let meta = std::fs::metadata(&src_path)?;
        let is_dir = meta.is_dir();
        let size = meta.len();

        let mut entry = if is_dir {
            SevenzEntry::new_directory(&arc_name)
        } else {
            SevenzEntry::from_path(&src_path, arc_name.clone())
        };

        if let Ok(modified) = meta.modified() {
            if let Ok(nt) = sevenz_rust2::NtTime::try_from(modified) {
                entry.last_modified_date = nt;
                entry.has_last_modified_date = true;
            }
        }

        if is_dir {
            writer.push_archive_entry(entry, None::<&mut dyn Read>)?;
        } else {
            let mut src_file = File::open(&src_path)?;
            writer.push_archive_entry(entry, Some(&mut src_file))?;
        }

        processed += 1;
        processed_bytes += size;

        if let Some(app) = app_handle {
            let prog = create_progress("create", ProgressPhase::Progress, processed, total_files, &arc_name, processed_bytes, total_bytes);
            let _ = emit_progress(app, prog);
        }
    }

    writer.finish()?;

    if let Some(app) = app_handle {
        let prog = create_progress("create", ProgressPhase::Done, total_files, total_files, "", total_bytes, total_bytes);
        let _ = emit_progress(app, prog);
    }

    Ok(spec.output.clone())
}

pub fn test_sevenz<P: AsRef<Path>>(path: P, password: Option<&str>) -> Result<TestReport> {
    let pwd = password.map(|p| Password::new(p)).unwrap_or(Password::empty());
    let mut reader = ArchiveReader::open(&path, pwd)?;
    let mut errors = Vec::new();
    let mut ok = true;
    let mut entries = 0;

    reader.for_each_entries(|entry, reader| {
        let name = entry.name.clone();
        entries += 1;
        let mut buf = vec![0u8; 8192];
        loop {
            match reader.read(&mut buf) {
                Ok(0) => break,
                Ok(_) => {}
                Err(e) => {
                    ok = false;
                    errors.push(format!("{}: {}", name, e));
                    break;
                }
            }
        }
        Ok(true)
    })?;

    Ok(TestReport { entries, ok, errors })
}