# Une interface allégée : moins de cadres, moins de choses à la fois

Alexis trouvait l'appli lourde visuellement (23/12/2026). Presque tout était dans une carte avec bord et ombre, les titres et étiquettes étaient en capitales espacées, et chaque écran montrait en même temps toutes ses actions et toutes ses explications.

Décision : l'option B de trois maquettes, construite par Claude pendant l'absence d'Alexis, puis fusionnée par lui. Pour l'écran de duel, il a préféré l'option C (ADR-0017). L'univers « Station Pilleur » reste (couleurs, Antonio, cassettes), avec ces règles :

- **Un bord veut dire quelque chose** : choisi, en lecture (couleur du côté) ou en alerte. Une carte n'a sinon ni bord ni ombre.
- **Un seul élément en relief par écran** : le bouton principal. Les touches de clavier sont un simple contour.
- **Capitales : le titre de la page et les noms propres à l'univers** (cassette, versions A et B). Les titres de section et les étiquettes sont en minuscules.
- **Une action rare est discrète** (`GenreBouton.discret`), une information rare est repliée (`Depliant`).
- **Ce qui prévient reste visible** : alertes, écarts de volume, duels de contrôle, touches prises par une autre appli ne sont jamais repliés.
- **Une information n'est écrite qu'une fois par écran.**

Sur les écrans : Tester ne dessine que la cassette du lecteur, les autres sont des tranches rangées par groupe ; les Réglages montrent une partie à la fois ; Nouveau test n'affiche plus les platines au repos.

## Options écartées

- **A, même contenu sans les cadres** : seulement `theme.slint`, `composants.slint` et `app.slint`. La plus simple, mais les écrans restent longs. C'est le premier commit de la PR : on y revient en annulant les suivants.
- **C, un seul geste par écran** (courbe pleine largeur, carrousel de cassettes, deux grandes cassettes en duel) : la plus légère à l'œil, mais on ne compare plus les tests d'un coup d'œil et tous les écrans sont à refaire.
