//! Ce qu'il faut savoir d'un son entier avant de l'utiliser dans un test : sa forme d'onde,
//! son passage le plus riche, et le spectre de ce qui sera joué (pour mettre A et B au même
//! volume sans attendre de l'avoir capté).

use crate::son::Echantillon;
use crate::synthese;
use crate::zone::Zone;
use retro_dsp::analyse::Analyseur;
use retro_dsp::{frequences_log, Spectre};
use std::sync::OnceLock;

/// Points des spectres rendus.
const POINTS: usize = 96;
const TAILLE_FFT: usize = 8_192;
/// Au-dessous de ce retrait (dB) sous son maximum, une zone compte comme absente du passage.
const RETRAIT_MAX_DB: f64 = 30.0;

/// L'analyse d'un son, seconde par seconde.
#[derive(Debug, Clone, PartialEq)]
pub struct AnalyseSon {
    pub duree_ms: u64,
    /// Hauteurs (0 à 1) des barres de la forme d'onde.
    pub barres: Vec<f32>,
    secondes: Vec<Spectre>,
}

impl AnalyseSon {
    /// Analyse un signal mono. Une seconde environ pour un morceau : hors du fil de l'interface.
    pub fn nouvelle(signal: &[f32], frequence: u32, barres: Vec<f32>) -> AnalyseSon {
        let par_seconde = frequence as usize;
        let mut analyseur = Analyseur::new(TAILLE_FFT, frequence as f32);
        AnalyseSon {
            duree_ms: signal.len() as u64 * 1000 / u64::from(frequence.max(1)),
            barres,
            secondes: signal
                .chunks(par_seconde.max(1))
                .map(|s| spectre_moyen(&mut analyseur, s))
                .collect(),
        }
    }

    /// Le spectre moyen de `debut_ms..fin_ms`.
    pub fn spectre(&self, debut_ms: u64, fin_ms: u64) -> Spectre {
        let n = self.secondes.len();
        let debut = (debut_ms / 1000) as usize;
        let fin = (fin_ms.div_ceil(1000) as usize).min(n);
        somme(self.secondes.get(debut..fin).unwrap_or(&self.secondes))
    }

    /// Le passage de `longueur_ms` où le plus de zones jouent fort en même temps, chacune
    /// jugée par rapport à son propre maximum dans le morceau. C'est là que n'importe quel
    /// duel a quelque chose à faire entendre.
    pub fn passage_riche(&self, longueur_ms: u64) -> (u64, u64) {
        let longueur = longueur_ms.min(self.duree_ms);
        let largeur = (longueur / 1000).max(1) as usize;
        let zones: Vec<[f64; 7]> = self.secondes.iter().map(puissance_par_zone).collect();
        let fenetres: Vec<[f64; 7]> = zones
            .windows(largeur)
            .map(|f| std::array::from_fn(|z| f.iter().map(|s| s[z]).sum()))
            .collect();
        let max: [f64; 7] =
            std::array::from_fn(|z| fenetres.iter().map(|f| f[z]).fold(0.0, f64::max));
        let note = |f: &[f64; 7]| -> f64 {
            (0..7)
                .filter(|&z| max[z] > 0.0)
                .map(|z| (10.0 * (f[z] / max[z]).log10()).max(-RETRAIT_MAX_DB))
                .sum()
        };
        let mut meilleur = (0, f64::NEG_INFINITY);
        for (i, f) in fenetres.iter().enumerate() {
            let n = note(f);
            // Strictement mieux : à égalité, on garde le premier.
            if n > meilleur.1 + 1e-9 {
                meilleur = (i, n);
            }
        }
        let debut = (meilleur.0 as u64 * 1000).min(self.duree_ms - longueur);
        (debut, debut + longueur)
    }
}

