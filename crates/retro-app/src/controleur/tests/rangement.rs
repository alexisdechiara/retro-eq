//! Archives et corbeille (ADR-0014).

use super::*;
use retro_core::DUREE_CORBEILLE_MS;

/// Le profil de départ (actif) et une copie, avec un test terminé sur la copie.
fn avec_une_copie(banc: &Banc) -> (Controleur, String) {
    let mut c = banc.ouvrir_autorise();
    let copie = c.dupliquer_profil("mon-profil", T0).unwrap();
    c.prendre_annonce();
    (c, copie)
}

fn annonce(c: &mut Controleur) -> Annonce {
    c.prendre_annonce().expect("un message attendu")
}

#[test]
fn archiver_sort_de_la_liste_libere_le_raccourci_et_s_annule() {
    let banc = Banc::nouveau();
    let (mut c, copie) = avec_une_copie(&banc);
    let troisieme = c.creer_depuis_preset("À plat", T0 + 9).unwrap();
    c.archiver_profil(&copie, T0 + 10);
    let message = annonce(&mut c);
    assert_eq!(message.annuler.as_deref(), Some(copie.as_str()));
    assert_eq!(c.vue_profils().len(), 2);
    assert_eq!(c.vue_nouveau_test().profils.len(), 1);
    // Ctrl+Maj+2 active maintenant le suivant.
    c.activer_profil_numero(2, T0 + 11);
    assert_eq!(c.id_actif(), troisieme);

    // Retenu au redémarrage, versions comprises.
    drop(c);
    let mut c = banc.ouvrir(T0 + 20);
    let vue = c.vue_rangement();
    assert_eq!(vue.archives.len(), 1);
    assert!(vue.archives[0]
        .detail
        .starts_with("1 version · archivé le "));
    assert!(vue.corbeille.is_empty());
    c.ressortir_profil(&copie);
    assert_eq!(c.vue_profils().len(), 3);
    assert_eq!(c.vue_rangement(), VueRangement::default());
}

#[test]
fn le_profil_actif_ne_s_archive_pas() {
    let banc = Banc::nouveau();
    let (mut c, _) = avec_une_copie(&banc);
    c.archiver_profil("mon-profil", T0);
    let message = annonce(&mut c);
    assert!(message.erreur && message.annuler.is_none());
    assert_eq!(c.vue_profils().len(), 2);
}

#[test]
fn la_corbeille_ne_prend_que_les_archives_et_rend_aux_archives() {
    let banc = Banc::nouveau();
    let (mut c, copie) = avec_une_copie(&banc);
    c.jeter_profil(&copie, T0);
    assert_eq!(c.vue_profils().len(), 2, "pas depuis la liste");
    c.effacer_profil(&copie);
    assert!(annonce(&mut c).erreur, "ni effacer ce qui n'est pas jeté");

    c.archiver_profil(&copie, T0);
    c.jeter_profil(&copie, T0 + 1);
    let vue = c.vue_rangement();
    assert!(vue.archives.is_empty());
    assert!(vue.corbeille[0]
        .detail
        .starts_with("1 version, aucun test."));
    c.ressortir_profil(&copie);
    assert_eq!(c.vue_rangement().archives.len(), 1);
}

#[test]
fn effacer_emporte_les_tests_du_profil_et_pas_ceux_des_autres() {
    let banc = Banc::nouveau();
    let (mut c, copie) = avec_une_copie(&banc);
    c.choisir_test(choix("duels-en-jeu"));
    assert!(c.demarrer_test(T0 + 1_000));
    let t = jouer(&mut c, &banc, T0 + 1_000, plus_de_graves);
    c.activer_profil(&copie, t);
    assert!(c.demarrer_test(t + 1_000));
    let t = jouer(&mut c, &banc, t + 1_000, plus_de_graves);
    c.activer_profil("mon-profil", t);
    assert_eq!(c.empreinte_journaux().len(), 2);

    c.archiver_profil(&copie, t);
    c.jeter_profil(&copie, t);
    let vue = c.vue_rangement();
    assert!(vue.corbeille[0].detail.contains("1 test."), "{vue:?}");
    assert!(vue.corbeille[0].avertissement.contains("Empreinte"));
    c.effacer_profil(&copie);
    let restants: Vec<String> = c.empreinte_journaux().into_iter().map(|j| j.0).collect();
    assert_eq!(restants, vec![identifiant(T0 + 1_000)]);
    assert!(banc.depot().charger_profil(&copie).is_err());
}

#[test]
fn la_corbeille_se_vide_apres_trente_jours() {
    let banc = Banc::nouveau();
    let (mut c, copie) = avec_une_copie(&banc);
    c.archiver_profil(&copie, T0);
    c.jeter_profil(&copie, T0);
    c.tic(T0 + DUREE_CORBEILLE_MS - 1);
    assert_eq!(c.vue_rangement().corbeille.len(), 1);
    // Appli restée ouverte : vérifié au plus une fois par heure.
    c.tic(T0 + DUREE_CORBEILLE_MS + 3_600_000);
    assert!(c.vue_rangement().corbeille.is_empty());
    assert!(banc.depot().charger_profil(&copie).is_err());
}

#[test]
fn un_nouveau_profil_n_ecrase_jamais_un_profil_range() {
    let banc = Banc::nouveau();
    let (mut c, copie) = avec_une_copie(&banc);
    c.archiver_profil(&copie, T0);
    // Même instant, donc même identifiant de base que la copie.
    let autre = c.dupliquer_profil("mon-profil", T0).unwrap();
    assert_ne!(autre, copie);
    assert_eq!(c.vue_rangement().archives.len(), 1);
}
