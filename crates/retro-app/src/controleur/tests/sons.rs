//! Les tests qui apportent leur propre son : musique, échantillons, parcours.

use super::*;
use crate::controleur::{BasculeMusique, CleSon, Poignee};
use retro_audio::ErreurAudio;
use retro_core::analyse_son::AnalyseSon;
use retro_core::Echantillon;

const MORCEAU: &str = "/musique/boss-fight.flac";

/// 40 s de deux notes : de quoi choisir un passage.
fn analyse() -> AnalyseSon {
    let signal: Vec<f32> = (0..40 * 8_000)
        .map(|i| {
            let t = i as f32 / 8_000.0;
            0.3 * (t * 700.0).sin() + 0.2 * (t * 9_000.0).sin()
        })
        .collect();
    AnalyseSon::nouvelle(&signal, 8_000, vec![0.5; 8])
}

fn charger_morceau(c: &mut Controleur) {
    c.choisir_musique(MORCEAU.into());
    let chemin = c.fichier_a_lire().unwrap();
    assert_eq!(c.fichier_a_lire(), None, "demandé une seule fois");
    c.fichier_lu(&chemin, Ok(analyse()));
}

fn lancer(c: &mut Controleur, mode: &str) -> String {
    c.choisir_test(choix(mode));
    assert!(c.demarrer_test(T0), "{:?}", c.prendre_annonce());
    identifiant(T0)
}

#[test]
fn sur_une_musique_la_boucle_choisie_tourne_et_repart_a_chaque_duel() {
    let banc = Banc::nouveau();
    let mut c = banc.ouvrir_autorise();
    c.choisir_test(choix("musique"));
    assert!(!c.demarrer_test(T0), "aucun morceau choisi");
    assert!(c.prendre_annonce().unwrap().erreur);

    charger_morceau(&mut c);
    c.regler_boucle(5_000, 20_000, Poignee::Passage);
    assert_eq!(
        c.intervalle_du_mode_s("musique"),
        15,
        "bascule à chaque tour"
    );
    c.regler_bascule_musique(BasculeMusique::Secondes(5));
    assert_eq!(c.intervalle_du_mode_s("musique"), 5);
    c.regler_bascule_musique(BasculeMusique::Secondes(1));
    assert_eq!(c.intervalle_du_mode_s("musique"), 3, "jamais moins de 3 s");

    let id = lancer(&mut c, "musique");
    assert_eq!(c.vue_duels(T0).mode, "musique");
    let voulu = c.son_voulu().unwrap();
    assert_eq!(voulu.cle, CleSon::Fichier(MORCEAU.into()));
    assert_eq!((voulu.debut_ms, voulu.fin_ms), (5_000, 20_000));
    assert_eq!(voulu.duel, Some(1));

    // Pendant le test, le passage ne bouge plus.
    c.regler_boucle(0, 15_000, Poignee::Passage);
    assert_eq!(c.son_voulu().unwrap().debut_ms, 5_000);

    entendre_les_deux(&mut c, T0 + 1_000);
    c.repondre(Reponse::A, T0 + 2_000);
    assert_eq!(c.son_voulu().unwrap().duel, Some(2));
    c.mettre_en_pause(T0 + 3_000);
    assert_eq!(c.son_voulu(), None, "silence pendant une pause");

    let entrees = banc.journal(&id).entrees;
    assert!(matches!(entrees[0], Entree::TestDemarre { .. }));
    assert_eq!(
        entrees
            .iter()
            .filter(|e| matches!(e, Entree::SonChoisi { .. }))
            .count(),
        1
    );
}

#[test]
fn un_test_repris_attend_que_son_morceau_soit_relu() {
    let banc = Banc::nouveau();
    {
        let mut c = banc.ouvrir_autorise();
        charger_morceau(&mut c);
        c.regler_boucle(5_000, 20_000, Poignee::Passage);
        lancer(&mut c, "musique");
    }
    let mut c = banc.ouvrir(T0 + 60_000);
    let chemin = c.fichier_a_lire().unwrap();
    assert_eq!(chemin, Path::new(MORCEAU));
    c.reprendre(T0 + 61_000);
    assert_eq!(c.son_voulu(), None, "toujours en pause");

    // Le fichier a été déplacé : on le dit, et « Reprendre » le recherche à nouveau.
    c.prendre_annonce();
    c.fichier_lu(&chemin, Err(ErreurAudio::Systeme("absent".into())));
    assert!(c.prendre_annonce().unwrap().texte.contains("boss-fight"));
    c.reprendre(T0 + 62_000);
    let chemin = c.fichier_a_lire().unwrap();
    c.fichier_lu(&chemin, Ok(analyse()));
    c.reprendre(T0 + 63_000);
    assert_eq!(c.son_voulu().unwrap().debut_ms, 5_000);
}

