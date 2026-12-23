# Sur une musique, Échantillons ciblés, Parcours complet

Status: ready-for-human
Type: task

Suite du ticket 35 : les trois tests où Retro EQ joue lui-même le son (ADR-0011).

## Ce qui est fait

- **Sur une musique** : un fichier MP3, M4A, FLAC ou WAV de 15 minutes au plus. Un passage de 10 secondes à 2 minutes tourne en boucle ; l'appli propose le plus riche. La bascule suit la boucle, ou 10 s, ou 20 s.
- **Échantillons ciblés** : 14 sons, deux par zone. Six duels, tous sur la zone du son choisi.
- **Parcours complet** : sept étapes de trois duels, une par zone, chacune avec son échantillon. On peut passer une étape.
- Le passage repart du début à chaque duel. La pause arrête aussi le son.
- L'égalisation du volume s'appuie sur le spectre du son joué, connu d'avance.
- L'appli au premier plan n'est pas enregistrée pour ces tests, puisqu'elle ne joue pas le son.

## Écarts voulus avec la maquette

- Pas de « Déjà trouvé » par étape : l'afficher casserait l'aveugle.
- Pas de glisser-déposer, de dossier ni d'historique de morceaux.
- Pas de bascule « Moi-même » : cliquer sur une cassette arrête déjà la bascule automatique.
- OGG n'est pas proposé : Windows ne garantit pas de savoir le lire.
- Le morceau choisi n'est pas retenu après un redémarrage, sauf pour un test interrompu.

## À vérifier sur le PC, au casque

- Lire un MP3, un M4A, un FLAC et un WAV.
- Écouter les 14 échantillons : ils sont fabriqués par le calcul et personne ne les a encore écoutés. Sont-ils reconnaissables et agréables ?
- La boucle et le passage de A à B ne font ni clic ni saut de volume.
- Changer de sortie audio pendant la lecture : le son reprend.
