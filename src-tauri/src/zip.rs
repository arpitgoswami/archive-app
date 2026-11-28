use crate::error::Result;
use crate::model::{ArchiveEntry, ArchiveInfo, CreateSpec, Format, Progress, ProgressPhase, SourceStats, TestReport};
use crate::util::{check_cancel, create_progress, emit_progress, entry_is_safe, find_winrar, walk_sources};
use chrono::{DateTime, Local, TimeZone};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tauri::Emitter;
use time;
use walkdir::WalkDir;
use zip::write::{FileOptions, SimpleFileOptions, ZipWriter};
use zip::read::ZipArchive;
use zip::CompressionMethod;
use zip::AesMode;

pub fn list_zip<P: AsRef<Path>>(path: P, password: Option<&str>) -> Result<ArchiveInfo> {
    let file = std::fs::File::open(&path)?;
    let mut archive = ZipArchive::new(file)?;
    let path_str = path.as_ref().to_string_lossy().to_string();
    let name = path.as_ref().file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("archive")
        .to_string();
    let archive_size = std::fs::metadata(&path)?.len();

    let mut entries = Vec::new();
    let mut total_size = 0u64;
    let mut total_packed = 0u64;
    let mut file_count = 0;
    let mut dir_count = 0;
    let mut encrypted = false;
    let mut comment = None;

    if let Ok(c) = std::str::from_utf8(archive.comment()) {
        if !c.is_empty() {
            comment = Some(c.to_string());
        }
    }

    for i in 0..archive.len() {
        let mut file = archive.by_index(i)?;
        let name = file.name().to_string();

        if !entry_is_safe(&name) {
            continue;
        }

        let is_dir = file.is_dir();
        let size = file.size();
        let packed = file.compressed_size();
        let method = format!("{:?}", file.compression());

        let modified = file.last_modified().and_then(|dt| {
            let naive = chrono::NaiveDate::from_ymd_opt(dt.year() as i32, dt.month() as u32, dt.day() as u32)?
                .and_hms_opt(dt.hour() as u32, dt.minute() as u32, dt.second() as u32)?;
            Local.from_local_datetime(&naive).single().map(|dt| dt.timestamp_millis())
        });

        let is_encrypted = file.encrypted();
        if is_encrypted {
            encrypted = true;
        }

        entries.push(ArchiveEntry {
            index: i,
            name,
            is_dir,
            size,
            packed,
            modified,
            encrypted: is_encrypted,
            method,
        });

        if is_dir {
            dir_count += 1;
        } else {
            file_count += 1;
            total_size += size;
            total_packed += packed;
        }
    }

    Ok(ArchiveInfo {
        path: path_str,
        name,
        format: "ZIP".to_string(),
        entries,
        total_size,
        total_packed,
        file_count,
        dir_count,
        encrypted,
        comment,
        solid: false,
        archive_size,
    })
}

