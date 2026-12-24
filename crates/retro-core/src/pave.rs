//! Le pavé : placer un point à l'oreille, graves dans un sens et aigus dans l'autre (ADR-0018).
//!
//! Trois essais, chacun depuis un autre départ. La moyenne donne le réglage, l'écart entre les
//! essais dit si on peut s'y fier. Rien ici ne joue de son : l'appelant demande la courbe d'un
//! point et la fait entendre.

use crate::hasard::Hasard;
use crate::resultat::ajouter_fusionne;
use retro_dsp::{compensation_db, Courbe, Filtre, Spectre, TypeFiltre};

/// Nombre d'essais.
pub const ESSAIS_PAVE: usize = 3;
/// Du centre au bord du pavé (dB).
const PORTEE_DB: f64 = 6.0;
/// Décalage caché du pavé, tiré à chaque essai (dB, dans les deux sens). Sans lui, il suffirait
/// de reposer le point au même endroit de l'écran pour paraître constant sans rien écouter.
const DECALAGE_MAX_DB: f64 = 2.0;
/// Le départ d'un essai est tiré dans cette part du pavé, pour ne jamais commencer au bord.
const DEPART_MAX: f64 = 0.6;
/// Jusqu'à cet écart entre un essai et la moyenne (dB), les essais se confirment. Valeur de
/// départ, à revoir après de vrais essais.
const ECART_FIABLE_DB: f64 = 1.5;
/// Sous ce changement (dB), graves et aigus sont laissés comme avant.
const CHANGEMENT_MIN_DB: f64 = 0.5;

const GRAVES_HZ: f64 = 120.0;
const AIGUS_HZ: f64 = 4_000.0;
const Q: f64 = std::f64::consts::FRAC_1_SQRT_2;

/// Un réglage du pavé, en dB par rapport à la courbe de départ.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PointPave {
    pub graves_db: f64,
    pub aigus_db: f64,
}

impl PointPave {
    fn distance(self, autre: PointPave) -> f64 {
        (self.graves_db - autre.graves_db).hypot(self.aigus_db - autre.aigus_db)
    }

    /// La courbe de départ plus ce réglage. Refaire un pavé corrige les filtres du précédent au
    /// lieu d'en empiler d'autres.
    fn courbe(self, depart: &Courbe) -> Courbe {
        let mut courbe = depart.clone();
        for (type_filtre, frequence_hz, gain_db) in [
            (TypeFiltre::PlateauBas, GRAVES_HZ, self.graves_db),
            (TypeFiltre::PlateauHaut, AIGUS_HZ, self.aigus_db),
        ] {
            let filtre = Filtre {
                type_filtre,
                frequence_hz,
                gain_db,
                q: Q,
            };
            ajouter_fusionne(&mut courbe.filtres, filtre);
        }
        courbe
    }
}

/// Ce que donnent les trois essais.
#[derive(Debug, Clone, PartialEq)]
pub struct ResultatPave {
    pub essais: Vec<PointPave>,
    pub moyenne: PointPave,
    /// La plus grande distance d'un essai à la moyenne (dB).
    pub ecart_db: f64,
    /// Les essais se confirment.
    pub fiable: bool,
    /// La courbe à enregistrer, préampli compris ; `None` si le réglage de départ convient déjà.
    pub courbe: Option<Courbe>,
}

/// Une séance de pavé.
#[derive(Debug, Clone)]
pub struct Pave {
    depart: Courbe,
    decalage: PointPave,
    /// Où est le point sur le pavé, de -1 à 1 : graves vers la droite, aigus vers le haut.
    x: f64,
    y: f64,
    essais: Vec<PointPave>,
    spectre: Spectre,
    /// Baisse commune à tout l'essai (dB) : la position la plus forte ne sature pas, et le
    /// volume ne bouge pas d'un point à l'autre.
    marge_db: f64,
}

impl Pave {
    /// `spectre` : celui du son qui joue, sans l'effet de l'égaliseur.
    pub fn nouveau(depart: Courbe, spectre: Spectre, hasard: &mut impl Hasard) -> Pave {
        let mut pave = Pave {
            depart,
            decalage: PointPave::default(),
            x: 0.0,
            y: 0.0,
            essais: Vec::new(),
            spectre: spectre.clone(),
            marge_db: 0.0,
        };
        pave.preparer_essai(spectre, hasard);
        pave
    }

