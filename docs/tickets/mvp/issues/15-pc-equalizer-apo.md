# Sur le PC : délai, clic et droits d'écriture d'Equalizer APO

Status: ready-for-human
Type: prototype
Blocked by: 02

Sauvegarder config.txt avant, le rendre après. Mesurer le délai entre l'écriture et le changement audible, écouter s'il y a un clic à la bascule, essayer le fondu par paliers, vérifier que le dossier config est inscriptible sans droits d'administrateur et qu'un remplacement par renommage est bien rechargé.

À vérifier aussi (relevé par la relecture) : nos plateaux (`LSC` et `HSC` écrits avec un `Q`) donnent-ils dans Equalizer APO la même courbe que celle que `retro-dsp` calcule ? La documentation d'Equalizer APO ne donne pas la formule. Méthode : activer un plateau bas de +6 dB à 100 Hz, Q 0,71, ouvrir le graphique de l'éditeur d'Equalizer APO et comparer à la courbe affichée par Retro EQ. Si elles diffèrent, les variantes des zones Sub-graves et Air ne sonnent pas comme l'appli le croit.

## Comments

### 2026-11-28 : mesures machine avec `sonde_apo` (personne n'a écouté)

**Conditions**

- Sortie audio par défaut (console, multimédia et communications) : « Casque (INZONE H9 II - Game) », `{057d83ca-b1b8-4ad6-9764-0987aeffae6c}`. C'est la seule sortie audio sous `HKLM\SOFTWARE\EqualizerAPO\Child APOs`, donc la seule où Equalizer APO est installé (Equalizer APO 1.4.2). Volume Windows à 0,20, non muet ; aucun réglage Windows touché.
- Sons fabriqués par `sonde_apo wav` (48 kHz, 16 bits, stéréo), joués en boucle par `System.Media.SoundPlayer` : bruit blanc à environ −20 dBFS efficaces, sinus 1 kHz à −20 dBFS, et `multi` (un sinus à chacune des 26 fréquences de `reponse`).
- Sonde : `crates/retro-engine/examples/sonde_apo.rs`, compilée en `--release`. `delai`, `fondu` et `reponse` ont tourné au commit `c2f5318`. Les mesures de clic ont tourné avec la version corrigée qui ajoute `clic-filtre`, pas encore commitée au moment des mesures.
- Peace fermé, ni éditeur d'Equalizer APO ni `retro-eq.exe` lancés ; ces processus ont été revérifiés avant chaque commande.
- `config.txt` d'origine : une seule ligne, `Include: peace.txt`. Il a été copié avant les mesures. Après chaque commande, son SHA-256 (`AC45311B…2FBF9E`) et celui de `peace.txt` (`49E27916…1EF08B6`) étaient inchangés, et il ne restait ni `retro-eq.txt` ni `config.txt.avant-retro-eq`. Le fichier `config.txt.avant-retro-eq.1` (25/11) existait déjà avant ces mesures et n'a pas bougé.
- La sonde tournait sans droits d'administrateur.

**Mesuré : droits d'écriture et renommage**

- Le moteur a écrit `retro-eq.txt`, `config.txt` et `config.txt.avant-retro-eq` dans `C:\Program Files\EqualizerAPO\config` sans droits d'administrateur. Aucune écriture n'a été refusée.
- Toutes les écritures passent par `ecrire_atomique` (fichier temporaire `*.tmp` puis `fs::rename` par-dessus, vérifié dans `equalizer_apo.rs`). Toutes les bascules ont été captées (48 sur 48 au total, aucun « AUCUN changement capté »). Le remplacement par renommage est donc bien rechargé par Equalizer APO.
- `config.txt` lu pendant une mesure `delai`, contenu exact :

  ```
  # [retro-eq] Include: peace.txt
  Include: retro-eq.txt
  ```

  La ligne d'origine est mise en commentaire avec le préfixe : la courbe de Peace ne s'ajoute pas à la nôtre pendant les mesures. Le dossier contenait alors `config.txt.avant-retro-eq`, `config.txt.avant-retro-eq.1` et `retro-eq.txt`. Après `retirer`, `config.txt` est revenu à l'octet près.

**Mesuré : délai (`delai`, bruit, préampli 0 ↔ −12 dB, 8 bascules par passe)**

| Passe | Écriture (1re / suivantes) | Délai min | médian | max | Niveaux 0 / −12 dB |
|---|---|---|---|---|---|
| 1 (`SONDE_DETAIL=1`) | 5 ms / 1 ms | 38 ms | 39 ms | 39 ms | −56,4 / −68,4 dB |
| 2 | 1 ms / 1 ms | 39 ms | 39 ms | 39 ms | −56,4 / −68,3 à −68,4 dB |

