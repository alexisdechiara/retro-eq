//! Les applis qui prennent le dessus sur Retro EQ (`retro_core::conflits`) : la question à
//! poser, ce que l'utilisateur y répond, et la remise de son profil ensuite.
//!
//! Le contrôleur ne ferme rien lui-même : il ne connaît pas le système. Le pont lui donne la
//! liste des applis ouvertes et ferme celle que l'utilisateur a accepté de fermer.

use super::Controleur;
use crate::textes;
use retro_core::conflits::{AppliGenante, Constat, Question, Veille};
use retro_dsp::Courbe;
use std::collections::BTreeSet;

#[derive(Default)]
pub(super) struct Etat {
    veille: Veille,
    constat: Constat,
    question: Option<Question>,
}

impl Controleur {
    fn applis_ignorees(&self) -> BTreeSet<AppliGenante> {
        let noms = self.reglages.applis_ignorees.iter();
        noms.filter_map(|n| AppliGenante::depuis_executable(n))
            .collect()
    }

    /// Reçoit les exécutables ouverts, met la question à jour et, quand l'appli qu'on fermait
    /// a disparu, remet le profil. Sans l'accord du premier lancement, Retro EQ n'a encore
    /// rien écrit : personne ne peut prendre sa place.
    pub fn signaler_applis(&mut self, executables: &[String], t: u64) {
        let ouvertes = executables
            .iter()
            .filter_map(|n| AppliGenante::depuis_executable(n))
            .collect();
        self.conflits.constat = Constat {
            ouvertes,
            remplace: self.moteur_utilisable() && self.moteur.remplace(),
        };
        self.revoir_conflits(t);
    }

    fn revoir_conflits(&mut self, t: u64) {
        if !self.moteur_utilisable() {
            self.conflits.question = None;
            return;
        }
        let ignorees = self.applis_ignorees();
        let suite = self
            .conflits
            .veille
            .observer(&self.conflits.constat, &ignorees, t);
        self.conflits.question = suite.question;
        if let Some(appli) = suite.fermee {
            if self.remettre_courbe() {
                self.annoncer(textes::annonce_appli_fermee(
                    appli.nom(),
                    self.reglages.langue,
                ));
            }
        }
    }

    /// Réécrit ce que le moteur doit faire entendre en ce moment, et remet de côté ce qu'une
    /// autre appli a mis dans sa configuration. Rend faux si le moteur a refusé.
    fn remettre_courbe(&mut self) -> bool {
        // Une référence encore refusée passe avant : c'est elle qu'on veut entendre.
        if let Some((reference, _)) = self.reference_a_remettre.clone() {
            return self.remettre(&reference);
        }
        // C'est la même courbe qu'avant : une séance de pavé ou une écoute avant / après
        // continue. On les sort le temps de l'envoi, car `noter_courbe_moteur` les efface
        // (`take` prend la valeur et laisse `None` à sa place).
        let pave = self.pave.take();
        let avant_apres = self.avant_apres.take();
        let reussi = self.remettre(&self.courbe_moteur.clone());
        self.pave = pave;
        self.avant_apres = avant_apres;
        reussi
    }

    fn remettre(&mut self, courbe: &Courbe) -> bool {
        let reussi = self.tenter(|c| c.appliquer_au_moteur(courbe).map(|()| None));
        if reussi {
            self.conflits.constat.remplace = false;
        }
        reussi
    }

    /// La question à montrer, s'il y en a une.
    pub fn conflit(&self) -> Option<Question> {
        self.conflits.question
    }

    /// Les applis gênantes ouvertes, et si le réglage est remplacé, pour le Diagnostic.
    pub fn constat_conflits(&self) -> &Constat {
        &self.conflits.constat
    }

    /// L'utilisateur accepte la fermeture : rend l'appli que le pont doit fermer.
    pub fn accepter_fermeture(&mut self, forcer: bool, t: u64) -> Option<AppliGenante> {
        let appli = self.conflits.question?.appli.filter(|a| a.fermable())?;
        self.conflits.veille.fermeture_demandee(appli, forcer, t);
        self.revoir_conflits(t);
        Some(appli)
    }

    /// « Pas maintenant ».
    pub fn reporter_conflit(&mut self, t: u64) {
        if let Some(question) = self.conflits.question {
            self.conflits.veille.reporter(question.appli);
            self.revoir_conflits(t);
        }
    }

    /// « Ne plus demander » pour cette appli. On y revient depuis le Diagnostic.
    pub fn ignorer_conflit(&mut self, t: u64) {
        if let Some(appli) = self.conflits.question.and_then(|q| q.appli) {
            let nom = appli.executable().to_string();
            self.reglages.applis_ignorees.insert(nom);
            self.sauver_reglages();
            self.annoncer(textes::annonce_appli_ignoree(
                appli.nom(),
                self.reglages.langue,
            ));
            self.reporter_conflit(t);
        }
    }

    /// Repose la question pour cette appli, même ignorée ou reportée (Diagnostic).
    pub fn redemander_conflit(&mut self, appli: AppliGenante, t: u64) {
        if self.reglages.applis_ignorees.remove(appli.executable()) {
            self.sauver_reglages();
        }
        self.conflits.veille.redemander(appli);
        self.revoir_conflits(t);
    }

    /// « Remettre mon profil », quand on ne sait pas qui l'a remplacé.
    pub fn reprendre_la_main(&mut self, t: u64) {
        if self.remettre_courbe() {
            self.annoncer(textes::annonce_profil_remis(self.reglages.langue));
        }
        self.revoir_conflits(t);
    }
}
