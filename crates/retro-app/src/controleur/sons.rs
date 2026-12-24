//! Les tests qui apportent leur propre son : « Sur une musique », « Échantillons ciblés » et
//! « Parcours complet » (ADR-0011).
//!
//! Le contrôleur décide quoi jouer et quand ([`Controleur::son_voulu`]) ; le pont lit les
//! fichiers et joue (`lecture.rs`). Rien ici ne touche à la sortie audio.

use super::{Controleur, ErreurControleur, Issue, TestEnCours};
use crate::textes;
use retro_audio::ErreurAudio;
use retro_core::analyse_son::{spectre_echantillon, AnalyseSon};
use retro_core::reglages::INTERVALLE_MAX_MS;
use retro_core::synthese::DUREE_MS;
use retro_core::{Echantillon, Entree, EtatTest, Evenement, SourceSon, Zone};
use retro_dsp::Spectre;
use std::path::{Path, PathBuf};

/// Bornes d'une boucle. Au moins 10 s, même si la bascule peut aller plus vite : une boucle de
/// 3 s lasserait vite. Au plus la plus longue bascule, pour pouvoir changer à chaque tour.
const BOUCLE_MIN_MS: u64 = 10_000;
const BOUCLE_MAX_MS: u64 = INTERVALLE_MAX_MS as u64;
/// Longueur du passage proposé à l'ouverture d'un morceau.
const BOUCLE_PROPOSEE_MS: u64 = 20_000;

/// Quel son : un fichier, ou un échantillon préparé.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CleSon {
    Fichier(PathBuf),
    Echantillon(Echantillon),
}

/// Ce que le lecteur doit jouer en ce moment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SonVoulu {
    pub cle: CleSon,
    pub debut_ms: u64,
    pub fin_ms: u64,
    /// Le duel pour lequel il joue : la boucle repart du début à chaque nouveau duel.
    /// `None` pour une simple écoute avant le test.
    pub duel: Option<u32>,
}

/// Ce que l'utilisateur déplace sur la forme d'onde.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Poignee {
    Debut,
    Fin,
    /// Tout le passage, sans changer sa longueur.
    Passage,
}

/// Quand passer de A à B pendant un test sur une musique.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BasculeMusique {
    /// Toutes les tant de secondes.
    Secondes(u32),
    #[default]
    TourDeBoucle,
}

struct Musique {
    chemin: PathBuf,
    analyse: AnalyseSon,
    boucle: (u64, u64),
}

/// Un fichier demandé, pas encore lu.
struct Demande {
    chemin: PathBuf,
    /// La boucle à reprendre, si un test repris l'impose.
    boucle: Option<(u64, u64)>,
    /// Le pont a déjà pris la demande.
    prise: bool,
}

pub(super) struct Etat {
    musique: Option<Musique>,
    demande: Option<Demande>,
    bascule: BasculeMusique,
    echantillon: Echantillon,
    parcours: [Echantillon; 7],
    /// Ce qu'on écoute avant de lancer le test.
    ecoute: Option<CleSon>,
}

impl Default for Etat {
    fn default() -> Self {
        Etat {
            musique: None,
            demande: None,
            bascule: BasculeMusique::default(),
            echantillon: Echantillon::VoixParlee,
            parcours: Zone::TOUTES.map(|z| Echantillon::de_zone(z)[0]),
            ecoute: None,
        }
    }
}

/// Le morceau choisi, tel que l'écran le montre.
#[derive(Debug, Clone, PartialEq)]
pub struct VueMusique<'a> {
    pub nom: String,
    pub duree_ms: u64,
    pub barres: &'a [f32],
    pub debut_ms: u64,
    pub fin_ms: u64,
}

/// Les choix de son, pour l'écran « Nouveau test ».
#[derive(Debug, Clone, PartialEq)]
pub struct VueSons<'a> {
    pub musique: Option<VueMusique<'a>>,
    pub chargement: bool,
    pub bascule: BasculeMusique,
    pub echantillon: Echantillon,
    pub parcours: [Echantillon; 7],
    pub ecoute: Option<&'a CleSon>,
}

