//! Archives `.PKG` du jeu. On n'y change qu'un octet par fichier remplacé : la
//! première lettre de son nom devient `#`, le moteur ne le trouve plus dans
//! l'archive et prend le fichier posé sur le disque au même chemin.

use std::{
    collections::HashMap,
    fs::{self, File, OpenOptions},
    io::{self, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
};

use crate::i18n::{fill, tx};

const HEADER: usize = 0x30;
const HIDDEN: u8 = b'#';

struct Entry {
    pkg: usize,
    /// Position du nom dans l'archive.
    name_at: u64,
    data_at: u64,
    stored: u64,
    size: u64,
    compressed: bool,
    crc: u32,
    hidden: bool,
}

#[derive(Default)]
pub struct Pkgs {
    paths: Vec<PathBuf>,
    /// Par chemin en majuscules, avec des `/`.
    entries: HashMap<String, Vec<Entry>>,
}

impl Pkgs {
    /// `folder` est `WIN32/PKG`, qui contient des dossiers `CHUNK_*`.
    pub fn open(folder: &Path) -> Result<Self, String> {
        let mut paths = Vec::new();
        for chunk in fs::read_dir(folder).map_err(|e| e.to_string())?.flatten() {
            if let Ok(files) = fs::read_dir(chunk.path()) {
                paths.extend(files.flatten().map(|file| file.path()).filter(|path| {
                    path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("pkg"))
                }));
            }
        }
        paths.sort();
        let mut pkgs = Self::default();
        for path in paths {
            let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            let bad = |err: &str| fill(tx().err_pkg, &[("name", &name), ("err", err)]);
            let index = read_index(&path).map_err(|e| bad(&e.to_string()))?;
            pkgs.paths.push(path);
            pkgs.add(&index).ok_or_else(|| bad("index"))?;
        }
        Ok(pkgs)
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Range les entrées de la dernière archive ajoutée. `None` si l'index est incohérent.
    fn add(&mut self, (count, index): &(u32, Vec<u8>)) -> Option<()> {
        let mut at = 0;
        for _ in 0..*count {
            let length = u32::from_le_bytes(index.get(at..at + 4)?.try_into().ok()?) as usize;
            let name = index.get(at + 4..(at + 4).checked_add(length)?)?;
            let fields = index.get(at + 4 + length..at + 84 + length)?;
            let u32_at = |i: usize| u32::from_le_bytes(fields[i..i + 4].try_into().unwrap());
            let u64_at = |i: usize| u64::from_le_bytes(fields[i..i + 8].try_into().unwrap());

            let mut key = String::from_utf8_lossy(name).replace('\\', "/");
            let hidden = name.first() == Some(&HIDDEN);
            if hidden {
                // Tous les noms commencent par COMMON ou WIN32.
                let first = if key.starts_with("#OMMON/") { "C" } else { "W" };
                key.replace_range(..1, first);
            }
            self.entries.entry(key).or_default().push(Entry {
                pkg: self.paths.len() - 1,
                name_at: (HEADER + at + 4) as u64,
                data_at: u64_at(4),
                stored: u64_at(20),
                size: u64_at(28),
                compressed: u32_at(36) != 0,
                crc: u32_at(44),
                hidden,
            });
            at += 84 + length;
        }
        (at == index.len()).then_some(())
    }

    /// Vrai ou faux selon que l'entrée est masquée, `None` si elle n'existe pas.
    pub fn hidden(&self, key: &str) -> Option<bool> {
        self.entries.get(key).map(|entries| entries.iter().all(|entry| entry.hidden))
    }

    pub fn set_hidden(&mut self, key: &str, hidden: bool) -> io::Result<()> {
        let Some(entries) = self.entries.get_mut(key) else { return Ok(()) };
        for entry in entries.iter_mut().filter(|entry| entry.hidden != hidden) {
            let letter = key.as_bytes()[0];
            let (old, new) = if hidden { (letter, HIDDEN) } else { (HIDDEN, letter) };
            let mut file =
                OpenOptions::new().read(true).write(true).open(&self.paths[entry.pkg])?;
            let mut byte = [0];
            file.seek(SeekFrom::Start(entry.name_at))?;
            file.read_exact(&mut byte)?;
            if byte[0] != old {
                // L'archive a changé depuis la lecture de l'index : surtout ne rien écrire.
                return Err(io::Error::other(format!("{key}: PKG changed")));
            }
            file.seek(SeekFrom::Start(entry.name_at))?;
            file.write_all(&[new])?;
            file.sync_all()?;
            entry.hidden = hidden;
        }
        Ok(())
    }

    /// Le contenu d'origine, que l'entrée soit masquée ou non.
    pub fn read(&self, key: &str) -> io::Result<Option<Vec<u8>>> {
        let Some(entry) = self.entries.get(key).and_then(|entries| entries.last()) else {
            return Ok(None);
        };
        let mut file = File::open(&self.paths[entry.pkg])?;
        file.seek(SeekFrom::Start(entry.data_at))?;
        let mut mark = [0; 4];
        file.read_exact(&mut mark)?;
        let stored = file.take(entry.stored);
        let mut data = Vec::new();
        if entry.compressed {
            lz4_flex::frame::FrameDecoder::new(stored)
                .take(entry.size + 1)
                .read_to_end(&mut data)?;
        } else {
            stored.take(entry.size + 1).read_to_end(&mut data)?;
        }
        if &mark != b"PKGB" || crc32fast::hash(&data) != entry.crc {
            return Err(io::Error::other(format!("{key}: bad PKG data")));
        }
        Ok(Some(data))
    }
}

fn read_index(path: &Path) -> io::Result<(u32, Vec<u8>)> {
    let mut file = File::open(path)?;
    let mut header = [0; HEADER];
    file.read_exact(&mut header)?;
    if &header[..4] != b"PPKG" {
        return Err(io::Error::other("PPKG?"));
    }
    let u32_at = |i: usize| u32::from_le_bytes(header[i..i + 4].try_into().unwrap());
    let size = u64::from(u32_at(12));
    let mut index = Vec::new();
    file.take(size).read_to_end(&mut index)?;
    Ok((u32_at(8), index))
}

/// Une petite archive, pour les tests des autres modules.
#[cfg(test)]
pub fn build(files: &[(&str, &[u8])]) -> Vec<u8> {
    let index_size: usize = files.iter().map(|(name, _)| 84 + name.len()).sum();
    let (mut index, mut data) = (Vec::new(), Vec::new());
    for (i, (name, content)) in files.iter().enumerate() {
        // Une entrée sur deux est compressée.
        let stored = if i % 2 == 0 {
            let mut encoder = lz4_flex::frame::FrameEncoder::new(Vec::new());
            encoder.write_all(content).unwrap();
            encoder.finish().unwrap()
        } else {
            content.to_vec()
        };
        index.extend((name.len() as u32).to_le_bytes());
        index.extend(name.replace('/', "\\").bytes());
        index.extend([0; 4]);
        index.extend(((HEADER + index_size + data.len()) as u64).to_le_bytes());
        index.extend([0; 8]);
        index.extend((stored.len() as u64).to_le_bytes());
        index.extend((content.len() as u64).to_le_bytes());
        index.extend((if i % 2 == 0 { 2u32 } else { 0 }).to_le_bytes());
        index.extend(crc32fast::hash(&stored).to_le_bytes());
        index.extend(crc32fast::hash(content).to_le_bytes());
        index.extend([0; 32]);
        data.extend([&b"PKGB"[..], &stored, b"PKGE"].concat());
    }
    let mut out = b"PPKG\x02\0\0\0".to_vec();
    out.extend((files.len() as u32).to_le_bytes());
    out.extend((index.len() as u32).to_le_bytes());
    out.resize(HEADER, 0);
    out.extend(index);
    out.extend(data);
    out
}
