# Installateur Inno Setup et désinstallation qui rend le son d'origine

Status: ready-for-human
Type: task
Blocked by: 09, 15

ADR-0009. Installe aussi Equalizer APO. Signature par SignPath Foundation : demande à faire par Alexis (le projet doit être public).

## Comments

Écrit sans Windows : `installateur/retro-eq.iss`, `installateur/construire.ps1`, `--rendre-son-origine` (testé avec le moteur simulé), mutex `RetroEQ.EnCours`, CI et `release.yml`, `docs/signature-signpath.md`. Reste à faire par Alexis : voir « Jamais essayé sur une vraie machine » dans `installateur/README.md` (première compilation par la CI, première installation et désinstallation sur le PC, demande à SignPath).

### 2026-11-28 : `--rendre-son-origine` essayé sur le PC, sans l'installateur

Ce que le désinstalleur appelle a tourné sur le vrai Equalizer APO d'Alexis (`target\release\retro-eq.exe`, commit `cfd0bb6`), après un arrêt brutal de l'appli, moteur encore branché.

- Avant : `config.txt` = `# [retro-eq] Include: peace.txt` puis `Include: retro-eq.txt`.
- `retro-eq.exe --rendre-son-origine` : code de sortie 0, message « Son d’origine rendu : ce que Retro EQ avait écrit dans ta configuration audio est retiré. »
- Après : `config.txt` = `Include: peace.txt`, identique à l'octet près à la copie faite avant les essais (SHA-256 `AC45311B…2FBF9E`). `retro-eq.txt` et `config.txt.avant-retro-eq` sont supprimés. `moteur_autorise` est repassé à `false` dans `reglages.json`.
- Un second appel, alors que tout était déjà rendu, donne le même message et le code 0.

À savoir pour le script de l'installateur : l'appli est compilée sans console. Lancée telle quelle depuis PowerShell (`& retro-eq.exe --rendre-son-origine`), la commande rend la main tout de suite, sans code de sortie ; il faut attendre le processus (`Start-Process -Wait -PassThru`). `retro-eq.iss` le fait déjà : `RendreSonOrigine` appelle `Exec` avec `ewWaitUntilTerminated` et lit le code de sortie.

Pas essayé : l'installateur lui-même, l'installation d'Equalizer APO par l'installateur, la désinstallation complète. Aucun installeur n'a été exécuté.

### 2026-12-23 : première installation sur le PC (commit 288ff3c, installateur de la CI)

Code de sortie 0, sans redémarrage. Appli dans `C:\Program Files\Retro EQ`, raccourci dans le menu Démarrer. La configuration d'Equalizer APO, déjà installé, n'a pas changé (96 fichiers comparés). Pas encore essayé : l'installation d'Equalizer APO par l'installateur, et la désinstallation.
