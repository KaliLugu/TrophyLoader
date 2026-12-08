//! Les mods installés et les modpacks.

use serde::{Deserialize, Serialize};

pub type ModId = u32;
pub type PackId = u32;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ModInfo {
    pub name: String,
    /// En octets.
    pub size: u64,
    pub files: Vec<String>,
    pub file_count: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Source {
    /// Faux mod des premières versions (dont la fausse installation du
    /// Ghostrider mod), retiré au chargement.
    #[serde(alias = "Ghostrider")]
    Sample,
    /// Importé : le zip est dans le dossier de données, sous `mods/<id>.zip`.
    Archive,
}

#[derive(Serialize, Deserialize)]
pub struct Mod {
    pub id: ModId,
    pub source: Source,
    pub enabled: bool,
    pub info: ModInfo,
}

#[derive(Serialize, Deserialize)]
pub struct Modpack {
    pub id: PackId,
    pub name: String,
    pub mods: Vec<ModId>,
}

/// L'état d'un modpack se déduit de ses mods, il n'est pas stocké.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PackState {
    Empty,
    Off,
    Partial,
    On,
}

impl From<bool> for PackState {
    fn from(on: bool) -> Self {
        if on {
            Self::On
        } else {
            Self::Off
        }
    }
}

#[derive(Default, Serialize, Deserialize)]
pub struct Library {
    pub mods: Vec<Mod>,
    pub packs: Vec<Modpack>,
    next_id: u32,
}

impl Library {
    /// Retire les faux mods des premières versions, et les packs qui n'avaient qu'eux.
    pub fn remove_samples(&mut self) {
        let samples: Vec<ModId> =
            self.mods.iter().filter(|m| m.source == Source::Sample).map(|m| m.id).collect();
        self.packs.retain(|p| p.mods.is_empty() || !p.mods.iter().all(|id| samples.contains(id)));
        for id in samples {
            self.remove_mod(id);
        }
    }

    fn new_id(&mut self) -> u32 {
        self.next_id += 1;
        self.next_id
    }

    pub fn add_mod(&mut self, source: Source, info: ModInfo, enabled: bool) -> ModId {
        let id = self.new_id();
        self.mods.push(Mod { id, source, enabled, info });
        id
    }

    pub fn remove_mod(&mut self, id: ModId) {
        self.mods.retain(|m| m.id != id);
        for pack in &mut self.packs {
            pack.mods.retain(|m| *m != id);
        }
    }

    pub fn get(&self, id: ModId) -> Option<&Mod> {
        self.mods.iter().find(|m| m.id == id)
    }

    /// Un mod déjà importé sous le même nom : le réimporter le met à jour.
    pub fn find_archive(&mut self, name: &str) -> Option<&mut Mod> {
        let name = name.to_lowercase();
        self.mods
            .iter_mut()
            .find(|m| m.source == Source::Archive && m.info.name.to_lowercase() == name)
    }

    pub fn set_enabled(&mut self, ids: &[ModId], enabled: bool) {
        for m in self.mods.iter_mut().filter(|m| ids.contains(&m.id)) {
            m.enabled = enabled;
        }
    }

    pub fn enabled_count(&self) -> usize {
        self.mods.iter().filter(|m| m.enabled).count()
    }

    pub fn add_pack(&mut self, name: &str, mods: Vec<ModId>) -> PackId {
        let id = self.new_id();
        self.packs.push(Modpack { id, name: name.into(), mods });
        id
    }

    pub fn remove_pack(&mut self, id: PackId) {
        self.packs.retain(|p| p.id != id);
    }

    pub fn pack(&self, id: PackId) -> Option<&Modpack> {
        self.packs.iter().find(|p| p.id == id)
    }

    pub fn pack_mut(&mut self, id: PackId) -> Option<&mut Modpack> {
        self.packs.iter_mut().find(|p| p.id == id)
    }

    /// Ajoute des mods à un pack, sans doublon.
    pub fn add_to_pack(&mut self, pack: PackId, mods: &[ModId]) {
        if let Some(pack) = self.pack_mut(pack) {
            for id in mods {
                if !pack.mods.contains(id) {
                    pack.mods.push(*id);
                }
            }
        }
    }

    pub fn pack_state(&self, pack: &Modpack) -> PackState {
        let total = pack.mods.len();
        let on = pack.mods.iter().filter(|id| self.get(**id).is_some_and(|m| m.enabled)).count();
        match on {
            _ if total == 0 => PackState::Empty,
            0 => PackState::Off,
            n if n == total => PackState::On,
            _ => PackState::Partial,
        }
    }

    /// Noms des packs qui contiennent ce mod.
    pub fn packs_of(&self, id: ModId) -> String {
        let names: Vec<&str> =
            self.packs.iter().filter(|p| p.mods.contains(&id)).map(|p| p.name.as_str()).collect();
        names.join(", ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pack_state_follows_its_mods() {
        let mut lib = Library::default();
        let a = lib.add_mod(Source::Sample, ModInfo::default(), false);
        let b = lib.add_mod(Source::Sample, ModInfo::default(), false);
        let pack = lib.add_pack("p", vec![]);
        let state = |lib: &Library| lib.pack_state(lib.pack(pack).unwrap());

        assert_eq!(state(&lib), PackState::Empty);
        lib.add_to_pack(pack, &[a, b, a]);
        assert_eq!(lib.pack(pack).unwrap().mods, [a, b]);
        assert_eq!(state(&lib), PackState::Off);
        lib.set_enabled(&[a], true);
        assert_eq!(state(&lib), PackState::Partial);
        lib.remove_mod(b);
        assert_eq!(state(&lib), PackState::On);
    }

    #[test]
    fn samples_go_away_but_real_mods_and_packs_stay() {
        let mut lib = Library::default();
        let fake = lib.add_mod(Source::Sample, ModInfo::default(), true);
        let real = lib.add_mod(Source::Archive, ModInfo::default(), true);
        lib.add_pack("faux", vec![fake]);
        let mixed = lib.add_pack("mixte", vec![fake, real]);
        let empty = lib.add_pack("vide", vec![]);

        lib.remove_samples();
        assert_eq!(lib.mods.len(), 1);
        assert_eq!(lib.packs.iter().map(|p| p.id).collect::<Vec<_>>(), [mixed, empty]);
        assert_eq!(lib.pack(mixed).unwrap().mods, [real]);
    }
}
