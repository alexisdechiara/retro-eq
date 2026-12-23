//! Ranger les profils (ADR-0014) : les archives, puis la corbeille.
//!
//! `Controleur::profils` ne contient que les profils en service : tout ce qui parcourt cette
//! liste (cassettes, Ctrl+Alt+1 à 4, « profil contre profil ») ignore donc les autres sans avoir
//! à y penser. Les profils archivés ou jetés attendent dans `Controleur::ranges`.
//!
//! Archiver ne perd rien. Seule la corbeille efface, 30 jours plus tard ou à la demande, et
//! seulement un profil déjà archivé : il faut deux gestes pour perdre quelque chose.

use super::{dates, Controleur, ErreurControleur, Issue};
use super::{VueArchive, VueCorbeille, VueRangement};
use crate::textes;
use retro_core::{Entree, Place, Profil};

/// Entre deux recherches de profils à effacer, quand l'appli reste ouverte des semaines.
const VERIFIER_CORBEILLE_MS: u64 = 3_600_000;

impl Controleur {
    /// Sépare les profils lus sur le disque : ceux en service, et ceux qui sont rangés.
    pub(super) fn separer(profils: Vec<Profil>) -> (Vec<Profil>, Vec<Profil>) {
        profils
            .into_iter()
            .partition(|p| p.place() == Place::EnService)
    }

    /// Sort un profil de la liste. Refusé pour le profil actif : le ranger changerait le son
    /// sans qu'on l'ait demandé, et il faut toujours une référence.
    pub fn archiver_profil(&mut self, id: &str, t: u64) {
        let range = self.tenter(|c| {
            if c.actif.as_deref() == Some(id) {
                return Err(ErreurControleur::ProfilActifIndispensable);
            }
            let nom = c.deplacer(id, |p| p.archiver(t))?;
            Ok(Some(textes::annonce_profil_archive(
                &nom,
                c.reglages.langue,
            )))
        });
        self.proposer_d_annuler(range, id);
    }

    /// Met un profil archivé à la corbeille, pour 30 jours.
    pub fn jeter_profil(&mut self, id: &str, t: u64) {
        let range = self.tenter(|c| {
            let nom = c.deplacer(id, |p| p.jeter(t))?;
            Ok(Some(textes::annonce_profil_jete(&nom, c.reglages.langue)))
        });
        self.proposer_d_annuler(range, id);
    }

    /// Ajoute « Annuler » au message qui vient d'être posé ([`Self::ressortir_profil`] le fait).
    fn proposer_d_annuler(&mut self, range: bool, id: &str) {
        if let (true, Some(annonce)) = (range, self.annonce.as_mut()) {
            if !annonce.erreur {
                annonce.annuler = Some(id.to_string());
            }
        }
    }

    /// Revient d'un cran : de la corbeille aux archives, des archives à la liste. Sert aux
    /// boutons « Restaurer » et « Remettre dans mes profils », et à « Annuler ».
    pub fn ressortir_profil(&mut self, id: &str) {
        self.tenter(|c| {
            let nom = c.deplacer(id, Profil::ressortir)?;
            let en_service = c.profils.iter().any(|p| p.id() == id);
            Ok(Some(textes::annonce_profil_ressorti(
                &nom,
                en_service,
                c.reglages.langue,
            )))
        });
    }

    /// Efface pour de bon un profil de la corbeille, avec ses versions et les réponses de ses
    /// tests. Le seul geste de l'appli qu'on ne peut pas annuler.
    pub fn effacer_profil(&mut self, id: &str) {
        self.tenter(|c| {
            let nom = c.effacer(id)?;
            Ok(Some(textes::annonce_profil_efface(&nom, c.reglages.langue)))
        });
    }

    /// Efface les profils jetés depuis plus de 30 jours. Un échec (fichier ouvert ailleurs) ne
    /// dérange personne : on réessaiera à la prochaine vérification.
    pub(super) fn vider_corbeille_perimee(&mut self, t: u64) {
        if t < self.corbeille_a_verifier_ms {
            return;
        }
        self.corbeille_a_verifier_ms = t.saturating_add(VERIFIER_CORBEILLE_MS);
        let perimes: Vec<String> = self
            .ranges
            .iter()
            .filter(|p| p.place().a_effacer(t))
            .map(|p| p.id().to_string())
            .collect();
        for id in perimes {
            let _ = self.effacer(&id);
        }
    }

