//! Les applis qui prennent le dessus sur Retro EQ : les reconnaître, décider quand poser la
//! question, et suivre leur fermeture une fois l'accord donné.
//!
//! Rien ici ne regarde le système : l'appelant donne ce qu'il a constaté ([`Constat`]) et
//! l'heure, et la [`Veille`] rend ce qu'il faut montrer. C'est donc testable sans Windows.
//!
//! Deux façons de gêner, à ne pas confondre :
//!
//! - **remplacer** : Peace pilote le même Equalizer APO que nous et réécrit sa configuration.
//!   La fermer suffit, puis on remet notre profil ;
//! - **s'ajouter** : FxSound et SteelSeries Sonar traitent le son par leur propre sortie
//!   virtuelle. Les arrêter de force peut couper le son du PC tant que Windows pointe sur
//!   cette sortie : on prévient, mais on ne les ferme jamais.

use std::collections::BTreeSet;

/// Temps laissé à une appli pour se fermer avant de dire qu'elle résiste.
pub const DELAI_FERMETURE_MS: u64 = 4_000;

/// Une appli connue pour gêner Retro EQ.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AppliGenante {
    Peace,
    FxSound,
    Sonar,
}

impl AppliGenante {
    /// De la plus gênante à la moins gênante : c'est l'ordre des questions.
    pub const TOUTES: [AppliGenante; 3] = [
        AppliGenante::Peace,
        AppliGenante::FxSound,
        AppliGenante::Sonar,
    ];

    pub fn nom(self) -> &'static str {
        match self {
            AppliGenante::Peace => "Peace",
            AppliGenante::FxSound => "FxSound",
            AppliGenante::Sonar => "SteelSeries Sonar",
        }
    }

    /// Le nom de son exécutable. Sert aussi d'identifiant dans `reglages.json`.
    pub fn executable(self) -> &'static str {
        match self {
            AppliGenante::Peace => "Peace.exe",
            AppliGenante::FxSound => "FxSound.exe",
            AppliGenante::Sonar => "SteelSeriesSonar.exe",
        }
    }

    /// L'appli reconnue à ce nom d'exécutable. Windows ne distingue pas la casse.
    pub fn depuis_executable(nom: &str) -> Option<AppliGenante> {
        AppliGenante::TOUTES
            .into_iter()
            .find(|a| a.executable().eq_ignore_ascii_case(nom))
    }

    /// Retro EQ peut-il la fermer sans risquer de couper le son ?
    pub fn fermable(self) -> bool {
        self == AppliGenante::Peace
    }
}

/// Ce que l'appelant vient de constater sur le PC.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Constat {
    /// Les applis gênantes ouvertes en ce moment.
    pub ouvertes: BTreeSet<AppliGenante>,
    /// La configuration d'Equalizer APO n'est plus celle que Retro EQ a écrite.
    pub remplace: bool,
}

/// Où en est la fermeture d'une appli.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Etape {
    /// On demande l'accord.
    Demande,
    /// L'accord est donné, on attend qu'elle se ferme.
    Fermeture,
    /// Elle est restée ouverte : on propose de forcer.
    Resiste,
    /// Même de force, elle est restée ouverte : à l'utilisateur de la fermer.
    Impossible,
}

/// La question à montrer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Question {
    /// `None` : le réglage a été remplacé sans qu'on sache par quelle appli.
    pub appli: Option<AppliGenante>,
    pub etape: Etape,
    /// Le profil est remplacé en ce moment (sinon, l'appli est seulement ouverte).
    pub remplace: bool,
}

/// Ce que rend une observation.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Suite {
    pub question: Option<Question>,
    /// L'appli dont on attendait la fermeture vient de disparaître : c'est le moment de
    /// remettre notre profil, pas avant (elle peut écrire une dernière fois en se fermant).
    pub fermee: Option<AppliGenante>,
}

#[derive(Debug, Clone, Copy)]
struct Fermeture {
    appli: AppliGenante,
    depuis_ms: u64,
    forcee: bool,
}

/// Suit les applis gênantes le temps d'une session.
#[derive(Debug, Default)]
pub struct Veille {
    /// « Pas maintenant » : on n'en reparle pas tant que l'appli reste ouverte.
    reportees: BTreeSet<AppliGenante>,
    /// De même pour un remplacement dont on ne connaît pas l'auteur.
    remplacement_reporte: bool,
    fermeture: Option<Fermeture>,
}