/// Le son du test en cours, pour l'écran Duels.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VueSonDuel {
    pub nom: String,
    /// Ce qu'il faut écouter dans un échantillon ; vide pour un fichier.
    pub a_ecouter: String,
    pub fichier: bool,
    /// L'étape du parcours, à partir de 1 ; 0 hors parcours et pendant la vérification.
    pub etape: usize,
}

impl Controleur {
    // ----- Choisir le son -----

    /// Demande la lecture d'un morceau. Le pont le prend avec [`Controleur::fichier_a_lire`].
    pub fn choisir_musique(&mut self, chemin: PathBuf) {
        self.tenter(|c| {
            c.exiger_pas_de_test()?;
            c.sons.ecoute = None;
            c.sons.demande = Some(Demande {
                chemin,
                boucle: None,
                prise: false,
            });
            Ok(None)
        });
    }

    /// Le fichier que le pont doit aller lire, donné une seule fois.
    pub fn fichier_a_lire(&mut self) -> Option<PathBuf> {
        let demande = self.sons.demande.as_mut()?;
        (!std::mem::replace(&mut demande.prise, true)).then(|| demande.chemin.clone())
    }

    /// Un fichier demandé a été lu, ou n'a pas pu l'être.
    pub fn fichier_lu(&mut self, chemin: &Path, resultat: Result<AnalyseSon, ErreurAudio>) {
        // Une réponse à une demande dépassée (un autre morceau choisi entre-temps).
        if self.sons.demande.as_ref().map(|d| d.chemin.as_path()) != Some(chemin) {
            return;
        }
        let boucle = self.sons.demande.take().and_then(|d| d.boucle);
        let analyse = match resultat {
            Ok(analyse) if analyse.duree_ms > 0 => analyse,
            autre => {
                return self.signaler(ErreurControleur::SonIllisible {
                    nom: nom_fichier(chemin),
                    trop_long: matches!(autre, Err(ErreurAudio::TropLong)),
                })
            }
        };
        let boucle = boucle.unwrap_or_else(|| analyse.passage_riche(BOUCLE_PROPOSEE_MS));
        self.sons.musique = Some(Musique {
            chemin: chemin.to_path_buf(),
            analyse,
            boucle,
        });
        self.fixer_spectres_du_test();
    }

    /// Change le passage joué. Refusé pendant un test : tous ses duels se jugent sur le même.
    pub fn regler_boucle(&mut self, debut_ms: u64, fin_ms: u64, poignee: Poignee) {
        if self.test_en_cours() {
            return;
        }
        if let Some(m) = self.sons.musique.as_mut() {
            m.boucle = borner_boucle(debut_ms, fin_ms, m.analyse.duree_ms, poignee);
        }
    }

    /// « Choisir le passage le plus riche pour moi », en gardant la longueur de la boucle.
    pub fn choisir_passage_riche(&mut self) {
        if self.test_en_cours() {
            return;
        }
        if let Some(m) = self.sons.musique.as_mut() {
            m.boucle = m.analyse.passage_riche(m.boucle.1 - m.boucle.0);
        }
    }

    pub fn regler_bascule_musique(&mut self, bascule: BasculeMusique) {
        self.sons.bascule = bascule;
    }

    /// L'échantillon du test « Échantillons ciblés ».
    pub fn choisir_echantillon(&mut self, echantillon: Echantillon) {
        self.sons.echantillon = echantillon;
    }

    /// Prend l'autre échantillon de cette zone pour le prochain parcours.
    pub fn changer_etape(&mut self, zone: Zone) {
        let son = &mut self.sons.parcours[zone.index()];
        *son = son.autre();
        // Si on écoutait l'ancien, on écoute le nouveau.
        let nouveau = *son;
        if self.sons.ecoute == Some(CleSon::Echantillon(nouveau.autre())) {
            self.sons.ecoute = Some(CleSon::Echantillon(nouveau));
        }
    }

