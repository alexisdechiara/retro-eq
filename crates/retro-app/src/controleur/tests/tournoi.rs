//! Le tournoi, de la cassette au résultat.

use super::*;
use retro_core::Signature;

/// Préfère toujours `gagnante`, et la nouvelle version à la vérification.
fn supporter(gagnante: Signature) -> impl Fn(Sujet) -> Option<bool> {
    move |sujet| match sujet {
        Sujet::Rencontre { seconde, .. } if seconde == gagnante => Some(true),
        Sujet::Rencontre { premiere, .. } if premiere == gagnante => Some(false),
        Sujet::Verification => Some(true),
        _ => None,
    }
}

fn apres_un_tournoi(banc: &Banc, gagnante: Signature) -> (Controleur, u64) {
    let mut c = banc.ouvrir_autorise();
    c.choisir_test(choix("tournoi"));
    assert!(c.demarrer_test(T0), "{:?}", c.prendre_annonce());
    let vue = c.vue_duels(T0);
    assert_eq!((vue.mode, vue.tour, vue.total), ("tournoi", 1, 7));
    let fin = jouer(&mut c, banc, T0, supporter(gagnante));
    c.tic(fin + 1_000);
    (c, fin + 1_000)
}

#[test]
fn la_gagnante_du_tournoi_est_nommee_et_devient_une_version() {
    let banc = Banc::nouveau();
    let (mut c, t) = apres_un_tournoi(&banc, Signature::Voix);
    let vue = c.vue_resultat().unwrap();
    assert!(
        vue.resume.starts_with("« Voix en avant » gagne"),
        "{}",
        vue.resume
    );
    assert!(vue.zones.is_empty() && vue.applis.is_empty());
    assert!(vue.recommandee && !vue.active);
    assert_eq!(vue.confiance, 0, "un tournoi ne donne qu'un indice");
    assert_ne!(vue.courbe_nouvelle, vue.courbe_reference);

    // Une fois fini, le journal nomme les signatures ; la finale est avant la vérification.
    let journal = c.vue_duels(t).journal;
    assert_eq!(journal.len(), 8);
    assert!(
        journal[1].titre.contains("Voix en avant"),
        "{}",
        journal[1].titre
    );
    assert_eq!(journal[1].detail, "« Voix en avant » préféré");

    c.activer_resultat(t);
    assert_eq!(banc.derniere_courbe(), vue.courbe_nouvelle);
}

#[test]
fn si_le_reglage_du_jour_gagne_rien_ne_change() {
    let banc = Banc::nouveau();
    let (c, _) = apres_un_tournoi(&banc, Signature::Neutre);
    let vue = c.vue_resultat().unwrap();
    assert!(
        vue.resume.starts_with("Ton réglage du jour gagne"),
        "{}",
        vue.resume
    );
    assert!(!vue.recommandee);
    assert_eq!(vue.courbe_nouvelle, vue.courbe_reference);
}

#[test]
fn pendant_le_tournoi_rien_ne_dit_quel_son_joue() {
    let banc = Banc::nouveau();
    let mut c = banc.ouvrir_autorise();
    c.choisir_test(choix("tournoi"));
    c.demarrer_test(T0);
    let mut t = T0;
    for _ in 0..6 {
        t += PASSAGE;
        c.tic(t);
    }
    c.repondre(Reponse::Pareil, t);
    let ligne = &c.vue_duels(t).journal[0];
    assert_eq!(ligne.titre, "Duel 1 · réponse enregistrée");
    assert_eq!(ligne.detail, "Pareil");
}

#[test]
fn un_tournoi_ne_change_pas_le_plan_du_test_suivant() {
    let banc = Banc::nouveau();
    let (mut c, _) = apres_un_test_de_graves(&banc);
    let avant = c.historique_plan("mon-profil");
    c.choisir_test(choix("tournoi"));
    let depart = T0 + 10_000_000;
    assert!(c.demarrer_test(depart));
    let fin = jouer(&mut c, &banc, depart, supporter(Signature::Chaude));
    c.tic(fin + 1_000);
    assert_eq!(c.historique_plan("mon-profil"), avant);
}

fn apres_un_test_de_graves(banc: &Banc) -> (Controleur, u64) {
    let mut c = banc.ouvrir_autorise();
    c.choisir_test(choix("duels-en-jeu"));
    assert!(c.demarrer_test(T0));
    let fin = jouer(&mut c, banc, T0, plus_de_graves);
    c.tic(fin + 1_000);
    (c, fin + 1_000)
}
