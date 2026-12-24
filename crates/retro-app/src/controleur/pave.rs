//! Le pavé graves / aigus : on place un point à l'oreille, trois fois (ADR-0018).
//!
//! Comme pour l'écoute avant / après, rien n'est enregistré tant qu'on ne le demande pas :
//! la courbe du jour revient dès qu'on arrête, qu'on finit ou qu'on quitte l'écran.

use super::{Controleur, ErreurControleur, DELAI_NOUVELLE_TENTATIVE_MS};
use crate::textes;
use retro_core::{Origine, Pave, ResultatPave};
use retro_dsp::Courbe;

/// Temps minimal entre deux courbes envoyées pendant un glissement : Equalizer APO relit son
/// fichier à chaque fois, et la souris bouge bien plus souvent.
const PAS_MS: u64 = 80;

/// La séance en cours, ou finie et pas encore enregistrée.
pub(super) struct SeancePave {
    pave: Pave,
    profil_id: String,
    /// Le point a bougé depuis la dernière courbe envoyée.
    a_jouer: bool,
    joue_a_ms: u64,
}

impl SeancePave {
    pub(super) fn finie(&self) -> bool {
        self.pave.fini()
    }

    /// Ce que l'écoute avant / après compare, une fois la séance finie.
    pub(super) fn avant_apres(&self) -> Option<(Courbe, Courbe)> {
        let nouvelle = self.pave.resultat()?.courbe?;
        Some((self.pave.depart().clone(), nouvelle))
    }
}

/// Ce que l'écran du pavé affiche.
#[derive(Debug, Clone, PartialEq)]
pub struct VuePave {
    pub essai: usize,
    pub position: (f64, f64),
    pub resultat: Option<ResultatPave>,
}

impl Controleur {
    /// Commence une séance, ou la recommence. Rend vrai si elle est partie.
    pub fn commencer_pave(&mut self, t: u64) -> bool {
        self.tenter(|c| {
            c.exiger_pas_de_test()?;
            if c.options.moteur_absent {
                return Err(ErreurControleur::MoteurAbsent);
            }
            if !c.reglages.moteur_autorise {
                return Err(ErreurControleur::MoteurNonAutorise);
            }
            if c.brouillon.is_some() {
                return Err(ErreurControleur::BrouillonEnCours);
            }
            let profil = c.profil_actif()?;
            let (profil_id, depart) = (
                profil.id().to_string(),
                profil.version_active().courbe.clone(),
            );
            c.mettre_egaliseur_en_marche();
            let mut hasard = c.hasard();
            c.pave = Some(SeancePave {
                pave: Pave::nouveau(depart, c.spectre.clone(), &mut hasard),
                profil_id,
                a_jouer: true,
                joue_a_ms: 0,
            });
            c.avant_apres = None;
            Ok(None)
        });
        self.jouer_pave(t);
        self.pave.is_some()
    }

    /// Déplace le point ; le son suit à la prochaine image.
    pub fn bouger_pave(&mut self, x: f64, y: f64) {
        if let Some(seance) = self.pave.as_mut().filter(|s| !s.finie()) {
            seance.pave.bouger(x, y);
            seance.a_jouer = true;
        }
    }

    /// « C'est là ».
    pub fn valider_pave(&mut self, t: u64) {
        let mut hasard = self.hasard();
        let spectre = self.spectre.clone();
        let Some(seance) = self.pave.as_mut().filter(|s| !s.finie()) else {
            return;
        };
        seance.pave.valider(spectre, &mut hasard);
        if seance.finie() {
            self.remettre_courbe_du_jour(t);
        } else {
            seance.a_jouer = true;
            seance.joue_a_ms = 0;
            self.jouer_pave(t);
        }
    }

    /// Envoie la courbe du point si elle a changé, pas plus souvent que [`PAS_MS`].
    pub fn jouer_pave(&mut self, t: u64) {
        // On sort la séance le temps de l'envoi : `noter_courbe_moteur` efface celle qui est en
        // cours, puisque toute autre courbe envoyée veut dire qu'on fait autre chose.
        let Some(mut seance) = self.pave.take() else {
            return;
        };
        if seance.finie() || !seance.a_jouer || t < seance.joue_a_ms.saturating_add(PAS_MS) {
            self.pave = Some(seance);
            return;
        }
        match self.appliquer_au_moteur(&seance.pave.courbe_a_entendre()) {
            Ok(()) => {
                seance.a_jouer = false;
                seance.joue_a_ms = t;
                self.pave = Some(seance);
            }
            Err(e) => {
                self.remettre_courbe_du_jour(t);
                self.signaler(e);
            }
        }
    }

    /// Oublie la séance ; si elle jouait, remet la courbe du jour.
    pub fn arreter_pave(&mut self, t: u64) {
        if self.pave.take().is_some_and(|s| !s.finie()) {
            self.remettre_courbe_du_jour(t);
        }
    }

    /// Enregistre le résultat comme nouvelle version du profil, et l'active.
    pub fn enregistrer_pave(&mut self, t: u64) -> bool {
        self.tenter(|c| {
            c.exiger_pas_de_test()?;
            let (profil_id, courbe) = c
                .pave
                .as_ref()
                .and_then(|s| Some((s.profil_id.clone(), s.pave.resultat()?.courbe?)))
                .ok_or(ErreurControleur::AucunResultat)?;
            let garde = c.garder_brouillon(t)?;
            let date = c.date(t);
            // Sur une copie : si l'écriture échoue, le profil en mémoire n'a pas bougé.
            let mut profil = c.profil(&profil_id)?.clone();
            let pas = profil.version_active().pas_par_zone;
            let numero = profil.ajouter_version(courbe, Origine::Pave, pas, date);
            profil.activer(numero)?;
            c.depot.sauver_profil(&profil)?;
            let nom = profil.nom().to_string();
            *c.profil_mut(&profil_id)? = profil;
            c.actif = Some(profil_id);
            c.pave = None;
            c.sauver_etat_moteur()?;
            c.appliquer_courbe_du_jour()?;
            Ok(Some(textes::a_la_suite(
                textes::annonce_version_enregistree(numero, &nom, c.reglages.langue),
                garde,
            )))
        })
    }

    pub fn vue_pave(&self) -> Option<VuePave> {
        let pave = &self.pave.as_ref()?.pave;
        Some(VuePave {
            essai: pave.essai(),
            position: pave.position(),
            resultat: pave.resultat(),
        })
    }

    /// Remet la courbe du jour. Si le moteur la refuse, `tic` la retentera : un réglage
    /// seulement écouté ne doit pas rester en place.
    pub(super) fn remettre_courbe_du_jour(&mut self, t: u64) {
        if let Err(e) = self.appliquer_courbe_du_jour() {
            let courbe = if self.reglages.egaliseur_coupe {
                Courbe::default()
            } else {
                self.courbe_du_jour().unwrap_or_default()
            };
            self.reference_a_remettre = Some((courbe, t + DELAI_NOUVELLE_TENTATIVE_MS));
            self.signaler(e);
        }
    }
}