impl Veille {
    /// `ignorees` : les applis pour lesquelles l'utilisateur ne veut plus de question.
    pub fn observer(
        &mut self,
        constat: &Constat,
        ignorees: &BTreeSet<AppliGenante>,
        t: u64,
    ) -> Suite {
        // Fermée puis rouverte, une appli mérite une nouvelle question.
        self.reportees.retain(|a| constat.ouvertes.contains(a));
        self.remplacement_reporte &= constat.remplace;
        let mut suite = Suite::default();

        if let Some(f) = self.fermeture {
            if constat.ouvertes.contains(&f.appli) {
                let etape = if t.saturating_sub(f.depuis_ms) < DELAI_FERMETURE_MS {
                    Etape::Fermeture
                } else if f.forcee {
                    Etape::Impossible
                } else {
                    Etape::Resiste
                };
                suite.question = Some(Question {
                    appli: Some(f.appli),
                    etape,
                    remplace: constat.remplace,
                });
                return suite;
            }
            self.fermeture = None;
            suite.fermee = Some(f.appli);
        }

        let a_demander = AppliGenante::TOUTES.into_iter().find(|a| {
            constat.ouvertes.contains(a) && !ignorees.contains(a) && !self.reportees.contains(a)
        });
        // Si Peace est ouverte et que l'utilisateur a choisi de la laisser faire, on sait qui
        // a remplacé le réglage : inutile de reposer la question autrement.
        let remplacant_connu = constat.ouvertes.iter().any(|a| a.fermable());
        suite.question = if let Some(appli) = a_demander {
            Some(Question {
                appli: Some(appli),
                etape: Etape::Demande,
                remplace: constat.remplace && appli.fermable(),
            })
        } else if constat.remplace
            && !self.remplacement_reporte
            && !remplacant_connu
            && suite.fermee.is_none()
        {
            Some(Question {
                appli: None,
                etape: Etape::Demande,
                remplace: true,
            })
        } else {
            None
        };
        suite
    }

    /// L'utilisateur a accepté : on vient de demander à l'appli de se fermer (`forcee` :
    /// de l'arrêter). Sans effet pour une appli qu'on ne ferme jamais.
    pub fn fermeture_demandee(&mut self, appli: AppliGenante, forcee: bool, t: u64) {
        if appli.fermable() {
            self.fermeture = Some(Fermeture {
                appli,
                depuis_ms: t,
                forcee,
            });
        }
    }

    /// « Pas maintenant ».
    pub fn reporter(&mut self, appli: Option<AppliGenante>) {
        self.fermeture = None;
        match appli {
            Some(appli) => {
                self.reportees.insert(appli);
            }
            None => self.remplacement_reporte = true,
        }
    }

