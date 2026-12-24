//! Le pont avec la vraie fenêtre (moteur de test de Slint, sans écran) et un système
//! simulé : ce que le minuteur et les boutons font ensemble, que ni les tests du contrôleur
//! ni les tests de clic ne voient séparément.
#![allow(clippy::unwrap_used)]

use super::*;
use crate::controleur::Options;
use retro_audio::simule::{
    ApplicationsSimulees, BipMuet, CaptureSimulee, DetecteurAppelSimule, PleinEcranFixe,
    SortiesFixes,
};
use retro_core::{Commande, Entree, LectureJournal, Refus};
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
    applications: ApplicationsSimulees,
    moteur: MoteurSimule,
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
        let moteur = MoteurSimule::nouveau();
        let mut controleur = Controleur::ouvrir(
            dossier.path().join("donnees"),
            Box::new(moteur.clone()),
            options,
            horloge_systeme(),
        )
        .unwrap();
        controleur.autoriser_moteur();
        let premier_plan = PremierPlanPilote::default();
        let applications = ApplicationsSimulees::default();
        let systeme = Systeme {
            capture: Box::new(CaptureSimulee::new()),
            premier_plan: Box::new(premier_plan.clone()),
            appel: Box::new(DetecteurAppelSimule::default()),
            plein_ecran: Box::new(PleinEcranFixe(false)),
            sorties: Box::new(SortiesFixes(Vec::new())),
            bip: Box::new(BipMuet::default()),
            applications: Box::new(applications.clone()),
        };
        let fenetre = FenetrePrincipale::new().unwrap();
        let lecteur = Lecteur::new(retro_audio::simule::sortie_simulee);
        let raccourcis = Raccourcis::inertes(Default::default());
        let pont = Pont::nouveau(controleur, systeme, lecteur, raccourcis, None, None);
        let (pont, minuteur) = brancher(&fenetre, pont);
        Banc {
            dossier,
            fenetre,
            pont,
            premier_plan,
            applications,
            moteur,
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
    // Six passages de 10 s, sans aller jusqu'aux 2 min de la pause sans réponse.
    banc.pont.borrow_mut().avancer(80);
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

fn essaie(banc: &Banc, rang: usize, combinaison: &str) -> String {
    let mut pont = banc.pont.borrow_mut();
    pont.commencer_saisie(rang);
    let actions = pont.proposer_touche(combinaison.parse().unwrap());
    pont.finir_changement(&banc.fenetre, actions);
    banc.fenetre
        .global::<Reglages>()
        .get_saisie_message()
        .to_string()
}

#[test]
fn une_nouvelle_touche_est_gardee_et_nommee_partout() {
    let banc = Banc::nouveau();
    let reglages = banc.fenetre.global::<Reglages>();
    assert_eq!(essaie(&banc, 0, "Numpad1"), "");
    assert_eq!(reglages.get_saisie(), -1);
    assert_eq!(banc.fenetre.global::<Clavier>().get_a(), "Num 1");
    assert_eq!(
        reglages.get_raccourcis().row_data(0).unwrap().touches,
        "Num 1"
    );
    // Une touche changée à la main : plus aucun jeu n'est « choisi ».
    assert!(!reglages.get_jeux().iter().any(|j| j.choisi));
    let fichier = std::fs::read_to_string(banc.dossier.path().join("donnees/reglages.json"));
    assert!(fichier.unwrap().contains("Numpad1"));
}

#[test]
fn une_touche_refusee_laisse_la_saisie_ouverte_avec_la_raison() {
    let banc = Banc::nouveau();
    let reglages = banc.fenetre.global::<Reglages>();
    let l = banc.pont.borrow().controleur.langue();
    let raison = essaie(&banc, 0, "F7");
    assert_eq!(
        raison,
        textes::touches::refus("F7", Refus::Deja(Commande::Pareil), l)
    );
    assert_eq!(reglages.get_saisie(), 0);
    // Aller ailleurs abandonne la saisie : la prochaine touche n'est plus pour elle.
    banc.fenetre.global::<Appli>().set_ecran(Ecran::Accueil);
    banc.une_seconde();
    assert_eq!(reglages.get_saisie(), -1);
    assert_eq!(banc.fenetre.global::<Clavier>().get_a(), "F6");
}

#[test]
fn prendre_un_jeu_change_les_cinq_reponses_et_se_defait() {
    let banc = Banc::nouveau();
    let clavier = banc.fenetre.global::<Clavier>();
    let reglages = banc.fenetre.global::<Reglages>();
    reglages.invoke_prendre_jeu(2);
    assert_eq!(clavier.get_annuler(), "Ctrl+Alt+Z");
    assert_eq!(clavier.get_mini_prefixe(), "Ctrl+Alt+");
    assert_eq!(clavier.get_mini().row_data(0).unwrap(), "A");
    assert!(reglages.get_jeux().row_data(2).unwrap().choisi);
    reglages.invoke_remettre_touches();
    assert_eq!(clavier.get_annuler(), "F10");
    assert!(reglages.get_touches_origine());
}

/// La capture n'est annoncée active qu'une fois du son reçu : `demarrer` rend la main avant
/// que Windows ait répondu.
#[test]
fn la_capture_est_active_a_la_premiere_trame_seulement() {
    let banc = Banc::nouveau();
    let (envoi, trames) = std::sync::mpsc::channel();
    banc.pont.borrow_mut().trames = Some(trames);
    let active = || banc.fenetre.global::<Visualiseur>().get_capture_active();
    banc.pont.borrow_mut().ecouter(&banc.fenetre);
    assert!(!active());
    let trame = Trame {
        echantillons: vec![0.1; 960],
        frequence_echantillonnage: 48_000,
    };
    envoi.send(trame).unwrap();
    banc.pont.borrow_mut().ecouter(&banc.fenetre);
    assert!(active());
    drop(envoi);
    banc.pont.borrow_mut().ecouter(&banc.fenetre);
    assert!(!active());
}

/// Une seconde Retro EQ lancée à la main ramène la fenêtre de la première.
#[test]
fn une_seconde_instance_ramene_la_fenetre() {
    let banc = Banc::nouveau();
    assert!(!banc.fenetre.window().is_visible());
    crate::instance::demander_la_fenetre(&banc.dossier.path().join("donnees"));
    banc.une_seconde();
    assert!(banc.fenetre.window().is_visible());
}

/// Peace ouvert au démarrage : on demande, on ne ferme qu'après l'accord, et le profil n'est
/// remis qu'une fois Peace vraiment parti.
#[test]
fn peace_est_ferme_apres_accord_puis_le_profil_est_remis() {
    let banc = Banc::nouveau();
    let conflit = banc.fenetre.global::<Conflit>();
    banc.applications.mettre(&["explorer.exe", "Peace.exe"]);
    banc.moteur.definir_remplace(true);
    banc.une_seconde();
    assert_eq!(conflit.get_etape(), EtapeConflit::Demande);
    assert_eq!(conflit.get_appli(), "Peace");
    assert!(conflit.get_remplace());
    assert!(banc.applications.fermetures().is_empty());

    conflit.invoke_fermer(false);
    assert_eq!(
        banc.applications.fermetures(),
        [("Peace.exe".to_string(), false)]
    );
    assert_eq!(conflit.get_etape(), EtapeConflit::Fermeture);
    let avant = banc.moteur.courbes_appliquees().len();
    banc.une_seconde();
    banc.une_seconde();
    assert_eq!(banc.moteur.courbes_appliquees().len(), avant);

    // Toujours là après quelques secondes : on propose de forcer.
    banc.pont.borrow_mut().avance_ms += 5_000;
    banc.une_seconde();
    banc.une_seconde();
    assert_eq!(conflit.get_etape(), EtapeConflit::Resiste);
    conflit.invoke_fermer(true);
    assert_eq!(banc.applications.fermetures().len(), 2);
    assert!(banc.applications.fermetures()[1].1);

    banc.applications.mettre(&["explorer.exe"]);
    banc.une_seconde();
    banc.une_seconde();
    assert_eq!(conflit.get_etape(), EtapeConflit::Aucun);
    assert_eq!(banc.moteur.courbes_appliquees().len(), avant + 1);
    let annonce = banc.fenetre.global::<Appli>().get_annonce();
    assert!(annonce.contains("Peace est fermé"), "{annonce}");
}

/// « Ne plus demander » est retenu, et le Diagnostic permet d'y revenir.
#[test]
fn ne_plus_demander_se_defait_depuis_le_diagnostic() {
    let banc = Banc::nouveau();
    let conflit = banc.fenetre.global::<Conflit>();
    banc.applications.mettre(&["Peace.exe"]);
    banc.une_seconde();
    conflit.invoke_ignorer();
    assert_eq!(conflit.get_etape(), EtapeConflit::Aucun);
    assert!(banc.applications.fermetures().is_empty());
    let reglages = banc.dossier.path().join("donnees/reglages.json");
    assert!(std::fs::read_to_string(reglages)
        .unwrap()
        .contains("Peace.exe"));
    // Fermé puis rouvert : toujours rien.
    for ouvertes in [&[][..], &["Peace.exe"][..]] {
        banc.applications.mettre(ouvertes);
        banc.une_seconde();
        banc.une_seconde();
        assert_eq!(conflit.get_etape(), EtapeConflit::Aucun);
    }

    let diagnostic = banc.fenetre.global::<Diagnostic>();
    let rang = diagnostic
        .get_controles()
        .iter()
        .position(|c| c.titre.contains("Peace"))
        .unwrap();
    diagnostic.invoke_agir(rang as i32);
    assert_eq!(conflit.get_etape(), EtapeConflit::Demande);
}

/// Réglage remplacé sans appli connue : on ne ferme rien, on remet le profil sur demande.
#[test]
fn un_remplacement_inconnu_se_repare_sur_demande() {
    let banc = Banc::nouveau();
    let conflit = banc.fenetre.global::<Conflit>();
    banc.moteur.definir_remplace(true);
    banc.une_seconde();
    assert_eq!(conflit.get_etape(), EtapeConflit::Demande);
    assert_eq!(conflit.get_appli(), "");
    let avant = banc.moteur.courbes_appliquees().len();
    conflit.invoke_reprendre();
    assert_eq!(conflit.get_etape(), EtapeConflit::Aucun);
    assert_eq!(banc.moteur.courbes_appliquees().len(), avant + 1);
}
