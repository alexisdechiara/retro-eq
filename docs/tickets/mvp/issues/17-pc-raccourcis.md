# Sur le PC : raccourcis en plein écran fenêtré puis exclusif

Status: ready-for-human
Type: prototype
Blocked by: 10

F6 à F10 reçus pendant un jeu, dans les deux modes. Vérifier le bip en plein écran exclusif.

## Comments

### 2026-11-28 : essais à l'écran pilotés à distance (personne n'a écouté ni regardé sur place)

**Conditions**

- `target\release\retro-eq.exe` déjà compilé, lancé tel quel sur le PC d'Alexis (Windows 11, écran principal 3440 × 1440 à 150 %). Sortie « Casque (INZONE H9 II - Game) ».
- Pilotage par l'outil de contrôle d'écran de Claude (captures, clics). **Aucune frappe clavier n'a pu être envoyée** : l'outil a interrompu chaque touche, chaque maintien et chaque série d'actions (« user interrupt »). Une lecture de `GetAsyncKeyState` montrait qu'aucune touche n'était enfoncée.
- Un test « Duels en jeu » à 10 s a tourné, avec le Bloc-notes (onglet vide) au premier plan. Les réponses ont été données par clic dans la fenêtre.
- Captures dans le scratchpad de la session (hors dépôt), dossier `ecran\`.

**Mesuré**

- Quand la question arrive, la mini-fenêtre ne prend pas le focus. Pendant le duel 1, avec le Bloc-notes au premier plan, `GetForegroundWindow` rendait encore le Bloc-notes au moment de « Laquelle préfères-tu ? ». La mini-fenêtre, déjà affichée depuis le début du duel, ne lui a pas pris le premier plan (`18-mini-question-150pc.jpg`).
- Les touches F6, F7, F8 et F9 de la mini-fenêtre sont affichées, pas cliquables : un clic sur « F7 Pareil » pendant la question du duel d'essai n'a rien fait (`09-mini-touches-non-cliquables.jpg`).
- Au premier duel, aucune annonce de touche morte (voir ticket 30).

**Pas vérifié (reste entièrement à faire par Alexis)**

- F6 à F10 depuis une autre appli (Bloc-notes, puis un jeu en plein écran fenêtré et en exclusif) : réponse prise ou non, et effet de la touche dans l'appli au premier plan.
- Maintien de F6 ou de F8 (réécoute) : est-ce que `retro-eq.txt` change pendant le maintien ?
- F10 (annuler), F9 (plus tard) pendant un vrai test, Ctrl+Alt+Entrée pour lancer un test, Ctrl+Alt+0 à 4.
- Le bip de confirmation, inaudible à distance.