Détail de la passe 1 (ms après le début de l'écriture : dB), début de chaque bascule :

```
vers −12 dB : 18:-57 38:-68 58:-68 78:-68 …
vers   0 dB : 19:-64 39:-57 59:-56 79:-56 …
```

Le délai se lit avec la précision d'un bloc capté (20 ms) et il inclut la latence de la capture. Le changement est donc capté dans le 1er ou le 2e bloc après l'écriture, soit moins de 40 ms en tout. La dispersion entre bascules et entre passes est nulle à cette précision.

**Mesuré : clic sur le préampli et sur des filtres (`clic`, `clic-filtre`, sinus 1 kHz, 10 bascules par cas, 5 dans chaque sens)**

L'appli n'utilise aucun fondu : `main.rs` construit `EqualizerApo::nouveau` sans `avec_fondu`, donc 0 palier. C'est le réglage mesuré en premier.

Première version de la sonde, abandonnée : elle comparait chaque bascule à une fenêtre témoin prise au niveau d'arrivée. Elle donnait 4,0 × vers −12 dB et 1,0 × vers 0 dB, avec ou sans fondu. 4,0 vaut exactement 10^(12/20) : c'était l'écart de niveau entre les deux courbes, pas un clic.

La sonde corrigée mesure le saut ordinaire (pire saut sur trois fenêtres de 400 ms) en régime établi pour **chacune** des deux courbes, avant les bascules. Elle compare ensuite le pire saut des 400 ms qui suivent chaque bascule au plus grand des deux. Un rapport ≈ 1 veut donc dire « pas de cassure » dans les deux sens.

Les courbes exactes, telles qu'écrites dans `retro-eq.txt` :

- **préampli** : `Preamp: 0.00 dB` ↔ `Preamp: -12.00 dB`.
- **cloche** : `PK Fc 1000 Hz Gain 0.00 dB Q 1.410` ↔ la même à `Gain 6.00 dB`. Le niveau du sinus change de 6 dB.
- **plateau** : `LSC Fc 100 Hz Gain 0.00 dB Q 0.710` ↔ la même à `Gain 6.00 dB`. Le niveau à 1 kHz ne bouge presque pas, donc tout saut serait un pur transitoire.
- **duel** : une paire A/B réaliste.
  - Référence : `Preamp -2.50 dB` + `PK 62 Hz +2 Q 1.41`, `PK 250 Hz −2 Q 1.41`, `PK 4000 Hz +2.5 Q 1.41`.
  - Variante : la même avec `Preamp -3.25 dB`, plus le filtre de zone Médiums de `retro_core::zone::filtre_de_zone` (`PK 1000 Hz +3 Q 0.667`).
  - Volumes égalisés par `retro_dsp::egaliser_volumes` sur un bruit rose, comme un duel sans capture.

Pour cloche et plateau, la courbe « plate » garde le filtre à 0 dB : il ne change rien au son, mais il permet au fondu d'interpoler (voir plus bas).

| Cas | Fondu | Saut établi départ / arrivée | Départ → arrivée : médiane / pire | Arrivée → départ : médiane / pire |
|---|---|---|---|---|
| préampli 0 ↔ −12 dB | sans (appli) | 0,00004 / 0,00001 | 1,00 × / 1,00 × | 1,00 × / 1,00 × |
| cloche 1 kHz 0 ↔ +6 dB | sans (appli) | 0,00004 / 0,00007 | 1,00 × / 1,00 × | 1,00 × / 1,00 × |
| plateau bas 100 Hz 0 ↔ +6 dB | sans (appli) | 0,00004 / 0,00004 | 1,00 × / 1,00 × | 1,00 × / 1,00 × |
| duel référence ↔ variante Médiums +3 dB | sans (appli) | 0,00003 / 0,00004 | 1,00 × / 1,00 × | 1,00 × / 1,00 × |
| préampli 0 ↔ −12 dB | 4 × 20 ms | 0,00004 / 0,00001 | 1,00 × / 1,00 × | 1,00 × / 1,00 × |
| cloche 1 kHz 0 ↔ +6 dB | 4 × 20 ms | 0,00004 / 0,00007 | 1,00 × / 1,00 × | 1,00 × / 1,00 × |
| plateau bas 100 Hz 0 ↔ +6 dB | 4 × 20 ms | 0,00004 / 0,00004 | 1,00 × / 1,00 × | 1,00 × / 1,00 × |
| duel | 4 × 20 ms (sans effet, voir plus bas) | 0,00003 / 0,00004 | 1,00 × / 1,00 × | 1,00 × / 1,00 × |

Chacune des 80 bascules a donné 1,00 ×.

Témoin positif, pour vérifier que la chaîne de mesure voit bien un vrai clic (programme à part, hors dépôt, sans toucher à `config.txt`) :
- le même sinus 1 kHz, avec un saut de phase d'un quart de tour toutes les secondes, joué et capté en loopback de la même façon ;
- saut médian 0,00005, pire 0,00037, soit **7,2 ×**, visible sur chacune des 4 cassures ;
- avec le sinus sans cassure, le rapport vaut 1,0 ×.

Lecture :
- **Mesuré** : aucune bascule, de préampli ou de filtres, sans fondu ou avec 4 × 20 ms, ne produit de saut plus grand que le régime établi le plus fort. Une cassure de la forme d'onde comme celle du témoin serait sortie à environ 7 ×.
- **Déduit** : l'échange de coefficients quand Equalizer APO recharge `retro-eq.txt` ne crée pas de transitoire visible à 1 kHz, même pour une paire A/B de duel écrite sans fondu.
- **Limite** : la mesure ne regarde qu'un sinus à 1 kHz, avec un détecteur (différence seconde) peu sensible à un transitoire grave et lent. Un « pouf » dans les graves, par exemple sur le plateau à 100 Hz, ne serait pas forcément vu.

**Ce que fait le fondu (lu dans `src/equalizer_apo.rs`, fonction `paliers`)**

- Le fondu interpole le préampli **et** le gain de chaque filtre (moyenne linéaire en dB), mais seulement si les deux courbes ont la même disposition : même nombre de filtres, mêmes types, mêmes fréquences, mêmes Q. Sinon `paliers` rend une liste vide et le moteur écrit directement la courbe d'arrivée, en une seule écriture et sans pause.
- Une variante de duel est la référence plus un filtre (`retro_core::zone::variante` ajoute un filtre de zone). Les deux côtés d'un duel n'ont donc jamais la même disposition : **même activé, le fondu ne s'appliquerait pas à une bascule A/B**. Le cas `duel` avec 4 × 20 ms le confirme (la sonde l'annonce, « dispositions de filtres différentes : écriture directe »).
- Pour qu'un fondu serve en duel, il faudrait que la référence porte aussi le filtre de zone à 0 dB. Vu les mesures ci-dessus, rien ne montre pour l'instant qu'il en faille un.