    fn preparer_essai(&mut self, spectre: Spectre, hasard: &mut impl Hasard) {
        // De -1 à 1, par pas d'un millième.
        let mut tirer = || f64::from(hasard.entier(2_001)) / 1_000.0 - 1.0;
        self.decalage = PointPave {
            graves_db: tirer() * DECALAGE_MAX_DB,
            aigus_db: tirer() * DECALAGE_MAX_DB,
        };
        self.x = tirer() * DEPART_MAX;
        self.y = tirer() * DEPART_MAX;
        self.spectre = spectre;
        // Le maximum est à un bord : on regarde les coins, les milieux des côtés et le centre.
        let mut marge = 0.0_f64;
        for x in [-1.0, 0.0, 1.0] {
            for y in [-1.0, 0.0, 1.0] {
                let courbe = self.a_volume_egal(self.point(x, y));
                marge = marge.max(courbe.gain_max_db() + courbe.preampli_db);
            }
        }
        self.marge_db = marge;
    }

    fn point(&self, x: f64, y: f64) -> PointPave {
        PointPave {
            graves_db: x * PORTEE_DB + self.decalage.graves_db,
            aigus_db: y * PORTEE_DB + self.decalage.aigus_db,
        }
    }

    fn a_volume_egal(&self, point: PointPave) -> Courbe {
        let mut courbe = point.courbe(&self.depart);
        courbe.preampli_db += compensation_db(&self.depart, &courbe, &self.spectre);
        courbe
    }

    pub fn fini(&self) -> bool {
        self.essais.len() >= ESSAIS_PAVE
    }

    /// Le numéro de l'essai en cours, à partir de 1.
    pub fn essai(&self) -> usize {
        (self.essais.len() + 1).min(ESSAIS_PAVE)
    }

    /// Où dessiner le point, de -1 à 1.
    pub fn position(&self) -> (f64, f64) {
        (self.x, self.y)
    }

    /// Déplace le point ; hors du pavé, il reste au bord.
    pub fn bouger(&mut self, x: f64, y: f64) {
        if self.fini() || !x.is_finite() || !y.is_finite() {
            return;
        }
        self.x = x.clamp(-1.0, 1.0);
        self.y = y.clamp(-1.0, 1.0);
    }

    /// Ce que le point fait entendre, au même volume partout sur le pavé.
    pub fn courbe_a_entendre(&self) -> Courbe {
        let mut courbe = self.a_volume_egal(self.point(self.x, self.y));
        courbe.preampli_db -= self.marge_db;
        courbe
    }

    /// « C'est là » : garde le point et prépare l'essai suivant.
    pub fn valider(&mut self, spectre: Spectre, hasard: &mut impl Hasard) {
        if self.fini() {
            return;
        }
        self.essais.push(self.point(self.x, self.y));
        if !self.fini() {
            self.preparer_essai(spectre, hasard);
        }
    }

    /// La courbe d'avant le pavé.
    pub fn depart(&self) -> &Courbe {
        &self.depart
    }

