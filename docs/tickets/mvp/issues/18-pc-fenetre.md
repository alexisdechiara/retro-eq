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
