//! Le pont, côté pavé.

use super::*;

/// Du centre au bord quand les essais sont montrés (dB) : ±6 dB, plus le décalage caché.
const ECHELLE_DB: f64 = 8.0;

impl Pont {
    /// À chaque image : fait entendre le point qui vient de bouger, et oublie la séance dès
    /// qu'on quitte l'écran.
    pub(super) fn suivre_pave(&mut self, fenetre: &FenetrePrincipale, ecran: Ecran, t: u64) {
        if self.controleur.vue_pave().is_none() {
            return;
        }
        if ecran == Ecran::Pave {
            self.controleur.jouer_pave(t);
            if self.controleur.vue_pave().is_some() {
                return;
            }
        } else {
            self.controleur.arreter_pave(t);
        }
        self.synchroniser(fenetre);
    }

    pub(super) fn synchroniser_pave(&self, fenetre: &FenetrePrincipale) {
        let pave = fenetre.global::<Pave>();
        pave.set_ecoute(AvantApres::code(self.controleur.avant_apres()));
        let Some(vue) = self.controleur.vue_pave() else {
            pave.set_etape(0);
            return;
        };
        pave.set_essai(vue.essai as i32);
        let Some(r) = vue.resultat else {
            pave.set_etape(1);
            pave.set_x(vue.position.0 as f32);
            pave.set_y(vue.position.1 as f32);
            pave.set_essais(ModelRc::default());
            return;
        };
        let place = |db: f64| (db / ECHELLE_DB).clamp(-1.0, 1.0) as f32;
        let essais: Vec<PointPave> = r
            .essais
            .iter()
            .map(|p| PointPave {
                x: place(p.graves_db),
                y: place(p.aigus_db),
            })
            .collect();
        pave.set_etape(2);
        pave.set_essais(ModelRc::new(VecModel::from(essais)));
        pave.set_x(place(r.moyenne.graves_db));
        pave.set_y(place(r.moyenne.aigus_db));
        pave.set_graves(r.moyenne.graves_db as f32);
        pave.set_aigus(r.moyenne.aigus_db as f32);
        pave.set_ecart(r.ecart_db as f32);
        pave.set_fiable(r.fiable);
        pave.set_change(r.courbe.is_some());
    }
}
