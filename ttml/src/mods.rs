//! `ttml/mods.txt`, écrit par Trophy Loader : les mods actifs, dans l'ordre de priorité.
//!
//! ```text
//! ttml 1
//! mod ghostrider
//! format 2
//! build 675b5155-1e78000          (0 ou plus ; aucun = tous les builds)
//! modifie TT3.exe                 (0 ou plus : dll.modifiees)
//! dll 1 0 natif/trafic.dll        (au_demarrage, proxy_ancien, fichier)
//! option vitesse_lente 90         (valeur texte de api->option ; \\ et \n échappés)
//! fin
//! ```
//! Le dossier d'un mod est `ttml/mods/<id>/`.

use alloc::{string::String, vec::Vec};

pub struct Dll {
    pub file: String,
    pub at_start: bool,
    pub proxy: bool,
}

#[derive(Default)]
pub struct ModDesc {
    pub id: String,
    pub format: u32,
    pub builds: Vec<String>,
    pub patched: Vec<String>,
    pub dlls: Vec<Dll>,
    /// Nom, puis valeur terminée par un zéro (le pointeur est rendu tel quel à la DLL).
    pub options: Vec<(String, Vec<u8>)>,
}

fn unescape(s: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len() + 1);
    let mut it = s.bytes();
    while let Some(c) = it.next() {
        if c == b'\\' {
            match it.next() {
                Some(b'n') => out.push(b'\n'),
                Some(other) => out.push(other),
                None => out.push(b'\\'),
            }
        } else {
            out.push(c);
        }
    }
    out.push(0);
    out
}

/// Les mods, ou un message d'erreur avec le numéro de ligne.
pub fn parse(text: &str) -> Result<Vec<ModDesc>, String> {
    let mut mods = Vec::new();
    let mut cur: Option<ModDesc> = None;
    let mut header = false;
    for (i, raw) in text.lines().enumerate() {
        let line = raw.trim_end_matches('\r');
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let err = |what: &str| alloc::format!("mods.txt ligne {} : {what}", i + 1);
        let (key, rest) = line.split_once(' ').unwrap_or((line, ""));
        if !header {
            if key != "ttml" || rest != "1" {
                return Err(err("version inconnue (« ttml 1 » attendu)"));
            }
            header = true;
            continue;
        }
        match (key, cur.as_mut()) {
            ("mod", None) if !rest.is_empty() => {
                cur = Some(ModDesc { id: rest.into(), ..Default::default() });
            }
            ("format", Some(m)) => m.format = rest.parse().map_err(|_| err("format"))?,
            ("build", Some(m)) => m.builds.push(rest.into()),
            ("modifie", Some(m)) => m.patched.push(rest.into()),
            ("dll", Some(m)) => {
                let mut f = rest.splitn(3, ' ');
                let (a, p, file) = (f.next(), f.next(), f.next());
                match (a, p, file) {
                    (Some(a @ ("0" | "1")), Some(p @ ("0" | "1")), Some(file)) if !file.is_empty() => {
                        m.dlls.push(Dll { file: file.into(), at_start: a == "1", proxy: p == "1" });
                    }
                    _ => return Err(err("dll")),
                }
            }
            ("option", Some(m)) => {
                let (name, value) = rest.split_once(' ').unwrap_or((rest, ""));
                m.options.push((name.into(), unescape(value)));
            }
            ("fin", Some(_)) => mods.push(cur.take().unwrap()),
            _ => return Err(err("ligne inattendue")),
        }
    }
    if !header {
        return Err("mods.txt vide".into());
    }
    if cur.is_some() {
        return Err("mods.txt : « fin » manquant".into());
    }
    Ok(mods)
}
