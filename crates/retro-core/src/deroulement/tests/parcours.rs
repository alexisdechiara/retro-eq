//! Le parcours complet : une zone après l'autre, le troisième duel dépend des deux premiers.

use super::*;
use crate::hasard::HasardGraine;
use crate::plan::plan;
use Evenement as E;

fn banc() -> Banc {
    let plan = plan(&Mode::Parcours, &version(), &[], &mut HasardGraine::new(11));
    let mut b = Banc::avec(parametres(Mode::Parcours, plan));
    b.envoyer(E::Demarrer);
    b
}

/// Répond au duel en cours : la variante si `oui`, sinon « Pareil ».
fn repondre(b: &mut Banc, oui: impl Fn(Sujet) -> bool) {
    let duel = b.d.duel_courant().unwrap();
    for cote in [Cote::A, Cote::B, Cote::A] {
        b.t += 500;
        b.envoyer(E::Reecouter { cote, appuye: true });
    }
    let reponse = match (oui(duel.sujet), duel.cote_variante()) {
        (false, _) => Reponse::Pareil,
        (true, Cote::A) => Reponse::A,
        (true, Cote::B) => Reponse::B,
    };
    b.t += 500;
    b.envoyer(E::Reponse(reponse));
}

fn plus_de(z: Zone) -> impl Fn(Sujet) -> bool {
    move |s| {
        s == Sujet::Zone {
            zone: z,
            sens: Sens::Plus,
        }
    }
}

fn sujet(b: &Banc) -> Sujet {
    b.d.duel_courant().unwrap().sujet
}

#[test]
fn une_preference_est_confirmee_par_le_troisieme_duel() {
    let mut b = banc();
    let mut etapes = Vec::new();
    while b.d.indice_courant() < 21 {
        etapes.push(b.vue().etape.unwrap());
        repondre(&mut b, plus_de(Zone::SubGraves));
    }
    let attendu: Vec<Zone> = Zone::TOUTES.into_iter().flat_map(|z| [z; 3]).collect();
    assert_eq!(etapes, attendu);
    // La vérification, puis le résultat : les sub-graves ont changé, et rien d'autre.
    assert_eq!(sujet(&b), Sujet::Verification);
    assert_eq!(b.vue().etape, None);
    repondre(&mut b, |_| true);
    let r = resultat_de(&b.tous).unwrap();
    let changees: Vec<Zone> = r
        .zones
        .iter()
        .filter(|z| z.est_changee())
        .map(|z| z.zone)
        .collect();
    assert_eq!(changees, [Zone::SubGraves]);
    // Les six autres étapes ont fini par un contrôle.
    assert_eq!(r.controles.total, 6);
}

#[test]
fn annuler_change_ce_que_le_troisieme_duel_verifie() {
    let mut b = banc();
    repondre(&mut b, |_| true);
    let premier = b.d.plan[0].sujet;
    repondre(&mut b, |_| false);
    assert_eq!(sujet(&b), premier);
    b.envoyer(E::Annuler);
    repondre(&mut b, |_| true);
    // Les deux sens ont gagné : rien à confirmer.
    assert_eq!(sujet(&b), Sujet::Controle);
}

#[test]
fn un_parcours_interrompu_se_reprend_au_meme_duel() {
    let mut b = banc();
    repondre(&mut b, plus_de(Zone::SubGraves));
    repondre(&mut b, plus_de(Zone::SubGraves));
    let troisieme = sujet(&b);
    assert_ne!(troisieme, Sujet::Controle);
    let (d, _) = Deroulement::reprendre_depuis(&b.journal, contexte(), b.t).unwrap();
    assert_eq!(d.indice_courant(), 2);
    assert_eq!(d.duel_courant().unwrap().sujet, troisieme);
}