    /// Le résultat, une fois les trois essais faits.
    pub fn resultat(&self) -> Option<ResultatPave> {
        if !self.fini() {
            return None;
        }
        let n = self.essais.len() as f64;
        let moyenne = PointPave {
            graves_db: self.essais.iter().map(|p| p.graves_db).sum::<f64>() / n,
            aigus_db: self.essais.iter().map(|p| p.aigus_db).sum::<f64>() / n,
        };
        let ecart_db = self
            .essais
            .iter()
            .map(|p| p.distance(moyenne))
            .fold(0.0, f64::max);
        // Au demi-dB : une moyenne de trois gestes n'est pas plus précise que cela.
        let arrondi = |db: f64| (db * 2.0).round() / 2.0;
        let moyenne = PointPave {
            graves_db: arrondi(moyenne.graves_db),
            aigus_db: arrondi(moyenne.aigus_db),
        };
        let change = moyenne.graves_db.abs() >= CHANGEMENT_MIN_DB
            || moyenne.aigus_db.abs() >= CHANGEMENT_MIN_DB;
        Some(ResultatPave {
            essais: self.essais.clone(),
            moyenne,
            ecart_db,
            fiable: ecart_db <= ECART_FIABLE_DB,
            courbe: change.then(|| moyenne.courbe(&self.depart).avec_preampli_auto()),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hasard::HasardGraine;
    use retro_dsp::volume_percu_db;

    fn pave(graine: u64) -> (Pave, HasardGraine) {
        let mut hasard = HasardGraine::new(graine);
        let pave = Pave::nouveau(Courbe::default(), Spectre::rose(64), &mut hasard);
        (pave, hasard)
    }

    /// Place le point là où il fait entendre `voulu`, comme quelqu'un qui écoute vraiment.
    fn viser(pave: &mut Pave, voulu: PointPave) {
        pave.bouger(
            (voulu.graves_db - pave.decalage.graves_db) / PORTEE_DB,
            (voulu.aigus_db - pave.decalage.aigus_db) / PORTEE_DB,
        );
    }

    #[test]
    fn viser_trois_fois_le_meme_son_donne_ce_son() {
        for graine in 0..50 {
            let (mut p, mut h) = pave(graine);
            let voulu = PointPave {
                graves_db: 3.0,
                aigus_db: -2.0,
            };
            for _ in 0..ESSAIS_PAVE {
                assert!(p.resultat().is_none());
                viser(&mut p, voulu);
                p.valider(Spectre::rose(64), &mut h);
            }
            let r = p.resultat().unwrap();
            assert_eq!(r.moyenne, voulu);
            assert!(r.fiable && r.ecart_db < 1e-9);
            let gains: Vec<f64> = r
                .courbe
                .unwrap()
                .filtres
                .iter()
                .map(|f| f.gain_db)
                .collect();
            assert_eq!(gains, [3.0, -2.0]);
        }
    }

    #[test]
    fn reposer_le_point_au_meme_endroit_sans_ecouter_se_voit() {
        // Avec le décalage caché, ce geste ne paraît constant que par chance.
        let constants = (0..200)
            .filter(|graine| {
                let (mut p, mut h) = pave(*graine);
                for _ in 0..ESSAIS_PAVE {
                    p.bouger(0.5, 0.5);
                    p.valider(Spectre::rose(64), &mut h);
                }
                p.resultat().unwrap().fiable
            })
            .count();
        assert!(constants < 140, "{constants} sur 200");
    }

    #[test]
    fn le_volume_ne_bouge_pas_et_rien_ne_sature() {
        let (mut p, _) = pave(7);
        let spectre = Spectre::rose(64);
        let mut volumes = Vec::new();
        for x in -4..=4 {
            for y in -4..=4 {
                p.bouger(f64::from(x) / 4.0, f64::from(y) / 4.0);
                let courbe = p.courbe_a_entendre();
                assert!(courbe.gain_max_db() + courbe.preampli_db < 0.1);
                volumes.push(volume_percu_db(&courbe, &spectre));
            }
        }
        let max = volumes.iter().copied().fold(f64::MIN, f64::max);
        let min = volumes.iter().copied().fold(f64::MAX, f64::min);
        assert!(max - min < 0.01, "{min} à {max}");
    }

    #[test]
    fn un_reglage_de_depart_qui_convient_ne_change_rien() {
        let (mut p, mut h) = pave(3);
        for _ in 0..ESSAIS_PAVE {
            viser(&mut p, PointPave::default());
            p.valider(Spectre::rose(64), &mut h);
        }
        assert_eq!(p.resultat().unwrap().courbe, None);
        // Fini : ni déplacement ni quatrième essai.
        p.bouger(1.0, 1.0);
        p.valider(Spectre::rose(64), &mut h);
        assert_eq!(p.resultat().unwrap().essais.len(), ESSAIS_PAVE);
    }

    #[test]
    fn refaire_un_pave_n_empile_pas_les_filtres() {
        let point = |graves_db| PointPave {
            graves_db,
            aigus_db: 1.0,
        };
        let une = point(2.0).courbe(&Courbe::default());
        let deux = point(1.0).courbe(&une);
        assert_eq!(deux.filtres.len(), 2);
        assert_eq!(deux.filtres[0].gain_db, 3.0);
    }

    #[test]
    fn hors_du_pave_le_point_reste_au_bord() {
        let (mut p, _) = pave(1);
        p.bouger(4.0, -9.0);
        assert_eq!(p.position(), (1.0, -1.0));
        p.bouger(f64::NAN, 0.0);
        assert_eq!(p.position(), (1.0, -1.0));
    }
}