    /// L'utilisateur veut revoir la question (depuis le Diagnostic).
    pub fn redemander(&mut self, appli: AppliGenante) {
        self.reportees.remove(&appli);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use AppliGenante::*;

    fn constat(ouvertes: &[AppliGenante], remplace: bool) -> Constat {
        Constat {
            ouvertes: ouvertes.iter().copied().collect(),
            remplace,
        }
    }

    fn sans_ignorees() -> BTreeSet<AppliGenante> {
        BTreeSet::new()
    }

    /// L'appli et l'étape de la question montrée.
    fn vue(suite: Suite) -> Option<(Option<AppliGenante>, Etape)> {
        suite.question.map(|q| (q.appli, q.etape))
    }

    #[test]
    fn les_applis_se_reconnaissent_sans_tenir_compte_de_la_casse() {
        assert_eq!(AppliGenante::depuis_executable("PEACE.EXE"), Some(Peace));
        for appli in AppliGenante::TOUTES {
            assert_eq!(
                AppliGenante::depuis_executable(appli.executable()),
                Some(appli)
            );
        }
        assert_eq!(AppliGenante::depuis_executable("PeaceSetup.exe"), None);
        assert_eq!(AppliGenante::depuis_executable("retro-eq.exe"), None);
    }

    #[test]
    fn sans_conflit_on_ne_demande_rien() {
        let mut v = Veille::default();
        assert_eq!(
            v.observer(&constat(&[], false), &sans_ignorees(), 0),
            Suite::default()
        );
    }

    #[test]
    fn peace_passe_avant_les_autres_et_dit_si_elle_a_remplace_le_profil() {
        let mut v = Veille::default();
        let q = v
            .observer(&constat(&[Sonar, Peace], true), &sans_ignorees(), 0)
            .question
            .unwrap();
        assert_eq!((q.appli, q.remplace), (Some(Peace), true));
        let q = v
            .observer(&constat(&[Peace], false), &sans_ignorees(), 0)
            .question
            .unwrap();
        assert!(!q.remplace);
    }

    #[test]
    fn une_fermeture_reussie_demande_de_remettre_le_profil_une_seule_fois() {
        let mut v = Veille::default();
        v.fermeture_demandee(Peace, false, 1_000);
        let ouverte = constat(&[Peace], true);
        let s = v.observer(&ouverte, &sans_ignorees(), 1_500);
        assert_eq!(vue(s), Some((Some(Peace), Etape::Fermeture)));
        assert_eq!(s.fermee, None);
        // Peace partie, son réglage est encore en place : pas de question en plus.
        let partie = constat(&[], true);
        let s = v.observer(&partie, &sans_ignorees(), 2_000);
        assert_eq!((s.fermee, s.question), (Some(Peace), None));
        let s = v.observer(&constat(&[], false), &sans_ignorees(), 3_000);
        assert_eq!(s, Suite::default());
    }

    #[test]
    fn une_appli_qui_resiste_peut_etre_forcee_puis_on_rend_la_main() {
        let mut v = Veille::default();
        let ouverte = constat(&[Peace], false);
        v.fermeture_demandee(Peace, false, 0);
        let s = v.observer(&ouverte, &sans_ignorees(), DELAI_FERMETURE_MS);
        assert_eq!(vue(s), Some((Some(Peace), Etape::Resiste)));
        v.fermeture_demandee(Peace, true, 10_000);
        let s = v.observer(&ouverte, &sans_ignorees(), 10_100);
        assert_eq!(vue(s), Some((Some(Peace), Etape::Fermeture)));
        let s = v.observer(&ouverte, &sans_ignorees(), 20_000);
        assert_eq!(vue(s), Some((Some(Peace), Etape::Impossible)));
        // « Pas maintenant » sort de là.
        v.reporter(Some(Peace));
        assert_eq!(vue(v.observer(&ouverte, &sans_ignorees(), 20_100)), None);
    }

    #[test]
    fn pas_maintenant_vaut_tant_que_l_appli_reste_ouverte() {
        let mut v = Veille::default();
        let ouverte = constat(&[Peace], false);
        v.reporter(Some(Peace));
        assert_eq!(vue(v.observer(&ouverte, &sans_ignorees(), 0)), None);
        // Elle remplace le profil : l'utilisateur sait déjà, on ne redemande pas.
        let remplace = constat(&[Peace], true);
        assert_eq!(vue(v.observer(&remplace, &sans_ignorees(), 0)), None);
        v.observer(&constat(&[], false), &sans_ignorees(), 0);
        assert_eq!(
            vue(v.observer(&ouverte, &sans_ignorees(), 0)),
            Some((Some(Peace), Etape::Demande))
        );
    }

    #[test]
    fn une_appli_ignoree_ne_pose_jamais_de_question() {
        let mut v = Veille::default();
        let ignorees = BTreeSet::from([Peace]);
        assert_eq!(
            vue(v.observer(&constat(&[Peace], true), &ignorees, 0)),
            None
        );
        // Les autres, si.
        assert_eq!(
            vue(v.observer(&constat(&[Peace, FxSound], true), &ignorees, 0)),
            Some((Some(FxSound), Etape::Demande))
        );
    }

    #[test]
    fn redemander_annule_pas_maintenant() {
        let mut v = Veille::default();
        v.reporter(Some(Peace));
        v.redemander(Peace);
        assert!(v
            .observer(&constat(&[Peace], false), &sans_ignorees(), 0)
            .question
            .is_some());
    }

    #[test]
    fn un_remplacement_sans_auteur_connu_se_demande_aussi() {
        let mut v = Veille::default();
        let c = constat(&[], true);
        assert_eq!(
            vue(v.observer(&c, &sans_ignorees(), 0)),
            Some((None, Etape::Demande))
        );
        v.reporter(None);
        assert_eq!(vue(v.observer(&c, &sans_ignorees(), 0)), None);
        // Réglé puis de nouveau remplacé : on redemande.
        v.observer(&constat(&[], false), &sans_ignorees(), 0);
        assert!(v.observer(&c, &sans_ignorees(), 0).question.is_some());
    }

    #[test]
    fn une_appli_qui_porte_le_son_n_est_jamais_fermee() {
        let mut v = Veille::default();
        for appli in [FxSound, Sonar] {
            assert!(!appli.fermable());
            v.fermeture_demandee(appli, true, 0);
            let s = v.observer(&constat(&[appli], false), &sans_ignorees(), 1);
            assert_eq!(vue(s), Some((Some(appli), Etape::Demande)));
        }
    }
}
