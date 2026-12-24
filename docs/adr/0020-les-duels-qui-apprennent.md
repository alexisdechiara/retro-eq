# Duels en jeu : chaque réponse choisit le duel suivant

Le plan d'un test était tiré d'avance : chaque couple (zone, sens) joué deux fois, quoi qu'on réponde. On dépensait donc un second duel pour des changements déjà rejetés. Désormais, dans « Duels en jeu » et « Sur une musique », le sujet d'un duel de zone est choisi au moment où il commence, d'après les réponses déjà données.

Dans l'ordre :

1. confirmer un changement qui a gagné, jusqu'à 3 victoires ;
2. essayer l'inverse d'un changement rejeté ;
3. essayer un couple jamais joué, dans l'ordre de priorité du test (indices du test d'avant, puis les moins récents) ;
4. rejouer un couple jugé « Pareil » une seule fois.

Un couple est abandonné à la première défaite ou au deuxième « Pareil ». Le même couple ne revient pas deux fois de suite, sauf s'il ne reste que lui. Les duels de contrôle gardent leur place.

- **La référence reste fixe pendant tout le test** (ADR-0004) : seul l'ordre des questions change, pas ce à quoi on compare.
- **Ce qui fait changer une zone ne bouge pas** (ADR-0005) : deux victoires, aucune défaite.
- **Le test peut finir plus tôt** : quand il ne reste rien à demander et qu'au moins deux contrôles ont été répondus. Sinon la fin du test ne serait qu'une suite de duels identiques. Le journal le note (`PlanEcourte`), et « Annuler » rend les duels retirés.
- **Le pas d'une zone ne se réduit qu'après deux réponses** : un test couvre maintenant plus de couples, souvent une seule fois, et un « Pareil » isolé ne dit pas que la zone est réglée.

## Pourquoi cette règle

Simulation d'un test, avec un auditeur sincère mais imparfait, et avec quelqu'un qui répond au hasard. « Trouvé » est le nombre de zones utiles retenues par test ; « hasard » est la part des tests au hasard qui modifient le profil.

| Règle | Rapide : trouvé | Rapide : hasard | Précis : trouvé | Précis : hasard |
|---|---|---|---|---|
| Plan fixe (avant) | 0,21 | 5 % | 0,94 | 14 % |
| **Règle retenue, 3 victoires** | **0,31** | **5 %** | **1,42** | **16 %** |
| Même règle, 2 victoires | 0,35 | 7 % | | |
| Calcul bayésien, 3 victoires | 0,34 | 5 % | 1,52 | 17 % |

La règle retenue trouve environ une fois et demie plus de changements utiles, pour presque le même risque. Le calcul bayésien fait à peine mieux et ne s'explique pas en une phrase. Ces chiffres viennent d'un auditeur simulé, pas de vraies oreilles.
