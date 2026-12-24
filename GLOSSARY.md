# Retro EQ

Le vocabulaire du produit : comment on compare deux réglages d'égaliseur à l'oreille, et ce qu'on garde du résultat.

## Langage

### Comparer

**Passage** :
Une période d'écoute continue pendant laquelle une seule des deux versions comparées est active.
_À éviter_ : tour, écoute, séquence

**Duel** :
La comparaison de deux versions, A et B, faite de 3 passages de chacune et close par une réponse.
_À éviter_ : comparaison, manche, round, essai (qui désigne un placement du point sur le pavé)

**Duel de contrôle** :
Un duel dont les deux versions sont identiques, glissé dans un test pour mesurer la part de hasard dans les réponses.
_À éviter_ : duel témoin, duel piège

**Duel d'essai** :
Un duel unique joué au premier lancement, référence contre une variante très marquée (6 dB de graves en plus), pour vérifier que le son change vraiment. Il ne crée aucune version et n'entre dans aucun résultat.
_À éviter_ : duel de test, entraînement

**Réponse** :
Le choix donné à la fin d'un duel : A, Pareil ou B.
_À éviter_ : vote, avis, résultat

**Test** :
Une série de duels qui part d'une référence et aboutit à une nouvelle version d'un profil.
_À éviter_ : session, campagne

**Pavé** :
L'écran où l'on place un point à l'oreille, graves de gauche à droite et aigus de bas en haut. Il aboutit à une version, sans duel.
_À éviter_ : joystick, matrice, test du pavé

**Tournoi** :
Un test de sept duels où huit signatures s'éliminent jusqu'à la finale.
_À éviter_ : championnat, bracket

**Signature** :
Un caractère de son du tournoi (chaud, clair, en V…), fait de plusieurs filtres ajoutés à la référence.
_À éviter_ : preset, style, courbe

**Référence** :
La version active avant le test, celle qu'on retrouve toujours quand le test s'arrête, quelle qu'en soit la raison.
_À éviter_ : preset d'origine, base, original

**Variante** :
Une version candidate fabriquée à partir de la référence pour lui être opposée dans un duel.
_À éviter_ : candidat, proposition, mutation

**Zone** :
Une plage de fréquences nommée du spectre, par exemple « Graves · 60–250 Hz ». Une variante ne diffère de la référence que dans une zone (au tournoi, ce sont des signatures).
_À éviter_ : bande (qui désigne un fader de l'égaliseur), région, plage

**Bande** :
Un des 10 réglages de l'égaliseur, repéré par sa fréquence centrale. Une zone peut couvrir plusieurs bandes.
_À éviter_ : zone, fader (qui est sa représentation à l'écran), filtre

**Confiance** :
Le niveau de certitude d'un résultat, d'après le risque qu'il soit dû au hasard : Indice, Probable ou Sûr.
_À éviter_ : score, fiabilité, certitude

### Garder

**Profil** :
Un réglage d'égaliseur nommé que l'utilisateur garde et peut activer.
_À éviter_ : preset (pour ce qui est gardé dans Retro EQ), configuration, réglage

**Version** :
Un état figé d'un profil. Chaque test en crée une nouvelle ; aucune n'est supprimée.
_À éviter_ : révision, sauvegarde, archive

**Archives** :
Les profils sortis de la liste mais gardés sans limite de temps, avec leurs versions et leurs tests.
_À éviter_ : historique, profils masqués

**Corbeille** :
Les profils archivés que l'utilisateur ne veut plus ; ils sont effacés au bout de 30 jours.
_À éviter_ : suppression, poubelle

### Répondre

**Jeu de touches** :
Les cinq touches qui servent à répondre pendant un test, choisies ensemble.
_À éviter_ : profil de touches, mapping, keymap

### Faire sonner

**Sortie audio** :
Un périphérique de lecture vu par Windows, sur lequel le son peut être égalisé.
_À éviter_ : périphérique, device, endpoint, casque (quand on parle de la sortie)

**Moteur** :
Ce qui applique réellement une version au son d'une sortie audio.
_À éviter_ : backend, driver, pilote

## Ambiguïtés à lever

- « Version » désigne à la fois un état d'un profil et, dans « version A » et « version B », les deux côtés d'un duel. À trancher : garder le même mot, ou nommer autrement les deux côtés d'un duel.
- Les différentes façons de mener un test (duels en jeu, parcours complet, sur une musique, une seule zone, preset contre preset…) n'ont pas encore de nom. Candidat : « mode ». La maquette les montre comme des cassettes.
- « Preset » revient dans `PRODUCT.md` (presets de départ, presets Peace) à côté de « profil ». À trancher : un preset est-il un profil comme un autre, ou un point de départ en lecture seule ?
