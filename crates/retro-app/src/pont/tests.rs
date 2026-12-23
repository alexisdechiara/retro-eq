//! Le pont avec la vraie fenêtre (moteur de test de Slint, sans écran) et un système
//! simulé : ce que le minuteur et les boutons font ensemble, que ni les tests du contrôleur
//! ni les tests de clic ne voient séparément.
#![allow(clippy::unwrap_used)]

use super::*;
use crate::controleur::Options;
use retro_audio::simule::{
    BipMuet, CaptureSimulee, DetecteurAppelSimule, PleinEcranFixe, SortiesFixes,
};
use retro_core::{Entree, LectureJournal};
use retro_engine::MoteurSimule;
use std::sync::Mutex;
use tempfile::TempDir;

/// L'appli au premier plan, changée par le test pendant que le pont tourne. `Arc<Mutex<…>>`
/// parce que le trait demande une valeur qui peut changer de fil (`Send`).
#[derive(Clone, Default)]
struct PremierPlanPilote(Arc<Mutex<Option<String>>>);

impl PremierPlanPilote {
    fn mettre(&self, appli: Option<&str>) {
        *self.0.lock().unwrap() = appli.map(String::from);
    }
}

impl PremierPlan for PremierPlanPilote {
    fn appli(&self) -> Option<String> {
        self.0.lock().unwrap().clone()
    }
}

struct Banc {
    dossier: TempDir,
    fenetre: FenetrePrincipale,
    pont: Rc<RefCell<Pont>>,
    premier_plan: PremierPlanPilote,
    _minuteur: slint::Timer,
}

impl Banc {
    fn nouveau() -> Banc {
        i_slint_backend_testing::init_no_event_loop();
        let dossier = TempDir::new().unwrap();
        let options = Options {
            dossier_export: dossier.path().join("exports"),
            moteur_absent: false,
            decalage_minutes: 60,
            graine: Some(7),
            langue_systeme: Langue::Fr,
            langue_imposee: None,
        };
        let mut controleur = Controleur::ouvrir(
            dossier.path().join("donnees"),
            Box::new(MoteurSimule::nouveau()),
            options,
            horloge_systeme(),
        )
        .unwrap();
        controleur.autoriser_moteur();
        let premier_plan = PremierPlanPilote::default();
        let systeme = Systeme {
            capture: Box::new(CaptureSimulee::new()),
            premier_plan: Box::new(premier_plan.clone()),
            appel: Box::new(DetecteurAppelSimule::default()),
            plein_ecran: Box::new(PleinEcranFixe(false)),
            sorties: Box::new(SortiesFixes(Vec::new())),
            bip: Box::new(BipMuet::default()),
        };
        let fenetre = FenetrePrincipale::new().unwrap();
        let lecteur = Lecteur::new(retro_audio::simule::sortie_simulee);
        let raccourcis = Raccourcis::inertes();
        let pont = Pont::nouveau(controleur, systeme, lecteur, raccourcis, None, None);
        let (pont, minuteur) = brancher(&fenetre, pont);
        Banc {
            dossier,
            fenetre,
            pont,
            premier_plan,
            _minuteur: minuteur,
        }
    }

    /// Une seconde d'images du minuteur : de quoi relever l'appli au premier plan.
    fn une_seconde(&self) {
        for _ in 0..30 {
            self.pont.borrow_mut().image(&self.fenetre);
        }
    }

    fn entrees(&self) -> Vec<Entree> {
        let journal = std::fs::read_dir(self.dossier.path().join("donnees/tests"))
            .unwrap()
            .map(|e| e.unwrap().path())
            .max()
            .unwrap();
        LectureJournal::lire(journal).unwrap().entrees
    }

    /// L'appli notée par le passage le plus récent.
    fn dernier_passage_note(&self) -> Option<String> {
        self.entrees()
            .into_iter()
            .rev()
            .find_map(|e| match e {
                Entree::PassageDemarre {
                    appli_premier_plan, ..
                } => Some(appli_premier_plan),
                _ => None,
            })
            .expect("un passage a commencé")
    }

    /// L'appli notée au premier passage du duel `voulu`.
    fn appli_du_premier_passage(&self, voulu: u32) -> Option<String> {
        self.entrees()
            .into_iter()
            .find_map(|e| match e {
                Entree::PassageDemarre {
                    duel,
                    passage: 0,
                    appli_premier_plan,
                    ..
                } if duel == voulu => Some(appli_premier_plan),
                _ => None,
            })
            .expect("le duel a commencé")
    }
}

/// Ticket 28, vu sur le PC : passer d'une appli à Retro EQ puis cliquer moins d'une seconde
/// après notait encore l'appli d'avant.
#[test]
fn demarrer_ou_repondre_dans_la_fenetre_ne_note_aucune_appli() {
    let banc = Banc::nouveau();
    let test = banc.fenetre.global::<Test>();

    banc.premier_plan.mettre(Some("Notepad"));
    banc.une_seconde();
    // Retro EQ passe devant (`None`) et on clique aussitôt sur « Démarrer le test ».
    banc.premier_plan.mettre(None);
    test.invoke_demarrer();
    assert_eq!(banc.appli_du_premier_passage(0), None);

    // La question arrive pendant qu'on est dans le Bloc-notes ; on revient répondre.
    banc.premier_plan.mettre(Some("Notepad"));
    banc.une_seconde();
    banc.pont.borrow_mut().avancer(200);
    banc.premier_plan.mettre(None);
    test.invoke_repondre(0);
    assert_eq!(banc.appli_du_premier_passage(1), None);
}

/// Un passage qui commence tout seul (bascule du minuteur) note l'appli du moment, pas celle
/// du dernier relevé.
#[test]
fn une_bascule_note_l_appli_au_premier_plan_a_cet_instant() {
    let banc = Banc::nouveau();
    banc.premier_plan.mettre(Some("Notepad"));
    banc.fenetre.global::<Test>().invoke_demarrer();
    assert_eq!(
        banc.appli_du_premier_passage(0).as_deref(),
        Some("Notepad"),
        "l'appli est relevée au clic, sans attendre la seconde suivante"
    );
    // L'appli change juste avant la bascule suivante.
    banc.premier_plan.mettre(Some("Jeu"));
    banc.pont.borrow_mut().avance_ms += 121_000;
    banc.pont.borrow_mut().image(&banc.fenetre);
    assert_eq!(banc.dernier_passage_note().as_deref(), Some("Jeu"));
}
