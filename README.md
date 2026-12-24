# Retro EQ

**Trouve ton réglage d'égaliseur à l'oreille, pendant que tu joues.** Retro EQ est une appli Windows gratuite et libre. Elle fait passer le son d'une version A à une version B, sans te dire ce qui les sépare. Tu réponds A, B ou « Pareil », et elle en déduit la courbe que tu préfères.

*[English summary](#english) below. The app itself is available in French and English.*

![Un duel en cours : version A, version B, et les trois réponses](docs/captures/readme-duels.png)

## Ce qu'elle fait

- **Des duels à l'aveugle** pendant une partie, une vidéo ou un appel. Les réponses se donnent au clavier ou dans une mini-fenêtre, par-dessus les jeux en fenêtré sans bordure.
- **Des tests sur un son fourni** : un morceau à toi, 14 échantillons préparés, ou un parcours complet, une étape par zone de fréquences.
- **Un test à l'aveugle (ABX)**, pour savoir si tu entends vraiment une différence.
- **Un résultat honnête** : chaque changement porte un niveau de confiance, Indice, Probable ou Sûr.
- **Un égaliseur dix bandes et un visualiseur**, avec des profils dont chaque version se restaure.
- **La courbe de ton casque**, si AutoEQ l'a mesuré : tu la vois avant de partir de son réglage.
- **L'import et l'export** pour Peace, Equalizer APO, AutoEQ et Wavelet. Les réglages exportés de squig.link se lisent aussi, et une fiche donne les valeurs à recopier dans INZONE Hub, Sound Connect, Spotify ou SteelSeries Sonar.

A et B sont ramenées au même volume : sans cela, on préfère presque toujours la plus forte.

| Le résultat | L'égaliseur |
| --- | --- |
| ![La courbe avant et après un test](docs/captures/readme-resultat.png) | ![Les dix bandes de l'égaliseur](docs/captures/readme-egaliseur.png) |

## Installer

Il faut **Windows 10 22H2 ou Windows 11, en 64 bits**.

1. Télécharge l'installateur depuis la [page des versions](https://github.com/alexisdechiara/retro-eq/releases).
2. Lance-le. Il n'est **pas encore signé** : Windows peut afficher « Windows a protégé votre ordinateur ». Choisis alors « Informations complémentaires », puis « Exécuter quand même ». Pour vérifier le fichier avant, compare son empreinte à celle de `SHA256SUMS.txt` : `Get-FileHash .\retro-eq-0.1.0-installateur-x64.exe`.
3. Retro EQ a besoin d'[Equalizer APO](https://sourceforge.net/projects/equalizerapo/), un moteur audio libre fait par d'autres. S'il manque, l'installateur propose de le télécharger. Il faut ensuite choisir ta sortie audio dans sa fenêtre et redémarrer le PC.

## Ce qui change sur ton PC

- Retro EQ prend la main sur Equalizer APO, après t'avoir demandé ton accord au premier lancement. Il ajoute son fichier, `retro-eq.txt`, et met en commentaire les lignes déjà présentes dans `config.txt`. Une copie de l'original est gardée à côté, et tout est remis en place quand tu le demandes.
- Tes profils et tes réglages sont dans `%APPDATA%\Retro EQ`.
- **Pour désinstaller** : Paramètres › Applications › Retro EQ. Le désinstalleur rend d'abord le son d'origine, puis demande quoi faire de tes réglages. Tes profils sont gardés, sauf si tu demandes de les supprimer.

## Vie privée

Retro EQ n'a ni compte, ni publicité, ni mesure d'audience. Le son qu'il analyse et l'historique de tes tests, y compris le nom de l'appli au premier plan pendant un duel, restent sur ton PC.

Il se connecte à Internet dans trois cas :

- **les mises à jour** : il demande à GitHub le numéro de la dernière version, une fois par jour au plus. Cela se coupe dans les Réglages ;
- **la base AutoEQ** : quand tu cherches ton casque, il lit sur GitHub la liste des casques, puis la mesure et le réglage de celui que tu choisis ;
- **Equalizer APO** : l'installateur le télécharge depuis SourceForge, seulement si tu coches la case.

Dans ces trois cas, le site contacté reçoit ton adresse IP, comme pour toute page web. Leur politique de confidentialité est en bas de leurs pages.

## Code signing policy

*Current status: releases are not signed yet. The project intends to apply to the SignPath Foundation, and this policy will apply once it is accepted.*

Free code signing provided by [SignPath.io](https://signpath.io), certificate by [SignPath Foundation](https://signpath.org).

- **Authors, reviewers and approvers:** [alexisdechiara](https://github.com/alexisdechiara)
- Only binaries built from this repository by its [release workflow](.github/workflows/release.yml) are signed. Each signature is approved by hand.
- **Privacy:** Retro EQ collects no user data. It contacts GitHub once a day at most to check for updates (this can be turned off in Settings), and GitHub again when you search the AutoEQ headphone database. The installer downloads Equalizer APO from SourceForge only if you tick the box. It transfers no other information to other networked systems.

## Construire depuis les sources

Il faut [Rust](https://rustup.rs) 1.89 ou plus récent.

```sh
cargo run -p retro-app              # l'appli
cargo run -p retro-app -- --demo    # avec des données d'exemple
cargo test --workspace
```

Sous Linux, l'appli s'ouvre avec un moteur audio simulé : pratique pour l'interface, mais aucun son n'est modifié. L'installateur se construit sous Windows, voir [`installateur/README.md`](installateur/README.md).

Le vocabulaire est dans [`GLOSSARY.md`](GLOSSARY.md) et les décisions dans [`docs/adr/`](docs/adr/). Un problème ? [Ouvre un ticket](https://github.com/alexisdechiara/retro-eq/issues/new).

## English

**Find your equalizer setting by ear, while you play.** Retro EQ is a free, open-source Windows app. It switches your sound between two versions, A and B, without telling you what differs. You answer A, B or "Same", and it works out the curve you prefer. It also has a ten-band equalizer, a visualiser, an ABX test, and import and export for Peace, Equalizer APO, AutoEQ and Wavelet.

It needs Windows 10 22H2 or Windows 11 (64-bit) and [Equalizer APO](https://sourceforge.net/projects/equalizerapo/), which the installer can download for you. After asking you, Retro EQ takes over the Equalizer APO configuration: it adds its own file and comments out the existing lines. Uninstalling it from Windows Settings puts everything back.

## Licence

[GPL-3.0](LICENSE). Retro EQ utilise [Slint](https://slint.dev) sous GPLv3. Equalizer APO est un projet distinct, sous GPLv2 ; il n'est pas inclus dans Retro EQ.
