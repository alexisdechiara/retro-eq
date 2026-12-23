# Sur le PC : l'autotest vérifie vraiment le casque et les traitements Windows

Status: ready-for-human
Type: task
Blocked by: 11

BRIEF : « casque détecté, égaliseur et son 360 d'INZONE Hub coupés, son spatial Windows coupé, améliorations audio Windows coupées ».

`autotest.rs` affiche toujours « Attention » pour INZONE Hub, le son spatial et les améliorations (à vérifier soi-même), et « casque détecté » vérifie seulement qu'une sortie par défaut existe, pas que c'est le H9 II. Lire les propriétés de la sortie et l'état du son spatial demande les API Windows.

## Comments

### 2026-12-23 : lecture des traitements de Windows, écrite sans PC

- **Son spatial** : lu par `SpatialAudioDeviceConfiguration`. **Améliorations audio** : lues dans le registre (`FxProperties` de la sortie, `PKEY_AudioEndpoint_Disable_SysFx`), en lecture seule. Si Windows ne répond pas, le contrôle reste « à vérifier toi-même ».
- **Conseil corrigé.** L'autotest disait de couper les améliorations audio. Pour Windows, Equalizer APO en est une : son auteur répond que [« Disable all enhancements » doit rester décoché](https://sourceforge.net/p/equalizerapo/discussion/general/thread/7081fffc/). Un utilisateur dit pourtant que [l'égaliseur marche encore sous Windows 11 une fois l'option coupée](https://sourceforge.net/p/equalizerapo/tickets/259), donc l'appli dit « peut-être coupé », sans l'affirmer.
- INZONE Hub reste à vérifier soi-même : rien ne permet de le lire.

À essayer sur le PC, sans le casque : ouvrir Diagnostic, puis changer « Son spatial » et « Améliorations audio » dans Windows et relancer l'autotest à chaque fois. Les deux lignes doivent suivre. Noter aussi si l'égaliseur s'entend encore avec les améliorations coupées.
