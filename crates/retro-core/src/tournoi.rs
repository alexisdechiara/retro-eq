//! Le tournoi : huit signatures sonores ajoutées à la référence, opposées en duels à
//! élimination directe. Quatre quarts, deux demies, une finale (ADR-0019).
//!
//! Le tableau est tiré au hasard au départ. Les demies et la finale dépendent des réponses :
//! le plan leur réserve une place, et [`rencontre`] dit qui la joue.

use crate::hasard::Hasard;
use crate::plan::{DuelPrevu, Preference, Reponse, Sujet};
use crate::resultat::ajouter_fusionne;
use retro_dsp::{Courbe, Filtre, TypeFiltre};
use serde::{Deserialize, Serialize};

/// Quatre quarts, deux demies, une finale.
pub const DUELS_TOURNOI: usize = 7;

/// Un caractère de son reconnaissable, fait de deux ou trois filtres larges.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Signature {
    /// Le réglage du jour, tel quel.
    Neutre,
    Chaude,
    EnV,
    Claire,
    Graves,
    Voix,
    Douce,
    Detaillee,
}

impl Signature {
    pub const TOUTES: [Signature; 8] = [
        Signature::Neutre,
        Signature::Chaude,
        Signature::EnV,
        Signature::Claire,
        Signature::Graves,
        Signature::Voix,
        Signature::Douce,
        Signature::Detaillee,
    ];

    /// Ce que la signature ajoute à la référence. Des écarts de 3 à 6 dB sur de larges
    /// plages : on doit les entendre en jeu, en un seul duel.
    pub fn filtres(self) -> Vec<Filtre> {
        use TypeFiltre::{Cloche, PlateauBas, PlateauHaut};
        let f = |type_filtre, frequence_hz, gain_db, q| Filtre {
            type_filtre,
            frequence_hz,
            gain_db,
            q,
        };
        match self {
            Signature::Neutre => vec![],
            Signature::Chaude => vec![
                f(PlateauBas, 250.0, 3.5, 0.71),
                f(PlateauHaut, 4_000.0, -2.5, 0.71),
            ],
            Signature::EnV => vec![
                f(PlateauBas, 100.0, 5.0, 0.71),
                f(Cloche, 1_000.0, -2.5, 0.7),
                f(PlateauHaut, 6_000.0, 4.0, 0.71),
            ],
            Signature::Claire => vec![
                f(PlateauBas, 150.0, -2.5, 0.71),
                f(PlateauHaut, 3_500.0, 3.5, 0.71),
            ],
            Signature::Graves => vec![f(PlateauBas, 100.0, 6.0, 0.71)],
            Signature::Voix => vec![
                f(PlateauBas, 120.0, -3.0, 0.71),
                f(Cloche, 2_200.0, 4.0, 0.7),
            ],
            Signature::Douce => vec![
                f(Cloche, 3_500.0, -3.5, 0.8),
                f(PlateauHaut, 7_000.0, -4.0, 0.71),
            ],
            Signature::Detaillee => vec![
                f(Cloche, 350.0, -3.0, 0.8),
                f(PlateauHaut, 8_000.0, 5.0, 0.71),
            ],
        }
    }

    /// La référence avec cette signature par-dessus, préampli automatique.
    pub fn courbe(self, reference: &Courbe) -> Courbe {
        if self == Signature::Neutre {
            return reference.clone();
        }
        let mut filtres = reference.filtres.clone();
        for filtre in self.filtres() {
            ajouter_fusionne(&mut filtres, filtre);
        }
        Courbe {
            preampli_db: reference.preampli_db,
            filtres,
        }
        .avec_preampli_auto()
    }
}

/// Le tour où se joue un duel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tour {
    Quart,
    Demie,
    Finale,
}

/// Le tour du duel `i` (à partir de 0) d'un tournoi.
pub fn tour(i: usize) -> Option<Tour> {
    match i {
        0..=3 => Some(Tour::Quart),
        4 | 5 => Some(Tour::Demie),
        6 => Some(Tour::Finale),
        _ => None,
    }
}

/// Ce que le tournoi a donné.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BilanTournoi {
    pub gagnante: Signature,
    /// Celle qu'elle a battue en finale.
    pub finaliste: Signature,
}

/// Les sept rencontres d'un tournoi. Les places des demies et de la finale sont provisoires.
pub(crate) fn sujets_du_tournoi(hasard: &mut impl Hasard) -> Vec<Sujet> {
    let mut tableau = Signature::TOUTES;
    hasard.melanger(&mut tableau);
    [(0, 1), (2, 3), (4, 5), (6, 7), (0, 2), (4, 6), (0, 4)]
        .into_iter()
        .map(|(i, j)| Sujet::Rencontre {
            premiere: tableau[i],
            seconde: tableau[j],
        })
        .collect()
}

