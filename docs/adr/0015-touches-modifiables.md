# Les raccourcis se choisissent, par jeu ou un par un

L'ADR-0008 fixait F6 à F10 pour répondre et Ctrl+Alt+… pour le reste. Des jeux et des applis prennent F6 à F10, et les claviers compacts n'ont pas de touches F directes : une touche morte pendant un test empêche de répondre.

Décision (choix d'Alexis, 23/12/2026) : dans les Réglages,

- **trois jeux** pour les cinq réponses : touches F (d'origine), pavé numérique, Ctrl+Alt et une lettre. Chaque jeu dit s'il est libre ;
- **chaque raccourci** se change aussi seul, en appuyant sur la nouvelle touche.

La règle de l'ADR-0008 reste : les touches de réponse ne sont prises que pendant un test.

## Ce qui est refusé, avec la raison

- une touche déjà utilisée par Retro EQ, ou par une autre appli (on essaie de la prendre) ;
- ce que Windows garde : F12 seule, Alt+F4, Alt+Tab, Ctrl+Alt+Suppr ;
- une touche qui sert à écrire ou à se déplacer, sans deux touches parmi Ctrl, Alt et Maj ;
- pour les profils, tout ce qui n'est pas un chiffre : les quatre se suivent.

## AltGr et Ctrl+Alt

Windows ne distingue pas AltGr de Ctrl+Alt ([Raymond Chen, 2004](https://devblogs.microsoft.com/oldnewthing/20040329-00/?p=40003)). Prendre Ctrl+Alt+0 empêche donc sans doute AltGr+0 d'écrire « @ » sur un clavier français ; de même pour ~ # { avec Ctrl+Alt+2 à 4.

Décision (choix d'Alexis, 23/12/2026) : les touches d'origine deviennent **Ctrl+Maj+1 à 4** pour les profils et **Ctrl+Maj+0** pour couper l'égaliseur. Ctrl+Alt+Entrée ne change pas : AltGr+Entrée n'écrit rien. Qui choisit quand même Ctrl+Alt et un chiffre est prévenu sous la ligne concernée. Les lettres du jeu Ctrl+Alt (A, P, B, T, Z) n'écrivent rien avec AltGr sur ce clavier.

## Détails qui ne se devinent pas

- Une combinaison est gardée en texte avec les noms du standard W3C (« Ctrl+Alt+Enter », « Numpad1 »). Une lettre désigne la lettre tapée, pas l'emplacement : Windows enregistre les raccourcis ainsi.
- La saisie écoute winit et non Slint, qui ne distingue pas le 1 du haut de celui du pavé numérique.
- Nos propres raccourcis sont rendus à Windows le temps de la saisie : sinon la fenêtre ne verrait jamais la touche passer.
- Une touche tenue par une autre appli n'arrive pas non plus à la fenêtre. On ne peut pas le détecter, seulement le dire dans la consigne.
