/* ttml.h — ABI des DLL natif/ des mods TT3, format 2 (docs/modloader.md du dépôt tt3-decomp). */
#ifndef TTML_H
#define TTML_H
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct TtmlApi {
    uint32_t taille;      /* sizeof de la structure transmise */
    uint32_t format;      /* format du mod, celui de mod.toml */
    const char *build;    /* build de TT3.exe */
    uintptr_t base;       /* adresse de TT3.exe */
    const char *dossier;  /* dossier du mod (setup.lua, donnees/, natif/), terminé par une barre */

    void  (*journal)(const char *fmt, ...);
    void *(*export_)(const char *nom_decore);
    void *(*motif)(const char *motif, intptr_t decalage);
    const char *(*option)(const char *nom);             /* valeur en texte, NULL si absente */

    /* crochet partagé : *origine reçoit de quoi appeler la suite de la chaîne */
    int (*crochet)(void *cible, void *remplacement, void **origine);
    int (*crochet_vtable)(void **vtable, uint32_t index, void *remplacement, void **origine);
    /* evenement : "moteur_pret", "image", "present" (fil de rendu, natif seulement), "quitter" */
    int (*sur)(const char *evenement, void (*fn)(void *donnee, void *utilisateur), void *utilisateur);

    /* fonction appelable depuis Lua : ttm.natif["x"].nom(a, b, …) */
    int (*exposer)(const char *nom, int64_t (*fn)(const int64_t *args, int n));
} TtmlApi;

#ifdef __cplusplus
}
#endif
#endif
