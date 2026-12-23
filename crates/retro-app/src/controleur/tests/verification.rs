//! Le « Test à l'aveugle » (ABX) vu du contrôleur. Les tests « trichent » en comparant les
//! courbes reçues par le moteur : c'est le seul endroit où l'on peut savoir qui est X.

use super::*;
use retro_core::{Origine, Sens, Stimulus};

/// Un banc dont le dernier test a changé plusieurs zones : tout ce qui monte est préféré.
fn apres_un_test(banc: &Banc) -> (Controleur, u64) {
    let mut c = banc.ouvrir_autorise();
    c.choisir_test(choix("duels-en-jeu"));
    c.demarrer_test(T0);
    let t = jouer(&mut c, banc, T0, |sujet| match sujet {
        Sujet::Zone { sens, .. } => Some(sens == Sens::Plus),
        Sujet::Verification => Some(true),
        _ => None,
    });
    c.prendre_annonce();
    (c, t + 1_000)
}

/// Écoute A, B et X puis répond, juste ou faux. Rend l'heure de la réponse.
fn essai(c: &mut Controleur, banc: &Banc, t: u64, juste: bool) -> u64 {
    c.ecouter_stimulus(Stimulus::A, t);
    let a = banc.derniere_courbe();
    c.ecouter_stimulus(Stimulus::B, t + 1_000);
    c.ecouter_stimulus(Stimulus::X, t + 2_000);
    let x_est_a = banc.derniere_courbe() == a;
    let reponse = if x_est_a == juste {
        Reponse::A
    } else {
        Reponse::B
    };
    c.repondre(reponse, t + 3_000);
    t + 4_000
}

/// Fait toute la vérification ; `entend` dit si le n-ième changement est reconnu.
fn verifier(c: &mut Controleur, banc: &Banc, mut t: u64, entend: impl Fn(u32) -> bool) -> u64 {
    let mut garde = 0;
    while c.verification_en_cours() {
        garde += 1;
        assert!(garde < 200, "la vérification ne se termine pas");
        let sujet = c.vue_verification().sujet;
        t = essai(c, banc, t, entend(sujet));
    }
    t
}

fn lancer(c: &mut Controleur, rang: usize, t: u64) {
    c.choisir_test(ChoixTest {
        verification: rang,
        ..choix("abx")
    });
    assert!(c.demarrer_test(t));
}

#[test]
fn sans_test_ni_reglage_il_n_y_a_rien_a_verifier() {
    let banc = Banc::nouveau();
    let mut c = banc.ouvrir_autorise();
    assert!(c.vue_nouveau_test().verifications.is_empty());
    c.choisir_test(choix("abx"));
    assert!(!c.demarrer_test(T0));
    assert!(c.prendre_annonce().unwrap().erreur);
}

#[test]
fn un_profil_regle_se_compare_au_son_sans_egaliseur() {
    let banc = Banc::nouveau();
    let mut c = banc.ouvrir_autorise();
    c.regler_bande(5, 6.0);
    c.enregistrer_egaliseur(T0);
    c.prendre_annonce();
    let repos = banc.derniere_courbe();
    assert_eq!(
        c.vue_nouveau_test().verifications,
        ["Ton profil contre le son sans égaliseur"]
    );
    lancer(&mut c, 0, T0);
    assert!(c.test_en_cours() && c.touches_de_test_actives() && c.reecoute_possible());
    let vue = c.vue_duels(T0);
    assert_eq!((vue.mode, vue.duel, vue.total), ("abx", 1, 10));

    let t = verifier(&mut c, &banc, T0, |_| true);
    assert!(!c.test_en_cours());
    assert_eq!(banc.derniere_courbe(), repos);
    let vue = c.vue_verification();
    assert_eq!((vue.scores[0].bonnes, vue.scores[0].essais), (10, 10));
    assert!(vue.scores[0].entendu);
    // Rien à garder ni à activer : le profil est déjà là.
    assert_eq!(vue.proposition, Proposition::Aucune);
    c.appliquer_verification(t);
    assert!(c.prendre_annonce().is_none());
}

