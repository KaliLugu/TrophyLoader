#!/usr/bin/env bash
# Téléchargements des releases, d'après les compteurs publics de GitHub.
#   tools/downloads.sh [owner/repo ...]
# Sans argument : Trophy Loader et le Ghostrider mod.
#
# Lecture : la mise à jour automatique retélécharge l'exécutable à chaque version.
# Le compteur de la dernière release approche donc le nombre de joueurs actifs
# (ceux qui ont accepté la mise à jour, plus les nouveaux), et le total cumule
# installations et mises à jour. Ceux qui compilent avec install.sh n'y sont pas.
set -euo pipefail

repos=("$@")
[[ ${#repos[@]} -gt 0 ]] || repos=(KaliLugu/TrophyLoader KaliLugu/ghostrider-tt3mods)

for repo in "${repos[@]}"; do
    echo "== $repo"
    curl -fsSL "https://api.github.com/repos/$repo/releases?per_page=100" | perl -MJSON::PP -0e '
        my $releases = decode_json(<STDIN>);
        my $total = 0;
        print "  (aucune release)\n" unless @$releases;
        for my $release (@$releases) {
            my $n = 0;
            $n += $_->{download_count} for @{ $release->{assets} };
            $total += $n;
            printf "  %-12s %6d   %s\n", $release->{tag_name}, $n, substr($release->{published_at} // "", 0, 10);
        }
        printf "  %-12s %6d\n", "total", $total if @$releases;
    '
done