    /// Écoute un échantillon avant le test, ou s'arrête s'il joue déjà.
    pub fn ecouter_echantillon(&mut self, echantillon: Echantillon) {
        self.basculer_ecoute(CleSon::Echantillon(echantillon));
    }

    /// Écoute la boucle du morceau choisi, ou l'arrête.
    pub fn ecouter_musique(&mut self) {
        if let Some(m) = &self.sons.musique {
            self.basculer_ecoute(CleSon::Fichier(m.chemin.clone()));
        }
    }

    fn basculer_ecoute(&mut self, cle: CleSon) {
        let deja = self.sons.ecoute.as_ref() == Some(&cle);
        self.sons.ecoute = (!deja && !self.test_en_cours()).then_some(cle);
    }

    pub fn arreter_ecoute(&mut self) {
        self.sons.ecoute = None;
    }

    // ----- Pendant le test -----

    /// Ce que le lecteur doit jouer maintenant ; rien pendant une pause.
    pub fn son_voulu(&self) -> Option<SonVoulu> {
        if !self.test_en_cours() {
            let cle = self.sons.ecoute.clone()?;
            let (debut_ms, fin_ms) = match (&cle, &self.sons.musique) {
                (CleSon::Fichier(_), Some(m)) => m.boucle,
                _ => (0, DUREE_MS),
            };
            return Some(SonVoulu {
                cle,
                debut_ms,
                fin_ms,
                duel: None,
            });
        }
        let test = self.test.as_ref()?;
        let source = test.son.as_ref()?;
        let vue = test.deroulement.vue(0);
        if !matches!(
            vue.etat,
            EtatTest::EnEcoute { .. } | EtatTest::AttenteReponse
        ) {
            return None;
        }
        let (cle, debut_ms, fin_ms) = match (source, source.echantillon(vue.etape)) {
            (
                SourceSon::Fichier {
                    chemin,
                    debut_ms,
                    fin_ms,
                },
                _,
            ) => (CleSon::Fichier(chemin.into()), *debut_ms, *fin_ms),
            (_, son) => (CleSon::Echantillon(son?), 0, DUREE_MS),
        };
        Some(SonVoulu {
            cle,
            debut_ms,
            fin_ms,
            duel: Some(vue.duel),
        })
    }

    /// « Changer de son » pendant un test : l'autre échantillon de la même zone. Le duel en
    /// cours repart de zéro, car il aurait été jugé sur deux sons différents.
    pub fn changer_son_du_test(&mut self, t: u64) {
        let Some(test) = self.test.as_mut() else {
            return;
        };
        let etape = test.deroulement.vue(t).etape;
        match test.son.as_mut() {
            Some(SourceSon::Echantillon(e)) => *e = e.autre(),
            Some(SourceSon::Parcours(sons)) => {
                let son = &mut sons[etape.unwrap_or(Zone::Mediums).index()];
                *son = son.autre();
            }
            _ => return,
        }
        self.journaliser_son(t);
        self.fixer_spectres_du_test();
        self.envoyer(Evenement::RecommencerDuel, t);
    }

    /// Parcours : passe tout ce qui reste de l'étape en cours.
    pub fn passer_etape(&mut self, t: u64) {
        self.envoyer(Evenement::PasserEtape, t);
    }

    /// Le son du test qui va commencer ; `None` pour ce qui joue sur le PC.
    pub(super) fn source_choisie(&self) -> Issue<Option<SourceSon>> {
        Ok(match self.choix.mode.as_str() {
            "musique" => {
                let m = self
                    .sons
                    .musique
                    .as_ref()
                    .ok_or(ErreurControleur::MusiqueManquante)?;
                Some(SourceSon::Fichier {
                    chemin: m.chemin.to_string_lossy().into_owned(),
                    debut_ms: m.boucle.0,
                    fin_ms: m.boucle.1,
                })
            }
            "echantillons" => Some(SourceSon::Echantillon(self.sons.echantillon)),
            "parcours" => Some(SourceSon::Parcours(self.sons.parcours)),
            _ => None,
        })
    }

