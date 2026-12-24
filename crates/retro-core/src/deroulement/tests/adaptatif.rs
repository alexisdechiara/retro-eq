//! Les duels dont le sujet dépend des réponses : duels en jeu (ADR-0020) et tournoi (ADR-0019).

use super::*;
use crate::hasard::{Hasard, HasardGraine};
use crate::plan::{plan, Preference};
use crate::tournoi::{Signature, Tour};
use Evenement as E;

fn banc(mode: Mode, graine: u64) -> Banc {
    let p = plan(&mode, &version(), &[], &mut HasardGraine::new(graine));
    let mut b = Banc::avec(parametres(mode, p));
    b.envoyer(E::Demarrer);
    b
}

const RAPIDE: Mode = Mode::DuelsEnJeu { precis: false };

/// Répond au duel en cours, d'après son sujet.
fn repondre(b: &mut Banc, avis: &mut impl FnMut(Sujet) -> Preference) {
    let duel = b.d.duel_courant().unwrap();
    for cote in [Cote::A, Cote::B, Cote::A] {
        b.t += 500;
        b.envoyer(E::Reecouter { cote, appuye: true });
    }
    let cote = match avis(duel.sujet) {
        Preference::Aucune => None,
        Preference::Reference => Some(duel.cote_reference()),
        Preference::Variante => Some(duel.cote_variante()),
    };
    b.t += 500;
    b.envoyer(E::Reponse(match cote {
        None => Reponse::Pareil,
        Some(Cote::A) => Reponse::A,
        Some(Cote::B) => Reponse::B,
    }));
}

fn finir(b: &mut Banc, mut avis: impl FnMut(Sujet) -> Preference) -> ResultatTest {
    while b.etat() != EtatTest::Termine {
        repondre(b, &mut avis);
    }
    resultat_de(&b.tous).unwrap()
}

/// Quelqu'un qui veut plus de graves, moins de présence, et entend juste.
fn oreille_fine(s: Sujet) -> Preference {
    match s {
        Sujet::Zone {
            zone: Zone::Graves,
            sens: Sens::Plus,
        }
        | Sujet::Zone {
            zone: Zone::Presence,
            sens: Sens::Moins,
        }
        | Sujet::Verification => Preference::Variante,
        Sujet::Controle => Preference::Aucune,
        _ => Preference::Reference,
    }
}

#[test]
fn les_duels_en_jeu_trouvent_les_deux_zones_en_un_test_precis() {
    for graine in 0..20 {
        let mut b = banc(Mode::DuelsEnJeu { precis: true }, graine);
        let r = finir(&mut b, oreille_fine);
        let changees: Vec<_> = r.zones.iter().filter(|z| z.est_changee()).collect();
        assert_eq!(changees.len(), 2, "graine {graine}");
        assert_eq!(changees[0].zone, Zone::Graves);
        assert!(changees[0].gain_db > 0.0 && changees[1].gain_db < 0.0);
        // La troisième victoire est allée chercher la confirmation.
        assert_eq!(changees[0].plus.variante, 3);
    }
}

#[test]
fn repondre_au_hasard_ne_change_presque_jamais_le_profil() {
    // La leçon de l'ADR-0005. Avec les paires fixes d'avant : 5 % des tests rapides.
    let mut h = HasardGraine::new(8);
    let essais = 600;
    let mut changes = 0;
    for graine in 0..essais {
        let mut b = banc(RAPIDE, graine);
        while b.d.indice_courant() < 12 {
            repondre(&mut b, &mut |_| {
                [
                    Preference::Aucune,
                    Preference::Reference,
                    Preference::Variante,
                ][h.entier(3) as usize]
            });
        }
        changes += u64::from(b.d.resultat().a_des_changements());
    }
    assert!(changes * 100 <= essais * 9, "{changes} sur {essais}");
}

#[test]
fn quand_tout_est_su_le_test_finit_plus_tot_et_annuler_le_rallonge() {
    let mut b = banc(Mode::DuelsEnJeu { precis: true }, 5);
    assert_eq!(b.vue().total, 30);
    while !b.vue().est_verification {
        repondre(&mut b, &mut oreille_fine);
    }
    let joues = b.vue().historique.len();
    assert!(joues < 28, "{joues}");
    // Le journal dit la même chose, relu depuis le début.
    let (d, _) = Deroulement::reprendre_depuis(&b.journal, contexte(), b.t).unwrap();
    assert_eq!(d.vue(b.t).total as usize, joues + 1);
    b.envoyer(E::Annuler);
    assert_eq!(b.vue().total, 30);
    let r = finir(&mut b, oreille_fine);
    assert!(r.recommandee);
}