    /// Change un profil de place. Le disque d'abord : s'il refuse, rien ne bouge à l'écran.
    fn deplacer(&mut self, id: &str, changer: impl FnOnce(&mut Profil)) -> Issue<String> {
        let mut profil = self
            .profils
            .iter()
            .chain(&self.ranges)
            .find(|p| p.id() == id)
            .cloned()
            .ok_or(ErreurControleur::ProfilInconnu)?;
        changer(&mut profil);
        self.depot.sauver_profil(&profil)?;
        let nom = profil.nom().to_string();
        self.profils.retain(|p| p.id() != id);
        self.ranges.retain(|p| p.id() != id);
        let destination = if profil.place() == Place::EnService {
            &mut self.profils
        } else {
            &mut self.ranges
        };
        destination.push(profil);
        destination.sort_by(|a, b| a.id().cmp(b.id()));
        Ok(nom)
    }

    /// Les journaux d'abord, le profil en dernier : si l'appli s'arrête au milieu, le profil est
    /// encore dans la corbeille et l'effacement reprendra.
    fn effacer(&mut self, id: &str) -> Issue<String> {
        let profil = self
            .ranges
            .iter()
            .find(|p| p.id() == id && p.place().efface_le_ms().is_some())
            .ok_or(ErreurControleur::ProfilInconnu)?;
        let nom = profil.nom().to_string();
        for test in self.tests_du_profil(id) {
            self.depot.effacer_journal(&test)?;
        }
        self.depot.effacer_profil(id)?;
        self.ranges.retain(|p| p.id() != id);
        Ok(nom)
    }

    /// Les tests qui avaient ce profil pour référence, relus dans les journaux.
    fn tests_du_profil(&self, id: &str) -> Vec<String> {
        let du_profil = |test: &String| {
            self.depot.lire_journal(test).is_ok_and(|lecture| {
                matches!(
                    lecture.entrees.first(),
                    Some(Entree::TestDemarre { profil_id, .. }) if profil_id == id
                )
            })
        };
        self.ids_journaux().into_iter().filter(du_profil).collect()
    }

    /// Ce dont dépend [`Self::vue_rangement`], sans lire les journaux (comme
    /// `empreinte_journaux`) : tant que rien n'y change, inutile de refaire la vue.
    pub fn empreinte_rangement(&self) -> Vec<(String, Place)> {
        self.ranges
            .iter()
            .map(|p| (p.id().to_string(), p.place()))
            .collect()
    }

    /// Les cartes « Archives » et « Corbeille », la plus récente en haut.
    pub fn vue_rangement(&self) -> VueRangement {
        let l = self.reglages.langue;
        let date = |ms: u64| self.date(ms);
        let mut archives = Vec::new();
        let mut corbeille = Vec::new();
        for p in &self.ranges {
            let (id, nom) = (p.id().to_string(), p.nom().to_string());
            match p.place() {
                Place::EnService => {}
                Place::Archives { depuis_ms } => archives.push((
                    depuis_ms,
                    VueArchive {
                        id,
                        nom,
                        detail: textes::detail_archive(
                            p.versions().len(),
                            &dates::jour_mois(&date(depuis_ms)),
                            l,
                        ),
                    },
                )),
                Place::Corbeille { depuis_ms, .. } => {
                    let tests = self.tests_du_profil(p.id()).len();
                    let fin = p.place().efface_le_ms().unwrap_or(depuis_ms);
                    corbeille.push((
                        depuis_ms,
                        VueCorbeille {
                            id,
                            nom,
                            detail: textes::detail_corbeille(
                                p.versions().len(),
                                tests,
                                &dates::jour_mois_annee(&date(fin)),
                                l,
                            ),
                            avertissement: textes::avertir_effacement(tests, l).to_string(),
                        },
                    ));
                }
            }
        }
        // `Reverse` : du plus récent au plus ancien.
        archives.sort_by_key(|(depuis, _)| std::cmp::Reverse(*depuis));
        corbeille.sort_by_key(|(depuis, _)| std::cmp::Reverse(*depuis));
        VueRangement {
            archives: archives.into_iter().map(|(_, v)| v).collect(),
            corbeille: corbeille.into_iter().map(|(_, v)| v).collect(),
        }
    }
}
