//! Le « Test à l'aveugle » (ABX) : entends-tu vraiment la différence ?
//!
//! Un duel ordinaire demande ce qu'on **préfère**. Ici, la question a une bonne réponse :
//! A et B sont connus (sans et avec le changement), X est l'un des deux, tiré au hasard à
//! chaque essai, et il faut dire lequel. Celui qui répond au hasard a raison une fois sur
//! deux ; à partir de 8 bonnes réponses sur 10, le hasard n'explique plus grand-chose.
//!
//! Même principe que [`crate::deroulement`] : des événements en entrée, des effets en
//! sortie, aucune horloge ni moteur ici. Et la même règle (ADR-0012) : pendant un essai on
//! n'entend que des courbes mises au même volume ; à chaque sortie (pause, fin, abandon),
//! le dernier [`EffetAbx::Appliquer`] porte la courbe de tous les jours, telle quelle.
//!
//! Rien de ce qui est public pendant le test ne dit qui est X ni combien de réponses sont
//! justes : les scores ne sortent que dans le [`BilanAbx`].

use crate::confiance::risque_hasard;
use crate::hasard::Hasard;
use crate::journal::RaisonPause;
use crate::plan::Cote;
use crate::zone::Zone;
use retro_dsp::{egaliser_volumes, Courbe, Spectre};

/// Nombre d'essais par changement à vérifier.
pub const ESSAIS_PAR_SUJET: u32 = 10;

/// Bonnes réponses à partir desquelles on tient la différence pour entendue : le hasard y
/// arrive dans 5,5 % des cas (56 chances sur 1024).
pub const BONNES_REPONSES_MIN: u32 = 8;

/// Ce qu'on peut faire jouer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stimulus {
    A,
    B,
    X,
}

/// Une différence à vérifier.
#[derive(Debug, Clone, PartialEq)]
pub struct SujetAbx {
    /// La zone changée ; `None` pour une courbe entière contre une autre.
    pub zone: Option<Zone>,
    /// Le changement de cette zone, en dB (0 pour une courbe entière).
    pub gain_db: f64,
    /// Ce que joue A : sans le changement.
    pub sans: Courbe,
    /// Ce que joue B : avec le changement.
    pub avec: Courbe,
}

/// Ce que l'appli signale. Un événement qui n'a pas de sens dans l'état courant est ignoré.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvenementAbx {
    Demarrer,
    Tic,
    Ecouter(Stimulus),
    /// « X, c'est A » ou « X, c'est B ».
    Repondre(Cote),
    /// Revient à l'essai précédent, avec le même X.
    Annuler,
    Pause,
    Reprendre,
    AppelEnCours(bool),
    Abandonner,
}

/// Ce que l'appli doit faire, dans l'ordre.
#[derive(Debug, Clone, PartialEq)]
pub enum EffetAbx {
    Appliquer(Courbe),
    Bip,
    Termine(BilanAbx),
}

/// Le score d'un sujet.
#[derive(Debug, Clone, PartialEq)]
pub struct ScoreAbx {
    pub zone: Option<Zone>,
    pub gain_db: f64,
    pub bonnes: u32,
    pub essais: u32,
}

impl ScoreAbx {
    /// La différence est-elle entendue ?
    pub fn entendu(&self) -> bool {
        self.essais == ESSAIS_PAR_SUJET && self.bonnes >= BONNES_REPONSES_MIN
    }

    /// Probabilité de faire au moins aussi bien en répondant au hasard.
    pub fn risque(&self) -> f64 {
        risque_hasard(self.bonnes, self.essais)
    }
}

