# Sur le PC : fenêtre sans bordure, menu Snap, mini-fenêtre au-dessus d'un jeu

Status: ready-for-human
Type: prototype
Blocked by: 10

Déplacement, réduire, agrandir, fermer. La fenêtre ne doit avoir que deux tailles (1280 × 800 ou agrandie) : vérifier que Windows ne laisse aucun bord de redimensionnement ni menu Snap la redimensionner. La mini-fenêtre reste au-dessus d'un jeu en plein écran fenêtré sans lui prendre le clavier.

## Comments

### 2026-11-28 : styles des fenêtres lus par l'API Win32 (personne n'a regardé l'écran)

**Conditions**

- `target\release\retro-eq.exe` (commit `cfd0bb6`), lancé sur le PC d'Alexis, session Windows sans fenêtre au premier plan (écran sans doute verrouillé ou éteint).
- Écran principal 3440 × 1440, échelle 150 % (DPI 144). Lecture seule par `EnumWindows`, `GetWindowRect`, `DwmGetWindowAttribute`, `GetWindowLong` : aucun clic ni aucune touche simulés.

**Mesuré**

| | Fenêtre principale | Mini-fenêtre (cachée au repos) |
|---|---|---|
| Taille en pixels | 1920 × 1200 | 630 × 225 |
| Taille logique (÷ 1,5) | **1280 × 800** | 420 × 150 |
| Bord de redimensionnement (`WS_THICKFRAME`) | non | non |
| Bouton agrandir système (`WS_MAXIMIZEBOX`) | non | non |
| `WS_CAPTION`, `WS_SYSMENU`, `WS_MINIMIZEBOX` | oui | oui |
| Au-dessus des autres (`WS_EX_TOPMOST`) | non | oui |
| Ne prend pas le focus (`WS_EX_NOACTIVATE`) | non | oui |
| `WS_EX_TOOLWINDOW` / `WS_EX_APPWINDOW` | non / oui | oui / oui |

Le rectangle rendu par DWM est identique à celui de `GetWindowRect` : il n'y a pas de bordure invisible autour de la fenêtre.

**Déduit**

- Windows n'a aucun bord à offrir pour étirer la fenêtre, et le menu Snap du survol n'a pas de bouton agrandir système auquel s'accrocher.
- La mini-fenêtre a les deux styles qu'il faut pour rester au-dessus d'un jeu en plein écran fenêtré sans lui prendre le clavier.
- `WS_CAPTION` est présent alors que la fenêtre se veut sans bordure : c'est la façon de faire de winit (la bibliothèque de fenêtres sous Slint), qui garde le style et retire la bordure au dessin. À confirmer à l'œil.

**Pas vérifié (à faire par Alexis devant l'écran)**

- L'aspect réel : pas de bordure ni de barre de titre Windows visibles. La capture par `PrintWindow` est sortie noire (rendu par la carte graphique).
- Déplacer, réduire, agrandir par le bouton de l'appli puis revenir à 1280 × 800, fermer vers la barre des tâches.
- Les ancrages au clavier (Win + flèches) et le glisser vers un bord de l'écran, qui ne passent pas par le bouton agrandir.
- La mini-fenêtre au-dessus d'un vrai jeu, et sa lisibilité à 125 % (seul 150 % est réglé sur ce PC ; je ne change pas l'échelle de Windows sans accord).
- La mini-fenêtre porte à la fois `WS_EX_TOOLWINDOW` (pas de bouton dans la barre des tâches) et `WS_EX_APPWINDOW` (un bouton dans la barre des tâches). Regarder si elle ajoute un second bouton « Retro EQ » dans la barre des tâches quand elle s'affiche.

Les étapes 4, 7 et 8 de `scripts/essais-pc.sh` couvrent ces points.

### 2026-11-28 : essais à l'écran pilotés à distance (personne n'a écouté ni regardé sur place)

**Conditions**