pub fn extract_zip<P: AsRef<Path>, D: AsRef<Path>>(
    path: P,
    dest: D,
    entry_indices: Option<&[usize]>,
    password: Option<&str>,
    overwrite: bool,
    app_handle: Option<&tauri::AppHandle>,
) -> Result<()> {
    let file = std::fs::File::open(&path)?;
    let mut archive = ZipArchive::new(file)?;
    let dest = dest.as_ref();

    let total_entries = if let Some(indices) = entry_indices {
        indices.len()
    } else {
        archive.len()
    };

    let indices: Vec<usize> = if let Some(ids) = entry_indices {
        ids.to_vec()
    } else {
        (0..archive.len()).collect()
    };

    let mut processed = 0;
    let mut total_bytes = 0u64;
    let mut processed_bytes = 0u64;

    // Calculate total bytes for progress
    for &idx in &indices {
        if let Ok(f) = archive.by_index(idx) {
            if !f.is_dir() {
                total_bytes += f.size();
            }
        }
    }

    if let Some(app) = app_handle {
        let prog = create_progress("extract", ProgressPhase::Start, 0, total_entries, "", 0, total_bytes);
        let _ = emit_progress(app, prog);
    }

    for &idx in &indices {
        check_cancel()?;
        
        // Get file info first, then drop the file to avoid multiple borrows
        let (name, is_dir, size, last_modified) = {
            let mut file = archive.by_index(idx)?;
            let name = file.name().to_string();
            let is_dir = file.is_dir();
            let size = file.size();
            let last_modified = file.last_modified();
            (name, is_dir, size, last_modified)
        };

        if !entry_is_safe(&name) {
            continue;
        }

        let out_path = dest.join(&name);

        if let Some(app) = app_handle {
            let prog = create_progress("extract", ProgressPhase::Progress, processed, total_entries, &name, processed_bytes, total_bytes);
            let _ = emit_progress(app, prog);
        }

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

            let mut outfile = std::fs::File::create(&out_path)?;

            let mut reader: Box<dyn std::io::Read> = if let Some(pw) = password {
                Box::new(archive.by_index_decrypt(idx, pw.as_bytes())?)
            } else {
                Box::new(archive.by_index(idx)?)
            };

            std::io::copy(&mut reader, &mut outfile)?;
            processed_bytes += size;
        }

        // Set file time
        if let Some(dt) = last_modified {
            let naive = chrono::NaiveDate::from_ymd_opt(dt.year() as i32, dt.month() as u32, dt.day() as u32)
                .and_then(|d| d.and_hms_opt(dt.hour() as u32, dt.minute() as u32, dt.second() as u32));
            if let Some(naive) = naive {
                if let Some(local) = Local.from_local_datetime(&naive).single() {
                    let ft = filetime::FileTime::from_system_time(local.into());
                    let _ = filetime::set_file_times(&out_path, ft, ft);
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

pub fn create_zip(
    spec: &CreateSpec,
    app_handle: Option<&tauri::AppHandle>,
) -> Result<String> {
    let output_path = PathBuf::from(&spec.output);

    if output_path.exists() && !spec.overwrite {
        return Err(crate::error::ArchiveError::Other("Output file exists".to_string()));
    }

    let files = walk_sources(&spec.sources)?;
    let total_files = files.len();
    let total_bytes: u64 = files.iter().map(|(p, _)| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0)).sum();

    let mut processed = 0;
    let mut processed_bytes = 0u64;

    let file = std::fs::File::create(&output_path)?;
    let mut writer = ZipWriter::new(file);

    let compression = CompressionMethod::Deflated;
    let level = spec.level.min(9) as i64;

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

        let mut options: SimpleFileOptions = SimpleFileOptions::default()
            .compression_method(compression)
            .compression_level(Some(level))
            .large_file(size >= 0xFFFFFFFF);

        if let Ok(modified) = meta.modified() {
            if let Ok(dt) = time::OffsetDateTime::try_from(modified) {
                if let Ok(zip_dt) = zip::DateTime::try_from(dt) {
                    options = options.last_modified_time(zip_dt);
                }
            }
        }

        if is_dir {
            options = options.unix_permissions(0o755);
            writer.add_directory(&arc_name, options)?;
        } else {
            options = options.unix_permissions(0o644);
            if let Some(pw) = &spec.password {
                // Use ExtendedFileOptions for AES encryption
                let ext_options: zip::write::FileOptions<'_, zip::write::ExtendedFileOptions> = zip::write::FileOptions::default()
                    .compression_method(compression)
                    .compression_level(Some(level))
                    .large_file(size >= 0xFFFFFFFF)
                    .unix_permissions(0o644)
                    .with_aes_encryption(AesMode::Aes256, pw);
                if let Ok(modified) = meta.modified() {
                    if let Ok(dt) = time::OffsetDateTime::try_from(modified) {
                        if let Ok(zip_dt) = zip::DateTime::try_from(dt) {
                            writer.start_file(&arc_name, ext_options.last_modified_time(zip_dt))?;
                        } else {
                            writer.start_file(&arc_name, ext_options)?;
                        }
                    } else {
                        writer.start_file(&arc_name, ext_options)?;
                    }
                } else {
                    writer.start_file(&arc_name, ext_options)?;
                }
            } else {
                writer.start_file(&arc_name, options)?;
            }
            let mut src_file = std::fs::File::open(&src_path)?;
            std::io::copy(&mut src_file, &mut writer)?;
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

pub fn test_zip<P: AsRef<Path>>(path: P, password: Option<&str>) -> Result<TestReport> {
    let file = std::fs::File::open(&path)?;
    let mut archive = ZipArchive::new(file)?;
    let mut errors = Vec::new();
    let mut ok = true;
    let mut entries = 0;

    for i in 0..archive.len() {
        let name = {
            let file = archive.by_index(i)?;
            file.name().to_string()
        };
        entries += 1;

        let mut reader: Box<dyn std::io::Read> = if let Some(pw) = password {
            Box::new(archive.by_index_decrypt(i, pw.as_bytes())?)
        } else {
            Box::new(archive.by_index(i)?)
        };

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
    }

    Ok(TestReport { entries, ok, errors })
}

pub fn add_to_zip<P: AsRef<Path>>(path: P, sources: &[String]) -> Result<usize> {
    let output_path = path.as_ref();
    let temp_path = output_path.with_extension("zip.tmp");

    // Read existing archive
    let existing_file = std::fs::File::open(output_path)?;
    let mut existing = ZipArchive::new(existing_file)?;

    // Collect existing entries
    let mut existing_entries = Vec::new();
    for i in 0..existing.len() {
        let file = existing.by_index(i)?;
        let name = file.name().to_string();
        let is_dir = file.is_dir();
        let method = file.compression();
        let modified = file.last_modified();
        let data = if !is_dir {
            let mut reader: Box<dyn std::io::Read> = if file.encrypted() {
                return Err(crate::error::ArchiveError::Other("Cannot add to encrypted archive without password".to_string()));
            } else {
                Box::new(file)
            };
            let mut data = Vec::new();
            std::io::copy(&mut reader, &mut data)?;
            Some(data)
        } else {
            None
        };
        existing_entries.push((name, is_dir, data, method, modified));
    }

    // Write new archive with existing + new entries
    let new_file = std::fs::File::create(&temp_path)?;
    let mut writer = ZipWriter::new(new_file);

    for (name, is_dir, data, method, modified) in existing_entries {
        let mut options: SimpleFileOptions = SimpleFileOptions::default().compression_method(method);
        if let Some(dt) = modified {
            options = options.last_modified_time(dt);
        }
        if is_dir {
            options = options.unix_permissions(0o755);
            writer.add_directory(&name, options)?;
        } else {
            options = options.unix_permissions(0o644);
            writer.start_file(&name, options)?;
            if let Some(data) = data {
                std::io::copy(&mut std::io::Cursor::new(data), &mut writer)?;
            }
        }
    }

    // Add new sources
    let files = walk_sources(sources)?;
    let added = files.len();

    for (src_path, arc_name) in files {
        let meta = std::fs::metadata(&src_path)?;
        let is_dir = meta.is_dir();

        let mut options: SimpleFileOptions = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Deflated)
            .compression_level(Some(6))
            .large_file(meta.len() >= 0xFFFFFFFF);

        if let Ok(modified) = meta.modified() {
            if let Ok(dt) = time::OffsetDateTime::try_from(modified) {
                if let Ok(zip_dt) = zip::DateTime::try_from(dt) {
                    options = options.last_modified_time(zip_dt);
                }
            }
        }

        if is_dir {
            options = options.unix_permissions(0o755);
            writer.add_directory(&arc_name, options)?;
        } else {
            options = options.unix_permissions(0o644);
            writer.start_file(&arc_name, options)?;
            let mut src_file = std::fs::File::open(&src_path)?;
            std::io::copy(&mut src_file, &mut writer)?;
        }
    }

    writer.finish()?;
    std::fs::rename(&temp_path, output_path)?;
    Ok(added)
}

pub fn delete_from_zip<P: AsRef<Path>>(path: P, names: &[String]) -> Result<usize> {
    let output_path = path.as_ref();
    let temp_path = output_path.with_extension("zip.tmp");

    let existing_file = std::fs::File::open(output_path)?;
    let mut existing = ZipArchive::new(existing_file)?;

    let names_set: std::collections::HashSet<_> = names.iter().collect();
    let mut deleted = 0;

    let new_file = std::fs::File::create(&temp_path)?;
    let mut writer = ZipWriter::new(new_file);

    for i in 0..existing.len() {
        let file = existing.by_index(i)?;
        let name = file.name().to_string();

        if names_set.contains(&name) {
            deleted += 1;
            continue;
        }

        let is_dir = file.is_dir();
        let method = file.compression();
        let modified = file.last_modified();

        let mut options: SimpleFileOptions = SimpleFileOptions::default().compression_method(method);
        if let Some(dt) = modified {
            options = options.last_modified_time(dt);
        }

        if is_dir {
            options = options.unix_permissions(0o755);
            writer.add_directory(&name, options)?;
        } else {
            let mut reader: Box<dyn std::io::Read> = if file.encrypted() {
                return Err(crate::error::ArchiveError::Other("Cannot copy encrypted entry without password".to_string()));
            } else {
                Box::new(file)
            };
            options = options.unix_permissions(0o644);
            writer.start_file(&name, options)?;
            std::io::copy(&mut reader, &mut writer)?;
        }
    }

    writer.finish()?;
    std::fs::rename(&temp_path, output_path)?;
    Ok(deleted)
}