    pub(super) fn echantillon_choisi(&self) -> Echantillon {
        self.sons.echantillon
    }

    pub(super) fn musique_choisie(&self) -> Option<String> {
        self.sons.musique.as_ref().map(|m| nom_fichier(&m.chemin))
    }

    /// La durée d'un passage de A ou B, en secondes. Un échantillon dure 10 s : on change de
    /// version à chaque tour.
    pub(super) fn intervalle_choisi_s(&self) -> u32 {
        let secondes = match (self.choix.mode.as_str(), self.sons.bascule) {
            ("echantillons" | "parcours", _) => 10,
            ("musique", BasculeMusique::Secondes(s)) => s,
            ("musique", BasculeMusique::TourDeBoucle) => {
                let (debut, fin) = self.sons.musique.as_ref().map_or((0, 20_000), |m| m.boucle);
                (fin - debut).div_ceil(1000) as u32
            }
            _ => self.choix.intervalle_s,
        };
        retro_core::reglages::borner_intervalle(secondes.saturating_mul(1000)) / 1000
    }

    /// À appeler juste après le démarrage (l'entrée « test démarré » doit rester la première
    /// du journal).
    pub(super) fn journaliser_son(&mut self, t: u64) {
        let Some(test) = self.test.as_mut() else {
            return;
        };
        let (Some(source), Some(journal)) = (test.son.clone(), test.journal.as_mut()) else {
            return;
        };
        let ecriture = journal.ajouter(&Entree::SonChoisi {
            source,
            horodatage_ms: t,
        });
        if let Err(e) = ecriture {
            self.signaler(ErreurControleur::Journal(e));
        }
    }

    /// Donne au test le spectre des sons qu'il va jouer, pour égaliser A et B dès le premier
    /// duel. Sans effet tant que le morceau n'est pas lu.
    pub(super) fn fixer_spectres_du_test(&mut self) {
        let Some(TestEnCours { son: Some(son), .. }) = self.test.as_ref() else {
            return;
        };
        let spectres: Vec<Spectre> = match son {
            SourceSon::Fichier {
                chemin,
                debut_ms,
                fin_ms,
            } => match &self.sons.musique {
                Some(m) if m.chemin == Path::new(chemin) => {
                    vec![m.analyse.spectre(*debut_ms, *fin_ms)]
                }
                _ => return,
            },
            SourceSon::Echantillon(e) => vec![spectre_echantillon(*e)],
            SourceSon::Parcours(sons) => sons.iter().map(|&e| spectre_echantillon(e)).collect(),
        };
        if let Some(test) = self.test.as_mut() {
            test.deroulement.fixer_spectres(spectres);
        }
    }

    /// Un test repris sur un morceau : il faut relire le fichier avant de reprendre.
    pub(super) fn demander_son_du_test(&mut self) {
        let Some(TestEnCours {
            son:
                Some(SourceSon::Fichier {
                    chemin,
                    debut_ms,
                    fin_ms,
                }),
            ..
        }) = self.test.as_ref()
        else {
            return self.fixer_spectres_du_test();
        };
        self.sons.demande = Some(Demande {
            chemin: chemin.into(),
            boucle: Some((*debut_ms, *fin_ms)),
            prise: false,
        });
    }

    /// Le son du test est-il prêt à jouer ? Sinon on le dit, et on relance la lecture du
    /// fichier si elle a échoué (clé USB rebranchée, fichier remis à sa place).
    pub(super) fn son_du_test_pret(&mut self) -> bool {
        let Some(TestEnCours {
            son: Some(SourceSon::Fichier { chemin, .. }),
            ..
        }) = self.test.as_ref()
        else {
            return true;
        };
        let chemin = Path::new(chemin);
        if self
            .sons
            .musique
            .as_ref()
            .is_some_and(|m| m.chemin == chemin)
        {
            return true;
        }
        let nom = nom_fichier(chemin);
        if self.sons.demande.is_none() {
            self.demander_son_du_test();
        }
        self.annoncer(textes::sons::chargement(&nom, self.reglages.langue));
        false
    }