#[test]
fn on_garde_seulement_ce_qui_s_entend() {
    let banc = Banc::nouveau();
    let (mut c, t) = apres_un_test(&banc);
    let zones: Vec<_> = c.vue_resultat().unwrap().zones;
    let changees = zones.iter().filter(|z| z.change).count();
    assert!(changees >= 2, "il faut plusieurs changements : {zones:?}");
    let noms = c.vue_nouveau_test().verifications;
    assert_eq!(noms.len(), changees + 1);
    assert!(noms[0].starts_with("Les "), "{noms:?}");

    lancer(&mut c, 0, t);
    let t = verifier(&mut c, &banc, t, |sujet| sujet == 1);
    let vue = c.vue_verification();
    assert_eq!(vue.scores.len(), changees);
    assert_eq!(vue.scores.iter().filter(|s| s.entendu).count(), 1);
    assert_eq!(vue.proposition, Proposition::GarderEntendu);

    c.appliquer_verification(t);
    let profil = c.profil_actif().unwrap();
    assert!(matches!(
        profil.version_active().origine,
        Origine::Verification
    ));
    let gains = profil.version_active().courbe.filtres.clone();
    assert_eq!(gains.iter().filter(|f| f.gain_db != 0.0).count(), 1);
    assert_eq!(banc.derniere_courbe(), profil.version_active().courbe);
    assert!(c.vue_verification().applique);
    // Un deuxième clic ne crée pas une deuxième version.
    let numero = c.profil_actif().unwrap().numero_actif();
    c.appliquer_verification(t + 1_000);
    assert_eq!(c.profil_actif().unwrap().numero_actif(), numero);
}

#[test]
fn tout_entendu_propose_d_activer_et_rien_de_garder_la_reference() {
    for (entend, attendu) in [
        (true, Proposition::Activer),
        (false, Proposition::GarderReference),
    ] {
        let banc = Banc::nouveau();
        let (mut c, t) = apres_un_test(&banc);
        lancer(&mut c, 0, t);
        let t = verifier(&mut c, &banc, t, |_| entend);
        assert_eq!(c.vue_verification().proposition, attendu);
        let nouvelle = c.resultat.as_ref().unwrap().version_nouvelle;
        c.appliquer_verification(t);
        let actif = c.profil_actif().unwrap().numero_actif();
        assert_eq!(Some(actif) == nouvelle, entend);
    }
}

#[test]
fn pause_appel_et_arret_remettent_la_courbe_du_jour() {
    let banc = Banc::nouveau();
    let mut c = banc.ouvrir_autorise();
    c.regler_bande(5, 6.0);
    c.enregistrer_egaliseur(T0);
    let repos = banc.derniere_courbe();
    lancer(&mut c, 0, T0);
    assert_ne!(banc.derniere_courbe(), repos);

    c.mettre_en_pause(T0 + 1_000);
    assert_eq!(banc.derniere_courbe(), repos);
    assert_eq!(c.vue_duels(T0 + 1_000).etat, EtatTestVue::Pause);
    assert!(!c.touches_de_test_actives());
    assert!(c.demarrer_ou_reprendre(T0 + 2_000));
    assert_ne!(banc.derniere_courbe(), repos);

    c.signaler_appel(true, T0 + 3_000);
    assert_eq!(banc.derniere_courbe(), repos);
    c.signaler_appel(false, T0 + 4_000);
    assert_ne!(banc.derniere_courbe(), repos);

    c.arreter_test(T0 + 5_000);
    assert!(!c.test_en_cours());
    assert_eq!(banc.derniere_courbe(), repos);
    assert!(c.vue_verification().scores.is_empty());
}

#[test]
fn une_absence_met_en_pause_et_le_dit() {
    let banc = Banc::nouveau();
    let mut c = banc.ouvrir_autorise();
    c.regler_bande(5, 6.0);
    c.enregistrer_egaliseur(T0);
    c.prendre_annonce();
    let repos = banc.derniere_courbe();
    lancer(&mut c, 0, T0);
    c.tic(T0 + 60 * 60 * 1_000);
    assert!(c.vue_duels(T0).pause_sans_reponse);
    assert_eq!(banc.derniere_courbe(), repos);
    assert!(c.prendre_annonce().is_some());
}

#[test]
fn pendant_la_verification_ni_reponse_trop_tot_ni_indice() {
    let banc = Banc::nouveau();
    let mut c = banc.ouvrir_autorise();
    c.regler_bande(5, 6.0);
    c.enregistrer_egaliseur(T0);
    lancer(&mut c, 0, T0);
    c.repondre(Reponse::A, T0 + 500);
    let vue = c.vue_duels(T0 + 500);
    assert_eq!((vue.duel, vue.reponse_possible), (1, false));
    assert_eq!(vue.retour, "Écoute d’abord A, B et X");
    // Les touches suffisent : maintenir F8, puis F7 pour X, puis F6 pour répondre.
    c.reecouter(Cote::B, true, T0 + 1_000);
    c.repondre(Reponse::Pareil, T0 + 2_000);
    assert_eq!(c.vue_verification().joue, 3);
    c.repondre(Reponse::A, T0 + 3_000);
    let vue = c.vue_duels(T0 + 3_000);
    assert_eq!(vue.duel, 2);
    // Ni « juste » ni « faux ».
    assert_eq!(vue.retour, "A : réponse notée");
    assert!(c.vue_verification().scores.is_empty());
    c.annuler_reponse(T0 + 4_000);
    assert_eq!(c.vue_duels(T0 + 4_000).duel, 1);
}
