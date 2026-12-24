//! Tests de clic pour de vrai : on envoie les mêmes événements souris que Windows, sur la vraie
//! fenêtre, avec le moteur de test de Slint (sans écran, sans X). Les autres tests appellent
//! les callbacks directement et ne voient donc pas un bouton qui avale le premier clic.

use i_slint_backend_testing::ElementHandle;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, ModelRc, SharedString, VecModel};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::{
    Appli, AutoEq, Ecran, Egaliseur, FenetrePrincipale, LigneAutoEq, LigneMode, LigneProfil,
    LigneRangee, LigneVersion, LigneZone, Profils, Reglages, Resultat, Test,
};

slint::slint! {
    #[edition = "1.19"]
    export { BancClics } from "ui/tests/banc_clics.slint";
}

/// Prépare le moteur de test (une fois par fil de test) et affiche la fenêtre.
fn banc() -> BancClics {
    i_slint_backend_testing::init_no_event_loop();
    let banc = BancClics::new().expect("le banc se crée");
    banc.show().expect("le banc s'affiche");
    banc
}

fn trouve(fenetre: &impl ComponentHandle, nom: &str) -> ElementHandle {
    ElementHandle::find_by_accessible_label(fenetre, nom)
        .next()
        .unwrap_or_else(|| panic!("élément « {nom} » introuvable"))
}

fn centre(element: &ElementHandle) -> LogicalPosition {
    let p = element.absolute_position();
    let t = element.size();
    LogicalPosition::new(p.x + t.width / 2., p.y + t.height / 2.)
}

fn appuie(fenetre: &impl ComponentHandle, position: LogicalPosition) {
    fenetre
        .window()
        .dispatch_event(WindowEvent::PointerPressed {
            position,
            button: PointerEventButton::Left,
        });
}

fn relache(fenetre: &impl ComponentHandle, position: LogicalPosition) {
    fenetre
        .window()
        .dispatch_event(WindowEvent::PointerReleased {
            position,
            button: PointerEventButton::Left,
        });
}

/// Un clic, un seul : appui puis relâchement au centre de l'élément.
fn clique(fenetre: &impl ComponentHandle, nom: &str) {
    let position = centre(&trouve(fenetre, nom));
    appuie(fenetre, position);
    relache(fenetre, position);
}

#[test]
fn un_clic_sur_chaque_genre_de_bouton_agit_tout_de_suite() {
    let b = banc();
    clique(&b, "Principal");
    clique(&b, "Secondaire");
    clique(&b, "Choisi");
    clique(&b, "Lien");
    assert_eq!(b.get_n_principal(), 1);
    assert_eq!(b.get_n_secondaire(), 1);
    assert_eq!(b.get_n_choisi(), 1);
    assert_eq!(b.get_n_lien(), 1);
}

#[test]
fn un_bouton_inactif_ne_fait_rien() {
    let b = banc();
    clique(&b, "Inactif");
    clique(&b, "Inactif");
    assert_eq!(b.get_n_inactif(), 0);
}

#[test]
fn un_clic_sur_un_interrupteur_le_bascule_tout_de_suite() {
    let b = banc();
    clique(&b, "Interrupteur");
    assert_eq!(b.get_n_bascule(), 1);
    assert!(b.get_coche());
    clique(&b, "Interrupteur");
    assert_eq!(b.get_n_bascule(), 2);
    assert!(!b.get_coche());
}

fn touche(fenetre: &impl ComponentHandle, texte: &str) {
    fenetre
        .window()
        .dispatch_event(WindowEvent::KeyPressed { text: texte.into() });
    fenetre
        .window()
        .dispatch_event(WindowEvent::KeyReleased { text: texte.into() });
}

#[test]
fn entree_et_espace_activent_le_bouton_qui_a_le_focus() {
    let b = banc();
    // Tab donne le focus au premier bouton, sans souris.
    touche(&b, "\t");
    touche(&b, "\n");
    assert_eq!(b.get_n_principal(), 1);
    touche(&b, " ");
    assert_eq!(b.get_n_principal(), 2);
    // Un clic donne aussi le focus : Entrée agit ensuite sur le bouton cliqué.
    clique(&b, "Secondaire");
    assert_eq!(b.get_n_secondaire(), 1);
    touche(&b, "\n");
    assert_eq!(b.get_n_secondaire(), 2);
}

#[test]
fn tab_saute_le_bouton_inactif() {
    let b = banc();
    // Principal, Secondaire, Choisi, Lien, (Inactif sauté), Interrupteur.
    for _ in 0..5 {
        touche(&b, "\t");
    }
    touche(&b, "\n");
    assert_eq!(b.get_n_inactif(), 0);
    assert_eq!(b.get_n_bascule(), 1);
}