- `target\release\retro-eq.exe` déjà compilé, lancé tel quel sur le PC d'Alexis. Écran principal 3440 × 1440 à 150 % ; zone de travail 3440 × 1368 (barre des tâches en bas).
- Pilotage par l'outil de contrôle d'écran de Claude (captures, clics, glisser). Aucune frappe clavier n'a pu être envoyée (voir ticket 17), donc pas de Win + flèches. L'outil refuse un glisser qui se termine sur le bureau : les bords n'ont été tirés que vers l'intérieur.
- Rectangles et styles lus en lecture seule (`EnumWindows`, `GetWindowRect`, `GetWindowLong`, `IsZoomed`, `IsIconic`).
- Captures dans le scratchpad de la session (hors dépôt), dossier `ecran\`.

**Mesuré : fenêtre principale**

| Essai | Résultat |
|---|---|
| Aspect | Ni bordure ni barre de titre Windows visibles (`01-premier-lancement-fr.jpg`). |
| Déplacer par la barre du haut | Fonctionne, au pixel près (un glisser de 15 points d'écran déplace de 33 px). |
| Glisser la barre jusqu'au haut de l'écran | La fenêtre **s'agrandit** (ancrage de Windows) : zoomed=True, rect (-11,-11)-(3451,1451). |
| Réduire (–), puis rouvrir par le bouton de la barre des tâches | Revient en 1920 × 1200 à la même place. |
| Bouton □ de l'appli, fenêtre normale | Aucun effet sur deux clics à (1210,148). Un clic à (1215,150), 5 px plus à droite, a **réduit** la fenêtre (iconic=True). Voir défaut 1. |
| Double-clic sur la barre | Agrandit, puis restaure : retour à 1920 × 1200 px, soit 1280 × 800 logiques, à la position d'avant. |
| Bouton ❐ de l'appli, fenêtre agrandie | Aucun effet sur quatre clics. Voir défaut 1. |
| Survol du bouton ❐, fenêtre agrandie | Le menu de dispositions Snap de Windows 11 s'ouvre au bout de 1 à 2 s (`14-menu-snap-sur-bouton-restaurer.jpg`). Fenêtre normale : pas de menu Snap au survol de □. Voir défaut 2. |
| Fenêtre agrandie | rect (-11,-11)-(3451,1451), 3462 × 1462, plus grande que la zone de travail. Voir défaut 3. |
| Tirer le bord gauche, puis le coin haut-gauche, vers l'intérieur | Taille inchangée (1920 × 1200). |
| Fermer (×) | Cache la fenêtre dans un processus neuf ; la laisse réduite dans le processus qui avait déjà été agrandi et réduit. Voir défaut 5. Dans les deux cas l'icône reste près de l'horloge et `retro-eq.txt` reste actif (courbe inchangée). |
| Clic gauche sur l'icône près de l'horloge | Ouvre un menu « Ouvrir Retro EQ / ✓ Égaliseur actif / Quitter », pas la fenêtre. « Ouvrir Retro EQ » la rouvre à sa place. |

Styles relevés : fenêtre agrandie `0x17CA0000` (`WS_MAXIMIZE` oui, `WS_THICKFRAME` non, `WS_MAXIMIZEBOX` non) ; fenêtre réduite `0x36CA0000` (mêmes absences). Style étendu `0x00040110` partout.

**Mesuré : mini-fenêtre**

- Position : en bas à droite de l'écran principal, rect (2786,1119)-(3416,1344), 630 × 225 px, au-dessus de la barre des tâches. Style étendu `0x08040198` (`WS_EX_NOACTIVATE`, `WS_EX_APPWINDOW`, `WS_EX_TOOLWINDOW`, `WS_EX_TOPMOST`).
- Lisible à 150 % : « DUEL 1 / 12 », compte à rebours, barre des 12 duels, touches F6 à F9, question en orange (`18-mini-question-150pc.jpg`, `06-duel-essai-en-cours-mini.jpg`).
- **Pas de second bouton « Retro EQ » dans la barre des tâches** quand elle s'affiche, pendant le duel d'essai comme pendant un vrai test (barre zoomée : `06-duel-essai-en-cours-mini.jpg`, `17-test-duel1-mini-sans-conflit.jpg`). Le doute TOOLWINDOW/APPWINDOW relevé plus haut est levé : sur ce PC, `WS_EX_TOOLWINDOW` l'emporte.
- Elle ne prend pas le focus quand la question arrive : le Bloc-notes reste au premier plan (`GetForegroundWindow`).
- Ses touches sont affichées, pas cliquables.

**Défauts**

1. **Les boutons agrandir et restaurer de l'appli sont sans effet ; une fois, □ a réduit la fenêtre.**
   - Reproduire : fenêtre normale, cliquer □ (sans effet). Ou agrandir par double-clic sur la barre, puis cliquer ❐ (sans effet). Un clic un peu à droite sur □ peut réduire la fenêtre.
   - Attendu : bascule entre 1280 × 800 et agrandie, par `on_agrandir` (`crates/retro-app/src/fenetre.rs`).
   - Vu : six clics sans effet, un clic qui réduit. Le double-clic sur la barre, qui appelle le même `Appli.agrandir()` (`ui/app.slint`, l. 208), marche.
   - **Hypothèse** (non vérifiée) : la fenêtre garde `WS_CAPTION`, `WS_SYSMENU` et `WS_MINIMIZEBOX`. Windows situe sans doute encore ses propres boutons de titre (réduire, agrandir désactivé, fermer) sous nos `BoutonFenetre` (`ui/app.slint`, l. 237-239) et prend le clic avant Slint. L'agrandir système étant désactivé, le clic ne fait rien ; à la limite de son « réduire », il réduit.
2. **Menu Snap de Windows sur le bouton restaurer quand la fenêtre est agrandie.**
   - Reproduire : agrandir (double-clic sur la barre), laisser la souris 2 s sur ❐.
   - Vu : le menu Snap s'ouvre (`14-menu-snap-sur-bouton-restaurer.jpg`) alors que `WS_MAXIMIZEBOX` et `WS_THICKFRAME` sont absents (style `0x17CA0000`). Choisir une disposition pourrait donner une troisième taille.
   - **Hypothèse** : même cause qu'au défaut 1 (Windows voit un bouton agrandir système à cet endroit). `figer_la_taille` (`fenetre.rs`) retire bien le style, mais pas le test de position de Windows.
3. **Agrandie, la fenêtre recouvre la barre des tâches et y laisse une image figée.**
   - Reproduire : agrandir par double-clic sur la barre ou par glisser jusqu'au haut de l'écran.
   - Vu : rect (-11,-11)-(3451,1451) pour une zone de travail de 3440 × 1368. Les 11 px du haut (barre de titre) et des côtés sortent de l'écran. Dans la bande de la barre des tâches s'affiche un morceau figé de la fenêtre à son ancienne position (texte « Rendre le son d'origine » décalé) et les icônes du centre de la barre sont masquées (`12-agrandie-par-glisser-haut-barre-taches.jpg`, `13-agrandie-bande-barre-taches-zoom.jpg`, `15-agrandie-image-figee-barre-taches.jpg`).
   - **Hypothèse** : sans `WS_THICKFRAME`, Windows agrandit à la taille de l'écran entier plus la bordure invisible habituelle de 11 px, et non à la zone de travail. La partie sous la barre des tâches n'est pas redessinée.
4. Le glisser de la barre jusqu'au haut de l'écran agrandit la fenêtre (taille admise, mais par un chemin que l'appli ne voit pas : `Appli.agrandie` reste faux).
5. **Fermer (×) ne cache pas toujours la fenêtre.**
   - Reproduire : agrandir puis restaurer, réduire puis rouvrir par la barre des tâches, puis cliquer ×.
   - Vu dans ce processus (PID 18004), deux fois de suite : iconic=True, visible=True, bouton toujours dans la barre des tâches (`16-fermer-laisse-bouton-barre-taches.jpg`). Dans un processus neuf (PID 36868), × cache la fenêtre (visible=False, pas de bouton).
   - Fichier : `crates/retro-app/src/pont.rs`, `fermer` (l. 1472), qui appelle `fenetre.hide()`.
   - **Hypothèse** : soit le clic tombe sur la zone « réduire » de Windows comme au défaut 1, soit `hide()` agit mal sur une fenêtre déjà réduite et restaurée une fois.

**Défauts mineurs relevés au passage**

- **Clics absorbés** : environ sept clics sur des boutons (Ouvrir le Diagnostic, Importer un fichier…, Lancer, Démarrer le test, 10 s) n'ont pris qu'au deuxième essai, presque toujours juste après un défilement à la molette ou un changement d'écran. C'est **peut-être dû à l'outil**, qui clique sans bouger la souris avant, ou au clic qui arrête l'inertie du défilement. À vérifier à la main avant d'en faire un ticket.
- **Écran ouvert défilé** : Réglages, Tester et Mes profils s'ouvrent à la position de défilement de l'écran précédent, et non en haut.
- **Icône générique** : le bouton de Retro EQ dans la barre des tâches porte l'icône par défaut de Windows (`06-duel-essai-en-cours-mini.jpg`). L'icône près de l'horloge, elle, est la bonne.
- **Boîte d'import non centrée** : « Importer un fichier… » ouvre la boîte « Ouvrir » en haut à gauche de l'écran, dans Documents, et non sur la fenêtre de l'appli.

**Pas vérifié**

- Win + flèches (aucune touche envoyable).
- Le glisser de la fenêtre contre un bord gauche ou droit, et l'étirement vers l'extérieur (refusés par l'outil).
- La mini-fenêtre au-dessus d'un vrai jeu, et sa lisibilité à 125 %.

### 2026-12-23 : défauts 1, 2, 3 et 5, correction écrite, pas encore revue à l'écran

- **Défauts 1 et 2** (boutons sans effet, menu Snap) : `fenetre/systeme.rs` répond lui-même à `WM_NCHITTEST` que toute la surface est à l'appli. Un test Windows recrée une fenêtre avec les styles relevés ci-dessus et cherche les boutons « réduire » et « agrandir » de Windows sous la barre de titre, avant et après la correction.
- **Défaut 3** (déborde sur la barre des tâches) : la taille agrandie est demandée égale à la zone de travail (`WM_GETMINMAXINFO`), avec un test Windows.
- **Défaut 4** (agrandie par un glisser) : le signe ▢ / ❐ suit maintenant l'état réel de la fenêtre.
- **Défaut 5** (× laisse la fenêtre réduite) : la cause n'est pas prouvée. Si c'était un clic pris par Windows, il est corrigé avec le défaut 1 ; à rejouer sur le PC.
- La mini-fenêtre reçoit la même correction : elle avait les mêmes boutons invisibles.

**À rejouer sur le PC** : la recette de la barre de titre ci-dessus, puis × trois fois de suite après un agrandissement et une réduction ; un second écran si possible.

### 2026-12-23 : revu à l'écran sur le PC (commit 3fc6ddc)

Écran principal 3440 × 1440 à 150 %, compilation de développement, vrais clics simulés, dossiers temporaires.

| Essai | Résultat |
|---|---|
| Agrandir et restaurer | Réussi : 1920 × 1200 → 3440 × 1368 → retour à la même place, signe juste. 16 clics décalés du centre : jamais réduite. |
| Survol de ❐ pendant 4 s | Réussi : pas de menu Snap. |
| Fenêtre agrandie | Réussi : rect (0,0)-(3440,1368), égal à la zone de travail ; barre des tâches intacte. |
| × après agrandir, restaurer, réduire, rouvrir | Réussi quatre fois sur quatre : cachée, jamais réduite. |
| Déplacer par la barre | Réussi, au pixel près. |
| Tirer en haut de l'écran | N'agrandit pas (6 essais), et laisse 44 px de la barre hors de l'écran. La version du 28/11 fait pareil (3 essais), contrairement au relevé du 28/11 : écart inexpliqué. |

Les défauts 1, 2, 3 et 5 sont corrigés. Suite au dernier essai, la fenêtre lâchée trop haut redescend au bord de l'écran (`WM_EXITSIZEMOVE`, avec un test Windows) ; pas encore rejoué sur le PC. Choix d'Alexis : ce geste n'agrandit pas la fenêtre, il garde seulement la barre visible.

Pas testé : second écran, ancrage à gauche et à droite.