/// Vrai si, sans préférence, c'est la seconde qui passe (voir [`gagnante`]).
fn seconde_par_defaut(seconde: Signature) -> bool {
    seconde == Signature::Neutre
}

/// Celle qui passe quand on répond « Pareil » à une rencontre.
pub fn sans_preference(premiere: Signature, seconde: Signature) -> Signature {
    if seconde_par_defaut(seconde) {
        seconde
    } else {
        premiere
    }
}

/// Qui sort d'une rencontre. Sans préférence (« Pareil », ou duel passé), le réglage du jour
/// reste s'il est en lice : on ne change rien pour rien. Sinon la première passe, et sa place
/// a été tirée au hasard.
fn gagnante(duel: &DuelPrevu, reponse: Option<Reponse>) -> Option<(Signature, Signature)> {
    let Sujet::Rencontre { premiere, seconde } = duel.sujet else {
        return None;
    };
    let seconde_passe = match reponse.map(|r| duel.preference(r)) {
        Some(Preference::Variante) => true,
        Some(Preference::Reference) => false,
        Some(Preference::Aucune) | None => seconde_par_defaut(seconde),
    };
    Some(if seconde_passe {
        (seconde, premiere)
    } else {
        (premiere, seconde)
    })
}

/// Le sujet du duel `i`, d'après les réponses déjà données. `None` pour un quart, ou s'il
/// manque les réponses dont il dépend.
pub(crate) fn rencontre(i: usize, plan: &[DuelPrevu], issues: &[Option<Reponse>]) -> Option<Sujet> {
    let (a, b) = match i {
        4 => (0, 1),
        5 => (2, 3),
        6 => (4, 5),
        _ => return None,
    };
    let sortie = |j: usize| gagnante(plan.get(j)?, *issues.get(j)?).map(|(g, _)| g);
    Some(Sujet::Rencontre {
        premiere: sortie(a)?,
        seconde: sortie(b)?,
    })
}

/// Le bilan, une fois la finale jouée. Une finale passée ne désigne personne.
pub(crate) fn bilan(plan: &[DuelPrevu], issues: &[Option<Reponse>]) -> Option<BilanTournoi> {
    let finale = DUELS_TOURNOI - 1;
    let reponse = (*issues.get(finale)?)?;
    let (gagnante, finaliste) = gagnante(plan.get(finale)?, Some(reponse))?;
    Some(BilanTournoi {
        gagnante,
        finaliste,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hasard::HasardGraine;
    use retro_dsp::frequences_log;
    use std::collections::HashSet;

    #[test]
    fn deux_signatures_different_toujours_d_au_moins_3_db_quelque_part() {
        let reference = Courbe::default();
        let courbes = Signature::TOUTES.map(|s| s.courbe(&reference));
        for (i, a) in courbes.iter().enumerate() {
            for b in &courbes[i + 1..] {
                // L'écart de forme : à volume égal, un simple décalage ne s'entend pas.
                let ecarts: Vec<f64> = frequences_log(100)
                    .into_iter()
                    .filter(|f| (40.0..14_000.0).contains(f))
                    .map(|f| a.reponse_db(f) - b.reponse_db(f))
                    .collect();
                let max = ecarts.iter().copied().fold(f64::MIN, f64::max);
                let min = ecarts.iter().copied().fold(f64::MAX, f64::min);
                assert!(max - min >= 3.0, "{a:?} contre {b:?} : {}", max - min);
            }
        }
    }

    #[test]
    fn neutre_est_la_reference_a_l_octet_pres() {
        let reference = Courbe {
            preampli_db: -7.3,
            filtres: Signature::Graves.filtres(),
        };
        assert_eq!(Signature::Neutre.courbe(&reference), reference);
        // Une signature s'ajoute à ce qui est déjà là, sans doubler un filtre identique.
        let double = Signature::Graves.courbe(&reference);
        assert_eq!(double.filtres.len(), 1);
        assert_eq!(double.filtres[0].gain_db, 12.0);
    }

    #[test]
    fn le_tableau_fait_jouer_les_huit_signatures_une_fois_en_quart() {
        let mut premieres = HashSet::new();
        for graine in 0..100 {
            let sujets = sujets_du_tournoi(&mut HasardGraine::new(graine));
            assert_eq!(sujets.len(), DUELS_TOURNOI);
            let mut vues = HashSet::new();
            for s in &sujets[..4] {
                let Sujet::Rencontre { premiere, seconde } = s else {
                    panic!("{s:?}");
                };
                vues.extend([*premiere, *seconde]);
                premieres.insert(*premiere);
            }
            assert_eq!(vues.len(), 8);
        }
        assert_eq!(
            premieres.len(),
            8,
            "le tableau change d'un tournoi à l'autre"
        );
    }
}
