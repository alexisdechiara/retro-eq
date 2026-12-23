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

### 2026-11-28 : essais à l'écran pilotés à distance (personne n'a écouté ni regardé sur place)

Ce commentaire complète les séries ci-dessus. Il couvre deux points qu'elles laissaient « pas vérifié » : la seconde instance avec une fenêtre au premier plan, et l'arrêt brutal pendant le passage d'une variante.

**Conditions**

- `target\release\retro-eq.exe` déjà compilé, sur le PC d'Alexis. Equalizer APO 1.4.2, sortie « Casque (INZONE H9 II - Game) ». Peace fermé (revérifié).
- Pilotage par l'outil de contrôle d'écran de Claude (clics). Aucune frappe clavier n'a pu être envoyée (voir ticket 17).
- Test « Duels en jeu », bascule 10 s, bruit blanc en boucle (environ −56 dB capté).
- Une veille relisait `retro-eq.txt` et `config.txt` toutes les 150 ms et notait chaque changement avec l'heure et le PID de l'appli. Journal de test lu : `t1795872812658.jsonl`. Premier plan lu par `GetForegroundWindow`.
- Captures dans le scratchpad de la session (hors dépôt), dossier `ecran\`.

**Mesuré : a. fenêtre d'import**

- Pendant un test : « Importer un fichier… » (Mes profils) n'ouvre pas de boîte. Le message est « Un test est en cours : termine-le ou arrête-le d'abord. » (`19-import-refuse-pendant-test.jpg`). La question « la boîte suspend-elle les tics ? » ne se pose donc pas pendant un test. C'est le refus voulu par `importer` (`crates/retro-app/src/pont.rs`, l. 1480-1483).
- Hors test (Réglages) : la boîte « Ouvrir » s'ouvre, et « Annuler » la ferme sans message ni effet.

**Mesuré : b. seconde instance**

- Fenêtre de la première instance au premier plan : lancée à 14:36:24.528, la seconde se ferme à 14:36:24.632, code 0. Sur stderr : `Retro EQ est déjà ouverte.` Aucune écriture dans le dossier config.
- Bloc-notes au premier plan, fenêtre de Retro EQ derrière : seconde instance fermée, code 0. Le premier plan reste au Bloc-notes : **la première fenêtre n'est pas ramenée devant**, et rien ne s'affiche.
- Fenêtre de Retro EQ fermée (cachée près de l'horloge) : même chose, la fenêtre reste cachée.

**Mesuré : c. arrêt brutal pendant une variante**

- La variante (duel 2, Graves +) était active depuis 14:35:44.167 : `Preamp: -4.00 dB` + `PK Fc 122.47448713915891 Hz Gain 4.00 dB Q 0.645`.
- `Stop-Process -Force` à 14:35:55.725. **La variante reste dans `retro-eq.txt`** (attendu : personne ne peut l'enlever). `etat-moteur.json` ne contenait que la référence (préampli 0, aucun filtre).
- Relance à 14:36:06.127 : `retro-eq.txt` est réécrit à 14:36:06.142 avec `Preamp: 0.00 dB`, soit la référence en 15 ms.
- L'accueil propose « Reprendre le test · Duel 2 sur 12 · Ta référence est gardée : tu reprends là où tu t'es arrêté » (`20-relance-apres-arret-brutal-reprendre.jpg`).
- Le test est **en pause** (« Test en pause », rien ne bascule). La réponse du duel 1 est gardée, visible dans la barre d'avancement (`21-test-repris-en-pause-duel2.jpg`).
- À la reprise (14:37:35), le journal note `reprise` puis `duel_retire` du duel 2, qui recommence à son premier passage avec un nouveau tirage.

**Mesuré : d. Quitter par l'icône près de l'horloge pendant un duel**

- « Quitter » vers 14:38:04, pendant le passage de la variante.
- Référence écrite à 14:38:04.576 (`Preamp: 0.00 dB`). Processus parti à 14:38:06. Journal : `{"type":"pause","raison":"Manuelle",...}`.
- La relance suivante démarre normalement et propose de reprendre le test.

**Mesuré : e. gel. Le menu de l'icône arrête les bascules**

- Duel 2 repris, passage 1 (variante) commencé à 14:37:45.521 (journal) et écrit à 14:37:45.684. La bascule suivante était prévue vers 14:37:55,5.
- Le menu de l'icône (« Ouvrir Retro EQ / Égaliseur actif / Quitter ») a été ouvert entre 14:37:48 et 14:37:54 : la capture de 14:37:54 le montre ouvert, avec « Prochaine bascule dans 0:01 ».
- **Aucune bascule n'a eu lieu tant qu'il est resté ouvert** : pas de `passage_demarre` 2 dans le journal, `retro-eq.txt` inchangé jusqu'au « Quitter ». La variante a donc joué environ 19 s (14:37:45.7 → 14:38:04.6) au lieu de 10 s.
- **Déduit** : la boucle modale du menu Windows bloque la boucle d'événements de Slint, donc le minuteur du test. Toute boîte modale ouverte sur le fil de l'interface aurait le même effet. Pendant un vrai test, ouvrir ce menu allonge un passage sans que personne le voie.
- En dehors de ce cas, aucun clic resté sans réaction plus d'une seconde. Quelques clics n'ont pris qu'au deuxième essai, sans doute à cause de l'outil (voir ticket 18).

**Mesuré : rendre le son d'origine avec un test en pause**

- Réglages › « Rendre le son d'origine », avec le test toujours en pause, à 14:38:54.
- `config.txt` est revenu à `Include: peace.txt` (SHA-256 `AC45311B…2FBF9E`). `retro-eq.txt` et `config.txt.avant-retro-eq` sont retirés, `moteur_autorise` repasse à false, `peace.txt` est intact.

**Pas vérifié**

- L'arrêt ou le redémarrage de Windows pendant un duel.
- Le blocage de l'interface si WASAPI ne répond pas (rien ne l'a provoqué).
- Le même gel avec d'autres fenêtres modales (boîte « Ouvrir » hors test, par exemple pendant le Visualiseur).

### 2026-12-23 : gel pendant le menu de l'icône, correction écrite, pas encore revue à l'écran

Un minuteur de Windows (`Relais`, dans `fenetre/systeme.rs`) réveille ceux de Slint toutes les 50 ms, même quand un menu, un glisser de fenêtre ou une boîte de dialogue fait tourner sa propre boucle de messages. Un test Windows le vérifie avec une boucle de messages qui n'est pas celle de Slint. À rejouer sur le PC avec le vrai menu : le passage doit durer 10 s, menu ouvert ou non.

### 2026-12-23 : gel corrigé, revu sur le PC (commit 3fc6ddc)

Menu de l'icône ouvert 26 s pendant des passages de 10 s : trois bascules, espacées de 10,06 s, 10,01 s et 10,06 s dans le journal. Au passage, un clic gauche sur l'icône faisait clignoter le menu avant d'ouvrir la fenêtre : le menu ne s'ouvre plus qu'au clic droit (pas encore rejoué sur le PC).

### 2026-12-23 : l'interface n'attend plus l'audio de Windows

- `CaptureLoopback::demarrer` rend la main tout de suite : l'ouverture se fait sur le fil de capture, et un refus ferme le canal. Quitter n'attend pas non plus une ouverture bloquée.
- La recherche d'un appel Discord et la liste des sorties se font sur un fil à part (`retro-audio/src/fond.rs`) : au plus 50 ms d'attente par lecture (500 ms pour la toute première), puis la dernière réponse connue.
- Une seconde instance lancée à la main ramène la première fenêtre, par un fichier `instance.montrer` relevé une fois par seconde.

Essayé sous Linux seulement (système simulé). À essayer sur le PC : débrancher et rebrancher le dongle pendant que le visualiseur tourne ; relancer Retro EQ depuis le menu Démarrer, fenêtre cachée près de l'horloge puis derrière une autre fenêtre.