/// Le résultat du test, un score par sujet, dans l'ordre joué.
#[derive(Debug, Clone, PartialEq)]
pub struct BilanAbx {
    pub scores: Vec<ScoreAbx>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EtatAbx {
    Pret,
    EnEssai,
    EnPause(RaisonPause),
    Termine,
    Abandonne,
}

/// Ce que l'écran peut montrer sans rien trahir.
#[derive(Debug, Clone, PartialEq)]
pub struct VueAbx {
    pub etat: EtatAbx,
    /// Sujet en cours, à partir de 1.
    pub sujet: u32,
    pub sujets: u32,
    pub zone: Option<Zone>,
    pub gain_db: f64,
    /// Essai en cours dans ce sujet, à partir de 1.
    pub essai: u32,
    pub joue: Option<Stimulus>,
    /// Ce qui a été entendu : A et B depuis le début du sujet, X pendant cet essai.
    pub entendu_a: bool,
    pub entendu_b: bool,
    pub entendu_x: bool,
    pub reponse_possible: bool,
}

/// La machine à états. Voir la documentation du module.
#[derive(Debug, Clone, PartialEq)]
pub struct Abx {
    sujets: Vec<SujetAbx>,
    /// Qui est X à chaque essai, tous sujets à la suite. Tiré d'avance.
    tirages: Vec<Cote>,
    reponses: Vec<Cote>,
    /// La courbe de tous les jours, remise à chaque sortie.
    repos: Courbe,
    spectre: Spectre,
    delai_ms: u64,
    bip: bool,
    etat: EtatAbx,
    joue: Option<Stimulus>,
    depuis_ms: u64,
    appel: bool,
    /// (A, B) du sujet en cours au même volume, gardés jusqu'à sa fin.
    courbes: Option<(Courbe, Courbe)>,
    entendu: [bool; 3],
}

impl Abx {
    /// `delai_ms` : sans action pendant ce temps, le test se met en pause (ADR-0012).
    pub fn nouveau(
        sujets: Vec<SujetAbx>,
        repos: Courbe,
        spectre: Spectre,
        delai_ms: u64,
        bip: bool,
        hasard: &mut impl Hasard,
    ) -> Abx {
        let total = sujets.len() * ESSAIS_PAR_SUJET as usize;
        let tirages = (0..total)
            .map(|_| {
                if hasard.pile_ou_face() {
                    Cote::A
                } else {
                    Cote::B
                }
            })
            .collect();
        Abx {
            sujets,
            tirages,
            reponses: Vec::new(),
            repos,
            spectre,
            delai_ms,
            bip,
            etat: EtatAbx::Pret,
            joue: None,
            depuis_ms: 0,
            appel: false,
            courbes: None,
            entendu: [false; 3],
        }
    }

    /// Sert à partir du prochain sujet : A et B doivent rester comparables d'un essai à l'autre.
    pub fn maj_spectre(&mut self, spectre: Spectre) {
        self.spectre = spectre;
    }

    pub fn etat(&self) -> EtatAbx {
        self.etat
    }

    /// Commencé et pas fini.
    pub fn en_cours(&self) -> bool {
        !matches!(self.etat, EtatAbx::Termine | EtatAbx::Abandonne)
    }

    fn indice_sujet(&self) -> usize {
        self.reponses.len() / ESSAIS_PAR_SUJET as usize
    }

    fn reponse_possible(&self) -> bool {
        self.etat == EtatAbx::EnEssai && self.entendu == [true; 3]
    }

    pub fn vue(&self) -> VueAbx {
        let i = self.indice_sujet().min(self.sujets.len().saturating_sub(1));
        let sujet = self.sujets.get(i);
        let essai = if self.reponses.len() >= self.tirages.len() {
            ESSAIS_PAR_SUJET
        } else {
            self.reponses.len() as u32 % ESSAIS_PAR_SUJET + 1
        };
        VueAbx {
            etat: self.etat,
            sujet: i as u32 + 1,
            sujets: self.sujets.len() as u32,
            zone: sujet.and_then(|s| s.zone),
            gain_db: sujet.map_or(0.0, |s| s.gain_db),
            essai,
            joue: self.joue,
            entendu_a: self.entendu[0],
            entendu_b: self.entendu[1],
            entendu_x: self.entendu[2],
            reponse_possible: self.reponse_possible(),
        }
    }

