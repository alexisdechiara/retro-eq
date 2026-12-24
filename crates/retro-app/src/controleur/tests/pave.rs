//! Le pavé graves / aigus.

use super::*;
use crate::controleur::AvantApres;

fn commence(banc: &Banc) -> Controleur {
    let mut c = banc.ouvrir_autorise();
    assert!(c.commencer_pave(T0));
    c
}

/// Trois essais au même endroit de l'écran. Rend l'heure de fin.
fn finir(c: &mut Controleur) -> u64 {
    let mut t = T0;
    for _ in 0..3 {
        t += 1_000;
        c.bouger_pave(1.0, -1.0);
        c.valider_pave(t);
    }
    t
}

#[test]
fn le_point_s_entend_sans_inonder_le_moteur() {
    let banc = Banc::nouveau();
    let mut c = commence(&banc);
    let envois = banc.moteur.appels().len();
    c.bouger_pave(0.1, 0.1);
    c.jouer_pave(T0 + 10);
    c.bouger_pave(1.0, 0.0);
    c.jouer_pave(T0 + 20);
    assert_eq!(banc.moteur.appels().len(), envois, "trop tôt");
    c.jouer_pave(T0 + 100);
    c.jouer_pave(T0 + 900);
    assert_eq!(
        banc.moteur.appels().len(),
        envois + 1,
        "le dernier point seulement"
    );
    assert_eq!(banc.derniere_courbe().filtres.len(), 2);
}

#[test]
fn trois_essais_puis_une_version_de_plus() {
    let banc = Banc::nouveau();
    let mut c = commence(&banc);
    let versions = c.vue_versions("mon-profil").len();
    let t = finir(&mut c);
    let r = c.vue_pave().unwrap().resultat.unwrap();
    assert!(r.moyenne.graves_db >= 4.0 && r.moyenne.aigus_db <= -4.0);
    assert!(
        banc.derniere_courbe().filtres.is_empty(),
        "la courbe du jour revient"
    );
    assert_eq!(c.vue_versions("mon-profil").len(), versions);

    c.ecouter_avant_apres(AvantApres::Apres, t);
    assert_eq!(banc.derniere_courbe().filtres.len(), 2);
    assert!(c.vue_pave().is_some(), "écouter ne perd pas le résultat");

    assert!(c.enregistrer_pave(t));
    assert_eq!(banc.derniere_courbe(), r.courbe.unwrap());
    assert_eq!(c.vue_pave(), None);
    let profil = banc.depot().charger_profil("mon-profil").unwrap();
    assert_eq!(profil.versions().len(), versions + 1);
    assert_eq!(profil.version_active().origine, Origine::Pave);
}

#[test]
fn arreter_ou_faire_autre_chose_oublie_la_seance() {
    let banc = Banc::nouveau();
    let mut c = commence(&banc);
    c.arreter_pave(T0 + 1);
    assert_eq!(c.vue_pave(), None);
    assert!(banc.derniere_courbe().filtres.is_empty());

    assert!(c.commencer_pave(T0 + 2));
    c.choisir_test(choix("duels-en-jeu"));
    assert!(c.demarrer_test(T0 + 3));
    assert_eq!(c.vue_pave(), None);
    assert!(!c.commencer_pave(T0 + 4), "pas pendant un test");
}

#[test]
fn un_moteur_qui_refuse_arrete_la_seance_une_seule_fois() {
    let banc = Banc::nouveau();
    let mut c = commence(&banc);
    c.bouger_pave(0.5, 0.5);
    banc.moteur.echouer_au_prochain_appel("fichier occupé");
    c.jouer_pave(T0 + 500);
    assert_eq!(c.vue_pave(), None);
    assert!(c.prendre_annonce().unwrap().erreur);
    assert!(banc.derniere_courbe().filtres.is_empty());
}

#[test]
fn sans_accord_le_pave_ne_joue_rien() {
    let banc = Banc::nouveau();
    let mut c = banc.ouvrir(T0);
    assert!(!c.commencer_pave(T0));
    assert!(banc.moteur.appels().is_empty());
}

/// Fermer Peace remet la courbe qu'on entendait : la séance et l'écoute avant / après continuent.
#[test]
fn fermer_peace_ne_fait_perdre_ni_la_seance_ni_l_ecoute() {
    let banc = Banc::nouveau();
    let mut c = commence(&banc);
    let fermer_peace = |c: &mut Controleur, t: u64| {
        let entendue = banc.derniere_courbe();
        let envois = banc.moteur.appels().len();
        c.signaler_applis(&["Peace.exe".to_string()], t);
        assert!(c.accepter_fermeture(false, t).is_some());
        c.signaler_applis(&[], t + 100);
        assert_eq!(banc.moteur.appels().len(), envois + 1);
        assert_eq!(banc.derniere_courbe(), entendue);
    };
    c.bouger_pave(0.8, 0.2);
    c.jouer_pave(T0 + 500);
    fermer_peace(&mut c, T0 + 600);
    assert!(c.vue_pave().is_some());

    let t = finir(&mut c);
    c.ecouter_avant_apres(AvantApres::Apres, t);
    fermer_peace(&mut c, t + 100);
    assert_eq!(c.avant_apres(), Some(AvantApres::Apres));
}
