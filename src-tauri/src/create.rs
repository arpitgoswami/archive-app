use crate::error::Result;
use crate::model::{CreateSpec, Format};
use crate::util::find_winrar;

pub fn create_archive(spec: &CreateSpec, app_handle: Option<&tauri::AppHandle>) -> Result<String> {
    let format = Format::from_str(&spec.format)
        .ok_or_else(|| crate::error::ArchiveError::UnsupportedFormat(spec.format.clone()))?;

    match format {
        Format::Zip => crate::zip::create_zip(spec, app_handle),
        Format::SevenZ => crate::sevenz::create_sevenz(spec, app_handle),
        Format::Rar => {
            if find_winrar().is_none() {
                return Err(crate::error::ArchiveError::WinRarNotFound);
            }
            crate::rar::create_rar(spec, app_handle)
        }
        Format::Tar => crate::tar::create_tar(spec, app_handle),
        Format::TarGz => crate::tar::create_tar_gz(spec, app_handle),
        Format::TarBz2 => crate::tar::create_tar_bz2(spec, app_handle),
        Format::Gz => crate::single::create_gz(spec, app_handle),
        Format::Bz2 => crate::single::create_bz2(spec, app_handle),
    }
}