    pub fn traiter(&mut self, evt: EvenementAbx, t: u64) -> Vec<EffetAbx> {
        let mut effets = Vec::new();
        match evt {
            EvenementAbx::Demarrer if self.etat == EtatAbx::Pret => {
                self.jouer_ou_finir(t, &mut effets);
            }
            EvenementAbx::Tic if self.etat == EtatAbx::EnEssai => {
                if t.saturating_sub(self.depuis_ms) >= self.delai_ms {
                    self.mettre_en_pause(RaisonPause::SansReponse, &mut effets);
                }
            }
            EvenementAbx::Ecouter(s) if self.etat == EtatAbx::EnEssai => {
                self.depuis_ms = t;
                if self.joue != Some(s) {
                    self.jouer(s, &mut effets);
                }
            }
            EvenementAbx::Repondre(cote) if self.reponse_possible() => {
                self.reponses.push(cote);
                if self.bip {
                    effets.push(EffetAbx::Bip);
                }
                self.jouer_ou_finir(t, &mut effets);
            }
            EvenementAbx::Annuler if self.etat == EtatAbx::EnEssai && !self.reponses.is_empty() => {
                let avant = self.indice_sujet();
                self.reponses.pop();
                if self.indice_sujet() != avant {
                    self.oublier_sujet();
                }
                self.jouer_ou_finir(t, &mut effets);
            }
            EvenementAbx::Pause if self.etat == EtatAbx::EnEssai => {
                self.mettre_en_pause(RaisonPause::Manuelle, &mut effets);
            }
            EvenementAbx::Reprendre => {
                if matches!(self.etat, EtatAbx::EnPause(_)) && !self.appel {
                    self.jouer_ou_finir(t, &mut effets);
                }
            }
            EvenementAbx::AppelEnCours(en_cours) => {
                let change = self.appel != en_cours;
                self.appel = en_cours;
                if change && en_cours && self.etat == EtatAbx::EnEssai {
                    self.mettre_en_pause(RaisonPause::Appel, &mut effets);
                } else if change && self.etat == EtatAbx::EnPause(RaisonPause::Appel) {
                    self.jouer_ou_finir(t, &mut effets);
                }
            }
            EvenementAbx::Abandonner if self.en_cours() => {
                self.etat = EtatAbx::Abandonne;
                self.joue = None;
                effets.push(EffetAbx::Appliquer(self.repos.clone()));
            }
            _ => {}
        }
        effets
    }

    /// Met un essai sur la table, A en premier ; ou finit le test s'il n'en reste pas.
    ///
    /// On repart toujours de A : passer directement à X au lieu de A dirait, par le simple
    /// fait que le son change ou non, si X est ce qu'on vient de quitter.
    fn jouer_ou_finir(&mut self, t: u64, effets: &mut Vec<EffetAbx>) {
        self.depuis_ms = t;
        if self.reponses.len() >= self.tirages.len() {
            self.etat = EtatAbx::Termine;
            self.joue = None;
            effets.push(EffetAbx::Appliquer(self.repos.clone()));
            effets.push(EffetAbx::Termine(self.bilan()));
            return;
        }
        self.etat = EtatAbx::EnEssai;
        if (self.reponses.len() as u32).is_multiple_of(ESSAIS_PAR_SUJET) {
            self.oublier_sujet();
        }
        self.entendu[2] = false;
        self.jouer(Stimulus::A, effets);
    }

    fn oublier_sujet(&mut self) {
        self.courbes = None;
        self.entendu = [false; 3];
    }

    fn jouer(&mut self, stimulus: Stimulus, effets: &mut Vec<EffetAbx>) {
        let Some(sujet) = self.sujets.get(self.indice_sujet()) else {
            return;
        };
        let (a, b) = self
            .courbes
            .get_or_insert_with(|| egaliser_volumes(&sujet.sans, &sujet.avec, &self.spectre));
        let x = self.tirages.get(self.reponses.len()).copied();
        let courbe = match (stimulus, x) {
            (Stimulus::A, _) | (Stimulus::X, Some(Cote::A)) => a.clone(),
            _ => b.clone(),
        };
        self.joue = Some(stimulus);
        self.entendu[stimulus as usize] = true;
        effets.push(EffetAbx::Appliquer(courbe));
    }

    fn mettre_en_pause(&mut self, raison: RaisonPause, effets: &mut Vec<EffetAbx>) {
        self.etat = EtatAbx::EnPause(raison);
        self.joue = None;
        effets.push(EffetAbx::Appliquer(self.repos.clone()));
    }

