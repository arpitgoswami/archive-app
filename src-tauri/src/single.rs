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
use walkdir::WalkDir;

fn list_single<P: AsRef<Path>>(path: P, format: &str, _password: Option<&str>) -> Result<ArchiveInfo> {
    let file = File::open(&path)?;
    let meta = std::fs::metadata(&path)?;
    let path_str = path.as_ref().to_string_lossy().to_string();
    let name = path.as_ref().file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("archive")
        .to_string();
    let archive_size = meta.len();

    // Get uncompressed size by reading the entire file
    let mut decoder: Box<dyn Read> = if format == "gz" {
        Box::new(GzDecoder::new(BufReader::new(file)))
    } else {
        Box::new(bzip2::read::BzDecoder::new(BufReader::new(file)))
    };
    let mut uncompressed = Vec::new();
    decoder.read_to_end(&mut uncompressed)?;
    let uncompressed_size = uncompressed.len() as u64;

    let entry_name = name.trim_end_matches(&format!(".{}", format)).to_string();

    let entry = ArchiveEntry {
        index: 0,
        name: entry_name.clone(),
        is_dir: false,
        size: uncompressed_size,
        packed: archive_size,
        modified: meta.modified().ok().and_then(|t| {
            let secs = t.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
            Some(secs as i64 * 1000)
        }),
        encrypted: false,
        method: format.to_uppercase(),
    };

    Ok(ArchiveInfo {
        path: path_str,
        name,
        format: format.to_uppercase(),
        entries: vec![entry],
        total_size: uncompressed_size,
        total_packed: archive_size,
        file_count: 1,
        dir_count: 0,
        encrypted: false,
        comment: None,
        solid: false,
        archive_size,
    })
}

pub fn list_gz<P: AsRef<Path>>(path: P, password: Option<&str>) -> Result<ArchiveInfo> {
    list_single(path, "gz", password)
}

pub fn list_bz2<P: AsRef<Path>>(path: P, password: Option<&str>) -> Result<ArchiveInfo> {
    list_single(path, "bz2", password)
}

fn extract_single<P: AsRef<Path>, D: AsRef<Path>>(
    path: P,
    dest: D,
    format: &str,
    _password: Option<&str>,
    overwrite: bool,
    app_handle: Option<&tauri::AppHandle>,
) -> Result<()> {
    let file = File::open(&path)?;
    let meta = std::fs::metadata(&path)?;
    let dest = dest.as_ref();
    let archive_size = meta.len();

    let mut decoder: Box<dyn Read> = if format == "gz" {
        Box::new(GzDecoder::new(BufReader::new(file)))
    } else {
        Box::new(bzip2::read::BzDecoder::new(BufReader::new(file)))
    };

    let name = path.as_ref().file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("archive")
        .to_string();
    let out_name = name.trim_end_matches(&format!(".{}", format)).to_string();
    let out_path = dest.join(&out_name);

    if out_path.exists() && !overwrite {
        return Ok(());
    }

    if let Some(app) = app_handle {
        let prog = create_progress("extract", ProgressPhase::Start, 0, 1, &out_name, 0, archive_size);
        let _ = emit_progress(app, prog);
    }

    if let Some(parent) = out_path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let mut outfile = File::create(&out_path)?;
    let mut buffer = vec![0u8; 8192];
    let mut processed_bytes = 0u64;

    loop {
        check_cancel()?;
        let n = decoder.read(&mut buffer)?;
        if n == 0 { break; }
        outfile.write_all(&buffer[..n])?;
        processed_bytes += n as u64;

        if let Some(app) = app_handle {
            let prog = create_progress("extract", ProgressPhase::Progress, 1, 1, &out_name, processed_bytes, archive_size);
            let _ = emit_progress(app, prog);
        }
    }

    if let Some(app) = app_handle {
        let prog = create_progress("extract", ProgressPhase::Done, 1, 1, &out_name, processed_bytes, processed_bytes);
        let _ = emit_progress(app, prog);
    }

    Ok(())
}

