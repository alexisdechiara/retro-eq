//! Point d'entrée pour l'appli : la vraie implémentation sous Windows, la simulée ailleurs.

use crate::lecteur::Lecteur;
use crate::son::Son;
use crate::{
    Applications, Bip, Capture, DetecteurAppel, ErreurAudio, PleinEcran, PremierPlan, SortiesAudio,
};

use std::path::Path;

#[cfg(windows)]
use crate::fond::{AppelEnFond, ApplicationsEnFond, SortiesEnFond};
#[cfg(windows)]
use crate::windows_impl as impl_systeme;

pub fn capture() -> Box<dyn Capture> {
    #[cfg(windows)]
    return Box::new(impl_systeme::CaptureLoopback::new());
    #[cfg(not(windows))]
    return Box::new(crate::simule::CaptureSimulee::new());
}

pub fn premier_plan() -> Box<dyn PremierPlan> {
    #[cfg(windows)]
    return Box::new(impl_systeme::PremierPlanWindows);
    #[cfg(not(windows))]
    return Box::new(crate::simule::PremierPlanFixe(None));
}

pub fn detecteur_appel() -> Box<dyn DetecteurAppel> {
    #[cfg(windows)]
    return Box::new(AppelEnFond::nouveau(impl_systeme::DetecteurAppelDiscord));
    #[cfg(not(windows))]
    return Box::new(crate::simule::DetecteurAppelSimule::default());
}

pub fn plein_ecran() -> Box<dyn PleinEcran> {
    #[cfg(windows)]
    return Box::new(impl_systeme::PleinEcranWindows);
    #[cfg(not(windows))]
    return Box::new(crate::simule::PleinEcranFixe(false));
}

pub fn sorties() -> Box<dyn SortiesAudio> {
    #[cfg(windows)]
    return Box::new(SortiesEnFond::nouvelles(|| impl_systeme::SortiesWindows));
    #[cfg(not(windows))]
    return Box::new(crate::simule::SortiesFixes(Vec::new()));
}

pub fn applications() -> Box<dyn Applications> {
    #[cfg(windows)]
    return Box::new(ApplicationsEnFond::nouvelles(|| {
        crate::windows_applis::ApplicationsWindows
    }));
    #[cfg(not(windows))]
    return Box::new(crate::simule::ApplicationsSimulees::default());
}

pub fn bip() -> Box<dyn Bip> {
    #[cfg(windows)]
    return Box::new(impl_systeme::BipWindows);
    #[cfg(not(windows))]
    return Box::new(crate::simule::BipMuet::default());
}

/// Le lecteur intégré, sur la sortie par défaut du système.
pub fn lecteur() -> Lecteur {
    #[cfg(windows)]
    return Lecteur::new(crate::windows_son::sortie_wasapi);
    #[cfg(not(windows))]
    return Lecteur::new(crate::simule::sortie_simulee);
}

/// Lit un fichier audio en entier. Long (une à quelques secondes) : à faire hors du fil de
/// l'interface.
pub fn decoder(chemin: &Path) -> Result<Son, ErreurAudio> {
    #[cfg(windows)]
    return crate::windows_son::decoder(chemin);
    #[cfg(not(windows))]
    return std::fs::read(chemin)
        .map_err(|e| ErreurAudio::Systeme(e.to_string()))
        .and_then(|octets| crate::son::lire_wav(&octets));
}