    fn bilan(&self) -> BilanAbx {
        let n = ESSAIS_PAR_SUJET as usize;
        let scores = self
            .sujets
            .iter()
            .enumerate()
            .map(|(i, sujet)| {
                let paires = self.tirages.iter().zip(&self.reponses).skip(i * n).take(n);
                ScoreAbx {
                    zone: sujet.zone,
                    gain_db: sujet.gain_db,
                    bonnes: paires.clone().filter(|(x, r)| x == r).count() as u32,
                    essais: paires.count() as u32,
                }
            })
            .collect();
        BilanAbx { scores }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hasard::HasardGraine;
    use crate::zone::{variante, Sens};

    fn repos() -> Courbe {
        Courbe {
            preampli_db: -7.5,
            filtres: Vec::new(),
        }
    }

    fn sujet(zone: Zone) -> SujetAbx {
        SujetAbx {
            zone: Some(zone),
            gain_db: 4.0,
            sans: repos(),
            avec: variante(&repos(), zone, Sens::Plus, 4.0),
        }
    }

    fn abx(sujets: usize, graine: u64) -> Abx {
        let zones = [Zone::Graves, Zone::Presence, Zone::Air];
        Abx::nouveau(
            zones[..sujets].iter().map(|z| sujet(*z)).collect(),
            repos(),
            Spectre::rose(32),
            120_000,
            true,
            &mut HasardGraine::new(graine),
        )
    }

    fn courbe(effets: &[EffetAbx]) -> Option<Courbe> {
        effets.iter().rev().find_map(|e| match e {
            EffetAbx::Appliquer(c) => Some(c.clone()),
            _ => None,
        })
    }

    /// Joue un essai en écoutant tout, et répond juste ou faux.
    fn essai(abx: &mut Abx, juste: bool) -> Vec<EffetAbx> {
        let a = courbe(&abx.traiter(EvenementAbx::Ecouter(Stimulus::B), 0))
            .map(|_| courbe(&abx.traiter(EvenementAbx::Ecouter(Stimulus::A), 0)))
            .unwrap()
            .unwrap();
        let x = courbe(&abx.traiter(EvenementAbx::Ecouter(Stimulus::X), 0)).unwrap();
        let vrai = if x == a { Cote::A } else { Cote::B };
        abx.traiter(
            EvenementAbx::Repondre(if juste { vrai } else { vrai.autre() }),
            0,
        )
    }

    fn bilan(effets: &[EffetAbx]) -> BilanAbx {
        effets
            .iter()
            .find_map(|e| match e {
                EffetAbx::Termine(b) => Some(b.clone()),
                _ => None,
            })
            .unwrap()
    }

    #[test]
    fn huit_bonnes_reponses_sur_dix_suffisent_et_sept_non() {
        for (bonnes, entendu) in [(10, true), (8, true), (7, false), (0, false)] {
            let mut t = abx(1, 4);
            t.traiter(EvenementAbx::Demarrer, 0);
            let mut effets = Vec::new();
            for i in 0..10 {
                effets = essai(&mut t, i < bonnes);
            }
            let score = &bilan(&effets).scores[0];
            assert_eq!((score.bonnes, score.essais), (bonnes, 10));
            assert_eq!(score.entendu(), entendu, "{bonnes}/10");
            assert_eq!(t.etat(), EtatAbx::Termine);
            assert_eq!(courbe(&effets), Some(repos()), "la courbe du jour revient");
        }
    }

    #[test]
    fn le_seuil_laisse_moins_de_six_pour_cent_au_hasard() {
        let score = |bonnes| ScoreAbx {
            zone: None,
            gain_db: 0.0,
            bonnes,
            essais: 10,
        };
        assert!(score(8).risque() < 0.06);
        assert!(score(7).risque() > 0.15);
    }

    #[test]
    fn chaque_sujet_a_son_score() {
        let mut t = abx(3, 9);
        t.traiter(EvenementAbx::Demarrer, 0);
        let mut effets = Vec::new();
        for i in 0..30 {
            assert_eq!(t.vue().sujet, i / 10 + 1);
            assert_eq!(t.vue().essai, i % 10 + 1);
            effets = essai(&mut t, i / 10 != 1);
        }
        let b = bilan(&effets);
        let entendus: Vec<_> = b.scores.iter().map(|s| (s.zone, s.entendu())).collect();
        assert_eq!(
            entendus,
            [
                (Some(Zone::Graves), true),
                (Some(Zone::Presence), false),
                (Some(Zone::Air), true)
            ]
        );
    }

    #[test]
    fn x_est_tantot_a_tantot_b() {
        let t = abx(3, 1);
        assert!(t.tirages.contains(&Cote::A) && t.tirages.contains(&Cote::B));
    }

    #[test]
    fn on_ne_repond_qu_apres_avoir_entendu_a_b_et_x() {
        let mut t = abx(1, 2);
        t.traiter(EvenementAbx::Demarrer, 0);
        assert_eq!(t.vue().joue, Some(Stimulus::A));
        assert!(t.traiter(EvenementAbx::Repondre(Cote::A), 0).is_empty());
        t.traiter(EvenementAbx::Ecouter(Stimulus::X), 0);
        assert!(!t.vue().reponse_possible);
        t.traiter(EvenementAbx::Ecouter(Stimulus::B), 0);
        assert!(t.vue().reponse_possible);
        t.traiter(EvenementAbx::Repondre(Cote::A), 0);
        // A et B sont les mêmes d'un essai à l'autre : seul le nouveau X reste à écouter.
        let vue = t.vue();
        assert_eq!(vue.essai, 2);
        assert!(vue.entendu_a && vue.entendu_b && !vue.entendu_x);
        assert_eq!(vue.joue, Some(Stimulus::A));
    }

    #[test]
    fn a_et_b_sont_au_meme_volume_et_reecouter_le_meme_ne_fait_rien() {
        let mut t = abx(1, 2);
        let a = courbe(&t.traiter(EvenementAbx::Demarrer, 0)).unwrap();
        let b = courbe(&t.traiter(EvenementAbx::Ecouter(Stimulus::B), 0)).unwrap();
        let attendu = egaliser_volumes(
            &sujet(Zone::Graves).sans,
            &sujet(Zone::Graves).avec,
            &Spectre::rose(32),
        );
        assert_eq!((a, b), attendu);
        assert!(t.traiter(EvenementAbx::Ecouter(Stimulus::B), 0).is_empty());
    }

    #[test]
    fn chaque_sortie_remet_la_courbe_du_jour() {
        for sortie in [
            EvenementAbx::Pause,
            EvenementAbx::AppelEnCours(true),
            EvenementAbx::Abandonner,
        ] {
            let mut t = abx(1, 5);
            t.traiter(EvenementAbx::Demarrer, 0);
            t.traiter(EvenementAbx::Ecouter(Stimulus::X), 0);
            let effets = t.traiter(sortie, 0);
            assert_eq!(effets, [EffetAbx::Appliquer(repos())], "{sortie:?}");
            assert_eq!(t.vue().joue, None);
        }
    }

    #[test]
    fn sans_action_le_test_se_met_en_pause_puis_reprend_au_meme_essai() {
        let mut t = abx(1, 5);
        t.traiter(EvenementAbx::Demarrer, 0);
        essai(&mut t, true);
        t.traiter(EvenementAbx::Ecouter(Stimulus::X), 60_000);
        assert!(t.traiter(EvenementAbx::Tic, 179_999).is_empty());
        let effets = t.traiter(EvenementAbx::Tic, 180_000);
        assert_eq!(effets, [EffetAbx::Appliquer(repos())]);
        assert_eq!(t.etat(), EtatAbx::EnPause(RaisonPause::SansReponse));
        t.traiter(EvenementAbx::Reprendre, 200_000);
        assert_eq!(t.vue().essai, 2);
        assert_eq!(t.etat(), EtatAbx::EnEssai);
    }

    #[test]
    fn un_appel_bloque_la_reprise_et_sa_fin_relance_le_test() {
        let mut t = abx(1, 5);
        t.traiter(EvenementAbx::Demarrer, 0);
        t.traiter(EvenementAbx::AppelEnCours(true), 0);
        assert!(t.traiter(EvenementAbx::Reprendre, 0).is_empty());
        t.traiter(EvenementAbx::AppelEnCours(false), 0);
        assert_eq!(t.etat(), EtatAbx::EnEssai);
    }

    #[test]
    fn annuler_rejoue_l_essai_precedent_avec_le_meme_x() {
        let mut t = abx(2, 5);
        t.traiter(EvenementAbx::Demarrer, 0);
        assert!(t.traiter(EvenementAbx::Annuler, 0).is_empty());
        let tirages = t.tirages.clone();
        for _ in 0..10 {
            essai(&mut t, true);
        }
        assert_eq!((t.vue().sujet, t.vue().essai), (2, 1));
        t.traiter(EvenementAbx::Annuler, 0);
        assert_eq!((t.vue().sujet, t.vue().essai), (1, 10));
        assert_eq!(t.vue().zone, Some(Zone::Graves));
        assert!(!t.vue().entendu_x);
        assert_eq!(t.tirages, tirages);
        // On peut finir normalement après un retour en arrière.
        for _ in 0..10 {
            essai(&mut t, true);
        }
        assert_eq!(t.vue().sujet, 2);
    }
}
