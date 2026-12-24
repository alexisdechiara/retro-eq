//! Écouter le réglage d'avant et celui d'après, sans rien activer : sur l'écran Résultat et à
//! la fin du pavé.
//!
//! C'est une écoute, pas un choix : ni profil, ni version, ni `etat-moteur.json` ne changent.
//! La courbe du jour revient dès qu'on quitte l'écran, et au prochain démarrage si l'appli
//! s'est arrêtée entre-temps.

use super::{Controleur, ErreurControleur};
use retro_dsp::egaliser_volumes;

/// Le réglage écouté.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AvantApres {
    Avant,
    Apres,
}

impl AvantApres {
    /// Le code des écrans : 1 avant, 2 après.
    pub fn depuis(code: i32) -> AvantApres {
        if code == 1 {
            AvantApres::Avant
        } else {
            AvantApres::Apres
        }
    }

    /// Le code des écrans, 0 si rien n'est écouté.
    pub fn code(lequel: Option<AvantApres>) -> i32 {
        match lequel {
            None => 0,
            Some(AvantApres::Avant) => 1,
            Some(AvantApres::Apres) => 2,
        }
    }
}

impl Controleur {
    /// Fait entendre l'un des deux réglages du résultat affiché. Demander celui qui joue déjà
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
            // Le pavé fini passe avant : il est oublié dès qu'on quitte son écran.
            let (reference, nouvelle) = match c.pave.as_ref().and_then(|s| s.avant_apres()) {
                Some(paire) => paire,
                None => {
                    let vue = c.vue_resultat().ok_or(ErreurControleur::AucunResultat)?;
                    (vue.courbe_reference, vue.courbe_nouvelle)
                }
            };
            let (avant, apres) = egaliser_volumes(&reference, &nouvelle, &c.spectre);
            c.appliquer_au_moteur(match lequel {
                AvantApres::Avant => &avant,
                AvantApres::Apres => &apres,
            })?;
            // Après l'envoi : `noter_courbe_moteur` oublie l'écoute à chaque nouvelle courbe.
            c.avant_apres = Some(lequel);
            Ok(None)
        });
    }

    /// Remet la courbe du jour. Sans effet si rien n'est écouté.
    pub fn arreter_avant_apres(&mut self, t: u64) {
        if self.avant_apres.take().is_none() {
            return;
        }
        self.remettre_courbe_du_jour(t);
    }

    pub fn avant_apres(&self) -> Option<AvantApres> {
        self.avant_apres
    }
}