#[test]
fn le_fader_suit_la_souris_des_le_premier_appui() {
    let b = banc();
    let fader = trouve(&b, "Fader");
    let p = fader.absolute_position();
    let t = fader.size();
    let x = p.x + t.width / 2.;
    // Appui en haut de la fente : la valeur change tout de suite, sans relâcher.
    appuie(&b, LogicalPosition::new(x, p.y + 40.));
    assert!(
        b.get_n_regle() >= 1,
        "le premier appui doit régler le fader"
    );
    let en_haut = b.get_gain();
    assert!(en_haut > 6., "gain après appui en haut : {en_haut}");
    // Glisser vers le bas descend la valeur.
    fenetre_glisse(&b, LogicalPosition::new(x, p.y + t.height - 40.));
    assert!(
        b.get_gain() < -6.,
        "gain après glissement : {}",
        b.get_gain()
    );
    relache(&b, LogicalPosition::new(x, p.y + t.height - 40.));
}

fn fenetre_glisse(fenetre: &impl ComponentHandle, position: LogicalPosition) {
    fenetre
        .window()
        .dispatch_event(WindowEvent::PointerMoved { position });
}

// ---- La vraie fenêtre principale ----

fn fenetre_principale() -> FenetrePrincipale {
    i_slint_backend_testing::init_no_event_loop();
    let f = FenetrePrincipale::new().expect("la fenêtre se crée");
    // Les libellés cherchés sont en français. Slint suit sinon la langue du système (une machine
    // anglaise, comme le runner Windows de la CI) : on impose la langue source, comme l'appli.
    // À faire après `new()`, qui enregistre les traductions embarquées. `banc()` n'en a pas
    // besoin : ses textes sont compilés sans traductions.
    slint::select_bundled_translation("").expect("le français (langue source) se sélectionne");
    // Certains tests agrandissent la fenêtre pour atteindre le bas d'une page.
    Appli::get(&f).set_taille_libre(true);
    f.window().set_size(slint::LogicalSize::new(1280., 800.));
    f.show().expect("la fenêtre s'affiche");
    f
}

#[test]
fn un_clic_sur_un_onglet_change_d_ecran() {
    let f = fenetre_principale();
    clique(&f, "Réglages");
    assert_eq!(Appli::get(&f).get_ecran(), Ecran::Reglages);
    clique(&f, "Mes profils");
    assert_eq!(Appli::get(&f).get_ecran(), Ecran::Profils);
    clique(&f, "Accueil");
    assert_eq!(Appli::get(&f).get_ecran(), Ecran::Accueil);
}

#[test]
fn les_boutons_de_la_fenetre_agissent_au_premier_clic() {
    let f = fenetre_principale();
    let reduit = Rc::new(Cell::new(0));
    let agrandi = Rc::new(Cell::new(0));
    let ferme = Rc::new(Cell::new(0));
    let (r, a, c) = (reduit.clone(), agrandi.clone(), ferme.clone());
    Appli::get(&f).on_reduire(move || r.set(r.get() + 1));
    Appli::get(&f).on_agrandir(move || a.set(a.get() + 1));
    Appli::get(&f).on_fermer(move || c.set(c.get() + 1));
    clique(&f, "Réduire");
    clique(&f, "Agrandir");
    clique(&f, "Fermer");
    assert_eq!((reduit.get(), agrandi.get(), ferme.get()), (1, 1, 1));
}

#[test]
fn la_barre_de_titre_deplace_des_l_appui_et_agrandit_au_double_clic() {
    let f = fenetre_principale();
    let deplace = Rc::new(Cell::new(0));
    let agrandi = Rc::new(Cell::new(0));
    let (d, a) = (deplace.clone(), agrandi.clone());
    Appli::get(&f).on_deplacer_fenetre(move || d.set(d.get() + 1));
    Appli::get(&f).on_agrandir(move || a.set(a.get() + 1));
    // Un coin libre de la barre de titre, entre les onglets et les boutons de fenêtre.
    let position = LogicalPosition::new(900., 30.);
    appuie(&f, position);
    relache(&f, position);
    assert_eq!(deplace.get(), 1, "un seul appui lance le déplacement");
    assert_eq!(agrandi.get(), 0);
    appuie(&f, position);
    relache(&f, position);
    assert_eq!(agrandi.get(), 1, "le double-clic agrandit");
}

