# Mesures de casques et applis sans import

Alexis a demandé l'import de la « base de données des visualiseurs », précisé ensuite en **mesures de casques**, et plus de compatibilité avec d'autres applis (24/12/2026). Peace, Equalizer APO, AutoEQ, Wavelet et la recherche de casque AutoEQ existaient déjà.

## Mesures

- **AutoEQ** : « Voir la courbe » télécharge la mesure (`<Nom>.csv`) du casque choisi et la garde dans `…/autoeq/mesures/`, selon les règles de l'ADR-0013 : rien n'est embarqué. La courbe est ramenée à 0 dB à 1 kHz, à côté de la cible d'AutoEQ.
- **squig.link** : aucun téléchargement automatique. On n'a trouvé ni licence, ni conditions, ni API publique pour ces mesures, qui appartiennent à chaque testeur. L'appli ouvre le site dans le navigateur, et lit le fichier que son égaliseur exporte. C'est la voie proposée quand AutoEQ ne connaît pas le casque, ce qui est le cas de l'INZONE H9 II au 24/12/2026.

## Applis

- **Avec import** : pas de nouveau format. Poweramp et EasyEffects lisent déjà notre export AutoEQ.
- **Sans import** (INZONE Hub, Sound Connect, Spotify, SteelSeries Sonar) : une fiche texte « à recopier ». On cherche par moindres carrés les gains des curseurs qui approchent le mieux la courbe, bornés à ±10 dB et arrondis au décibel. La fiche annonce l'écart maximal qui reste.
- La largeur exacte des curseurs de Sony et de Spotify n'est pas documentée : elle est supposée. La fiche est donc une approximation, à vérifier à l'oreille (ticket 41).

## Options écartées

- **Copier les mesures de squig.link**, ou les embarquer : pas de droit clair, et Retro EQ sera publié.
- **Écrire directement dans les applis de Sony, Spotify ou SteelSeries** : aucune voie officielle trouvée.
- **FxSound** (`.fac`) : format non vérifié, donc non proposé.