pub fn extract_gz<P: AsRef<Path>, D: AsRef<Path>>(
    path: P,
    dest: D,
    _entry_indices: Option<&[usize]>,
    password: Option<&str>,
    overwrite: bool,
    app_handle: Option<&tauri::AppHandle>,
) -> Result<()> {
    // Single file, ignore entry_indices
    extract_single(path, dest, "gz", password, overwrite, app_handle)
}

pub fn extract_bz2<P: AsRef<Path>, D: AsRef<Path>>(
    path: P,
    dest: D,
    _entry_indices: Option<&[usize]>,
    password: Option<&str>,
    overwrite: bool,
    app_handle: Option<&tauri::AppHandle>,
) -> Result<()> {
    extract_single(path, dest, "bz2", password, overwrite, app_handle)
}

fn create_single(
    spec: &CreateSpec,
    format: &str,
    app_handle: Option<&tauri::AppHandle>,
) -> Result<String> {
    let output_path = PathBuf::from(&spec.output);

    if output_path.exists() && !spec.overwrite {
        return Err(crate::error::ArchiveError::Other("Output file exists".to_string()));
    }

    // Single file formats can only contain one file
    let files = walk_sources(&spec.sources)?;
    if files.len() != 1 || files[0].1.contains('/') || files[0].1.contains('\\') {
        return Err(crate::error::ArchiveError::SingleFileOnly);
    }

    let (src_path, _) = &files[0];
    let meta = std::fs::metadata(src_path)?;
    let size = meta.len();

    let file = File::create(&output_path)?;

    let mut encoder: Box<dyn Write> = if format == "gz" {
        Box::new(GzEncoder::new(file, Compression::new(spec.level.min(9) as u32)))
    } else {
        Box::new(bzip2::write::BzEncoder::new(file, bzip2::Compression::new(spec.level.min(9) as u32)))
    };

    if let Some(app) = app_handle {
        let prog = create_progress("create", ProgressPhase::Start, 0, 1, &src_path.to_string_lossy(), 0, size);
        let _ = emit_progress(app, prog);
    }

    let mut src_file = File::open(src_path)?;
    let mut buffer = vec![0u8; 8192];
    let mut processed = 0u64;

    loop {
        check_cancel()?;
        let n = src_file.read(&mut buffer)?;
        if n == 0 { break; }
        encoder.write_all(&buffer[..n])?;
        processed += n as u64;

        if let Some(app) = app_handle {
            let prog = create_progress("create", ProgressPhase::Progress, 1, 1, &src_path.to_string_lossy(), processed, size);
            let _ = emit_progress(app, prog);
        }
    }

    encoder.flush()?;

    if let Some(app) = app_handle {
        let prog = create_progress("create", ProgressPhase::Done, 1, 1, &src_path.to_string_lossy(), size, size);
        let _ = emit_progress(app, prog);
    }

    Ok(spec.output.clone())
}

pub fn create_gz(spec: &CreateSpec, app_handle: Option<&tauri::AppHandle>) -> Result<String> {
    create_single(spec, "gz", app_handle)
}

pub fn create_bz2(spec: &CreateSpec, app_handle: Option<&tauri::AppHandle>) -> Result<String> {
    create_single(spec, "bz2", app_handle)
}

fn test_single<P: AsRef<Path>>(path: P, format: &str, _password: Option<&str>) -> Result<TestReport> {
    let file = File::open(&path)?;
    let mut decoder: Box<dyn Read> = if format == "gz" {
        Box::new(GzDecoder::new(BufReader::new(file)))
    } else {
        Box::new(bzip2::read::BzDecoder::new(BufReader::new(file)))
    };

    let mut buf = vec![0u8; 8192];
    let mut ok = true;
    let mut errors = Vec::new();

    loop {
        match decoder.read(&mut buf) {
            Ok(0) => break,
            Ok(_) => {}
            Err(e) => {
                ok = false;
                errors.push(e.to_string());
                break;
            }
        }
    }

    Ok(TestReport { entries: 1, ok, errors })
}

pub fn test_gz<P: AsRef<Path>>(path: P, password: Option<&str>) -> Result<TestReport> {
    test_single(path, "gz", password)
}

pub fn test_bz2<P: AsRef<Path>>(path: P, password: Option<&str>) -> Result<TestReport> {
    test_single(path, "bz2", password)
}