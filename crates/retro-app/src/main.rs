//! Retro EQ : le point d'entrée.
//!
//! Sans option, l'appli démarre pour de vrai : dossier de données, moteur audio, contrôleur,
//! interface. Les options servent aux captures d'écran et aux essais :
//!
//! - `--demo` : données d'exemple de la maquette, sans moteur ni dossier ;
//! - `--ecran <nom>` : ouvre directement cet écran (`mini` : la mini-fenêtre, pour une
//!   capture avec `--demo`) ;
//! - `--capture <fichier.png>` (avec `--hauteur <px>`) : enregistre l'écran et quitte ;
//! - `--rail` : navigation dans le rail latéral ;
//! - `--rendre-son-origine` : sans fenêtre, retire le moteur des sorties audio, écrit une ligne
//!   et rend 0 (réussi) ou 1 (échec). Appelé par le désinstalleur ;
//! - `--langue <fr|en>` : impose la langue de l'interface pour cette exécution (sans toucher
//!   aux réglages enregistrés). Sans elle, `--demo` est en français et l'appli suit ses
//!   réglages, ou la langue du système au tout premier lancement.
//!
//! Variables d'environnement : `RETRO_EQ_DEMO_MAJ`, `RETRO_EQ_DEMO_TEST` et
//! `RETRO_EQ_DEMO_CONFLIT` (avec `--demo` : l'état des mises à jour, les alertes du test et la
//! question sur une appli gênante montrés, voir `demo.rs`),
//! `RETRO_EQ_DONNEES` (dossier de données),
//! `RETRO_EQ_CONFIG_APO` (dossier `config` d'Equalizer APO, au lieu de le chercher),
//! `RETRO_EQ_SCENARIO` (suite d'actions d'essai, voir `Pont::jouer_scenario`) et, hors
//! Windows, `RETRO_EQ_IMPORT` et `RETRO_EQ_MUSIQUE` (fichiers que « Importer » et « Choisir un
//! morceau » lisent, faute de boîte de dialogue).

// Pas de console noire derrière la fenêtre sous Windows (sauf en version de mise au point).
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

// Le code Rust que Slint génère depuis les fichiers .slint. Nos règles de lint ne s'y appliquent pas.
#[allow(clippy::all, clippy::unwrap_used)]
mod ui {
    slint::include_modules!();
}
pub use ui::*;

mod autotest;
mod barre;
#[cfg(test)]
mod clics_tests;
mod controleur;
mod courbes;
mod demo;
mod fenetre;
mod http;
mod instance;
mod lecture;
mod mini;
mod niveaux;
mod pont;
mod raccourcis;
mod saisie;
mod sans_fenetre;
mod textes;
mod traductions;

use controleur::{Controleur, Options};
use retro_core::Langue;
use retro_engine::{EqualizerApo, Moteur, MoteurSimule};
use slint::ComponentHandle;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

/// Nom d'écran passé à `--ecran`, pour ouvrir l'appli directement dessus.
fn ecran_depuis(nom: &str) -> Option<Ecran> {
    Some(match nom {
        "demarrage" => Ecran::Demarrage,
        "accueil" => Ecran::Accueil,
        "tester" => Ecran::Tester,
        "nouveau-test" => Ecran::NouveauTest,
        "duels" => Ecran::Duels,
        "resultat" => Ecran::Resultat,
        "profils" | "autoeq" => Ecran::Profils,
        "egaliseur" => Ecran::Egaliseur,
        "visualiseur" => Ecran::Visualiseur,
        "reglages" => Ecran::Reglages,
        "diagnostic" => Ecran::Diagnostic,
        "a-propos" => Ecran::APropos,
        "essai" => Ecran::Essai,
        "verification" => Ecran::Verification,
        "pave" => Ecran::Pave,
        _ => return None,
    })
}

fn argument(arguments: &[String], nom: &str) -> Option<String> {
    let position = arguments.iter().position(|a| a == nom)?;
    arguments.get(position + 1).cloned()
}

