# Empreinte : préférences par activité

Status: resolved
Type: task

PRODUCT.md : « Chaque passage note l'appli au premier plan : l'Empreinte montre les préférences par activité (jeu, vidéo, Discord). »

Trois manques :

- Le premier passage de chaque test n'enregistre aucune appli : elle n'est relevée qu'une fois par seconde, après la création du test.
- Retro EQ lui-même n'est pas écarté des applis relevées.
- Il n'existe qu'une liste par test sur l'écran Résultat. L'Empreinte regroupe les réponses de tous les tests d'un profil par appli.

## Comments

Fait (worktree des tickets 26 à 28).

- **Premier passage** : le pont relève l'appli au premier plan chaque seconde, test ou pas ; le contrôleur garde la dernière connue et la donne à chaque test dès sa création (et à un test repris). Le premier passage la note donc.
- **Retro EQ écarté** : `retro_audio::appli_a_noter` rend « aucune appli » quand la fenêtre au premier plan appartient au processus de Retro EQ (fenêtre principale ou mini-fenêtre) ; l'implémentation Windows l'appelle avec `std::process::id()`. Un passage passé dans Retro EQ compte comme « appli inconnue » et ne prend pas la place de l'activité.
- **Empreinte** : une carte « Empreinte de « profil » » dans **Mes profils**, sous les versions du profil ouvert (c'est là que la maquette « Mon empreinte sonore » la range, section « Selon ce que tu faisais »). Une ligne par appli : nombre de duels, au plus trois tendances (« Plus de présence · 3 sur 3 ») et la confiance de la plus nette.
- **Règles** (`retro-core/src/empreinte.rs`, `duels_pour_empreinte`) : seuls comptent les duels **sur une zone**, répondus, avec une appli connue, dans les tests **terminés** dont les duels de contrôle n'ont pas tout bloqué. Contrôles, vérifications, duels contre un autre profil ou une autre version, tests abandonnés : ignorés. Une tendance est un couple (zone, sens) où la variante a gagné plus souvent que la référence ; sa confiance se calcule comme sur l'écran Résultat (victoires sur duels tranchés).
- Les duels sont relus dans les journaux avec les règles de la reprise (nouveaux tirages, annulations), sans nouveau fichier.
- Pas fait (hors ticket) : regrouper les exécutables par activité (jeu, vidéo, Discord) et « Créer un profil pour cette appli » de la maquette.

### 2026-11-28 : essais à l'écran pilotés à distance (personne n'a écouté ni regardé sur place)

**Conditions**

- `target\release\retro-eq.exe` déjà compilé, sur le PC d'Alexis. Test « Duels en jeu », bascule 10 s.
- Une autre appli : le Bloc-notes (onglet vide). Réponses données par clic dans la fenêtre de Retro EQ, car aucune touche n'a pu être envoyée (voir ticket 17).
- Premier plan relevé en lecture seule par `GetForegroundWindow`. Journal lu : `%APPDATA%\Retro EQ\tests\t1795872812658.jsonl`.

**Mesuré**

- Le nom noté est celui du processus, sans `.exe` : `"appli_premier_plan":"Notepad"`.
- Un passage passé dans Retro EQ est bien noté `null`, sauf le premier de chaque duel (voir le défaut ci-dessous).
- L'Empreinte de « Mon profil » (Mes profils) dit « Pas encore de réponse à regrouper » : aucun test n'est terminé.

**Défaut : le premier passage d'un duel est noté avec l'appli d'avant Retro EQ**

Duel 1. Le Bloc-notes était au premier plan. Clic sur Retro EQ pour l'activer, puis clic sur « Démarrer le test » (14:33:32.658). Retro EQ est resté au premier plan jusqu'au clic dans le Bloc-notes, vers 14:33:45 :

```
{"type":"passage_demarre","duel":0,"passage":0,"cote":"A","appli_premier_plan":"Notepad","horodatage_ms":1795872812658}
{"type":"passage_demarre","duel":0,"passage":1,"cote":"B","appli_premier_plan":null,"horodatage_ms":1795872822684}
{"type":"passage_demarre","duel":0,"passage":2,"cote":"B","appli_premier_plan":"Notepad","horodatage_ms":1795872832684}
```

Duel 2. Le Bloc-notes était au premier plan pendant la question. La réponse « A » a été cliquée dans la fenêtre de Retro EQ, et le duel suivant commence au même instant :

```
{"type":"reponse_donnee","duel":0,"reponse":"A","horodatage_ms":1795872904009}
{"type":"passage_demarre","duel":1,"passage":0,"cote":"B","appli_premier_plan":"Notepad","horodatage_ms":1795872904009}
{"type":"passage_demarre","duel":1,"passage":1,"cote":"A","appli_premier_plan":null,"horodatage_ms":1795872914029}
```

- Attendu : répondre ou démarrer dans la fenêtre n'enregistre aucune appli, donc `null` pour ces deux passages, passés entièrement dans Retro EQ.
- Vu : « Notepad » pour les deux.
- Code en cause :
  - `crates/retro-app/src/pont.rs`, `observer`, l. 806-816 : l'appli au premier plan n'est relevée qu'une fois par seconde.
  - `crates/retro-app/src/controleur/mod.rs`, `signaler_premier_plan` (l. 1818) et `donner_premier_plan_au_test` (l. 549) : le test reçoit la dernière appli connue.
  - `crates/retro-core/src/deroulement/mod.rs` l. 556 : le passage note `premier_plan` au moment où il commence.
- **Déduit** : un passage qui commence moins d'une seconde après le passage à Retro EQ hérite de l'appli d'avant. Avec une réponse donnée par une touche depuis un jeu, la règle tiendrait. Avec un clic dans la fenêtre ou la mini-fenêtre, le passage suivant est presque toujours attribué à tort.

**Cas « explorer »**

- Pendant le duel 2 repris, l'ouverture de la zone de notification pour atteindre l'icône de Retro EQ a fait afficher dans le bandeau du duel « Appli détectée : explorer ».
- Ce nom n'est pas arrivé dans le journal, parce qu'aucun passage n'a commencé pendant ce temps (les bascules étaient gelées, voir ticket 33).
- **Déduit** : un passage qui commencerait à ce moment serait noté « explorer », qui n'est pas une activité.

**Pas vérifié**

- Une vraie appli de jeu, de vidéo ou Discord.
- L'Empreinte remplie après un test terminé.
- Une réponse par touche depuis le Bloc-notes (aucune touche envoyable).

### 2026-12-23 : défaut du premier passage corrigé

L'appli au premier plan est relevée avant tout ce qui peut lancer un passage (action dans la fenêtre, raccourci, bascule), et plus seulement une fois par seconde. Deux tests du pont (`pont/tests.rs`) rejouent les deux cas du journal ci-dessus ; ils échouaient avant la correction. Le cas « explorer » n'est pas traité : il attend le choix d'Alexis sur le regroupement par activité.
