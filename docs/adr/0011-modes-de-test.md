# Trois modes en v1, tous sur ce qui joue sur le PC

Un mode décrit une façon de mener un test : d'où vient le son, et quel est le plan de duels. La v1 livre les trois modes qui écoutent ce qui joue sur le PC, parce qu'ils partagent toute la mécanique : **Duels en jeu** (Rapide, 12 duels, ou Précis, 30 duels), **Une seule zone**, et **Profil contre profil**. Les modes qui demandent un lecteur audio dans l'appli (Sur une musique, Parcours complet, Échantillons ciblés) et les modes de vérification (ABX, test d'audition) viennent après : il faut décoder, boucler, caler la bascule sur la boucle, et régler les droits des échantillons préparés.

Un mode est une donnée (source du son + plan de duels) : en ajouter un ne change pas le déroulement d'un test.

## Conséquence

La maquette marque « Parcours complet » comme recommandé pour commencer. En v1, cette place revient à « Duels en jeu », et les cassettes des autres modes sont affichées avec la mention « Bientôt ».

## Note du 23/12/2026 : quatre modes de plus avant la première version publiée

Après son premier essai, Alexis a choisi d'ajouter avant la 0.1.0 le Test à l'aveugle (ABX), Sur une musique, Échantillons ciblés et Parcours complet. Seul le test d'audition garde la mention « Bientôt ». Les raisons d'attendre sont levées ainsi :

- **Décoder** : Media Foundation, livré avec Windows, plutôt qu'une bibliothèque de plus.
- **Droits des échantillons** : aucun enregistrement n'est distribué. Les sons sont fabriqués par le programme.
- **Boucler et caler la bascule** : le lecteur boucle sur un passage, et l'intervalle de bascule peut être la durée de ce passage.

## Note du 24/12/2026 : le pavé et le tournoi

Deux façons de plus de trouver un point de départ : le pavé (ADR-0018) et le tournoi (ADR-0019).
