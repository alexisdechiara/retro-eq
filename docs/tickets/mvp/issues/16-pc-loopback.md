# Sur le PC : la capture loopback se fait-elle avant ou après le moteur ?

Status: resolved
Type: prototype
Blocked by: 08

Jouer un bruit rose, activer une courbe très marquée, comparer le spectre capté. Décide si le spectre doit être divisé par la courbe active (ADR-0006).

## Comments

### 2026-11-28 : mesure machine avec `sonde_apo` (personne n'a écouté)

**Conditions**

Ce sont les mêmes que pour les mesures du ticket 15 du même jour (voir ses Comments) :
- sortie audio par défaut « Casque (INZONE H9 II - Game) », la seule où Equalizer APO est installé ;
- capture loopback de `retro-audio` (`CaptureLoopback`), blocs de 20 ms, 48 kHz ;
- sonde `crates/retro-engine/examples/sonde_apo.rs` au commit `c2f5318`, en `--release` ;
- ligne `Include: peace.txt` mise en commentaire par le moteur pendant les mesures : seule notre courbe était active ;
- `config.txt` et `peace.txt` rendus à l'identique (SHA-256 vérifiés) après chaque commande.

Il n'y a pas eu de bruit rose : la sonde utilise un bruit blanc pour le niveau et un son à 26 sinus pour le spectre.

**Mesuré**

| Mesure | Son | Courbe | Résultat capté |
|---|---|---|---|
| `delai`, 2 passes × 8 bascules | bruit blanc | préampli 0 dB | −56,4 dB |
| | | préampli −12 dB | −68,3 à −68,4 dB |
| | | écart | **12,0 dB** (11,9 à 12,0), sur 16 bascules sur 16 |
| `reponse` | 26 sinus | plateau bas +6 dB à 100 Hz, Q 0,71 | +5,99 dB à 20 Hz, +3,00 à 100 Hz, 0,00 au-dessus de 630 Hz |
| `reponse` | 26 sinus | plateau haut +6 dB à 8 kHz, Q 0,71 | +3,00 à 8 kHz, +5,93 à 16 kHz, 0,00 en dessous de 800 Hz |

Pour les deux plateaux, l'écart avec la courbe de `retro-dsp` est de 0,00 dB sur les 26 fréquences. Les tableaux complets sont dans le ticket 15.

**Lecture**

- La capture loopback se fait **après** Equalizer APO. Un préampli de −12 dB baisse le niveau capté de 12,0 dB, et une courbe marquée (plateau de +6 dB) se retrouve telle quelle dans le spectre capté. Pour estimer le spectre de ce qui joue, il faut donc diviser le spectre capté par la courbe active.
- C'est cohérent avec `docs/adr/0006-compensation-du-volume.md`, qui affirme déjà : « capture loopback après Equalizer APO, −12 dB de préampli → −12 dB capté », vérifié le 25/11/2026. Ce ticket ne gardait pas trace de cette mesure du 25/11 ; celle-ci la confirme avec des chiffres.
- Déduit : la division par la courbe active (`Spectre::divise_par`) est justifiée. La précaution de l'ADR, qui ne retient pas une mesure prise pendant un changement de courbe, est raisonnable au vu du délai mesuré au ticket 15 : moins de 40 ms sans fondu, environ 100 ms avec un fondu de 4 ou 8 paliers. Une fenêtre d'une seconde couvre largement ce délai.

**Pas vérifié**

- Rien n'a été écouté.
- Le graphique de l'éditeur d'Equalizer APO n'a pas été ouvert.
- Une seule sortie audio a été testée.
- Le traitement propre au casque (INZONE Hub, son 360), s'il existe, se fait après ce que voit la capture et n'a pas été mesuré.
- L'appli elle-même (`retro-eq.exe`) n'a pas été lancée : `Spectre::divise_par` n'a pas été vu à l'œuvre sur le PC.

**Décision**

L'ADR-0006 tient tel qu'il est écrit : la capture se fait après le moteur, le spectre capté est divisé par la courbe active. Ticket résolu. Voir le visualiseur réagir dans l'appli relève des essais à l'écran (étape 6 de `scripts/essais-pc.sh`), pas de ce ticket.
