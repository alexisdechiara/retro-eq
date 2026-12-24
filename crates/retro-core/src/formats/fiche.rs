//! La fiche « à recopier » : les valeurs à entrer à la main dans une appli qui n'importe aucun
//! fichier (INZONE Hub, Sound Connect, Spotify…).
//!
//! Ce module ne fait que le calcul ; le texte de la fiche, traduit, est écrit par l'appli.
//! Une appli à curseurs ne sait pas refaire toute la courbe : ses fréquences sont fixes, et
//! son Q n'est en général pas publié. Les curseurs sont donc une **approximation**, dont
//! l'écart est rendu avec eux.

use super::ajustement::{ajuster_cloches, cloche};
use crate::egaliseur::{BANDES_HZ, Q_BANDES};
use retro_dsp::{frequences_log, Courbe};

/// Les 6 curseurs de l'égaliseur de Spotify, en Hz.
pub const BANDES_SPOTIFY_HZ: [f64; 6] = [60.0, 150.0, 400.0, 1_000.0, 2_400.0, 15_000.0];

/// Q supposé des curseurs de Spotify, celui qu'AutoEQ retient aussi (`PEQ_CONFIGS`).
const Q_SPOTIFY: f64 = 1.0;

/// Course des curseurs, en dB de part et d'autre de 0 : ±10 dB dans INZONE Hub. Un gain
/// plus fort est ramené à cette limite, et l'écart annoncé en tient compte.
pub const COURSE_DB: f64 = 10.0;

/// Des curseurs à régler, au dB près.
#[derive(Debug, Clone, PartialEq)]
pub struct Curseurs {
    /// Fréquence (Hz) et gain (dB, entier) de chaque curseur, du grave à l'aigu.
    pub reglages: Vec<(f64, i32)>,
    /// Le plus grand écart de forme (dB) entre ces curseurs et la vraie courbe, de 40 Hz
    /// à 12 kHz. Au-delà, ni les curseurs ni les mesures ne sont fiables.
    pub ecart_max_db: f64,
}

/// Les 10 curseurs d'une octave (31 Hz à 16 kHz) les plus proches de la courbe.
pub fn dix_curseurs(courbe: &Courbe) -> Curseurs {
    curseurs(courbe, &BANDES_HZ, Q_BANDES)
}

/// Les 6 curseurs de Spotify les plus proches de la courbe.
pub fn curseurs_spotify(courbe: &Courbe) -> Curseurs {
    curseurs(courbe, &BANDES_SPOTIFY_HZ, Q_SPOTIFY)
}

fn curseurs(courbe: &Courbe, bandes_hz: &[f64], q: f64) -> Curseurs {
    // Seule la forme compte : ces applis n'ont pas de préampli à régler. L'ajustement est
    // libre de décaler l'ensemble, puis ce décalage est oublié.
    let ajuste = ajuster_cloches(&|f| courbe.reponse_db(f), bandes_hz, q);
    let reglages: Vec<(f64, i32)> = bandes_hz
        .iter()
        .zip(&ajuste.gains_db)
        .map(|(&f, g)| (f, g.clamp(-COURSE_DB, COURSE_DB).round() as i32))
        .collect();

    let ecarts: Vec<f64> = frequences_log(240)
        .into_iter()
        .filter(|f| (40.0..=12_000.0).contains(f))
        .map(|f| {
            let obtenu: f64 = reglages
                .iter()
                .map(|&(hz, g)| cloche(hz, f64::from(g), q).gain_db_a(f))
                .sum();
            obtenu - courbe.reponse_db(f)
        })
        .collect();
    // Un décalage constant n'est qu'une différence de volume : on le retire avant de mesurer.
    let decalage = ecarts.iter().sum::<f64>() / ecarts.len() as f64;
    let ecart_max_db = ecarts
        .iter()
        .map(|e| (e - decalage).abs())
        .fold(0.0, f64::max);
    Curseurs {
        reglages,
        ecart_max_db,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::egaliseur::courbe_10_bandes;
    use crate::formats::outils_de_test::courbe_melangee;
    use retro_dsp::{Filtre, TypeFiltre};

    fn gains(c: &Curseurs) -> Vec<i32> {
        c.reglages.iter().map(|&(_, g)| g).collect()
    }

    #[test]
    fn une_courbe_plate_laisse_tous_les_curseurs_a_zero() {
        for c in [
            dix_curseurs(&Courbe::default()),
            curseurs_spotify(&Courbe::default()),
        ] {
            assert!(gains(&c).iter().all(|&g| g == 0), "{c:?}");
            assert!(c.ecart_max_db < 0.01);
        }
    }

    #[test]
    fn une_courbe_a_10_bandes_se_recopie_telle_quelle() {
        let voulu = [4.0, 0.0, -3.0, 0.0, 2.0, 0.0, 0.0, -5.0, 0.0, 3.0];
        let c = dix_curseurs(&courbe_10_bandes(voulu).avec_preampli_auto());
        assert_eq!(gains(&c), voulu.map(|g| g as i32));
        assert!(c.ecart_max_db < 0.1, "{}", c.ecart_max_db);
        assert_eq!(c.reglages[0].0, 31.0);
        assert_eq!(c.reglages[9].0, 16_000.0);
    }

    #[test]
    fn le_preampli_ne_change_pas_les_curseurs() {
        let mut courbe = courbe_melangee();
        let avant = dix_curseurs(&courbe);
        courbe.preampli_db = -20.0;
        assert_eq!(dix_curseurs(&courbe), avant);
    }

    #[test]
    fn un_plateau_de_graves_monte_les_curseurs_du_bas_seulement() {
        let courbe = Courbe {
            preampli_db: 0.0,
            filtres: vec![Filtre {
                type_filtre: TypeFiltre::PlateauBas,
                frequence_hz: 105.0,
                gain_db: 6.0,
                q: 0.7,
            }],
        };
        let c = curseurs_spotify(&courbe);
        assert_eq!(c.reglages.len(), 6);
        // Le décalage d'ensemble est libre : c'est la différence grave / médium qui compte.
        assert!(c.reglages[0].1 - c.reglages[3].1 >= 3, "{c:?}");
    }

    #[test]
    fn un_gain_hors_course_est_ramene_a_la_limite_et_l_ecart_le_dit() {
        let mut fort = [0.0; 10];
        fort[5] = 18.0;
        let c = dix_curseurs(&courbe_10_bandes(fort));
        assert_eq!(c.reglages[5].1, 10);
        assert!(c.ecart_max_db > 5.0, "{}", c.ecart_max_db);
    }
}
