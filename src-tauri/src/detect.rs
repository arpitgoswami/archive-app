use crate::model::{ArchiveInfo, Format};
use crate::util::entry_is_safe;
use std::path::Path;

pub fn list_archive(path: &Path, password: Option<&str>) -> Result<ArchiveInfo, crate::error::ArchiveError> {
    let format = Format::from_str(
        path.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
    ).ok_or_else(|| crate::error::ArchiveError::UnsupportedFormat(
        path.to_string_lossy().to_string()
    ))?;

    match format {
        Format::Zip => crate::zip::list_zip(path, password),
        Format::SevenZ => crate::sevenz::list_sevenz(path, password),
        Format::Rar => crate::rar::list_rar(path, password),
        Format::Tar => crate::tar::list_tar(path, password),
        Format::TarGz => crate::tar::list_tar_gz(path, password),
        Format::TarBz2 => crate::tar::list_tar_bz2(path, password),
        Format::Gz => crate::single::list_gz(path, password),
        Format::Bz2 => crate::single::list_bz2(path, password),
    }
}

pub fn extract_archive(
    path: &Path,
    dest: &Path,
    entry_indices: Option<&[usize]>,
    password: Option<&str>,
    overwrite: bool,
    app_handle: Option<&tauri::AppHandle>,
) -> Result<(), crate::error::ArchiveError> {
    let format = Format::from_str(
        path.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
    ).ok_or_else(|| crate::error::ArchiveError::UnsupportedFormat(
        path.to_string_lossy().to_string()
    ))?;

    match format {
        Format::Zip => crate::zip::extract_zip(path, dest, entry_indices, password, overwrite, app_handle),
        Format::SevenZ => crate::sevenz::extract_sevenz(path, dest, entry_indices, password, overwrite, app_handle),
        Format::Rar => crate::rar::extract_rar(path, dest, entry_indices, password, overwrite, app_handle),
        Format::Tar => crate::tar::extract_tar(path, dest, entry_indices, password, overwrite, app_handle),
        Format::TarGz => crate::tar::extract_tar_gz(path, dest, entry_indices, password, overwrite, app_handle),
        Format::TarBz2 => crate::tar::extract_tar_bz2(path, dest, entry_indices, password, overwrite, app_handle),
        Format::Gz => crate::single::extract_gz(path, dest, entry_indices, password, overwrite, app_handle),
        Format::Bz2 => crate::single::extract_bz2(path, dest, entry_indices, password, overwrite, app_handle),
    }
}

pub fn test_archive(path: &Path, password: Option<&str>) -> Result<crate::model::TestReport, crate::error::ArchiveError> {
    let format = Format::from_str(
        path.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
    ).ok_or_else(|| crate::error::ArchiveError::UnsupportedFormat(
        path.to_string_lossy().to_string()
    ))?;

    match format {
        Format::Zip => crate::zip::test_zip(path, password),
        Format::SevenZ => crate::sevenz::test_sevenz(path, password),
        Format::Rar => crate::rar::test_rar(path, password),
        Format::Tar => crate::tar::test_tar(path, password),
        Format::TarGz => crate::tar::test_tar_gz(path, password),
        Format::TarBz2 => crate::tar::test_tar_bz2(path, password),
        Format::Gz => crate::single::test_gz(path, password),
        Format::Bz2 => crate::single::test_bz2(path, password),
    }
}

pub fn inspect_sources(sources: &[String]) -> Result<crate::model::SourceStats, crate::error::ArchiveError> {
    crate::util::compute_stats(sources)
}