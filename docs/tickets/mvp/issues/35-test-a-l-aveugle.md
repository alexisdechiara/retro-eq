# Test à l'aveugle (ABX)

Status: ready-for-human
Type: task

Alexis a choisi le 23/12/2026 d'ajouter les quatre tests manquants avant de publier la 0.1.0 (ADR-0011). Celui-ci vérifie qu'on entend vraiment une différence : X est A ou B, tiré au hasard à chaque essai, et il faut dire lequel.

## Ce qui est fait

- `retro-core::abx` : 10 essais par changement, réponse possible après avoir entendu A, B et X, score montré seulement à la fin. Pause, appel et deux minutes sans réponse remettent la courbe du jour.
- À vérifier, au choix : tous les changements du dernier test, un seul d'entre eux, ou le profil actif contre le son sans égaliseur.
- « Entendu » à partir de 8 bonnes réponses sur 10 : en répondant au hasard, on y arrive moins de 6 fois sur 100.
- À la fin, l'appli propose d'activer la nouvelle version, de garder seulement ce qui s'entend (nouvelle version du profil) ou de garder la référence.
- Touches : F6 et F8 répondent, maintenues elles font écouter A ou B ; F7 fait écouter X ; F9 met en pause ; F10 annule la dernière réponse.
- Rien n'est écrit au journal : après un arrêt brutal, la courbe du jour revient et la vérification est à refaire.

## À vérifier sur le PC, au casque

- Passer de A à B puis X : aucun clic ni saut de volume ne doit trahir X.
- Répondre depuis un jeu, avec la mini-fenêtre.