#[test]
fn un_clic_sur_un_bouton_d_ecran_agit_au_premier_clic() {
    let f = fenetre_principale();
    Appli::get(&f).set_ecran(Ecran::Accueil);
    clique(&f, "Mes profils");
    // L'onglet et le bouton de l'accueil portent le même nom : l'un des deux a répondu.
    assert_eq!(Appli::get(&f).get_ecran(), Ecran::Profils);
}

#[test]
fn un_clic_sur_une_cassette_du_tester_la_choisit() {
    let f = fenetre_principale();
    let mode = |id: &str, nom: &str| LigneMode {
        id: id.into(),
        nom: nom.into(),
        groupe: "G".into(),
        disponible: true,
        ..Default::default()
    };
    // Fenêtre haute : les étagères sont sous le pli, et un clic hors fenêtre ne prouverait rien.
    f.window().set_size(slint::LogicalSize::new(1280., 2400.));
    let t = Test::get(&f);
    t.set_modes(ModelRc::new(VecModel::from(vec![
        mode("a", "Mode un"),
        mode("b", "Mode deux"),
    ])));
    t.set_mode_choisi("a".into());
    Appli::get(&f).set_ecran(Ecran::Tester);
    clique(&f, "Mode deux");
    assert_eq!(Test::get(&f).get_mode_choisi(), SharedString::from("b"));
}

#[test]
fn un_clic_sur_la_reduction_de_bruit_la_choisit_au_premier_clic() {
    let f = fenetre_principale();
    // Fenêtre haute : la carte « Réglages du test » est sous le pli.
    f.window().set_size(slint::LogicalSize::new(1280., 2400.));
    let choisis = Rc::new(RefCell::new(Vec::<bool>::new()));
    let c = choisis.clone();
    Test::get(&f).on_choisir_reduction_bruit(move |v| c.borrow_mut().push(v));
    Appli::get(&f).set_ecran(Ecran::NouveauTest);
    clique(&f, "Coupée");
    clique(&f, "Activée");
    assert_eq!(*choisis.borrow(), vec![false, true]);
}

// ---- Le duel d'essai (ticket 25) ----

#[test]
fn continuer_apres_l_autotest_mene_au_duel_d_essai() {
    let f = fenetre_principale();
    f.window().set_size(slint::LogicalSize::new(1280., 2400.));
    Appli::get(&f).set_ecran(Ecran::Demarrage);
    clique(&f, "Continuer");
    assert_eq!(Appli::get(&f).get_ecran(), Ecran::Essai);
}

#[test]
fn le_bouton_lancer_le_duel_d_essai_agit_au_premier_clic() {
    let f = fenetre_principale();
    let lances = Rc::new(Cell::new(0));
    let l = lances.clone();
    crate::Essai::get(&f).on_demarrer(move || l.set(l.get() + 1));
    Appli::get(&f).set_ecran(Ecran::Essai);
    clique(&f, "Lancer le duel d’essai");
    assert_eq!(lances.get(), 1);
    // « Passer l'essai » mène à l'accueil sans rien lancer.
    clique(&f, "Passer l’essai");
    assert_eq!(Appli::get(&f).get_ecran(), Ecran::Accueil);
    assert_eq!(lances.get(), 1);
}

#[test]
fn sans_difference_entendue_l_essai_propose_le_diagnostic() {
    let f = fenetre_principale();
    let essai = crate::Essai::get(&f);
    essai.set_issue(3);
    Appli::get(&f).set_ecran(Ecran::Essai);
    clique(&f, "Ouvrir le Diagnostic");
    assert_eq!(Appli::get(&f).get_ecran(), Ecran::Diagnostic);
}

// ---- La mini-fenêtre (tickets 29 et 30) ----

fn mini_fenetre() -> crate::MiniFenetre {
    i_slint_backend_testing::init_no_event_loop();
    let m = crate::MiniFenetre::new().expect("la mini-fenêtre se crée");
    slint::select_bundled_translation("").expect("le français (langue source) se sélectionne");
    m.show().expect("la mini-fenêtre s'affiche");
    m
}

fn montre(fenetre: &impl ComponentHandle, texte: &str) -> bool {
    ElementHandle::find_by_accessible_label(fenetre, texte)
        .next()
        .is_some()
}

const CONSEIL_PAUSE: &str = "Plus de 40 min d’écoute : F9 pour faire une pause";
const TOUCHE_MORTE: &str = "Sans effet : F8 (une autre appli les garde)";

#[test]
fn la_mini_fenetre_conseille_la_pause_apres_40_minutes() {
    let m = mini_fenetre();
    let test = Test::get(&m);
    test.set_etat(crate::EtatTest::Ecoute);
    assert!(!montre(&m, CONSEIL_PAUSE));
    test.set_pause_conseillee(true);
    assert!(montre(&m, CONSEIL_PAUSE));
}