    // ----- Vues -----

    pub fn vue_sons(&self) -> VueSons<'_> {
        VueSons {
            musique: self.sons.musique.as_ref().map(|m| VueMusique {
                nom: nom_fichier(&m.chemin),
                duree_ms: m.analyse.duree_ms,
                barres: &m.analyse.barres,
                debut_ms: m.boucle.0,
                fin_ms: m.boucle.1,
            }),
            chargement: self.sons.demande.is_some(),
            bascule: self.sons.bascule,
            echantillon: self.sons.echantillon,
            parcours: self.sons.parcours,
            ecoute: self.sons.ecoute.as_ref(),
        }
    }

    /// Le son du test en cours, s'il apporte le sien.
    pub fn vue_son_du_test(&self) -> Option<VueSonDuel> {
        let l = self.reglages.langue;
        let test = self.test.as_ref()?;
        let source = test.son.as_ref()?;
        let etape = test.deroulement.vue(0).etape;
        Some(match (source, source.echantillon(etape)) {
            (SourceSon::Fichier { chemin, .. }, _) => VueSonDuel {
                nom: nom_fichier(Path::new(chemin)),
                fichier: true,
                ..VueSonDuel::default()
            },
            (_, son) => {
                let son = son?;
                VueSonDuel {
                    nom: textes::sons::nom(son, l).to_string(),
                    a_ecouter: textes::sons::a_ecouter(son, l).to_string(),
                    fichier: false,
                    etape: etape.map_or(0, |z| z.index() + 1),
                }
            }
        })
    }
}

fn nom_fichier(chemin: &Path) -> String {
    chemin
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Ramène une boucle dans le morceau, entre 10 s et 2 min (ou tout le morceau s'il est plus
/// court). C'est le bout que l'utilisateur tient qui cède.
fn borner_boucle(debut: u64, fin: u64, duree: u64, poignee: Poignee) -> (u64, u64) {
    let mini = BOUCLE_MIN_MS.min(duree);
    let maxi = BOUCLE_MAX_MS.min(duree);
    match poignee {
        Poignee::Debut => {
            let fin = fin.clamp(mini, duree);
            (debut.clamp(fin.saturating_sub(maxi), fin - mini), fin)
        }
        Poignee::Fin => {
            let debut = debut.min(duree - mini);
            (debut, fin.clamp(debut + mini, (debut + maxi).min(duree)))
        }
        Poignee::Passage => {
            let longueur = fin.saturating_sub(debut).clamp(mini, maxi);
            let debut = debut.min(duree - longueur);
            (debut, debut + longueur)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_boucle_reste_dans_le_morceau_et_garde_une_longueur_jouable() {
        let d = 200_000;
        let b = |a, z, p| borner_boucle(a, z, d, p);
        assert_eq!(b(50_000, 70_000, Poignee::Passage), (50_000, 70_000));
        assert_eq!(b(190_000, 210_000, Poignee::Passage), (180_000, 200_000));
        assert_eq!(b(65_000, 70_000, Poignee::Debut), (60_000, 70_000));
        assert_eq!(b(0, 180_000, Poignee::Debut), (60_000, 180_000));
        assert_eq!(b(50_000, 52_000, Poignee::Fin), (50_000, 60_000));
        assert_eq!(b(50_000, 999_000, Poignee::Fin), (50_000, 170_000));
        // Un son plus court que la boucle minimale tourne en entier.
        assert_eq!(borner_boucle(3, 5, 4_000, Poignee::Fin), (0, 4_000));
    }
}
