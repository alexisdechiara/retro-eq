# Choisir à la souris, écouter librement, revenir à un test quitté

Status: ready-for-human
Type: task

Retour d'Alexis après son premier essai de la 0.1.0 installée (23/12/2026) : on ne peut choisir qu'avec les touches de fonction ; il veut passer d'une cassette à l'autre comme il veut ; en choisissant celle qui joue déjà, sa durée double ; un test quitté ne se retrouve pas dans l'onglet Tester.

## Causes

- Les réponses à la souris n'apparaissaient qu'à la fin des six passages, et les cassettes n'étaient pas cliquables.
- Durée doublée, deux causes trouvées dans le code : le tirage pouvait donner deux passages de suite au même côté, donc le compte à rebours repartait sans bascule ; et F6 pendant l'écoute comptait comme une réponse, ce qui lançait aussitôt le duel suivant, parfois du même côté.
- La grande carte de Tester ne savait pas qu'un test existait.

## Ce qui change

- Un clic sur une cassette la fait jouer. Passer à l'autre arrête la bascule automatique pour ce duel et pose la question. Cliquer sur celle qui joue ne change rien. Maintenir F6 ou F8 fait la même chose.
- A et B alternent toujours ; seul le premier côté est tiré au hasard. L'orientation (qui est la référence) reste tirée au hasard : le test reste à l'aveugle.
- Les trois réponses sont visibles pendant tout le duel, actives dès que A et B ont été entendues. Une réponse trop tôt est refusée, et l'écran dit pourquoi. Une réponse acceptée est confirmée un court instant.
- La grande carte de Tester montre le test en cours ou en pause, avec « Reprendre le test » ou « Revenir au test », et « Arrêter le test ».

## À vérifier sur le PC, au casque

- Cliquer plusieurs fois d'une cassette à l'autre : le son change à chaque fois.
- Un duel entier sans rien toucher : le son bascule à chaque passage.
- Quitter un test, revenir par Tester, reprendre.
