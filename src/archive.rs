//! Lecture d'un mod en .zip. Rien n'est extrait, et le contenu n'est pas
//! interprété : le format des mods reste à définir.

use std::{fs::File, io::BufReader, path::Path};

use zip::ZipArchive;

use crate::{
    i18n::{fill, tx},
    library::ModInfo,
};

const MAX_LISTED_FILES: usize = 200;

pub fn read_info(path: &Path) -> Result<ModInfo, String> {
    let label = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let file = File::open(path)
        .map_err(|e| fill(tx().err_open, &[("name", &label), ("err", &e.to_string())]))?;
    let size = file.metadata().map(|m| m.len()).unwrap_or(0);
    let zip = ZipArchive::new(BufReader::new(file))
        .map_err(|_| fill(tx().err_not_zip, &[("name", &label)]))?;

    // Sans les dossiers, ni les fichiers que macOS ajoute à ses zips.
    let mut files: Vec<String> = zip
        .file_names()
        .filter(|name| !name.ends_with(['/', '\\']) && !name.starts_with("__MACOSX/"))
        .filter(|name| !name.ends_with(".DS_Store"))
        .map(str::to_owned)
        .collect();
    if files.is_empty() {
        return Err(fill(tx().err_empty, &[("name", &label)]));
    }
    files.sort();
    let file_count = files.len();
    files.truncate(MAX_LISTED_FILES);

    let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    Ok(ModInfo { name, size, files, file_count })
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use zip::{write::SimpleFileOptions, ZipWriter};

    use super::*;

    fn temp(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("trophy-{}-{name}", std::process::id()))
    }

    #[test]
    fn lists_the_files_of_a_zip() {
        let path = temp("mod.zip");
        let mut zip = ZipWriter::new(File::create(&path).unwrap());
        for name in ["b/x.bin", "a.txt", "__MACOSX/._a.txt", ".DS_Store"] {
            zip.start_file(name, SimpleFileOptions::default()).unwrap();
        }
        zip.finish().unwrap();

        let info = read_info(&path).unwrap();
        assert!(info.name.ends_with("-mod"));
        assert_eq!(info.files, ["a.txt", "b/x.bin"]);
        assert_eq!(info.file_count, 2);
    }

    #[test]
    fn rejects_what_is_not_a_zip() {
        let path = temp("faux.zip");
        std::fs::write(&path, b"pas un zip").unwrap();
        assert!(read_info(&path).is_err());
    }
}