/// Un dossier donné par une variable d'environnement, si elle existe et n'est pas vide.
fn dossier_env(nom: &str) -> Option<PathBuf> {
    std::env::var_os(nom)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

/// Où l'appli range ses données : `%APPDATA%\Retro EQ` sous Windows (ADR-0007), le dossier
/// de données de l'utilisateur ailleurs.
fn dossier_donnees() -> PathBuf {
    if let Some(dossier) = dossier_env("RETRO_EQ_DONNEES") {
        return dossier;
    }
    if cfg!(windows) {
        if let Some(appdata) = dossier_env("APPDATA") {
            return appdata.join("Retro EQ");
        }
    }
    if let Some(xdg) = dossier_env("XDG_DATA_HOME") {
        return xdg.join("retro-eq");
    }
    match dossier_env("HOME").or_else(|| dossier_env("USERPROFILE")) {
        Some(maison) => maison.join(".local/share/retro-eq"),
        None => PathBuf::from("retro-eq-donnees"),
    }
}

/// Où vont les exports : `Documents\Retro EQ` sous Windows, le dossier de données ailleurs.
// A VERIFIER SUR LE PC : si « Documents » est redirigé (OneDrive), ce chemin n'est pas celui
// que l'Explorateur montre ; l'annonce affiche le chemin complet pour qu'on le retrouve.
fn dossier_export(donnees: &std::path::Path) -> PathBuf {
    match dossier_env("USERPROFILE") {
        Some(profil) if cfg!(windows) => profil.join("Documents").join("Retro EQ"),
        _ => donnees.join("exports"),
    }
}

/// Le moteur audio : Equalizer APO s'il est installé (ou si `RETRO_EQ_CONFIG_APO` donne son
/// dossier), sinon un moteur simulé qui ne fait rien, et l'appli le dit.
fn moteur() -> (Box<dyn Moteur>, Option<PathBuf>) {
    let dossier = dossier_env("RETRO_EQ_CONFIG_APO")
        .filter(|d| d.is_dir())
        .or_else(EqualizerApo::detecter);
    match dossier {
        Some(dossier) => (
            Box::new(EqualizerApo::nouveau(dossier.clone())),
            Some(dossier),
        ),
        None => (Box::new(MoteurSimule::nouveau()), None),
    }
}

fn maintenant_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arguments: Vec<String> = std::env::args().collect();
    // Mode sans fenêtre, lancé par le désinstalleur : on ne montre rien et on rend un code.
    if arguments
        .iter()
        .any(|a| a == sans_fenetre::RENDRE_SON_ORIGINE)
    {
        std::process::exit(sans_fenetre::lancer_rendre_son_origine());
    }
    // Dit à l'installateur que l'appli tourne, et apprend si une autre Retro EQ tourne
    // déjà (voir `instance.rs`).
    let autre_instance = instance::poser();
    let capture = argument(&arguments, "--capture");
    let ecran = argument(&arguments, "--ecran").and_then(|nom| ecran_depuis(&nom));
    let langue_imposee =
        argument(&arguments, "--langue").and_then(|code| Langue::depuis_code(&code));
    let reduite = arguments.iter().any(|a| a == instance::OPTION_REDUITE);
    let demo = arguments.iter().any(|a| a == "--demo");

    // `_vivant` garde le pont et son minuteur en vie jusqu'à la fin de `main`, `_verrou`
    // le verrou d'instance unique.
    let mut _vivant = None;
    let mut _verrou = None;
    // S'ouvrir sans fenêtre : seulement si l'icône près de l'horloge permet de la retrouver.
    let mut sans_fenetre_au_depart = false;
    // Le contrôleur s'ouvre avant la fenêtre : c'est lui qui remet la référence dans le
    // moteur, et rien de ce qui peut échouer ensuite (la fenêtre comprise) ne passe avant.
    let mut ouvert = None;
    if !demo {
        let donnees = dossier_donnees();
        // Une seule instance, vérifiée avant de toucher au moteur : une seconde réécrirait
        // la courbe pendant un duel de la première et reprendrait son journal de test.
        // Elle demande à la première de se montrer, sauf si c'est Windows qui la lance à son
        // démarrage : personne n'a alors rien demandé.
        let deja_ouverte = || {
            eprintln!("Retro EQ est déjà ouverte.");
            if !reduite {
                instance::demander_la_fenetre(&donnees);
            }
            Ok(())
        };
        if autre_instance {
            return deja_ouverte();
        }
        match instance::verrouiller(&donnees) {
            Ok(verrou) => _verrou = Some(verrou),
            Err(instance::ErreurVerrou::DejaOuverte) => return deja_ouverte(),
            // Sans verrou possible (dossier protégé...), on continue : le contrôleur dira
            // ce qui ne va pas avec le dossier de données.
            Err(instance::ErreurVerrou::Fichier(e)) => {
                eprintln!("verrou d'instance impossible : {e}");
            }
        }
        // Une demande restée d'une fois précédente ne compte plus : la fenêtre s'ouvre.
        instance::fenetre_demandee(&donnees);
        let (moteur, dossier_moteur) = moteur();
        let options = Options {
            dossier_export: dossier_export(&donnees),
            moteur_absent: dossier_moteur.is_none(),
            // L'heure locale ne sert qu'à dater les versions de façon lisible.
            decalage_minutes: chrono::Local::now().offset().local_minus_utc() / 60,
            graine: None,
            langue_systeme: textes::langue_depuis_locale(sys_locale::get_locale().as_deref()),
            langue_imposee,
        };
        let controleur = Controleur::ouvrir(&donnees, moteur, options, maintenant_ms())?;
        ouvert = Some((controleur, dossier_moteur));
    }
    let fenetre = FenetrePrincipale::new()?;

    if let Some((controleur, dossier_moteur)) = ouvert {
        let premier_lancement = !controleur.moteur_autorise();

        // Pour une capture d'écran : ni raccourcis globaux ni mini-fenêtre.
        let (raccourcis, mini) = if capture.is_some() {
            (
                raccourcis::Raccourcis::inertes(controleur.touches().clone()),
                None,
            )
        } else {
            // La vraie fenêtre Win32 n'est créée qu'au premier `montrer`, depuis la boucle
            // d'événements (voir `mini.rs`).
            (
                raccourcis::Raccourcis::nouveau(controleur.touches().clone()),
                mini::Mini::nouvelle().ok(),
            )
        };
        let pont = pont::Pont::nouveau(
            controleur,
            pont::Systeme::reel(),
            retro_audio::systeme::lecteur(),
            raccourcis,
            mini,
            dossier_moteur,
        );
        sans_fenetre_au_depart = reduite && !premier_lancement && pont.a_une_icone();
        let (pont, minuteur) = pont::brancher(&fenetre, pont);
        if let Ok(scenario) = std::env::var("RETRO_EQ_SCENARIO") {
            if let Ok(mut pont) = pont.try_borrow_mut() {
                pont.jouer_scenario(&fenetre, &scenario);
            }
        }
        if ecran.is_none() && premier_lancement {
            fenetre.global::<Appli>().set_ecran(Ecran::Demarrage);
        }
        // La vérification des mises à jour du jour (sur un fil à part). Jamais pour une
        // capture d'écran ni un scénario d'essai : ils ne doivent pas toucher le réseau.
        if capture.is_none() && std::env::var_os("RETRO_EQ_SCENARIO").is_none() {
            if let Ok(mut pont) = pont.try_borrow_mut() {
                pont.verifier_au_demarrage(&fenetre);
            }
        }
        _vivant = Some((pont, minuteur));
    } else {
        let langue = langue_imposee.unwrap_or(Langue::Fr);
        // Sans pont pour le faire, c'est ici qu'on choisit la langue du texte écrit en `.slint`.
        if let Err(erreur) = slint::select_bundled_translation(match langue {
            Langue::Fr => "",
            Langue::En => "en",
        }) {
            eprintln!("langue : {erreur}");
        }
        demo::remplir(&fenetre, langue);
    }

    if let Some(ecran) = ecran {
        fenetre.global::<Appli>().set_ecran(ecran);
    }
    // `--ecran autoeq` : l'écran Mes profils, panneau de recherche AutoEQ ouvert (captures).
    if argument(&arguments, "--ecran").as_deref() == Some("autoeq") {
        fenetre.global::<AutoEq>().set_ouvert(true);
    }
    if arguments.iter().any(|a| a == "--rail") {
        fenetre.global::<Appli>().set_rail(true);
    }
    if let Some(chemin) = capture {
        if demo && argument(&arguments, "--ecran").as_deref() == Some("mini") {
            return capturer_mini(chemin);
        }
        let hauteur = argument(&arguments, "--hauteur")
            .and_then(|h| h.parse().ok())
            .unwrap_or(800);
        return capturer(&fenetre, chemin, hauteur);
    }
    // `_veille` garde la fenêtre à taille fixe tant que l'appli tourne (voir `fenetre.rs`).
    let _veille = fenetre::brancher(&fenetre);
    // Sans lui, un menu ouvert ou une fenêtre qu'on déplace arrêterait les bascules du test.
    #[cfg(windows)]
    let _relais = fenetre::Relais::nouveau();
    // Jamais montrée, la fenêtre sera créée par le premier `show`, depuis l'icône.
    if !sans_fenetre_au_depart {
        fenetre.show()?;
    }
    // `run_event_loop_until_quit` et non `run` : la boucle continue quand la fenêtre est
    // cachée dans la barre des tâches. Elle s'arrête sur « Quitter ».
    let fin = slint::run_event_loop_until_quit();
    // Quelle que soit la façon dont la boucle s'est arrêtée (« Quitter », fermeture de
    // session, erreur), un test en plein duel est mis en pause sur la référence.
    if let Some((pont, _)) = &_vivant {
        if let Ok(mut pont) = pont.try_borrow_mut() {
            let t = pont.maintenant();
            pont.controleur.avant_de_quitter(t);
        }
    }
    fin?;
    Ok(())
}

