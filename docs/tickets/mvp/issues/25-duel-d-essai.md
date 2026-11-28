# Duel d'essai au premier lancement

Status: resolved
Type: task

PRODUCT.md : « Premier lancement avec autotest, puis duel d'essai (différence énorme, vérifie de bout en bout que le son change). »

Absent du code. Après l'autotest du premier lancement, proposer un duel unique entre la référence et une variante très marquée, avec les mêmes touches que les vrais duels. Il ne crée aucune version et n'entre dans aucun résultat. Une réponse « Pareil » indique que le son ne change pas : renvoyer vers le Diagnostic. La vérification à l'oreille sur le PC reste à faire par Alexis.

## Comments

- **Domaine** (`retro-core/src/essai.rs`) : le duel d'essai prend la forme d'un mode existant, « profil contre profil » avec un seul duel, l'« autre profil » étant la référence plus une cloche de +6 dB sur la zone Graves (`variante`, préampli de la référence gardé ; A et B mis au même volume perçu comme dans tout duel). Ce mode n'ajoute jamais de duel de vérification : l'essai se termine dès la réponse. `BilanEssai::depuis` traduit la réponse : graves reconnues, différence entendue sans les reconnaître, « Pareil », ou passé.
- **Même machine à états** que les vrais duels (`Deroulement`) et mêmes chemins du contrôleur (`tic`, `repondre`, `mettre_en_pause`, `arreter_test`, `avant_de_quitter`) : référence remise à la pause, à la fin, à l'abandon et en quittant ; mêmes touches F6 à F9 (réécoute comprise), mini-fenêtre, pause pendant les appels.
- **Pas de journal** pour l'essai (`TestEnCours::journal` vaut `None`) : sinon il serait repris au démarrage suivant et lu par le plan des vrais tests. Après un arrêt brutal, `etat-moteur.json` (qui ne contient jamais une variante) remet la référence ; rien n'est repris, l'essai dure une minute. À la fin : aucune version, le dernier résultat ne bouge pas, seul le bilan est gardé pour la session.
- **Question posée** : « Laquelle a plus de graves ? » (et non « Laquelle préfères-tu ? »), sur l'écran d'essai et dans la mini-fenêtre. Le côté des graves est révélé dans le bilan : l'essai ne compte pas.
- **Passages de 10 s** (le minimum) quel que soit le réglage : six passages et la question tiennent en une minute.
- **Écran** : nouvel écran `essai`, ouvert par « Continuer » du premier lancement (après l'accord pour écrire dans Equalizer APO). Plus simple que la maquette `00b-duel-d-essai.png` : pas de frise des trois étapes ni de carte « Ce que l'essai vérifie » (l'appli ne sait pas encore vérifier elle-même les touches et la mini-fenêtre). Un bandeau selon l'état (prêt / écoute / question / pause / bilan), les deux platines, les touches. « Passer l'essai » mène à l'accueil. Bilan : « Continuer » et « Refaire l'essai » ; si aucune différence n'est entendue, « Ouvrir le Diagnostic » passe en bouton principal, avec « Continuer quand même ».
- L'essai n'est proposé qu'au premier lancement (pas d'entrée depuis Réglages ou Diagnostic) : à ajouter si Alexis veut pouvoir le refaire plus tard.
- Ajout au glossaire : « Duel d'essai ».
- Tests : `retro-core/src/essai.rs` (4 tests, dont la fin dès la réponse sur la référence), `controleur/tests/debut.rs` (11 tests « essai » : touches, pas de version ni de résultat ni de journal, pause, arrêt, quitter, arrêt brutal, dernier résultat intact, Ctrl+Alt+Entrée, refus sans accord ou pendant un vrai test), `clics_tests.rs` (3 tests), `textes/debut.rs`.
- Captures : `RETRO_EQ_DEMO_ESSAI=pret|question|reconnue|confondue|pareil scripts/capture.sh essai …` ; `RETRO_EQ_DEMO_ESSAI=question scripts/capture.sh mini …`.
- **À faire par Alexis sur le PC, casque sur les oreilles** : entendre nettement la différence de graves de l'essai (sur de la musique et dans un jeu), vérifier qu’aucun clic n’accompagne la bascule vers la version aux graves (la saturation est évitée par `egaliser_volumes`, qui baisse les deux côtés), que la référence revient bien à la réponse, à la pause (F9) et en quittant, et qu'une réponse « Pareil » renvoie au Diagnostic.

### 2026-11-28 : essais à l'écran pilotés à distance (personne n'a écouté ni regardé sur place)

**Conditions**

- `target\release\retro-eq.exe` déjà compilé, premier lancement sur le PC d'Alexis (`moteur_autorise: false` au départ). Sortie « Casque (INZONE H9 II - Game) », Equalizer APO 1.4.2.
- Bruit blanc en boucle, à faible niveau (environ −56 dB capté ; volume Windows non touché).
- Une veille relisait `retro-eq.txt` et `config.txt` toutes les 150 ms et notait chaque changement avec l'heure.
- Aucune frappe clavier n'a pu être envoyée (voir ticket 17) : F6 à F9 remplacés par les boutons de la fenêtre.
- Captures dans le scratchpad de la session (hors dépôt), dossier `ecran\`.

**Mesuré**

- « Continuer » du premier lancement (14:19:49) branche le moteur, puis ouvre l'écran « Un duel pour t'entraîner » (`05-duel-essai-pret.jpg`). `config.txt` = `# [retro-eq] Include: peace.txt` + `Include: retro-eq.txt`. `retro-eq.txt` = `Preamp: 0.00 dB`, sans filtre (le profil plat de Retro EQ remplace donc le réglage Peace dès l'accord).
- Contenu exact des deux côtés pendant les passages :
  - variante : `Preamp: -6.00 dB` + `Filter 1: ON PK Fc 122.47448713915891 Hz Gain 6.00 dB Q 0.645` ;
  - référence : `Preamp: -4.82 dB` au premier essai, `Preamp: -5.95 dB` au second, sans filtre.
  - C'est une **cloche (PK) de +6 dB centrée à 122 Hz**, pas un plateau. Le texte de l'écran (« 6 dB de graves en plus ») reste juste.
- Bascules du premier essai : 14:20:30.530 (variante, côté B), 40.445 (réf.), 50.515 (var.), 21:00.559 (réf.), 21:20.560 (var.), soit 10 s à quelques millisecondes près. Quand deux passages du même côté se suivent, le fichier n'est pas réécrit. Mini-fenêtre « DUEL D'ESSAI » affichée dès le début (`06-duel-essai-en-cours-mini.jpg`).
- **Pendant la question, le dernier côté joué reste actif** : dans les deux essais c'était la variante (+6 dB à 122 Hz), de 14:21:20 jusqu'à la réponse (`07-duel-essai-question.jpg`).
- « Mettre en pause » pendant la question (à la place de F9) : `Preamp: 0.00 dB` écrit à 14:22:14.188, environ 1 s après le clic. Bandeau « Essai en pause · Ta référence est remise », mini-fenêtre cachée (`08-duel-essai-pause.jpg`). « Reprendre » relance le duel depuis son premier passage, avec un nouveau tirage.
- Réponse « Pareil » (clic) à 14:23:53 : `Preamp: 0.00 dB` écrit à 14:23:53.840, la référence revient. Bilan « Aucune différence entendue · La version aux graves était B ; tu as répondu « Pareil » », avec « Ouvrir le Diagnostic » en bouton principal, puis « Refaire l'essai » et « Continuer quand même » (`10-essai-bilan-pareil.jpg`). « Ouvrir le Diagnostic » mène bien au Diagnostic.
- Les touches F6 à F9 de la mini-fenêtre ne sont pas cliquables (`09-mini-touches-non-cliquables.jpg`).
- **Aucune entrée pour relancer l'essai** ailleurs que le bouton « Refaire l'essai » de l'écran de bilan : rien dans le Diagnostic (`11-diagnostic-sans-relance-essai.jpg`), rien dans Réglages (section Aide : Diagnostic, À propos), rien dans Tester.

**Déduit**

- La référence perd de 4,8 à 6 dB de préampli pendant l'essai : la compensation de volume baisse les deux côtés, comme prévu par `egaliser_volumes`. L'écart entre les deux essais (−4,82 puis −5,95 dB) vient de la compensation calculée sur ce qui joue.

**Pas vérifié**

- La différence entendue, et un éventuel clic, à l'oreille.
- F6 à F9 pendant l'essai (aucune touche envoyable) ; une réponse juste (B) et son bilan « graves reconnues ».
- La référence remise en quittant pendant l'essai.
