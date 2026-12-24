//! Capture audio et observation du système pour Retro EQ.
//!
//! Chaque capacité est un trait (`Capture`, `PremierPlan`, ...). Sous Windows, `windows_impl`
//! les réalise avec les API du système ; ailleurs (et dans les tests), `simule` fournit des
//! versions factices. L'appli passe par `systeme` et n'a donc aucun `cfg` à écrire.

use std::sync::mpsc::Receiver;

pub mod fond;
pub mod lecteur;
pub mod mesure;
pub mod simule;
pub mod son;
pub mod systeme;
#[cfg(windows)]
mod windows_applis;
#[cfg(windows)]
pub mod windows_impl;
#[cfg(windows)]
mod windows_son;

pub use lecteur::Lecteur;
pub use mesure::Mesure;
pub use son::Son;

/// Ce qui peut mal tourner côté audio.
#[derive(Debug, thiserror::Error)]
pub enum ErreurAudio {
    /// Aucune sortie audio (ou aucun accès) pour le moment.
    #[error("périphérique audio indisponible : {0}")]
    Indisponible(String),
    /// Le format du flux n'est pas géré (ni flottant 32 bits ni entier 16/24/32 bits).
    #[error("format audio non géré : {0}")]
    FormatInconnu(String),
    /// Fichier plus long que ce qu'on garde en mémoire (voir [`son::DUREE_MAX_MS`]).
    #[error("fichier trop long")]
    TropLong,
    /// Erreur renvoyée par le système.
    #[error("erreur du système audio : {0}")]
    Systeme(String),
}

/// Un bloc de son mono (moyenne des canaux), de l'ordre de 20 à 50 ms.
#[derive(Debug, Clone, PartialEq)]
pub struct Trame {
    pub echantillons: Vec<f32>,
    pub frequence_echantillonnage: u32,
}

/// Une sortie audio du système (casque, enceintes, dongle USB...).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InfoSortie {
    /// Identifiant stable du système : change si le casque passe sur un autre port USB.
    pub id: String,
    /// Nom lisible, celui du panneau de son de Windows.
    pub nom: String,
    pub par_defaut: bool,
}

/// Les traitements de Windows sur la sortie par défaut. `None` : l'appli n'a pas pu lire.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Traitements {
    /// Un son spatial (Windows Sonic, Dolby Atmos...) est actif.
    pub son_spatial: Option<bool>,
    /// Les « Améliorations audio » sont permises. Equalizer APO en est une pour Windows.
    pub ameliorations: Option<bool>,
}

/// Écoute de ce que joue la sortie par défaut. `Send` pour pouvoir vivre dans l'état de l'appli
/// pendant que le son est lu par un fil d'arrière-plan.
pub trait Capture: Send {
    /// Lance la capture et rend le canal des trames, sans attendre que le système l'ouvre :
    /// s'il refuse, le canal se ferme sans avoir rien livré. Le fil d'arrière-plan s'arrête quand le
    /// récepteur est lâché, quand `arreter` est appelé, ou sur erreur (le canal se ferme alors :
    /// à l'appli de relancer).
    fn demarrer(&mut self) -> Result<Receiver<Trame>, ErreurAudio>;
    /// Arrête la capture et attend la fin du fil. Sans effet si rien ne tourne.
    fn arreter(&mut self);
}

/// Quelle appli est au premier plan.
pub trait PremierPlan: Send {
    /// Nom de l'exécutable sans chemin ni extension (ex. `VALORANT-Win64-Shipping`).
    fn appli(&self) -> Option<String>;
}

/// Y a-t-il un appel vocal en cours ?
pub trait DetecteurAppel: Send {
    fn appel_en_cours(&self) -> bool;
}

/// Un jeu occupe-t-il l'écran en plein écran exclusif (où aucune fenêtre ne s'affiche) ?
pub trait PleinEcran: Send {
    fn exclusif(&self) -> bool;
}

/// Les sorties audio présentes, pour repérer un nouveau casque.
pub trait SortiesAudio: Send {
    fn sortie_par_defaut(&self) -> Option<InfoSortie>;
    fn sorties(&self) -> Vec<InfoSortie>;
    /// Les traitements de Windows sur la sortie par défaut ; rien de lisible hors Windows.
    fn traitements(&self) -> Traitements {
        Traitements::default()
    }
}

/// Les applis ouvertes sur le PC, pour repérer celles qui prennent le dessus sur Retro EQ.
pub trait Applications: Send {
    /// Le nom d'exécutable de chaque processus, extension comprise (« Peace.exe »).
    fn ouvertes(&self) -> Vec<String>;
    /// Demande à l'appli de se fermer, comme son bouton ✕ ; avec `forcer`, l'arrête net. Ne
    /// dit pas si elle a obéi : on le voit dans `ouvertes`. À n'appeler qu'avec l'accord de
    /// l'utilisateur.
    fn fermer(&self, executable: &str, forcer: bool);
}

/// Petit son de confirmation, utile quand aucune fenêtre ne peut s'afficher.
pub trait Bip: Send {
    /// Ne bloque jamais l'appelant.
    fn bip(&self);
}

/// L'appli à noter au premier plan, d'après le processus (`pid_fenetre`) de la fenêtre au
/// premier plan : rien quand c'est Retro EQ lui-même (`pid_retro_eq`, sa fenêtre principale
/// ou sa mini-fenêtre). Répondre dans Retro EQ ne dit rien de l'activité en cours, et
/// l'Empreinte ne doit pas montrer « Retro EQ » comme une activité. `nom` n'est appelé que
/// pour un autre processus.
pub fn appli_a_noter(
    pid_fenetre: u32,
    pid_retro_eq: u32,
    nom: impl FnOnce(u32) -> Option<String>,
) -> Option<String> {
    if pid_fenetre == 0 || pid_fenetre == pid_retro_eq {
        return None;
    }
    nom(pid_fenetre)
}

/// Le format de son spatial rendu par Windows (un GUID écrit en texte) désigne-t-il un vrai
/// format ? Un texte vide et le GUID nul veulent dire « aucun ».
#[cfg_attr(not(windows), allow(dead_code))]
fn format_spatial_actif(guid: &str) -> bool {
    guid.chars().any(|c| c.is_ascii_hexdigit() && c != '0')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sans_format_spatial_windows_rend_un_texte_vide_ou_un_guid_nul() {
        assert!(!format_spatial_actif(""));
        assert!(!format_spatial_actif(
            "{00000000-0000-0000-0000-000000000000}"
        ));
        assert!(format_spatial_actif(
            "{B53D940C-B846-4831-9F76-D102B9B725A0}"
        ));
    }

    fn nom(pid: u32) -> Option<String> {
        Some(format!("appli-{pid}"))
    }

    #[test]
    fn retro_eq_lui_meme_n_est_jamais_note_au_premier_plan() {
        // Fenêtre principale ou mini-fenêtre : même processus que l'appli.
        assert_eq!(appli_a_noter(42, 42, nom), None);
    }

    #[test]
    fn une_autre_appli_est_notee_sous_son_nom() {
        assert_eq!(appli_a_noter(7, 42, nom), Some("appli-7".into()));
    }

    #[test]
    fn sans_processus_on_ne_demande_pas_de_nom() {
        assert_eq!(
            appli_a_noter(0, 42, |_| -> Option<String> { panic!("pas d'appel") }),
            None
        );
    }
}