#[test]
fn dans_la_mini_fenetre_une_touche_morte_passe_avant_le_conseil_de_pause() {
    let m = mini_fenetre();
    let test = Test::get(&m);
    test.set_pause_conseillee(true);
    test.set_touches_mortes("F8".into());
    assert!(montre(&m, TOUCHE_MORTE));
    assert!(!montre(&m, CONSEIL_PAUSE));
}

#[test]
fn un_clic_sur_une_cassette_de_profil_la_choisit() {
    let f = fenetre_principale();
    let profil = |id: &str, nom: &str| LigneProfil {
        id: id.into(),
        nom: nom.into(),
        versions: 1,
        ..Default::default()
    };
    let choisis = Rc::new(RefCell::new(Vec::<String>::new()));
    let c = choisis.clone();
    Profils::get(&f).on_choisir(move |id| c.borrow_mut().push(id.to_string()));
    Profils::get(&f).set_liste(ModelRc::new(VecModel::from(vec![
        profil("p1", "Un"),
        profil("p2", "Deux"),
    ])));
    Appli::get(&f).set_ecran(Ecran::Profils);
    clique(&f, "Deux");
    assert_eq!(*choisis.borrow(), vec!["p2".to_string()]);
}

#[test]
fn renommer_un_profil_se_fait_sur_place() {
    let f = fenetre_principale();
    f.window().set_size(slint::LogicalSize::new(1280., 2400.));
    let noms = Rc::new(RefCell::new(Vec::<(String, String)>::new()));
    let n = noms.clone();
    let profils = Profils::get(&f);
    profils.on_renommer(move |id, nom| n.borrow_mut().push((id.to_string(), nom.to_string())));
    profils.set_liste(ModelRc::new(VecModel::from(vec![LigneProfil {
        id: "p1".into(),
        nom: "Un".into(),
        ..Default::default()
    }])));
    profils.set_choisi("p1".into());
    Appli::get(&f).set_ecran(Ecran::Profils);

    // Échap abandonne sans rien renommer.
    clique(&f, "Renommer");
    touche(&f, &SharedString::from(slint::platform::Key::Escape));
    assert!(noms.borrow().is_empty());

    // Le champ s'ouvre avec le nom actuel et le curseur dedans : on complète, Entrée valide.
    clique(&f, "Renommer");
    touche(&f, "2");
    touche(&f, &SharedString::from(slint::platform::Key::Return));
    let noms = noms.borrow();
    assert_eq!(noms.len(), 1);
    assert_eq!(noms[0].0, "p1");
    assert!(
        noms[0].1.contains("Un") && noms[0].1.contains('2'),
        "{noms:?}"
    );
}

#[test]
fn rendre_le_son_d_origine_demande_confirmation() {
    let f = fenetre_principale();
    f.window().set_size(slint::LogicalSize::new(1280., 3000.));
    let rendus = Rc::new(Cell::new(0));
    let r = rendus.clone();
    Reglages::get(&f).on_rendre_son_origine(move || r.set(r.get() + 1));
    Appli::get(&f).set_moteur_autorise(true);
    Appli::get(&f).set_ecran(Ecran::Reglages);
    clique(&f, "Aide");
    clique(&f, "Rendre le son d’origine…");
    assert_eq!(rendus.get(), 0);
    clique(&f, "Oui, rendre le son d’origine");
    assert_eq!(rendus.get(), 1);
}

#[test]
fn les_reglages_montrent_une_partie_a_la_fois() {
    let f = fenetre_principale();
    let annulees = Rc::new(Cell::new(0));
    let a = annulees.clone();
    Reglages::get(&f).on_annuler_saisie(move || a.set(a.get() + 1));
    Appli::get(&f).set_ecran(Ecran::Reglages);
    assert!(!montre(&f, "Diagnostic"));
    clique(&f, "Aide");
    assert!(montre(&f, "Diagnostic"));
    assert_eq!(annulees.get(), 0);
    // Changer de partie abandonne la saisie d'une touche : elle ne continue pas hors de vue.
    clique(&f, "Raccourcis");
    Reglages::get(&f).set_saisie(1);
    clique(&f, "Général");
    assert_eq!(annulees.get(), 1);
    clique(&f, "Aide");
    clique(&f, "Diagnostic");
    assert_eq!(Appli::get(&f).get_ecran(), Ecran::Diagnostic);
}

#[test]
fn le_diagnostic_permet_de_refaire_le_duel_d_essai() {
    let f = fenetre_principale();
    Appli::get(&f).set_ecran(Ecran::Diagnostic);
    clique(&f, "Refaire le duel d’essai");
    assert_eq!(Appli::get(&f).get_ecran(), Ecran::Essai);
}

