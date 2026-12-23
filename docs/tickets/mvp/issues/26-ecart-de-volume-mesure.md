# Vérifier la compensation du volume sur ce qui joue

Status: resolved
Type: task

PRODUCT.md : « compensation calculée et vérifiée sur ce qui joue ». ADR-0006 : la capture sert « à afficher l'écart mesuré ».

Aujourd'hui le spectre capté ne sert qu'au calcul. Cumuler le volume perçu mesuré pendant les passages de A et de B d'un duel, en déduire l'écart mesuré en dB et le garder avec le duel dans le journal. L'afficher sur l'écran Résultat et signaler un duel dont l'écart dépasse un seuil. Testable avec la capture simulée ; la validation réelle demande le PC (ticket 16).

## Comments

Fait (worktree des tickets 26 à 28).

- **Mesure** : une fois par seconde pendant un test, le pont donne au contrôleur le volume perçu de ce qui joue (niveau RMS + écart de pondération K du spectre : le même chiffre que le « volume » du visualiseur). Le déroulement le cumule pour le côté qui joue (`Evenement::VolumeMesure`), en moyenne de puissances comme une mesure LUFS intégrée (`retro_dsp::VolumeIntegre`). Les mesures prises moins de **2 s** après une bascule ne comptent pas (fondu, rechargement d'Equalizer APO, lissage de la mesure), le silence (sous −70 dB) non plus. Il faut au moins **3 mesures retenues de chaque côté** pour donner un écart.
- **Journal** : nouvelle entrée `ecart_volume_mesure { duel, ecart_db }` (variante moins référence, en dB), écrite juste après `reponse_donnee`. Rien pour un duel passé ou mal mesuré. Les anciens journaux se relisent : leurs duels n'ont pas d'écart et l'écran Résultat dit « pas mesuré ». La reprise après plantage retrouve les écarts.
- **Seuil : 2 dB** (`SEUIL_ECART_VOLUME_DB`, `retro-core/src/deroulement/clos.rs`). Plus haut que le seuil de perception (≈ 1 dB) parce que la mesure se fait sur ce qui joue et qu'en jeu le contenu change d'un passage à l'autre (ADR-0006) : sous 2 dB, l'écart peut venir du contenu seul. Valeur de départ, à revoir avec les vrais tests.
- **Écran Résultat** : sous la vérification, une phrase (écart moyen, maximum, nombre de duels au-delà du seuil), puis chaque duel signalé avec son écart en pastille rouge et ce qu'il veut dire (« la variante sonnait 2,6 dB plus fort que la référence »). `ResultatTest` n'est pas modifié : les écarts sont relus avec les duels clos (`duels_clos_du_journal`).
- À vérifier sur le PC : que le chiffre mesuré suit un changement de préampli connu, et que 2 s suffisent après une bascule.

### 2026-11-28 : essais à l'écran pilotés à distance (personne n'a écouté ni regardé sur place)

**Conditions**

- `target\release\retro-eq.exe` déjà compilé, sur le PC d'Alexis. Test « Duels en jeu », bascule 10 s, deux duels joués (le second interrompu).
- Bruit blanc en boucle, à faible niveau : visualiseur −56,3 dB en moyenne, crête −51,6 dB, volume perçu −52,6 LUFS (`22-visualiseur-spectre.jpg`). C'est au-dessus du seuil de silence (−70 dB). Volume Windows non touché.
- Captures dans le scratchpad de la session (hors dépôt), dossier `ecran\`.

**Mesuré**

- Pendant un duel, l'écran Duels n'affiche aucun écart entre A et B. Seule la barre du haut donne le niveau de ce qui joue (« Mon profil · −56 dB » à « −62 dB »). C'est conforme au ticket, qui réserve l'écart à l'écran Résultat.
- Journal `t1795872812658.jsonl`, écrit au moment de la réponse du duel 1 :

  ```
  {"type":"ecart_volume_mesure","duel":0,"ecart_db":0.0014481602250810965,"horodatage_ms":1795872904009}
  ```

  Duel 1 : variante = référence + `LSC Fc 60 Hz Gain 4.00 dB Q 0.710`, préampli −3.95 dB des deux côtés.

**Déduit**

- Un écart d'environ 0 dB est plausible ici : sur un bruit blanc pondéré K, une étagère de +4 dB sous 60 Hz ne change presque rien au volume perçu, et la compensation n'a d'ailleurs pas bougé le préampli.

**Pas vérifié**

- L'écran Résultat (phrase sur les écarts, pastilles des duels au-delà de 2 dB) : aucun test n'est allé au bout.
- Que le chiffre suit un changement de préampli connu, et que 2 s suffisent après une bascule : rien n'est affiché en direct, et je n'ai pas modifié `retro-eq.txt` à la main.
- Un son plus fort : le bruit était à −56 dB seulement.