#[test]
fn le_parcours_joue_un_son_par_zone_et_permet_d_en_changer() {
    let banc = Banc::nouveau();
    let mut c = banc.ouvrir_autorise();
    c.changer_etape(Zone::Graves);
    let id = lancer(&mut c, "parcours");
    let son = |c: &Controleur| c.son_voulu().unwrap().cle;
    let vue = c.vue_son_du_test().unwrap();
    assert_eq!((vue.etape, vue.fichier), (1, false));
    assert_eq!(son(&c), CleSon::Echantillon(Echantillon::NappeGrave));

    c.passer_etape(T0 + 1_000);
    assert_eq!(c.vue_son_du_test().unwrap().etape, 2);
    assert_eq!(son(&c), CleSon::Echantillon(Echantillon::MoteurDeVehicule));

    entendre_les_deux(&mut c, T0 + 2_000);
    c.changer_son_du_test(T0 + 3_000);
    assert_eq!(
        son(&c),
        CleSon::Echantillon(Echantillon::GrosseCaisseEtBasse)
    );
    assert!(
        !c.vue_duels(T0 + 3_000).reponse_possible,
        "le duel repart de zéro avec le nouveau son"
    );
    drop(c);

    // Le changement survit à un arrêt brutal.
    let mut c = banc.ouvrir(T0 + 60_000);
    c.reprendre(T0 + 61_000);
    assert_eq!(
        son(&c),
        CleSon::Echantillon(Echantillon::GrosseCaisseEtBasse)
    );
    assert!(!banc.journal(&id).entrees.is_empty());
}

#[test]
fn un_echantillon_ne_teste_que_sa_zone_et_ne_compte_pas_pour_une_appli() {
    let banc = Banc::nouveau();
    let mut c = banc.ouvrir_autorise();
    c.signaler_premier_plan(Some("jeu.exe".into()), T0);
    c.choisir_echantillon(Echantillon::PasSurGravier);
    let id = lancer(&mut c, "echantillons");
    c.signaler_premier_plan(Some("autre.exe".into()), T0);
    let mut t = T0;
    while c.test_en_cours() {
        t += 1_000;
        entendre_les_deux(&mut c, t);
        c.repondre(Reponse::Pareil, t);
    }
    for duel in banc.duels(&id) {
        assert!(!matches!(duel.sujet, Sujet::Zone { zone, .. } if zone != Zone::Presence));
    }
    let journal = format!("{:?}", banc.journal(&id).entrees);
    assert!(!journal.contains("jeu.exe") && !journal.contains("autre.exe"));
    assert!(c.vue_resultat().unwrap().applis.is_empty());
}

#[test]
fn l_ecoute_avant_le_test_s_arrete_toute_seule() {
    let banc = Banc::nouveau();
    let mut c = banc.ouvrir_autorise();
    c.choisir_test(choix("echantillons"));
    c.ecouter_echantillon(Echantillon::Violoncelle);
    assert_eq!(c.son_voulu().unwrap().duel, None);
    c.ecouter_echantillon(Echantillon::Violoncelle);
    assert_eq!(c.son_voulu(), None, "un second clic arrête");

    c.ecouter_echantillon(Echantillon::Violoncelle);
    c.choisir_test(choix("parcours"));
    assert_eq!(c.son_voulu(), None, "on a changé de test");

    c.ecouter_echantillon(Echantillon::Violoncelle);
    c.choisir_test(choix("duels-en-jeu"));
    assert!(c.demarrer_test(T0));
    assert_eq!(c.son_voulu(), None, "un test sur le PC n'ajoute aucun son");
}
