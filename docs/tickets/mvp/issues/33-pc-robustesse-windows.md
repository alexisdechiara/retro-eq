# Sur le PC : ce que la relecture n'a pas pu vérifier sans Windows

Status: ready-for-human
Type: prototype
Blocked by: 15, 16

- `ecrire_atomique` (`equalizer_apo.rs`) ne réessaie pas le renommage final. Si Equalizer APO ou un antivirus tient le fichier un instant, l'écriture échoue : mesurer si cela arrive, et réessayer si oui.
- `CaptureLoopback::demarrer` attend jusqu'à 5 s sur le fil de l'interface et est relancée toutes les 5 s : si WASAPI ne répond pas, l'interface et les touches se figent.
- Le garde d'instance unique (mutex Windows) et la remise de la référence à l'arrêt de Windows n'ont jamais été compilés ni essayés sur une vraie machine.
- La fenêtre d'import (`rfd`) suspend-elle les tics du test tant qu'elle est ouverte ?
- Licences des dépendances propres à Windows : les contrôler avec `cargo deny` ou `cargo metadata` en ligne.

## Comments

### 2026-11-28 : renommage de `ecrire_atomique` en rafale (premier point seulement)

**Conditions**

- PC Windows 11 d'Alexis, Equalizer APO 1.4.2.
- Sortie audio par défaut « Casque (INZONE H9 II - Game) », la seule où Equalizer APO est installé.
- Antivirus : Windows Defender, seul produit déclaré au Centre de sécurité (`productState` 397568, actif). Aucune exclusion n'a été ajoutée ni regardée.
- Pas de droits d'administrateur. Peace, l'éditeur d'Equalizer APO et `retro-eq.exe` étaient fermés (vérifié avant chaque commande).
- Nouveau mode de la sonde : `sonde_apo rafale <dossier> <nombre> <pause ms>`, compilé en `--release`.
  - Il alterne deux courbes de même forme mais de contenu différent (préampli −2 dB, cloche 1 kHz Q 1,41 à +2 puis −2 dB) : chaque écriture change vraiment `retro-eq.txt`.
  - Il ne s'arrête pas à la première erreur. Il regroupe les échecs par message, avec le code d'erreur Windows quand il y en a un.
  - À la fin, il cherche les `*.tmp` restés dans le dossier config.
- Bruit blanc en lecture continue sur la sortie par défaut. Equalizer APO ne relit le fichier que si un flux est actif : avant **et** après chaque rafale, la sonde passe le préampli de 0 à −12 dB et exige un changement de niveau capté en loopback entre 10 et 14 dB. Sinon elle refuse de conclure.
- Après chaque commande, `config.txt` et `peace.txt` ont été comparés à leur empreinte d'origine (identiques), et le dossier vérifié : ni `retro-eq.txt`, ni `config.txt.avant-retro-eq`, ni `.tmp`.

**Mesuré**

| Rafale | Réussies | Échouées | Durée d'un `appliquer` min / médiane / max | `.tmp` restants | Écart capté avant / après |
|---|---|---|---|---|---|
| 2000 écritures, pause 0 ms | 2000 | 0 | 0,84 / 1,00 / 16,90 ms | aucun | 11,9 / 12,0 dB |
| 2000 écritures, pause 1 ms | 2000 | 0 | 0,92 / 1,06 / 1,92 ms | aucun | 12,0 / 12,0 dB |
| 1000 écritures, pause 5 ms | 1000 | 0 | 0,98 / 1,27 / 7,42 ms | aucun | 12,0 / 12,0 dB |
| 500 écritures, pause 20 ms | 500 | 0 | 1,05 / 1,37 / 2,12 ms | aucun | 12,0 / 12,0 dB |

Au total, 5500 écritures pour 0 échec : aucun message d'erreur à regrouper.

**Lecture**

- Mesuré : sur ce PC, le renommage final de `ecrire_atomique` n'a jamais été refusé, même en enchaînant les écritures sans pause pendant qu'Equalizer APO suivait le fichier. Aucun fichier temporaire n'est resté.
- Le pire `appliquer` a pris 16,9 ms, une fois sur 2000, dans la rafale sans pause. La médiane tourne autour de 1 ms.
- Décision : `ecrire_atomique` n'est pas modifié, puisque rien ne montre qu'une nouvelle tentative soit utile ici.

