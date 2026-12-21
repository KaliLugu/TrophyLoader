/* DLL natif/ d'essai : exerce l'API ttml (journal, option, crochets, événements, exposer). */
#include <stdint.h>
#include <string.h>
#include "../ttml.h"

static const TtmlApi *api;
static int images, presents;

static void sur_image(void *d, void *u) {
    (void)u;
    if (images++ < 2) api->journal("image %d, dt = %.3f s", images, (double)*(float *)d);
}
static void sur_pret(void *d, void *u) { (void)d; (void)u; api->journal("moteur_pret reçu"); }
static void sur_present(void *d, void *u) { (void)u; if (presents++ < 1) api->journal("present : swapchain %p", d); }

static int (*suite1)(int), (*suite2)(int);
static int remplace1(int x) { return suite1(x) + 100; }
static int remplace2(int x) { return suite2(x) * 2; }

static int (*suite_m)(void *);
static int remplace_m(void *s) { return suite_m(s) + 1000; }

static int64_t double_(const int64_t *a, int n) { return n > 0 ? a[0] * 2 : 0; }

__declspec(dllexport) const uint32_t ttml_format = 2;

__declspec(dllexport) int ttml_demarrer(const TtmlApi *a) {
    api = a;
    a->journal("démarrage : build %s, base %p, dossier %s, %d %s %ls", a->build, (void *)a->base, a->dossier, 42, "texte", L"large");
    const char *v = a->option("vitesse"), *t = a->option("texte");
    a->journal("option vitesse = %s, texte = [%s], absente = %p", v ? v : "(null)", t ? t : "(null)", (void *)a->option("rien"));
    void *cible = a->export_("cible_essai");
    int r1 = a->crochet(cible, (void *)remplace1, (void **)&suite1);
    int r2 = a->crochet(cible, (void *)remplace2, (void **)&suite2);
    void **vt = (void **)a->export_("vtable_essai");
    int r3 = a->crochet_vtable(vt, 1, (void *)remplace_m, (void **)&suite_m);
    void *m = a->motif("FF ?? 00 00 00 00", 0);
    a->journal("crochets : %d %d vtable %d ; motif %s", r1, r2, r3, m ? "trouvé" : "absent");
    int r4 = a->sur("image", sur_image, 0) | a->sur("moteur_pret", sur_pret, 0) | a->sur("present", sur_present, 0)
             | a->exposer("double", double_) | (a->sur("inconnu", sur_pret, 0) == 0);
    return r4;
}
