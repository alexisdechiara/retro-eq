//! Écouter « avant » et « après » sur l'écran Résultat.

use super::*;
use crate::controleur::AvantApres;

/// Un contrôleur dont un test vient de finir, avec plus de graves préférés.
fn apres_un_test(banc: &Banc) -> (Controleur, u64) {
    let mut c = banc.ouvrir_autorise();
    c.choisir_test(choix("duels-en-jeu"));
    assert!(c.demarrer_test(T0), "{:?}", c.prendre_annonce());
    let fin = jouer(&mut c, banc, T0, plus_de_graves);
    c.tic(fin + 1_000);
    c.prendre_annonce();
    (c, fin + 1_000)
}

#[test]
fn on_entend_les_deux_reglages_au_meme_volume_sans_rien_activer() {
    let banc = Banc::nouveau();
    let (mut c, t) = apres_un_test(&banc);
    let du_jour = banc.derniere_courbe();
    let versions = c.vue_versions("mon-profil").len();
    let vue = c.vue_resultat().unwrap();
    let (avant, apres) =
        retro_dsp::egaliser_volumes(&vue.courbe_reference, &vue.courbe_nouvelle, &c.spectre);

    c.ecouter_avant_apres(AvantApres::Apres, t);
    assert_eq!(banc.derniere_courbe(), apres);
    c.ecouter_avant_apres(AvantApres::Avant, t);
    assert_eq!(banc.derniere_courbe(), avant);
    assert_eq!(c.avant_apres(), Some(AvantApres::Avant));

    // Recliquer celui qui joue arrête l'écoute.
    c.ecouter_avant_apres(AvantApres::Avant, t);
    assert_eq!(c.avant_apres(), None);
    assert_eq!(banc.derniere_courbe(), du_jour);
    assert_eq!(c.vue_versions("mon-profil").len(), versions);
    assert!(!c.vue_resultat().unwrap().active);
}

#[test]
fn sans_resultat_ou_sans_accord_rien_n_est_joue() {
    let banc = Banc::nouveau();
    let mut c = banc.ouvrir(T0);
    c.ecouter_avant_apres(AvantApres::Apres, T0);
    assert!(banc.moteur.appels().is_empty());
    assert!(c.prendre_annonce().unwrap().erreur);

    c.autoriser_moteur();
    c.prendre_annonce();
    let avant = banc.moteur.appels().len();
    c.ecouter_avant_apres(AvantApres::Apres, T0);
    assert_eq!(banc.moteur.appels().len(), avant);
    assert_eq!(c.avant_apres(), None);
    assert!(c.prendre_annonce().unwrap().erreur);
}

#[test]
fn si_le_moteur_refuse_de_remettre_la_courbe_elle_est_retentee() {
    let banc = Banc::nouveau();
    let (mut c, t) = apres_un_test(&banc);
    let du_jour = banc.derniere_courbe();
    c.ecouter_avant_apres(AvantApres::Apres, t);

    banc.moteur.echouer_au_prochain_appel("fichier occupé");
    c.arreter_avant_apres(t);
    assert_eq!(c.avant_apres(), None);
    c.tic(t + 60_000);
    assert_eq!(banc.derniere_courbe(), du_jour);
}

#[test]
fn quitter_l_appli_ou_activer_met_fin_a_l_ecoute() {
    let banc = Banc::nouveau();
    let (mut c, t) = apres_un_test(&banc);
    let du_jour = banc.derniere_courbe();
    c.ecouter_avant_apres(AvantApres::Apres, t);
    c.avant_de_quitter(t);
    assert_eq!(c.avant_apres(), None);
    assert_eq!(banc.derniere_courbe(), du_jour);

    c.ecouter_avant_apres(AvantApres::Avant, t);
    c.activer_resultat(t);
    assert_eq!(c.avant_apres(), None);
    assert!(c.vue_resultat().unwrap().active);
}

#[test]
fn les_minutes_affichees_suivent_la_duree_d_un_passage() {
    let banc = Banc::nouveau();
    let mut c = banc.ouvrir_autorise();
    c.choisir_test(choix("duels-en-jeu"));
    assert_eq!(c.chiffres_du_mode("duels-en-jeu"), (12, 12));
    assert_eq!(c.chiffres_du_mode("parcours"), (21, 21));
    assert_eq!(c.chiffres_du_mode("echantillons"), (6, 6));
    assert_eq!(c.chiffres_du_mode("abx"), (10, 5));
    assert_eq!(c.chiffres_du_mode("audition"), (0, 0));

    c.choisir_test(ChoixTest {
        intervalle_s: 5,
        precis: true,
        ..choix("duels-en-jeu")
    });
    assert_eq!(c.chiffres_du_mode("duels-en-jeu"), (30, 15));
    // Les échantillons gardent leurs 10 s.
    assert_eq!(c.chiffres_du_mode("echantillons"), (6, 6));
}