**Pas vérifié**

- Antivirus tiers (Kaspersky, Bitdefender, Avast…) : ils analysent parfois chaque fichier écrit et peuvent le tenir plus longtemps que Defender. Ce n'est pas mesuré.
- Un autre PC, un disque plus lent ou réseau, OneDrive ou un outil de sauvegarde qui surveille `Program Files` : pas mesuré.
- On ne sait pas combien de fois Equalizer APO a réellement relu le fichier pendant une rafale : il peut regrouper plusieurs changements rapprochés en une seule relecture. La mesure prouve seulement qu'il suivait le fichier juste avant et juste après chaque rafale, pas qu'il l'a ouvert 2000 fois.
- Une sortie audio où Equalizer APO tournerait sur plusieurs flux à la fois (plusieurs relectures en parallèle) : pas mesuré.
- L'appli elle-même (`retro-eq.exe`, geste rapide sur un fader) n'a pas été lancée : la rafale imite seulement son rythme d'écriture.

### 2026-11-28 : instance unique et arrêt brutal, sans souris ni clavier

`target\release\retro-eq.exe` (commit `cfd0bb6`) lancé sur le PC, moteur déjà autorisé, courbe plate. Tout est relevé par des commandes et par la lecture des fichiers ; aucune entrée simulée.

**Mesuré : seconde instance**

| | Essai 1 | Essai 2 |
|---|---|---|
| La seconde instance se ferme seule | oui, en 134 ms | oui, en 88 ms |
| Code de sortie | 0 | 0 |
| Première instance | toujours en vie, même PID | idem |
| `config.txt` et `retro-eq.txt` | inchangés (empreinte et date) | idem |
| Nouvelle fenêtre | aucune | aucune |
| `%APPDATA%\Retro EQ\instance.verrou` | inchangé (0 octet, date du premier lancement) | idem |

Le garde d'instance unique compile et fonctionne sur une vraie machine : la seconde instance ne touche pas au son.

**Mesuré : arrêt brutal (`Stop-Process -Force`), hors duel**

- Après l'arrêt : `config.txt` et `retro-eq.txt` restent tels quels (moteur branché, courbe plate), `instance.verrou` reste sur le disque.
- Relance : l'appli démarre normalement malgré le fichier verrou resté (processus vivant après 5 s, fenêtre présente). Elle réécrit `retro-eq.txt` au démarrage, avec le même contenu. `config.txt` n'est pas retouché.
- Déduit : le verrou est un verrou du système sur le fichier, relâché à la mort du processus, et non la simple présence du fichier.

**Pas vérifié dans cette série**

- Si la première fenêtre passe au premier plan quand on lance une seconde instance : aucune fenêtre n'était au premier plan pendant l'essai.
- L'arrêt brutal pendant le passage d'une variante, et la remise de la référence au lancement suivant.
- L'arrêt ou le redémarrage de Windows pendant un duel : il demande Alexis devant le PC.
- Le blocage de l'interface si WASAPI ne répond pas : rien ne l'a provoqué.

### 2026-11-28 : licences des dépendances propres à Windows

`cargo metadata --format-version 1 --filter-platform x86_64-pc-windows-msvc`, en ligne, en ne gardant que les paquets du graphe résolu.

- 364 paquets, dont les 5 du workspace. Tous ont un champ `license` renseigné ; aucun n'est hors de la règle du projet (MIT, Apache 2.0, BSD, GPL et licences aussi permissives : ISC, Zlib, BSL-1.0, Unicode-3.0, 0BSD, CC0, Unlicense).
- Les 13 crates Slint (1.19.1) déclarent `GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0` : on les prend par la branche GPL-3.0-only.
- Les expressions avec `AND` (`dpi`, `unicode-ident`) n'ont que des branches admises.

Limites : seul le champ `license` déclaré a été lu, pas le texte des licences ; `cargo deny` n'est pas installé ; le code non Rust embarqué (Skia, téléchargé à la compilation par le moteur de rendu de Slint) n'apparaît pas dans `cargo metadata`.