#[test]
fn exporter_se_deplie_dans_le_resultat() {
    let f = fenetre_principale();
    f.window().set_size(slint::LogicalSize::new(1280., 2000.));
    let formats = Rc::new(RefCell::new(Vec::new()));
    let v = formats.clone();
    Resultat::get(&f).on_exporter(move |x| v.borrow_mut().push(x.to_string()));
    Resultat::get(&f).set_disponible(true);
    Appli::get(&f).set_ecran(Ecran::Resultat);
    assert!(!montre(&f, "Peace"));
    clique(&f, "Exporter");
    clique(&f, "Peace");
    assert_eq!(*formats.borrow(), ["peace"]);
}

#[test]
fn sans_accord_l_accueil_mene_a_l_ecran_qui_le_donne() {
    let f = fenetre_principale();
    Appli::get(&f).set_etat_moteur(1);
    Appli::get(&f).set_moteur_autorise(false);
    Appli::get(&f).set_ecran(Ecran::Accueil);
    clique(&f, "Activer Retro EQ");
    assert_eq!(Appli::get(&f).get_ecran(), Ecran::Demarrage);
}

#[test]
fn comparer_a_l_aveugle_une_version_part_au_premier_clic() {
    let f = fenetre_principale();
    // Fenêtre haute : la liste des versions est sous les cassettes.
    f.window().set_size(slint::LogicalSize::new(1280., 2400.));
    let demandes = Rc::new(RefCell::new(Vec::<(String, i32)>::new()));
    let d = demandes.clone();
    let profils = Profils::get(&f);
    profils.on_comparer_version(move |id, numero| d.borrow_mut().push((id.to_string(), numero)));
    profils.set_liste(ModelRc::new(VecModel::from(vec![LigneProfil {
        id: "p1".into(),
        nom: "Un".into(),
        actif: true,
        versions: 2,
        ..Default::default()
    }])));
    profils.set_choisi("p1".into());
    let version = |numero: i32, active: bool| LigneVersion {
        numero,
        active,
        ..Default::default()
    };
    profils.set_versions(ModelRc::new(VecModel::from(vec![
        version(2, true),
        version(1, false),
    ])));
    Appli::get(&f).set_ecran(Ecran::Profils);
    // Une seule version n'est pas active : un seul bouton « Comparer à l'aveugle ».
    clique(&f, "Comparer à l’aveugle");
    assert_eq!(*demandes.borrow(), vec![("p1".to_string(), 1)]);
}

#[test]
fn un_clic_sur_une_reponse_de_duel_repond_au_premier_clic() {
    let f = fenetre_principale();
    let reponses = Rc::new(RefCell::new(Vec::<i32>::new()));
    let r = reponses.clone();
    Test::get(&f).on_repondre(move |v| r.borrow_mut().push(v));
    Test::get(&f).set_etat(crate::EtatTest::AttenteReponse);
    Appli::get(&f).set_ecran(Ecran::Duels);
    clique(&f, "B est mieux");
    assert_eq!(*reponses.borrow(), vec![2]);
}

#[test]
fn le_bouton_chercher_mon_casque_ouvre_le_panneau_au_premier_clic() {
    let f = fenetre_principale();
    Appli::get(&f).set_ecran(Ecran::Profils);
    assert!(!AutoEq::get(&f).get_ouvert());
    clique(&f, "Chercher mon casque (AutoEQ)");
    assert!(
        AutoEq::get(&f).get_ouvert(),
        "un seul clic ouvre le panneau"
    );
}

#[test]
fn un_clic_sur_un_resultat_autoeq_le_choisit_au_premier_clic() {
    let f = fenetre_principale();
    let ligne = |nom: &str| LigneAutoEq {
        nom: nom.into(),
        source: "Rtings".into(),
        ..Default::default()
    };
    let choisis = Rc::new(RefCell::new(Vec::<i32>::new()));
    let c = choisis.clone();
    let autoeq = AutoEq::get(&f);
    autoeq.on_choisir(move |i| c.borrow_mut().push(i));
    autoeq.set_etat(1);
    autoeq.set_ouvert(true);
    autoeq.set_resultats(ModelRc::new(VecModel::from(vec![
        ligne("Casque un"),
        ligne("Casque deux"),
    ])));
    Appli::get(&f).set_ecran(Ecran::Profils);
    // Chaque ligne a son bouton « Créer un profil » : on clique celui de la dernière (la seconde).
    let bouton = ElementHandle::find_by_accessible_label(&f, "Créer un profil")
        .last()
        .expect("le bouton de la dernière ligne existe");
    let position = centre(&bouton);
    appuie(&f, position);
    relache(&f, position);
    assert_eq!(*choisis.borrow(), vec![1], "un seul clic choisit la ligne");
}