**Mesuré : forme du fondu (`fondu`, bruit, `SONDE_DETAIL=1`)**

Sans fondu (valeur de l'appli), voir le détail de `delai` ci-dessus : le passage se fait en 1 à 2 blocs de 20 ms. Le bloc partiel vaut −64 dB à la remontée et −57 dB à la descente.

| Réglage | Durée d'`appliquer` | Blocs successifs à la descente (dB) | Blocs successifs à la remontée (dB) |
|---|---|---|---|
| 4 × 20 ms | 85 à 88 ms | −57, −59, −62, −64, −67, −68 | −68, −65, −63, −60, −58, −56 |
| 8 × 10 ms | 91 à 94 ms | −56/−57, −59, −61/−62, −64, −66, −68 | −68, −66, −63, −61, −59, −57, −56 |

Limite de la mesure : `appliquer` bloque pendant tout le fondu. La sonde ne lit donc les blocs qu'à la fin de l'écriture, et les quatre premiers portent le même horodatage, si bien que leur vraie date est perdue. Il reste l'ordre et les niveaux : la transition est progressive et s'étale sur environ 5 blocs, soit environ 100 ms. Avec 4 × 20 ms comme avec 8 × 10 ms, le dernier palier arrive environ 99 ms après le début.

**Mesuré : plateaux (`reponse`, son `multi`, 2 allers-retours de 8 s par courbe)**

Plateau bas de +6 dB à 100 Hz, Q 0,71 :

```
  f (Hz)   capté (dB)   retro-dsp (dB)   écart
      20        5.99            5.99    -0.00
      30        5.95            5.95    -0.00
      40        5.85            5.85    -0.00
      50        5.63            5.63    -0.00
      63        5.15            5.15    -0.00
      80        4.23            4.23    -0.00
     100        3.00            3.00    -0.00
     125        1.77            1.77    -0.00
     160        0.82            0.82     0.00
     200        0.37            0.37     0.00
     250        0.15            0.15     0.00
     315        0.06            0.06    -0.00
     400        0.02            0.02     0.00
     500        0.01            0.01     0.00
     630        0.00            0.00     0.00
     800        0.00            0.00    -0.00
    1000        0.00            0.00     0.00
    2000       -0.00           -0.00    -0.00
    3000       -0.00           -0.00    -0.00
    4000       -0.00           -0.00    -0.00
    5000       -0.00           -0.00    -0.00
    6300       -0.00           -0.00    -0.00
    8000       -0.00           -0.00     0.00
   10000       -0.00           -0.00    -0.00
   12500       -0.00           -0.00     0.00
   16000       -0.00           -0.00     0.00
écart maximal : 0.00 dB
```

Plateau haut de +6 dB à 8 kHz, Q 0,71 (`SONDE_HAUT=1`) :

```
  f (Hz)   capté (dB)   retro-dsp (dB)   écart
      20        0.00           -0.00     0.00
      30        0.00           -0.00     0.00
      40        0.00           -0.00     0.00
      50        0.00           -0.00     0.00
      63       -0.00           -0.00    -0.00
      80       -0.00           -0.00    -0.00
     100       -0.00           -0.00    -0.00
     125       -0.00           -0.00     0.00
     160       -0.00           -0.00     0.00
     200       -0.00           -0.00     0.00
     250       -0.00           -0.00    -0.00
     315       -0.00           -0.00     0.00
     400       -0.00           -0.00    -0.00
     500       -0.00           -0.00     0.00
     630       -0.00           -0.00     0.00
     800        0.00            0.00     0.00
    1000        0.00            0.00     0.00
    2000        0.01            0.01     0.00
    3000        0.08            0.08     0.00
    4000        0.28            0.28     0.00
    5000        0.66            0.66     0.00
    6300        1.52            1.52    -0.00
    8000        3.00            3.00    -0.00
   10000        4.51            4.51    -0.00
   12500        5.51            5.51    -0.00
   16000        5.93            5.93    -0.00
écart maximal : 0.00 dB
```

Les `LSC` et `HSC` écrits avec un `Q` donnent dans Equalizer APO la courbe que calcule `retro-dsp`, à 0,01 dB près sur les 26 fréquences, pour les deux plateaux. Pendant ces mesures, la ligne `Include: peace.txt` était commentée (voir plus haut) : le rapport capté avec et sans plateau ne contient que notre courbe.

**Pas vérifié**

- Rien n'a été entendu par une oreille humaine. Un rapport de saut de 1,00 × est une mesure sur la forme d'onde captée, pas un « je n'entends pas de clic ». L'écoute au casque reste à faire, sans fondu, sur une vraie bascule A/B de duel et sur de la musique ou un jeu, pas seulement sur un sinus.
- Le clic n'a été cherché qu'avec un sinus à 1 kHz. Un transitoire grave (« pouf ») après un changement de filtre dans les graves n'est pas couvert par ce détecteur.
- Le fondu n'a été mesuré qu'avec 4 × 20 ms sur les cas de filtres. Il n'a aucun effet sur une paire A/B réelle (dispositions différentes).
- Le graphique de l'éditeur d'Equalizer APO n'a pas été ouvert. La comparaison des plateaux repose sur le son capté, pas sur l'affichage de l'éditeur.
- Une seule sortie audio a été mesurée (le casque INZONE en mode Game), à une seule fréquence d'échantillonnage (48 kHz).
- On ne sait pas si la capture loopback voit ce qui sort du casque après son propre traitement (INZONE Hub, son 360) : elle voit la sortie d'Equalizer APO.

**Où en est le ticket**

Tranché par la mesure :
- le dossier `config` est inscriptible sans droits d'administrateur ;
- le remplacement par renommage est rechargé, en moins de 40 ms ;
- les plateaux écrits avec un `Q` donnent la courbe que calcule `retro-dsp` ;
- aucune cassure de forme d'onde à la bascule, sans fondu. On ne branche donc pas de fondu dans l'appli pour l'instant.

Reste à faire par Alexis, casque sur les oreilles, avant de passer le ticket à `resolved` : écouter une bascule A/B de duel et un geste franc sur un fader des graves, et dire s'il entend un clic ou un « pouf » (étapes 5 et 7 de `scripts/essais-pc.sh`). S'il en entend un, il faudra faire porter le filtre de zone à 0 dB par la référence, pour que le fondu puisse s'appliquer.
