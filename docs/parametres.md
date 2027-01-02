# Normes de la page Paramètres

À suivre pour tout réglage ajouté dans `src/pages/settings.rs`. Chaque règle vient d'un guide
officiel, ou est marquée « choix maison » quand les guides ne disent rien.

## Ce qui a sa place ici

- Des réglages généraux, qu'on change rarement. Une option liée à une tâche va sur l'écran
  de cette tâche. [Apple]
- Le moins possible : Microsoft conseille quatre ou cinq réglages au maximum, avec de bonnes
  valeurs par défaut. [Microsoft, Apple]

## Mise en page

- Une seule colonne, de haut en bas, qui défile si besoin. [Microsoft]
- Une largeur limitée, pour que le contrôle reste près de son texte. Microsoft donne 1000 à
  1100 px ; ici 760 px, car la fenêtre est plus petite (choix maison).
- Les réglages proches sont réunis dans un même cadre, sous un titre de section.
  [Microsoft, GNOME]
- Plus d'espace entre les sections qu'entre les lignes d'une section. [KDE]

## Une ligne

- À gauche, le nom et une explication, qui se distinguent par la taille et la couleur. À
  droite, le contrôle. [Microsoft, GNOME]
- Pas d'explication quand le nom suffit : « Langue ». Elle est facultative. [Microsoft]
- Un contrôle par ligne, deux au maximum. [GNOME] Le dossier du jeu en a deux : le bouton, et
  le chemin en dessous, sur toute la largeur.
- Les contrôles ont tous la même largeur. [GNOME, pour les boutons voisins]
- Marges de 16 px, 60 px de haut au minimum ; la ligne grandit si le texte passe à la ligne
  (choix maison).

## Quel contrôle

| Besoin | Contrôle |
|---|---|
| Faire une action tout de suite | Bouton [Microsoft] |
| Activer ou désactiver | Interrupteur [Microsoft, GNOME] |
| Choisir une valeur dans une liste | Liste déroulante [Microsoft] |
| Donner un dossier | Champ et bouton « Parcourir » (choix maison) |

Le raccourci est un bouton et non un interrupteur : il crée ou retire un fichier.

Pour cinq choix au plus, Microsoft conseille plutôt des boutons radio. Ici, la liste déroulante
tient sur une ligne et laisse la place d'ajouter des langues (choix maison).

## Textes

- Un bouton commence par un verbe et reste court : « Créer un raccourci ». [GNOME] Il dit ce
  qui va se passer, jamais « OK » ni « Activer » seul (choix maison).
- Prévoir la place des traductions. [GNOME]
- Le nom du réglage est un nom, pas une phrase : « Langue ». [Microsoft]

## Comportement

- Un changement s'applique tout de suite, sans bouton « Enregistrer ». [Microsoft]
- Le bouton propose l'action possible, ce qui suffit à montrer l'état actuel : « Créer un
  raccourci » devient « Retirer le raccourci » (choix maison).
- Une erreur prend la place de l'explication de sa ligne, en `theme::ERROR`, et dit ce qui a échoué
  (choix maison).
- Un réglage momentanément indisponible reste visible, désactivé, avec la raison.
  [Microsoft] Un réglage qui n'a aucun sens sur le système est absent (choix maison).
- Tous les contrôles s'atteignent au clavier ; la ligne elle-même ne prend pas le focus.
  [GNOME]

## Sources

- Microsoft : [Guidelines for app settings](https://learn.microsoft.com/en-us/windows/apps/design/app-settings/guidelines-for-app-settings)
- GNOME : [Boxed lists](https://developer.gnome.org/hig/patterns/containers/boxed-lists.html),
  [Buttons](https://developer.gnome.org/hig/patterns/controls/buttons.html),
  [Switches](https://developer.gnome.org/hig/patterns/controls/switches.html)
- KDE : [Layout and navigation](https://develop.kde.org/hig/layout_and_nav/)
- Apple : [Settings](https://developer.apple.com/design/human-interface-guidelines/settings)