/// Comme [`capturer`], pour la mini-fenêtre remplie avec les données de démonstration.
fn capturer_mini(chemin: String) -> Result<(), Box<dyn std::error::Error>> {
    let mini = MiniFenetre::new()?;
    demo::remplir_mini(&mini);
    mini.show()?;
    let faible = mini.as_weak();
    slint::Timer::single_shot(std::time::Duration::from_millis(500), move || {
        if let Some(mini) = faible.upgrade() {
            enregistrer_png(mini.window(), &chemin);
        }
        let _ = slint::quit_event_loop();
    });
    slint::run_event_loop()?;
    Ok(())
}

/// Enregistre ce que montre `fenetre` dans un PNG ; un échec est seulement écrit.
fn enregistrer_png(fenetre: &slint::Window, chemin: &str) {
    let resultat = fenetre
        .take_snapshot()
        .map_err(|e| e.to_string())
        .and_then(|pixels| {
            image::save_buffer(
                chemin,
                pixels.as_bytes(),
                pixels.width(),
                pixels.height(),
                image::ColorType::Rgba8,
            )
            .map_err(|e| e.to_string())
        });
    if let Err(erreur) = resultat {
        eprintln!("capture impossible : {erreur}");
    }
}

/// Affiche la fenêtre, enregistre ce qu'elle montre dans un PNG, puis quitte.
/// Sert à comparer l'appli à la maquette sans écran.
fn capturer(
    fenetre: &FenetrePrincipale,
    chemin: String,
    hauteur: u32,
) -> Result<(), Box<dyn std::error::Error>> {
    // Une capture peut être plus haute que la fenêtre réelle (pages entières).
    fenetre.global::<Appli>().set_taille_libre(true);
    fenetre
        .window()
        .set_size(slint::PhysicalSize::new(1280, hauteur));
    fenetre.show()?;
    let faible = fenetre.as_weak();
    slint::Timer::single_shot(std::time::Duration::from_millis(500), move || {
        if let Some(fenetre) = faible.upgrade() {
            enregistrer_png(fenetre.window(), &chemin);
        }
        let _ = slint::quit_event_loop();
    });
    slint::run_event_loop()?;
    Ok(())
}
