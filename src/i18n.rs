//! Tous les textes de l'interface. Pour ajouter une langue : une entrée dans
//! `Lang`, une colonne dans `texts!`.

use std::sync::atomic::{AtomicU8, Ordering};

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Lang {
    #[default]
    Fr,
    En,
}

impl Lang {
    pub const ALL: [(Lang, &'static str); 2] = [(Lang::Fr, "Français"), (Lang::En, "English")];
}

static CURRENT: AtomicU8 = AtomicU8::new(Lang::Fr as u8);

pub fn set_lang(lang: Lang) {
    CURRENT.store(lang as u8, Ordering::Relaxed);
}

/// Les textes dans la langue choisie.
pub fn tx() -> &'static Texts {
    if CURRENT.load(Ordering::Relaxed) == Lang::En as u8 {
        &EN
    } else {
        &FR
    }
}

macro_rules! texts {
    ($($key:ident: $fr:literal, $en:literal;)*) => {
        pub struct Texts { $(pub $key: &'static str,)* }
        static FR: Texts = Texts { $($key: $fr,)* };
        static EN: Texts = Texts { $($key: $en,)* };
    };
}

texts! {
    home: "Accueil", "Home";
    explore: "Explorer", "Explore";
    settings: "Paramètres", "Settings";

    mods: "Mods", "Mods";
    modpacks: "Modpacks", "Modpacks";
    enabled_of: "{on} actifs sur {all}", "{on} of {all} enabled";
    import: "Importer un .zip", "Import a .zip";
    importing: "Import en cours : {name}", "Importing {name}";
    imported: "{name} a été importé.", "{name} was imported.";
    updated: "{name} a été mis à jour.", "{name} was updated.";
    drop_zip: "Déposer le .zip pour l'importer", "Drop the .zip to import it";
    close: "Fermer", "Close";
    search_mods: "Rechercher un mod", "Search mods";
    all: "Tous", "All";
    enabled: "Actifs", "Enabled";
    disabled: "Inactifs", "Disabled";
    view_list: "Liste", "List";
    view_grid: "Grille", "Grid";
    col_name: "Nom", "Name";
    col_size: "Taille", "Size";
    no_match: "Aucun mod ne correspond.", "No mods match.";
    show_all: "Tout afficher", "Show all";
    no_mods: "Aucun mod installé. Importe un .zip pour commencer.", "No mods installed. Import a .zip to get started.";
    one_selected: "1 mod sélectionné", "1 mod selected";
    n_selected: "{n} mods sélectionnés", "{n} mods selected";
    add_to_pack: "Ajouter à un modpack", "Add to a modpack";
    enable: "Activer", "Enable";
    disable: "Désactiver", "Disable";
    clear_selection: "Annuler la sélection", "Clear selection";
    select: "Sélectionner", "Select";

    new_pack: "Nouveau modpack", "New modpack";
    no_packs: "Aucun modpack pour l'instant.", "No modpacks yet.";
    packs_help: "Un modpack regroupe des mods pour les activer ou les couper ensemble.", "A modpack groups mods so you can turn them on or off together.";
    pack_name: "Nom du modpack", "Modpack name";
    unnamed: "Sans nom", "Unnamed";
    delete: "Supprimer", "Delete";
    cancel: "Annuler", "Cancel";
    delete_q: "Supprimer « {name} » ?", "Delete “{name}”?";
    delete_pack_help: "Les mods qu'il contient restent installés.", "The mods inside it stay installed.";
    pack_empty: "Ce modpack est vide", "This modpack is empty";
    add_mods: "Ajouter des mods", "Add mods";
    search: "Rechercher", "Search";
    nothing_to_add: "Aucun autre mod à ajouter.", "No other mods to add.";
    remove: "Retirer", "Remove";
    state_empty: "Vide", "Empty";
    state_off: "désactivé", "off";
    state_partial: "activé en partie", "partly on";
    state_on: "activé", "on";

    back: "Retour", "Back";
    uninstall: "Désinstaller", "Uninstall";
    uninstall_q: "Désinstaller « {name} » ?", "Uninstall “{name}”?";
    uninstall_help: "Il sera aussi retiré de tes modpacks.", "It will also be removed from your modpacks.";
    files: "Fichiers", "Files";
    more_files: "et {n} autres", "and {n} more";

    explore_wip: "En travaux", "Under construction";
    db_loading: "Connexion à la base de mods…", "Connecting to the mod database…";
    db_missing: "Dépôt de la base de mods introuvable", "Mod database repository not found";
    db_missing_help: "Impossible de récupérer index.json (erreur {code}).", "Couldn't fetch index.json (error {code}).";
    db_unreachable: "Impossible de joindre la base de mods", "Couldn't reach the mod database";
    retry: "Réessayer", "Retry";

    game_folder: "Dossier de Tourist Trophy 3", "Tourist Trophy 3 folder";
    game_folder_hint: "Aucun dossier choisi", "No folder selected";
    browse: "Parcourir", "Browse";
    folder_missing: "Ce dossier n'existe pas.", "This folder doesn't exist.";
    language: "Langue", "Language";

    ghost_text: "Une GSX-R noire, sans assistance, sur une grande autoroute travaillée comme les autoroutes européennes. Tout se passe sur le sec.", "A black GSX-R with no rider aids, on a long motorway modelled on real European ones. Dry roads only.";
    coming_soon: "Bientôt disponible", "Coming soon";

    err_open: "Impossible d'ouvrir {name} : {err}", "Couldn't open {name}: {err}";
    err_not_zip: "{name} n'est pas un .zip lisible.", "{name} isn't a readable .zip.";
    err_empty: "{name} est vide.", "{name} is empty.";
    err_copy: "Impossible de copier {name} : {err}", "Couldn't copy {name}: {err}";
    err_save: "Impossible d'enregistrer : {err}", "Couldn't save: {err}";
}

/// Remplace `{clé}` par sa valeur.
pub fn fill(text: &str, values: &[(&str, &str)]) -> String {
    let mut out = text.to_owned();
    for (key, value) in values {
        out = out.replace(&format!("{{{key}}}"), value);
    }
    out
}

pub fn count_mods(n: usize) -> String {
    if n == 1 {
        "1 mod".to_owned()
    } else {
        format!("{n} mods")
    }
}

pub fn format_size(bytes: u64) -> String {
    let french = CURRENT.load(Ordering::Relaxed) == Lang::Fr as u8;
    let units = if french { ["Ko", "Mo", "Go"] } else { ["KB", "MB", "GB"] };
    let kb = bytes as f64 / 1e3;
    if kb < 1000.0 {
        format!("{:.0} {}", kb.max(1.0), units[0])
    } else if kb < 1e6 {
        format!("{:.0} {}", kb / 1e3, units[1])
    } else {
        let text = format!("{:.1} {}", kb / 1e6, units[2]);
        if french {
            text.replace('.', ",")
        } else {
            text
        }
    }
}
