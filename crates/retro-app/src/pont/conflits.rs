//! La question « une autre appli prend le dessus » : ce que le minuteur regarde, et les
//! boutons de la boîte (`ui/conflit.slint`). Les décisions sont dans le contrôleur.

use super::{montrer_fenetre, Pont};
use crate::{Conflit, EtapeConflit, FenetrePrincipale};
use retro_core::conflits::{Etape, Question};
use slint::ComponentHandle;

/// Pendant les deux premières minutes, la question ramène la fenêtre cachée : lancée avec
/// Windows, Retro EQ s'ouvre sans fenêtre, et Peace peut démarrer juste après elle. Ensuite,
/// la question attend dans la fenêtre : elle ne doit pas surgir au milieu d'un jeu.
const IMAGES_DU_DEMARRAGE: u64 = 30 * 120;

impl Pont {
    /// Regarde les applis ouvertes et montre la question s'il en faut une.
    pub(super) fn veiller_aux_conflits(&mut self, fenetre: &FenetrePrincipale, t: u64) {
        let avant = self.controleur.conflit();
        let constat = self.controleur.constat_conflits().clone();
        let ouvertes = self.systeme.applications.ouvertes();
        self.controleur.signaler_applis(&ouvertes, t);
        self.montrer_conflit(fenetre);
        if *self.controleur.constat_conflits() != constat {
            // Le Diagnostic a une ligne là-dessus.
            self.autotester(fenetre);
        }
        if avant.is_none()
            && self.controleur.conflit().is_some()
            && self.images < IMAGES_DU_DEMARRAGE
            && !fenetre.window().is_visible()
            && !self.controleur.test_en_cours()
            && !self.systeme.plein_ecran.exclusif()
        {
            montrer_fenetre(fenetre);
        }
    }

    /// Recopie la question du contrôleur dans l'interface.
    pub(super) fn montrer_conflit(&self, fenetre: &FenetrePrincipale) {
        montrer(fenetre, self.controleur.conflit());
    }

    /// L'utilisateur a dit oui : demande à l'appli de se fermer, ou l'arrête s'il a choisi de
    /// forcer. `veiller_aux_conflits` verra si elle est partie.
    pub(super) fn fermer_appli(&mut self, forcer: bool, t: u64) {
        if let Some(appli) = self.controleur.accepter_fermeture(forcer, t) {
            self.systeme.applications.fermer(appli.executable(), forcer);
        }
    }
}

/// Affiche cette question, ou ferme la boîte.
pub fn montrer(fenetre: &FenetrePrincipale, question: Option<Question>) {
    let global = fenetre.global::<Conflit>();
    let Some(q) = question else {
        global.set_etape(EtapeConflit::Aucun);
        return;
    };
    global.set_appli(q.appli.map_or("", |a| a.nom()).into());
    global.set_fermable(q.appli.is_none_or(|a| a.fermable()));
    global.set_remplace(q.remplace);
    global.set_etape(match q.etape {
        Etape::Demande => EtapeConflit::Demande,
        Etape::Fermeture => EtapeConflit::Fermeture,
        Etape::Resiste => EtapeConflit::Resiste,
        Etape::Impossible => EtapeConflit::Impossible,
    });
}
