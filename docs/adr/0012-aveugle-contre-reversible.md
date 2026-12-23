# Rester à l'aveugle sans laisser une variante active

Deux règles du produit se contredisent. « La variante ne reste jamais active » poussait à remettre la référence dès qu'on n'écoute plus : après le 6ᵉ passage, au relâchement de F6 ou F8, à chaque pause. Mais la référence s'entend : si le son ne change pas quand la question arrive, le dernier passage était la référence ; s'il change, c'était la variante. Le test n'était donc plus à l'aveugle (relevé par la relecture du code).

Décision : pendant un duel, on ne repasse jamais par la référence.

- Après le 6ᵉ passage, le dernier côté entendu reste en place pendant la question. Maintenir F6 ou F8 fait entendre A ou B ; au relâchement, ce côté reste.
- Sans réponse au bout de 2 minutes, le test se met en pause tout seul : la référence est remise.
- Toute pause en cours de duel (manuelle, appel, « plus tard », délai dépassé) remet la référence, ce qui peut trahir un côté. Le duel est donc rejoué avec un nouveau tirage : qui est A, qui est B, et l'ordre des passages. Ce qu'on a pu deviner ne sert plus.
- En dehors d'un duel en cours (pause, fin, abandon, démarrage de l'appli), la référence est toujours active.

## Conséquences

- Une variante peut rester active au plus 2 minutes sans que rien ne se passe, au lieu de jamais. Après un plantage, la référence est remise au démarrage suivant (ADR-0007).
- Le nouveau tirage d'un duel rejoué est écrit dans le journal, pour que la reprise après un arrêt brutal retrouve le même test.
- Le journal affiché pendant le test (écran Duels) est aveugle lui aussi : chaque duel jugé n'y montre que « réponse enregistrée » et la réponse donnée (A, Pareil ou B). Montrer la zone, ou qui jouait la référence, pour tous les duels sauf les contrôles, laissait repérer les contrôles par élimination. Le détail complet (zone, référence, contrôle) n'apparaît qu'une fois le test fini.
- Depuis le ticket 34, l'utilisateur peut choisir le côté qu'il écoute à tout moment d'un duel (platine cliquée, F6 ou F8 maintenue). Demander l'autre côté arrête la bascule automatique pour ce duel et pose la question. L'aveugle tient toujours : on passe de A à B, jamais par la référence. Le délai de 2 minutes court à partir du dernier choix.