// ---- Choisir et écouter à la souris, revenir à un test (ticket 34) ----

fn en_duel(f: &FenetrePrincipale, etat: crate::EtatTest) {
    f.window().set_size(slint::LogicalSize::new(1280., 2400.));
    Appli::get(f).set_test_en_cours(true);
    Test::get(f).set_etat(etat);
    Test::get(f).set_cote_actif(1);
    Appli::get(f).set_ecran(Ecran::Duels);
}

#[test]
fn pendant_l_ecoute_un_clic_sur_une_cassette_la_fait_jouer() {
    let f = fenetre_principale();
    en_duel(&f, crate::EtatTest::Ecoute);
    let ecoutes = Rc::new(RefCell::new(Vec::<i32>::new()));
    let e = ecoutes.clone();
    Test::get(&f).on_ecouter(move |cote| e.borrow_mut().push(cote));
    clique(&f, "Écouter la version B");
    Test::get(&f).set_etat(crate::EtatTest::AttenteReponse);
    clique(&f, "Écouter la version A");
    assert_eq!(*ecoutes.borrow(), vec![2, 1]);
    // En pause, la cassette ne répond plus.
    Test::get(&f).set_etat(crate::EtatTest::Pause);
    clique(&f, "Écouter la version B");
    assert_eq!(ecoutes.borrow().len(), 2);
}

#[test]
fn on_repond_a_la_souris_sans_attendre_la_question() {
    let f = fenetre_principale();
    en_duel(&f, crate::EtatTest::Ecoute);
    let reponses = Rc::new(RefCell::new(Vec::<i32>::new()));
    let r = reponses.clone();
    Test::get(&f).on_repondre(move |choix| r.borrow_mut().push(choix));
    // Un seul côté entendu : les boutons sont là, mais inactifs.
    Test::get(&f).set_reponse_possible(false);
    clique(&f, "A est mieux");
    assert!(reponses.borrow().is_empty());
    Test::get(&f).set_reponse_possible(true);
    clique(&f, "A est mieux");
    clique(&f, "Pareil");
    clique(&f, "B est mieux");
    assert_eq!(*reponses.borrow(), vec![1, 0, 2]);
}

#[test]
fn repondre_dans_la_cassette_ne_la_fait_pas_jouer() {
    let f = fenetre_principale();
    en_duel(&f, crate::EtatTest::Ecoute);
    Test::get(&f).set_reponse_possible(true);
    let ecoutes = Rc::new(Cell::new(0));
    let e = ecoutes.clone();
    Test::get(&f).on_ecouter(move |_| e.set(e.get() + 1));
    clique(&f, "A est mieux");
    assert_eq!(
        ecoutes.get(),
        0,
        "le bouton est posé sur la cassette, pas mêlé à elle"
    );
}

#[test]
fn les_actions_rares_du_duel_sont_sous_autres_actions() {
    let f = fenetre_principale();
    en_duel(&f, crate::EtatTest::Ecoute);
    let passes = Rc::new(Cell::new(0));
    let p = passes.clone();
    Test::get(&f).on_passer(move || p.set(p.get() + 1));
    clique(&f, "Autres actions");
    clique(&f, "Passer ce duel");
    assert_eq!(passes.get(), 1);
}

#[test]
fn la_duree_d_un_passage_se_choisit_a_la_seconde_pres() {
    let f = fenetre_principale();
    f.window().set_size(slint::LogicalSize::new(1280., 1600.));
    Test::get(&f).set_mode_choisi("duels-en-jeu".into());
    Appli::get(&f).set_ecran(Ecran::NouveauTest);
    clique(&f, "3 s");
    assert_eq!(Test::get(&f).get_intervalle_s(), 3);
    clique(&f, "Personnalisée");
    assert_eq!(
        Test::get(&f).get_intervalle_s(),
        3,
        "on part de la durée choisie"
    );
    clique(&f, "Une seconde de moins");
    assert_eq!(Test::get(&f).get_intervalle_s(), 3, "jamais moins de 3 s");
    clique(&f, "Une seconde de plus");
    assert_eq!(Test::get(&f).get_intervalle_s(), 4);
    clique(&f, "5 s");
    assert_eq!(Test::get(&f).get_intervalle_s(), 5);
}

