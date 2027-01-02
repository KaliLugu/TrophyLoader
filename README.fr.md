<div align="center">

[English](README.md) · **Français**

<img src="assets/icon.png" width="112" alt="">

# Trophy Loader

**Installe et gère tes mods pour TT Isle of Man: Ride on the Edge 3, en quelques clics.**

[![Mods disponibles](https://img.shields.io/badge/dynamic/json?url=https%3A%2F%2Fraw.githubusercontent.com%2FKaliLugu%2Ftt3-mod-db%2FHEAD%2Findex.json&query=%24.mods.length&label=mods%20disponibles&color=b82a22)](https://github.com/KaliLugu/tt3-mod-db)
[![Téléchargements](https://img.shields.io/github/downloads/KaliLugu/TrophyLoader/total?label=t%C3%A9l%C3%A9chargements)](https://github.com/KaliLugu/TrophyLoader/releases)
[![Dernière version](https://img.shields.io/github/v/release/KaliLugu/TrophyLoader?label=version)](https://github.com/KaliLugu/TrophyLoader/releases/latest)

### [⬇ Windows](https://github.com/KaliLugu/TrophyLoader/releases/latest/download/trophy-loader-windows-x86_64-setup.exe) · [⬇ Linux](https://github.com/KaliLugu/TrophyLoader/releases/latest/download/trophy-loader-linux-x86_64)

</div>

## Ce que fait Trophy Loader

- **Un catalogue de mods** : motos, livrées, circuits… Choisis, clique sur Installer, c'est prêt.
- **Ta bibliothèque** : active ou désactive chaque mod d'un clic, sans jamais toucher aux fichiers du jeu à la main.
- **Retour arrière facile** : les fichiers d'origine du jeu sont sauvegardés, tu peux tout désactiver quand tu veux.
- **Tes parties à l'abri** : sauvegarde-les avant d'essayer un mod, remets-les en deux clics.
- **Des mods depuis n'importe où** : glisse un `.zip` dans la fenêtre pour l'ajouter.
- **Toujours à jour** : le launcher te prévient quand un mod ou Trophy Loader lui-même a une nouvelle version.
- **Le Ghostrider mod** à portée de clic : une GSX-R noire sans assistance sur une grande autoroute.
- En français et en anglais.

## Installation

### Windows

1. Télécharge l'installeur [`trophy-loader-windows-x86_64-setup.exe`](https://github.com/KaliLugu/TrophyLoader/releases/latest/download/trophy-loader-windows-x86_64-setup.exe).
2. Lance-le : il installe Trophy Loader pour ton utilisateur uniquement, sans droits administrateur, et l'ajoute au menu Démarrer.

Si Windows affiche « Windows a protégé votre ordinateur », clique sur **Informations complémentaires** puis **Exécuter quand même** : le programme n'est pas signé, c'est normal pour un projet amateur.

Tu préfères ne rien installer ? Télécharge plutôt [`trophy-loader-windows-x86_64.exe`](https://github.com/KaliLugu/TrophyLoader/releases/latest/download/trophy-loader-windows-x86_64.exe), range-le où tu veux et lance-le. Pour l'ajouter au menu Démarrer, va dans **Paramètres** et clique sur **Créer** à côté de **Raccourci**.

### Linux (Steam / Proton)

1. Télécharge [`trophy-loader-linux-x86_64`](https://github.com/KaliLugu/TrophyLoader/releases/latest/download/trophy-loader-linux-x86_64).
2. Rends-le exécutable (clic droit → Propriétés → « Autoriser l'exécution », ou `chmod +x trophy-loader-linux-x86_64`) et lance-le. Pour le retrouver dans le menu des applications, va dans **Paramètres** et clique sur **Créer** à côté de **Raccourci**.
3. Pour les mods qui ajoutent du code au jeu (comme le Ghostrider mod), dans Steam : clic droit sur le jeu → Propriétés → Options de lancement, et colle :
   ```
   WINEDLLOVERRIDES="dinput8=n,b" %command%
   ```

## Premiers pas

1. Ouvre **Paramètres** et choisis le dossier du jeu (celui qui contient `TT3.exe`).
2. Va dans **Explorer**, choisis un mod et clique sur **Installer**.
3. Clique sur **Appliquer au jeu** en bas de la fenêtre, puis lance le jeu.

Le jeu doit être fermé pendant que Trophy Loader applique les mods.

## Les mods

Tous les mods du catalogue viennent de la [base de mods TT3](https://github.com/KaliLugu/tt3-mod-db) : elle ne contient que des liens vers les pages de leurs auteurs, d'où ils sont téléchargés.

**Tu as créé un mod ?** [Ajoute-le au catalogue](https://github.com/KaliLugu/tt3-mod-db/issues/new?template=1-add-mod.yml) : il suffit d'un formulaire, et il apparaît dans Trophy Loader quelques minutes plus tard.

Un mod pose problème ? [Signale-le](https://github.com/KaliLugu/tt3-mod-db/issues/new?template=2-report-mod.yml).

## Avancement

- [x] Bibliothèque de mods, activation en un clic, modpacks
- [x] Catalogue en ligne avec installation et mises à jour des mods
- [x] Mods qui ajoutent du code au jeu (modloader intégré)
- [x] Ghostrider mod
- [x] Mise à jour automatique de Trophy Loader
- [x] Windows et Linux
- [x] Première version publique (v0.2.0)

Une idée, un bug ? [Ouvre une issue](https://github.com/KaliLugu/TrophyLoader/issues/new).

## Le projet grandit

Une ⭐ sur ce dépôt aide d'autres joueurs à le trouver.

<a href="https://www.star-history.com/?repos=kalilugu%2Ftrophyloader&type=date&legend=top-left">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=KaliLugu/TrophyLoader&type=Date&theme=dark&legend=top-left">
    <img alt="Évolution des étoiles du projet" src="https://api.star-history.com/svg?repos=KaliLugu/TrophyLoader&type=Date&legend=top-left">
  </picture>
</a>

---

<sub>Trophy Loader est un projet de fans, sans lien avec les éditeurs du jeu. Pour compiler depuis les sources sous Linux : `./install.sh`.</sub>
