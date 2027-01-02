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
    saves: "Sauvegardes", "Saves";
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

    version: "Version {version}", "Version {version}";
    by: "par {authors}", "by {authors}";
    untested: "Pas encore testé en jeu par son auteur.", "Not tested in game by its author yet.";
    has_native: "Contient du code natif : {dll}", "Contains native code: {dll}";
    patches: "Modifie en mémoire : {dll}", "Patches in memory: {dll}";
    not_a_mod: "Ce zip n'est pas un mod TT3 valide.", "This zip isn't a valid TT3 mod.";
    options: "Options", "Options";
    defaults: "Valeurs par défaut", "Reset to defaults";

    apply: "Appliquer au jeu", "Apply to game";
    pending: "Des changements attendent d'être appliqués au jeu.", "Some changes haven't been applied to the game yet.";
    choose_game: "Choisis le dossier du jeu pour y installer tes mods.", "Choose the game folder to install your mods into it.";
    preparing: "Préparation des mods…", "Preparing mods…";
    applying: "Installation dans le jeu… {n} / {all} fichiers", "Installing into the game… {n} / {all} files";
    applied: "Le jeu est à jour avec tes mods.", "The game is up to date with your mods.";
    needs_modloader: "{name} : ses fichiers et ses DLL sont en place, mais sa partie Lua en jeu (demarrer) n'est pas encore gérée par le modloader.", "{name}: its files and DLLs are in place, but its in-game Lua part (demarrer) isn't supported by the modloader yet.";

    refresh: "Actualiser", "Refresh";
    install_mod: "Installer", "Install";
    update_mod: "Mettre à jour", "Update";
    installed_mod: "Installé", "Installed";
    needs_update: "Demande un Trophy Loader plus récent", "Needs a newer Trophy Loader";
    native_warning: "Contient du code natif : ne l'installe que si tu fais confiance à son auteur.", "Contains native code: only install it if you trust its author.";
    db_empty: "Aucun mod dans la base pour l'instant.", "No mods in the database yet.";
    db_newer: "La base de mods a changé de format : mets Trophy Loader à jour.", "The mod database changed format: update Trophy Loader.";
    db_loading: "Connexion à la base de mods…", "Connecting to the mod database…";
    db_missing: "Dépôt de la base de mods introuvable", "Mod database repository not found";
    db_missing_help: "Impossible de récupérer index.json (erreur {code}).", "Couldn't fetch index.json (error {code}).";
    db_unreachable: "Impossible de joindre la base de mods", "Couldn't reach the mod database";
    retry: "Réessayer", "Retry";

    saves_help: "Copie tes parties avant d'essayer un mod, et remets-les si quelque chose tourne mal.", "Copy your saves before trying a mod, and put them back if something goes wrong.";
    saves_folder: "Dossier de tes parties", "Your saves folder";
    saves_none_found: "Parties introuvables. Lance le jeu une fois, ou choisis le dossier qui contient SAVEDATA.", "No saves found. Start the game once, or choose the folder that contains SAVEDATA.";
    saves_several: "Plusieurs dossiers de parties trouvés. Choisis le bon.", "Several saves folders found. Pick the right one.";
    saves_refused: "Ce dossier ne contient pas de parties : il doit contenir un dossier SAVEDATA.", "This folder has no saves: it must contain a SAVEDATA folder.";
    search_again: "Rechercher à nouveau", "Search again";
    backup_name: "Nom (facultatif)", "Name (optional)";
    backup_now: "Sauvegarder", "Back up";
    backup_done: "Parties sauvegardées et vérifiées.", "Saves backed up and verified.";
    backups_none: "Aucune sauvegarde pour l'instant.", "No backups yet.";
    backups_where: "Sauvegardes rangées dans {path}", "Backups are kept in {path}";
    restore: "Restaurer", "Restore";
    restore_q: "Remettre « {name} » ?", "Restore “{name}”?";
    restore_help: "Tes parties actuelles seront remplacées. Elles sont d'abord mises dans une nouvelle sauvegarde.", "Your current saves will be replaced. They are first put into a new backup.";
    restore_done: "Parties remises. Si Steam propose de choisir, garde les fichiers locaux.", "Saves restored. If Steam asks, keep the local files.";
    delete_backup_help: "Cette sauvegarde sera perdue. Tes parties actuelles ne changent pas.", "This backup will be lost. Your current saves don't change.";
    before_restore: "avant de remettre « {name} »", "before restoring “{name}”";
    working: "Copie en cours…", "Copying…";

    section_game: "Jeu", "Game";
    section_app: "Application", "Application";
    game_folder: "Dossier de Tourist Trophy 3", "Tourist Trophy 3 folder";
    game_folder_help: "Le dossier qui contient TT3.exe.", "The folder that contains TT3.exe.";
    game_folder_hint: "Aucun dossier choisi", "No folder selected";
    browse: "Parcourir", "Browse";
    folder_not_game: "TT3.exe n'est pas dans ce dossier.", "TT3.exe isn't in this folder.";
    folder_missing: "Ce dossier n'existe pas.", "This folder doesn't exist.";
    language: "Langue", "Language";
    app_menu: "Menu des applications", "Application menu";
    start_menu: "Menu Démarrer", "Start menu";
    shortcut_create: "Créer un raccourci", "Create a shortcut";
    shortcut_remove: "Retirer le raccourci", "Remove the shortcut";
    err_shortcut: "Impossible de modifier le raccourci : {err}", "Couldn't change the shortcut: {err}";

    ghost_text: "Une GSX-R noire, sans assistance, sur une grande autoroute travaillée comme les autoroutes européennes. Tout se passe sur le sec.", "A black GSX-R with no rider aids, on a long motorway modelled on real European ones. Dry roads only.";
    checking: "Vérification…", "Checking…";
    check_updates: "Vérifier les mises à jour", "Check for updates";
    install: "Installer {version} ({size})", "Install {version} ({size})";
    update_to: "Mettre à jour vers {version} ({size})", "Update to {version} ({size})";
    downloading: "Téléchargement… {n} %", "Downloading… {n}%";
    installed: "{version} installée", "{version} installed";
    up_to_date: "{version} installée, à jour", "{version} installed, up to date";

    app_update_title: "Trophy Loader {version} est disponible", "Trophy Loader {version} is available";
    app_update_text: "Tu as la version {current}. Le téléchargement fait {size} ; tes mods et réglages sont conservés.", "You have version {current}. The download is {size}; your mods and settings are kept.";
    app_update_now: "Mettre à jour", "Update";
    later: "Plus tard", "Later";
    app_updating: "Mise à jour de Trophy Loader…", "Updating Trophy Loader…";
    app_updated: "Mise à jour installée. Elle s'appliquera au prochain lancement.", "Update installed. It takes effect on the next launch.";
    restart: "Redémarrer", "Restart";
    app_update_failed: "La mise à jour a échoué", "The update failed";
    err_app_changed: "Le fichier téléchargé ne correspond pas à la release.", "The downloaded file doesn't match the release.";

    err_open: "Impossible d'ouvrir {name} : {err}", "Couldn't open {name}: {err}";
    err_not_zip: "{name} n'est pas un .zip lisible.", "{name} isn't a readable .zip.";
    err_mod: "{name} : {err}", "{name}: {err}";
    err_no_manifest: "pas un mod TT3 (il faut un seul mod.toml, à la racine ou dans un dossier)", "not a TT3 mod (it needs a single mod.toml, at the root or in a folder)";
    err_format: "format {format} trop récent, mets Trophy Loader à jour", "format {format} is too recent, update Trophy Loader";
    err_value: "« {key} » manque ou n'est pas valide", "“{key}” is missing or invalid";
    err_path: "emplacement interdit : {path}", "forbidden location: {path}";
    err_duplicate: "fichier en double : {path}", "duplicate file: {path}";
    err_dll: "DLL absente, ou non déclarée dans mod.toml : {path}", "DLL missing, or not declared in mod.toml: {path}";
    err_image: "image refusée (format, proportions ou taille) : {path}", "image refused (format, proportions or size): {path}";
    err_too_big: "fichier trop gros : {path}", "file too big: {path}";
    err_dependency: "{name} a besoin du mod {needed}. Importe-le ou active-le.", "{name} needs the mod {needed}. Import or enable it.";
    err_incompatible: "{a} et {b} ne vont pas ensemble. Désactive l'un des deux.", "{a} and {b} don't work together. Disable one of them.";
    err_conflict: "{a} et {b} remplacent le même fichier ({path}). Désactive l'un des deux.", "{a} and {b} replace the same file ({path}). Disable one of them.";
    err_order: "Des mods demandent chacun à passer après l'autre.", "Some mods each ask to come after the other.";
    err_running: "Ferme le jeu avant d'appliquer les mods.", "Close the game before applying mods.";
    err_no_game: "Le jeu n'est pas dans {path}.", "The game isn't in {path}.";
    err_pkg: "{name} est illisible : {err}", "{name} is unreadable: {err}";
    err_journal: "Le journal de Trophy Loader dans le dossier du jeu est illisible : {err}", "Trophy Loader's journal in the game folder is unreadable: {err}";
    err_written: "le fichier écrit ne correspond pas au mod", "the written file doesn't match the mod";
    err_undone: "{err}. Le jeu a été remis sans les mods de Trophy Loader.", "{err}. The game was put back without Trophy Loader's mods.";
    err_not_undone: "{err}. Des fichiers n'ont pas pu être remis en place ({undo}) : réessaie avant de lancer le jeu.", "{err}. Some files couldn't be put back ({undo}): try again before starting the game.";
    err_copy: "Impossible de copier {name} : {err}", "Couldn't copy {name}: {err}";
    err_release: "Impossible de vérifier la dernière version : {err}", "Couldn't check the latest version: {err}";
    err_no_zip: "La dernière release ne contient pas le mod.", "The latest release doesn't contain the mod.";
    err_changed: "Le fichier de l'auteur n'est plus celui annoncé. Réessaie plus tard, le temps que la base se mette à jour.", "The author's file is no longer the announced one. Try again later, once the database has caught up.";
    err_details: "Impossible de lire la présentation du mod : {err}", "Couldn't read the mod's presentation: {err}";
    err_download: "Téléchargement interrompu : {err}", "Download failed: {err}";
    err_saves_running: "Ferme le jeu avant de toucher aux parties.", "Close the game before touching the saves.";
    err_no_saves: "Il n'y a aucune partie dans {path}.", "There are no saves in {path}.";
    err_backup: "La sauvegarde a échoué, rien n'a été gardé : {err}", "The backup failed, nothing was kept: {err}";
    err_restore: "La restauration a échoué : {err}", "The restore failed: {err}";
    err_delete_backup: "Impossible de supprimer la sauvegarde : {err}", "Couldn't delete the backup: {err}";
    err_saves_changed: "les parties ont changé pendant la copie", "the saves changed during the copy";
    err_saves_too_big: "plus de 1 Go, ce ne sont pas des parties", "over 1 GB, these aren't saves";
    err_backup_empty: "elle ne contient aucune partie", "it contains no saves";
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