#[test]
fn la_grande_carte_de_tester_ramene_au_test_quitte() {
    let f = fenetre_principale();
    en_duel(&f, crate::EtatTest::Pause);
    let reprises = Rc::new(Cell::new(0));
    let r = reprises.clone();
    Test::get(&f).on_reprendre(move || r.set(r.get() + 1));
    clique(&f, "Tester");
    assert_eq!(Appli::get(&f).get_ecran(), Ecran::Tester);
    clique(&f, "Reprendre le test");
    assert_eq!(Appli::get(&f).get_ecran(), Ecran::Duels);
    assert_eq!(reprises.get(), 1, "le test en pause repart");
    // Un test qui tourne encore : on y revient sans rien relancer.
    Test::get(&f).set_etat(crate::EtatTest::Ecoute);
    clique(&f, "Tester");
    clique(&f, "Revenir au test");
    assert_eq!(Appli::get(&f).get_ecran(), Ecran::Duels);
    assert_eq!(reprises.get(), 1);
}

#[test]
fn un_clic_sur_un_fader_choisit_sa_bande_et_plus_moins_la_reglent() {
    let f = fenetre_principale();
    let e = Egaliseur::get(&f);
    Appli::get(&f).set_ecran(Ecran::Egaliseur);
    let regles = Rc::new(RefCell::new(Vec::new()));
    let r = regles.clone();
    e.on_regler(move |bande, gain| r.borrow_mut().push((bande, gain)));
    clique(&f, "125");
    assert_eq!(e.get_bande(), 2);
    regles.borrow_mut().clear();
    clique(&f, "Monter cette bande d’un demi-dB");
    clique(&f, "Baisser cette bande d’un demi-dB");
    assert_eq!(*regles.borrow(), vec![(2, 0.5), (2, -0.5)]);
}

#[test]
fn la_barre_du_bas_n_existe_que_pour_une_courbe_modifiee() {
    let f = fenetre_principale();
    let e = Egaliseur::get(&f);
    Appli::get(&f).set_ecran(Ecran::Egaliseur);
    assert!(!montre(&f, "Vérifier en duel"));
    e.set_modifie(true);
    let faits = Rc::new(RefCell::new(Vec::new()));
    let (a, b, c) = (faits.clone(), faits.clone(), faits.clone());
    e.on_annuler(move || a.borrow_mut().push("annuler"));
    e.on_verifier(move || b.borrow_mut().push("verifier"));
    e.on_enregistrer(move || c.borrow_mut().push("enregistrer"));
    clique(&f, "Annuler");
    clique(&f, "Vérifier en duel");
    clique(&f, "Enregistrer");
    assert_eq!(*faits.borrow(), vec!["annuler", "verifier", "enregistrer"]);
    Appli::get(&f).set_ecran(Ecran::Tester);
    assert!(
        !montre(&f, "Vérifier en duel"),
        "la barre reste sur son écran"
    );
}

#[test]
fn l_accueil_prepare_le_test_de_la_zone_proposee() {
    let f = fenetre_principale();
    Appli::get(&f).set_etat_moteur(2);
    Appli::get(&f).set_ecran(Ecran::Accueil);
    // Rien de testé : l'accueil mène au choix d'un test.
    clique(&f, "Lancer un test");
    assert_eq!(Appli::get(&f).get_ecran(), Ecran::Tester);

    let profils = Profils::get(&f);
    profils.set_deja_teste(true);
    profils.set_prochaine_zone(5);
    profils.set_prochain_bouton("Tester les aigus".into());
    Appli::get(&f).set_ecran(Ecran::Accueil);
    clique(&f, "Tester les aigus");
    assert_eq!(Appli::get(&f).get_ecran(), Ecran::NouveauTest);
    assert_eq!(Test::get(&f).get_mode_choisi(), "une-zone");
    assert_eq!(Test::get(&f).get_zone_choisie(), 5);
}

