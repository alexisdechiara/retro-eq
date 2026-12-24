//! Écouter le réglage d'avant et celui d'après sur l'écran Résultat, sans rien activer.
//!
//! C'est une écoute, pas un choix : ni profil, ni version, ni `etat-moteur.json` ne changent.
//! La courbe du jour revient dès qu'on quitte l'écran, et au prochain démarrage si l'appli
//! s'est arrêtée entre-temps.

use super::{Controleur, ErreurControleur, DELAI_NOUVELLE_TENTATIVE_MS};
use retro_dsp::{egaliser_volumes, Courbe};

/// Le réglage écouté sur l'écran Résultat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AvantApres {
    Avant,
    Apres,
}

impl Controleur {
    /// Fait entendre l'un des deux réglages du dernier résultat. Demander celui qui joue déjà
    /// arrête l'écoute. Les deux sont mis au même volume, comme dans un duel : sinon le plus
    /// fort plairait davantage (ADR-0006).
    pub fn ecouter_avant_apres(&mut self, lequel: AvantApres, t: u64) {
        if self.avant_apres == Some(lequel) {
            return self.arreter_avant_apres(t);
        }
        self.tenter(|c| {
            c.exiger_pas_de_test()?;
            if c.options.moteur_absent {
                return Err(ErreurControleur::MoteurAbsent);
            }
            if !c.reglages.moteur_autorise {
                return Err(ErreurControleur::MoteurNonAutorise);
            }
            let vue = c.vue_resultat().ok_or(ErreurControleur::AucunResultat)?;
            let (avant, apres) =
                egaliser_volumes(&vue.courbe_reference, &vue.courbe_nouvelle, &c.spectre);
            c.appliquer_au_moteur(match lequel {
                AvantApres::Avant => &avant,
                AvantApres::Apres => &apres,
            })?;
            // Après l'envoi : `noter_courbe_moteur` oublie l'écoute à chaque nouvelle courbe.
            c.avant_apres = Some(lequel);
            Ok(None)
        });
    }

    /// Remet la courbe du jour. Sans effet si rien n'est écouté. Si le moteur la refuse, `tic`
    /// la retentera : un réglage seulement écouté ne doit pas rester en place.
    pub fn arreter_avant_apres(&mut self, t: u64) {
        if self.avant_apres.take().is_none() {
            return;
        }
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

    pub fn avant_apres(&self) -> Option<AvantApres> {
        self.avant_apres
    }
}
