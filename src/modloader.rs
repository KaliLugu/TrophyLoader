//! Ce que le modloader en jeu (`ttml/`, compilé dans `ttml/dinput8.dll`) attend dans le dossier
//! du jeu : lui-même sous le nom `dinput8.dll`, la liste `ttml/mods.txt`, et pour chaque mod à
//! DLL ses dossiers `natif/` et `donnees/` sous `ttml/mods/<id>/`.

use std::fmt::Write;

use crate::{
    archive::GamePath,
    manifest::{key_code, Kind, Manifest, OptionValue, OptionValues},
};

/// Le modloader, construit par `ttml/construire.sh`.
pub const DLL: &[u8] = include_bytes!("../ttml/dinput8.dll");

/// Dossiers du mod copiés pour le modloader.
pub const FOLDERS: [&str; 2] = ["natif/", "donnees/"];

/// Le mod a des DLL à charger en jeu.
pub fn has_native(manifest: &Manifest) -> bool {
    manifest.format >= 2 && manifest.dll.as_ref().is_some_and(|dll| !dll.added.is_empty())
}

/// Un chemin depuis le dossier du jeu (`dinput8.dll`, `ttml/mods.txt`…), hors des règles des mods.
pub fn game_path(path: &str) -> GamePath {
    let parts: Vec<String> =
        ["RACINE"].into_iter().chain(path.split('/')).map(str::to_owned).collect();
    GamePath { key: parts.join("/").to_uppercase(), parts }
}

/// Valeur d'une option telle que la lit `api->option` (docs/format-mod.md, [options]).
fn option_text(kind: Kind, value: &OptionValue) -> Option<String> {
    Some(match (kind, value) {
        (_, OptionValue::Bool(b)) => if *b { "1" } else { "0" }.to_owned(),
        (_, OptionValue::Int(n)) => n.to_string(),
        (_, OptionValue::Real(x)) => x.to_string(),
        (Kind::Key, OptionValue::Text(key)) => key_code(key)?.to_string(),
        (_, OptionValue::Text(text)) => text.clone(),
    })
}

fn escape(text: &str) -> String {
    text.replace('\\', "\\\\").replace('\r', "").replace('\n', "\\n")
}

/// `ttml/mods.txt` : les mods à DLL, dans l'ordre de priorité.
pub fn mods_txt(mods: &[(&Manifest, OptionValues)]) -> String {
    let mut out = String::from("ttml 1\n");
    for (manifest, values) in mods {
        let Some(dll) = &manifest.dll else { continue };
        let _ = writeln!(out, "mod {}\nformat {}", manifest.id, manifest.format);
        for build in manifest.builds() {
            let _ = writeln!(out, "build {build}");
        }
        for module in &dll.patched {
            let _ = writeln!(out, "modifie {module}");
        }
        for file in &dll.added {
            let path = file.file.replace('\\', "/").to_lowercase();
            let _ = writeln!(out, "dll {} {} {path}", u8::from(file.au_demarrage), u8::from(file.proxy_ancien));
        }
        for (name, value) in values {
            let Some(option) = manifest.options.get(name) else { continue };
            if let Some(text) = option_text(option.kind, value) {
                let _ = writeln!(out, "option {name} {}", escape(&text));
            }
        }
        out.push_str("fin\n");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_dlls_and_options_as_text() {
        let toml = r#"format = 2
id = "multivue"
nom = "multivue"
version = "4"
description = "d"
[jeu]
builds = ["675b5155-1e78000"]
[dll]
ajoutees = [{ fichier = "natif\\Multivue.dll" }, { fichier = "natif/vieux.dll", proxy_ancien = true, au_demarrage = false }]
modifiees = ["TT3.exe"]
[options.touche]
type = "touche"
defaut = "V"
[options.mode]
type = "choix"
valeurs = ["a", "b"]
defaut = "b"
[options.focus]
type = "booleen"
defaut = true
[options.portee]
type = "reel"
defaut = 2.5
[options.camera]
type = "texte"
defaut = "a\\b\nc"
"#;
        let manifest = Manifest::parse(toml).unwrap();
        let values = manifest.values(&OptionValues::new());
        assert_eq!(
            mods_txt(&[(&manifest, values)]),
            "ttml 1\nmod multivue\nformat 2\nbuild 675b5155-1e78000\nmodifie TT3.exe\n\
             dll 1 0 natif/multivue.dll\ndll 0 1 natif/vieux.dll\n\
             option camera a\\\\b\\nc\noption focus 1\noption mode b\noption portee 2.5\noption touche 86\nfin\n"
        );
        assert_eq!(game_path("ttml/mods.txt").key, "RACINE/TTML/MODS.TXT");
    }
}