#[test]
fn deux_duels_de_suite_ne_portent_pas_sur_le_meme_changement() {
    let mut b = banc(Mode::DuelsEnJeu { precis: true }, 5);
    finir(&mut b, oreille_fine);
    let sujets: Vec<Sujet> = b.vue().historique.iter().map(|d| d.sujet).collect();
    // Tant qu'il reste autre chose à demander, donc pas en toute fin de test.
    for w in sujets[..10].windows(2) {
        assert!(w[0] != w[1] || w[0] == Sujet::Controle, "{sujets:?}");
    }
}

#[test]
fn annuler_rend_le_duel_que_la_reponse_avait_change() {
    let mut b = banc(RAPIDE, 3);
    let premier = b.d.duel_courant().unwrap().sujet;
    let mut contre = |_| Preference::Reference;
    repondre(&mut b, &mut contre);
    let apres_defaite = b.d.duel_courant().unwrap().sujet;
    b.envoyer(E::Annuler);
    assert_eq!(b.d.duel_courant().unwrap().sujet, premier);
    repondre(&mut b, &mut |_| Preference::Aucune);
    assert_ne!(b.d.duel_courant().unwrap().sujet, apres_defaite);
}

#[test]
fn un_test_adaptatif_interrompu_se_reprend_a_l_identique() {
    for mode in [RAPIDE, Mode::Tournoi] {
        for graine in 0..10 {
            for arret in 1..8 {
                let mut b = banc(mode.clone(), graine);
                let mut h = HasardGraine::new(graine);
                for _ in 0..arret {
                    repondre(&mut b, &mut |_| {
                        if h.pile_ou_face() {
                            Preference::Variante
                        } else {
                            Preference::Reference
                        }
                    });
                }
                if b.etat() == EtatTest::Termine {
                    continue;
                }
                let sujet = b.d.duel_courant().unwrap().sujet;
                let (d, _) = Deroulement::reprendre_depuis(&b.journal, contexte(), b.t).unwrap();
                assert_eq!(d.duel_courant().unwrap().sujet, sujet);
                assert_eq!(d.vue(b.t).historique, b.vue().historique);
            }
        }
    }
}

/// Préfère toujours celle qui vient en premier dans cette liste.
fn classement(ordre: [Signature; 3]) -> impl FnMut(Sujet) -> Preference {
    move |s| {
        let rang = |x: Signature| ordre.iter().position(|&o| o == x).unwrap_or(9);
        match s {
            Sujet::Rencontre { premiere, seconde } => match rang(premiere).cmp(&rang(seconde)) {
                std::cmp::Ordering::Less => Preference::Reference,
                std::cmp::Ordering::Equal => Preference::Aucune,
                std::cmp::Ordering::Greater => Preference::Variante,
            },
            _ => Preference::Variante,
        }
    }
}

#[test]
fn la_signature_preferee_gagne_le_tournoi_ou_qu_elle_soit_dans_le_tableau() {
    for graine in 0..40 {
        for favorite in Signature::TOUTES {
            let mut b = banc(Mode::Tournoi, graine);
            let r = finir(&mut b, classement([favorite; 3]));
            assert_eq!(r.tournoi.unwrap().gagnante, favorite);
            assert_eq!(r.nouvelle_courbe, favorite.courbe(&reference()));
            // Neutre est le réglage du jour : rien à vérifier ni à activer.
            let change = favorite != Signature::Neutre;
            assert_eq!(b.vue().historique.len(), if change { 8 } else { 7 });
            assert_eq!(r.recommandee, change);
            assert_eq!(r.confiance, crate::Confiance::Indice);
            assert_eq!(r.nouveaux_pas, version().pas_par_zone);
        }
    }
}

#[test]
fn les_tours_du_tournoi_sont_annonces() {
    let mut b = banc(Mode::Tournoi, 1);
    let mut tours = Vec::new();
    while b.etat() != EtatTest::Termine {
        tours.push(b.vue().tour);
        repondre(&mut b, &mut |_| Preference::Variante);
    }
    let (q, d) = (Some(Tour::Quart), Some(Tour::Demie));
    assert_eq!(tours, [q, q, q, q, d, d, Some(Tour::Finale), None]);
}

#[test]
fn toujours_pareil_garde_le_reglage_du_jour() {
    for graine in 0..40 {
        let mut b = banc(Mode::Tournoi, graine);
        let r = finir(&mut b, |_| Preference::Aucune);
        assert_eq!(r.tournoi.unwrap().gagnante, Signature::Neutre);
        assert!(!r.a_des_changements());
    }
}

#[test]
fn perdre_la_verification_laisse_la_gagnante_non_recommandee() {
    let mut b = banc(Mode::Tournoi, 2);
    let r = finir(&mut b, |s| match s {
        Sujet::Verification => Preference::Reference,
        s => classement([Signature::Chaude; 3])(s),
    });
    assert_eq!(r.tournoi.unwrap().gagnante, Signature::Chaude);
    assert!(!r.recommandee);
}
