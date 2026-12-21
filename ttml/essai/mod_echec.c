/* DLL d'essai qui échoue : son crochet doit être retiré et ses événements ignorés. */
#include <stdint.h>
#include "../ttml.h"
static const TtmlApi *api;
static int (*suite)(int);
static int remplace(int x) { return suite(x) + 1000000; }
static void sur_image(void *d, void *u) { (void)d; (void)u; api->journal("ERREUR : image reçue par un mod désactivé"); }
__declspec(dllexport) const uint32_t ttml_format = 2;
__declspec(dllexport) int ttml_demarrer(const TtmlApi *a) {
    api = a;
    a->crochet(a->export_("cible_essai"), (void *)remplace, (void **)&suite);
    a->sur("image", sur_image, 0);
    return 5;
}