#[test]
fn effacer_pour_de_bon_demande_confirmation_et_annuler_ressort_le_profil() {
    let f = fenetre_principale();
    f.window().set_size(slint::LogicalSize::new(1280., 2400.));
    let gestes = Rc::new(RefCell::new(Vec::<String>::new()));
    let profils = Profils::get(&f);
    let note = |quoi: &'static str| {
        let g = gestes.clone();
        move |id: SharedString| g.borrow_mut().push(format!("{quoi} {id}"))
    };
    profils.on_archiver(note("archiver"));
    profils.on_jeter(note("jeter"));
    profils.on_ressortir(note("ressortir"));
    profils.on_effacer(note("effacer"));
    let range = |id: &str| {
        ModelRc::new(VecModel::from(vec![LigneRangee {
            id: id.into(),
            nom: id.into(),
            avertissement: "Ses versions seront perdues.".into(),
            ..Default::default()
        }]))
    };
    profils.set_liste(ModelRc::new(VecModel::from(vec![LigneProfil {
        id: "un".into(),
        nom: "un".into(),
        ..Default::default()
    }])));
    profils.set_choisi("un".into());
    profils.set_archives(range("deux"));
    profils.set_corbeille(range("trois"));
    Appli::get(&f).set_ecran(Ecran::Profils);

    clique(&f, "Archiver");
    clique(&f, "Mettre à la corbeille");
    clique(&f, "Remettre dans mes profils");
    assert!(!montre(&f, "Ses versions seront perdues."));
    clique(&f, "Effacer maintenant…");
    assert!(montre(&f, "Ses versions seront perdues."));
    assert_eq!(gestes.borrow().len(), 3, "rien d'effacé sans confirmation");
    clique(&f, "Effacer pour de bon");

    Appli::get(&f).set_annonce("« trois » est dans la corbeille.".into());
    Appli::get(&f).set_annonce_annuler("trois".into());
    clique(&f, "Annuler");
    assert_eq!(
        *gestes.borrow(),
        [
            "archiver un",
            "jeter deux",
            "ressortir deux",
            "effacer trois",
            "ressortir trois"
        ]
    );
}

#[test]
fn cliquer_une_zone_de_la_courbe_ouvre_ses_duels_et_propose_de_la_retester() {
    i_slint_backend_testing::init_no_event_loop();
    let f = FenetrePrincipale::new().expect("la fenêtre se crée");
    f.show().expect("la fenêtre s'affiche");
    slint::select_bundled_translation("").expect("le français (langue source) se sélectionne");
    let zone = |rang, debut, fin, nom: &str, change| LigneZone {
        rang,
        debut,
        fin,
        nom: nom.into(),
        change,
        duels: format!("duels des {nom}").into(),
        ..Default::default()
    };
    let resultat = Resultat::get(&f);
    resultat.set_disponible(true);
    resultat.set_zones(ModelRc::new(VecModel::from(vec![
        zone(1, 0.16, 0.37, "graves", false),
        zone(4, 0.67, 0.8, "présence", true),
    ])));
    resultat.set_zone_marquante(1);
    let vers = Rc::new(Cell::new(Ecran::Resultat));
    let ici = vers.clone();
    Appli::get(&f).on_aller(move |e| ici.set(e));
    Appli::get(&f).set_ecran(Ecran::Resultat);

    // Ouverte d'office : la zone qui change.
    assert!(montre(&f, "duels des présence"));
    clique(&f, "Voir les duels : graves");
    assert!(montre(&f, "duels des graves"));
    assert!(!montre(&f, "duels des présence"));
    clique(&f, "Retester cette zone");
    assert_eq!(Test::get(&f).get_mode_choisi(), "une-zone");
    assert_eq!(Test::get(&f).get_zone_choisie(), 1);
    assert!(matches!(vers.get(), Ecran::NouveauTest));
}

#[test]
fn sur_le_pave_le_point_suit_la_souris_et_les_fleches() {
    let f = fenetre_principale();
    let pave = f.global::<crate::Pave>();
    f.global::<Appli>().set_ecran(Ecran::Pave);
    pave.set_etape(1);
    let places = Rc::new(RefCell::new(Vec::new()));
    let vues = places.clone();
    pave.on_bouger(move |x, y| vues.borrow_mut().push((x, y)));
    let surface = trouve(
        &f,
        "Pavé d’écoute : flèches pour déplacer le point, Entrée pour valider",
    );
    let c = centre(&surface);
    appuie(&f, c);
    // À droite et en haut : plus de graves, plus d'aigus.
    fenetre_glisse(&f, LogicalPosition::new(c.x + 200., c.y - 100.));
    relache(&f, LogicalPosition::new(c.x + 200., c.y - 100.));
    touche(&f, &char::from(slint::platform::Key::LeftArrow).to_string());
    let vues = places.borrow();
    let premier = vues.first().expect("l'appui place le point");
    assert!(premier.0.abs() < 0.01 && premier.1.abs() < 0.01);
    let avant_dernier = vues[vues.len() - 2];
    assert!(avant_dernier.0 > 0.2 && avant_dernier.1 > 0.2, "{vues:?}");
    let dernier = vues[vues.len() - 1];
    assert!((dernier.0 + 0.04).abs() < 0.001, "{vues:?}");

    let validations = Rc::new(Cell::new(0));
    let n = validations.clone();
    pave.on_valider(move || n.set(n.get() + 1));
    clique(&f, "C’est là");
    assert_eq!(validations.get(), 1);
}