#[test]
fn passer_l_etape_mene_a_la_zone_suivante() {
    let mut b = banc();
    repondre(&mut b, |_| false);
    b.envoyer(E::PasserEtape);
    assert_eq!(b.d.indice_courant(), 3);
    assert_eq!(b.vue().etape, Some(Zone::Graves));
    let (d, _) = Deroulement::reprendre_depuis(&b.journal, contexte(), b.t).unwrap();
    assert_eq!(d.indice_courant(), 3);
    // Tout passer finit le test sans rien changer.
    for _ in 0..6 {
        b.envoyer(E::PasserEtape);
    }
    assert!(resultat_de(&b.tous)
        .unwrap()
        .zones
        .iter()
        .all(|z| !z.est_changee()));
}

#[test]
fn hors_du_parcours_passer_l_etape_ne_fait_rien() {
    let mut b = Banc::nouveau(plan_gagnant());
    b.envoyer(E::Demarrer);
    assert!(b.envoyer(E::PasserEtape).is_empty());
    assert_eq!(b.vue().etape, None);
}

/// Même exigence que pour les autres modes (ADR-0005) : quelqu'un qui n'entend rien et
/// répond au hasard obtient rarement un profil modifié, malgré le troisième duel choisi en
/// cours de route.
#[test]
fn repondre_au_hasard_modifie_rarement_le_profil() {
    use crate::hasard::Hasard;
    use crate::plan::sujet_du_troisieme;
    use crate::resultat::calculer_resultat;
    const ESSAIS: u32 = 4_000;
    let mut hasard = HasardGraine::new(2026);
    for (choix, limite) in [
        (&[Reponse::A, Reponse::B][..], 0.05),
        (&[Reponse::A, Reponse::Pareil, Reponse::B][..], 0.15),
    ] {
        let mut modifies = 0;
        for _ in 0..ESSAIS {
            let mut p = plan(&Mode::Parcours, &version(), &[], &mut hasard);
            let mut reponses = Vec::new();
            for i in 0..p.len() {
                if i % 3 == 2 {
                    let deux = [(p[i - 2], reponses[i - 2]), (p[i - 1], reponses[i - 1])];
                    p[i].sujet = sujet_du_troisieme(&deux);
                }
                reponses.push(Some(choix[hasard.entier(choix.len() as u32) as usize]));
            }
            let r = calculer_resultat(
                &reference(),
                &version(),
                &ReglagesVariantes::default(),
                &p,
                &reponses,
                None,
                &[],
            );
            modifies += u32::from(r.a_des_changements());
        }
        let part = f64::from(modifies) / f64::from(ESSAIS);
        assert!(part < limite, "{part} avec {choix:?}");
        println!("{part} avec {choix:?}");
    }
}

#[test]
fn le_volume_est_egalise_sur_le_son_de_l_etape() {
    let un_ton = |hz: f64| {
        let mut s = Spectre::rose(96);
        let proche = s
            .frequences_hz
            .iter()
            .position(|&f| f >= hz)
            .unwrap_or_default();
        s.puissances = vec![0.0; 96];
        s.puissances[proche] = 1.0;
        s
    };
    let sons: Vec<Spectre> = Zone::TOUTES.iter().map(|z| un_ton(z.centre_hz())).collect();
    let mut b = banc();
    // Passer l'étape recalcule les courbes avec les spectres donnés.
    b.d.fixer_spectres(sons.clone());
    b.envoyer(E::PasserEtape);
    let [courbe_a, courbe_b] = [Cote::A, Cote::B].map(|cote| {
        b.t += 500;
        b.envoyer(E::Reecouter { cote, appuye: true });
        let (_, courbe) = b.appliquee.clone().unwrap();
        courbe
    });
    let ecart = |s: &Spectre| {
        retro_dsp::volume_percu_db(&courbe_a, s) - retro_dsp::volume_percu_db(&courbe_b, s)
    };
    assert!(ecart(&sons[1]).abs() < 0.05, "étape des graves");
    assert!(ecart(&sons[4]).abs() > 0.5, "le son d'une autre zone");
}