/// Le spectre d'un échantillon préparé. Fabriqué à la première demande, puis gardé.
pub fn spectre_echantillon(echantillon: Echantillon) -> Spectre {
    // `OnceLock` : une case qu'un seul fil remplit ; les autres attendent qu'elle le soit.
    static SPECTRES: [OnceLock<Spectre>; 14] = [const { OnceLock::new() }; 14];
    SPECTRES[echantillon.index()]
        .get_or_init(|| {
            let signal = synthese::fabriquer(echantillon);
            let mut analyseur = Analyseur::new(TAILLE_FFT, synthese::FREQUENCE as f32);
            spectre_moyen(&mut analyseur, &signal)
        })
        .clone()
}

fn spectre_moyen(analyseur: &mut Analyseur, signal: &[f32]) -> Spectre {
    let blocs: Vec<Spectre> = signal
        .chunks(TAILLE_FFT)
        .map(|bloc| {
            let magnitudes = analyseur.spectre(bloc);
            analyseur.vers_spectre(&magnitudes, POINTS)
        })
        .collect();
    somme(&blocs)
}

/// Seules les proportions comptent pour la compensation de volume : une somme vaut une moyenne.
fn somme(spectres: &[Spectre]) -> Spectre {
    let mut total = Spectre {
        frequences_hz: frequences_log(POINTS),
        puissances: vec![0.0; POINTS],
    };
    for s in spectres {
        for (t, p) in total.puissances.iter_mut().zip(&s.puissances) {
            *t += p;
        }
    }
    total
}

fn puissance_par_zone(s: &Spectre) -> [f64; 7] {
    Zone::TOUTES.map(|z| {
        let (bas, haut) = z.bornes_hz();
        s.frequences_hz
            .iter()
            .zip(&s.puissances)
            .filter(|(f, _)| (bas..haut).contains(*f))
            .map(|(_, p)| p)
            .sum()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;

    const FE: u32 = 48_000;

    fn note(secondes: u32, hz: &[f32], gain: f32) -> Vec<f32> {
        (0..secondes * FE)
            .map(|i| {
                let t = i as f32 / FE as f32;
                hz.iter().map(|f| gain * (TAU * f * t).sin()).sum()
            })
            .collect()
    }

    #[test]
    fn le_passage_riche_est_celui_ou_tout_joue_ensemble() {
        let mut s = note(20, &[100.0], 0.5);
        s.extend(note(12, &[100.0, 1_000.0, 7_000.0], 0.3));
        s.extend(note(20, &[1_000.0], 0.5));
        let a = AnalyseSon::nouvelle(&s, FE, Vec::new());
        assert_eq!(a.duree_ms, 52_000);
        assert_eq!(a.passage_riche(12_000), (20_000, 32_000));
        // Plus long que le morceau : le morceau entier.
        assert_eq!(a.passage_riche(90_000), (0, 52_000));
    }

    #[test]
    fn un_son_muet_ou_tres_court_ne_fait_pas_paniquer() {
        let a = AnalyseSon::nouvelle(&vec![0.0; 1_000], FE, Vec::new());
        assert_eq!(a.passage_riche(10_000), (0, a.duree_ms));
        a.spectre(5_000, 9_000);
        let vide = AnalyseSon::nouvelle(&[], FE, Vec::new());
        assert_eq!(vide.passage_riche(10_000), (0, 0));
    }

    #[test]
    fn le_spectre_est_celui_du_passage_et_pas_du_morceau() {
        let mut s = note(5, &[100.0], 0.5);
        s.extend(note(5, &[5_500.0], 0.5));
        let a = AnalyseSon::nouvelle(&s, FE, Vec::new());
        let zones = puissance_par_zone(&a.spectre(5_000, 10_000));
        assert!(zones[Zone::Aigus.index()] > 1_000.0 * zones[Zone::Graves.index()]);
    }

    #[test]
    fn le_spectre_d_un_echantillon_penche_vers_sa_zone() {
        let z = puissance_par_zone(&spectre_echantillon(Echantillon::NappeGrave));
        assert!(z[0] > z[3]);
    }
}
