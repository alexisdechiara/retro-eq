# Essayer la fermeture de Peace sur le PC

Status: ready-for-human
Type: task

## Ce qui est fait

- Au démarrage, puis toutes les 2 secondes, Retro EQ regarde si Peace, FxSound ou SteelSeries Sonar est ouvert, et si `config.txt` applique encore notre profil.
- Peace : la question propose de le fermer. Fermeture normale d'abord ; « Forcer la fermeture » n'apparaît qu'après 4 secondes sans effet. Notre profil est remis une fois Peace parti.
- FxSound et Sonar : on prévient, sans les fermer. Le son passe par leur sortie virtuelle, les arrêter pourrait le couper.
- Une appli inconnue qui réécrit `config.txt` : « Remettre mon profil ».
- « Ne plus demander » vaut pour une appli ; Réglages › Diagnostic permet de revenir dessus.

Tout est testé avec des applis simulées. La vraie liste des programmes et la fermeture d'une fenêtre ne se vérifient que sous Windows.

## À vérifier avec le vrai Peace

Sauvegarder d'abord `config.txt` et les fichiers `.peace`.

1. Peace ouvert, lancer Retro EQ : la question arrive, « Fermer Peace » le ferme, et le profil de Retro EQ est actif.
2. Pareil avec Peace réduit près de l'horloge. Il a pu ne pas se fermer : « Forcer la fermeture » doit alors marcher.
3. Peace lancé en administrateur : Windows refuse, Retro EQ le dit au lieu de rester bloqué.
4. Retro EQ ouvert, lancer Peace et changer son réglage sans répondre à la question : elle devient « Peace a remplacé ton profil ».
5. Les deux lancés avec Windows, Retro EQ sans fenêtre : la fenêtre revient pour poser la question.
6. « Pas maintenant » : plus de question tant que Peace reste ouvert, même s'il remplace le profil. Fermé puis rouvert, elle revient.
7. « Ne plus demander », puis le bouton de Réglages › Diagnostic.
