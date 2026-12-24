//! Poser une question au système sans jamais figer l'interface.
//!
//! Interroger l'audio de Windows prend d'ordinaire quelques millisecondes, mais peut bloquer
//! longtemps (pilote qui ne répond plus, casque en cours de branchement). [`EnFond`] pose la
//! question sur un fil à part et attend un court instant ; passé ce délai, il rend la dernière
//! réponse connue, et la nouvelle servira à la prochaine lecture.

use crate::{Applications, DetecteurAppel, InfoSortie, SortiesAudio, Traitements};
use std::cell::Cell;
use std::sync::mpsc::{self, SyncSender};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

/// Attente au plus à chaque lecture.
const ATTENTE: Duration = Duration::from_millis(50);
/// Attente au plus tant qu'aucune réponse n'est jamais arrivée : une seule fois.
const PREMIERE_ATTENTE: Duration = Duration::from_millis(500);

/// La dernière réponse, et le nombre de réponses reçues.
struct Reponse<T> {
    recues: u64,
    valeur: T,
}

/// Une question au système, posée sur son propre fil.
pub struct EnFond<T> {
    // Une seule place : inutile d'empiler les demandes pendant que le système réfléchit.
    // Lâcher l'émetteur termine le fil, sans l'attendre.
    demandes: Option<SyncSender<()>>,
    // `Condvar` : permet d'attendre « une nouvelle réponse » avec un délai, sans boucler.
    reponse: Arc<(Mutex<Reponse<T>>, Condvar)>,
    // `Cell` : se modifie à travers `&self`, puisque les traits lisent sans `&mut`.
    deja_lu: Cell<bool>,
}

impl<T: Clone + Default + Send + 'static> EnFond<T> {
    pub fn nouveau(question: impl Fn() -> T + Send + 'static) -> Self {
        let (demandes, recues) = mpsc::sync_channel::<()>(1);
        let reponse = Arc::new((
            Mutex::new(Reponse {
                recues: 0,
                valeur: T::default(),
            }),
            Condvar::new(),
        ));
        let partagee = Arc::clone(&reponse);
        let lance = thread::Builder::new()
            .name("question-systeme".into())
            .spawn(move || {
                while recues.recv().is_ok() {
                    // Le verrou n'est pris qu'une fois la réponse connue.
                    let valeur = question();
                    let (verrou, signal) = &*partagee;
                    let mut reponse = verrou.lock().unwrap_or_else(PoisonError::into_inner);
                    reponse.recues += 1;
                    reponse.valeur = valeur;
                    signal.notify_all();
                }
            });
        EnFond {
            demandes: lance.is_ok().then_some(demandes),
            reponse,
            deja_lu: Cell::new(false),
        }
    }

    /// La réponse à jour si elle vient vite, sinon la dernière connue (`T::default()` avant
    /// la toute première).
    pub fn lire(&self) -> T {
        let (verrou, signal) = &*self.reponse;
        let reponse = verrou.lock().unwrap_or_else(PoisonError::into_inner);
        let avant = reponse.recues;
        let Some(demandes) = &self.demandes else {
            return reponse.valeur.clone();
        };
        // Place prise : une demande attend déjà, elle vaut pour nous.
        let _ = demandes.try_send(());
        let attente = if self.deja_lu.replace(true) {
            ATTENTE
        } else {
            PREMIERE_ATTENTE
        };
        let (reponse, _) = signal
            .wait_timeout_while(reponse, attente, |r| r.recues == avant)
            .unwrap_or_else(PoisonError::into_inner);
        reponse.valeur.clone()
    }
}

/// Un détecteur d'appel qui ne fait jamais attendre l'interface.
pub struct AppelEnFond(EnFond<bool>);

impl AppelEnFond {
    pub fn nouveau(detecteur: impl DetecteurAppel + 'static) -> Self {
        AppelEnFond(EnFond::nouveau(move || detecteur.appel_en_cours()))
    }
}

impl DetecteurAppel for AppelEnFond {
    fn appel_en_cours(&self) -> bool {
        self.0.lire()
    }
}

/// Les sorties audio, lues sans jamais faire attendre l'interface.
pub struct SortiesEnFond {
    sorties: EnFond<Vec<InfoSortie>>,
    traitements: EnFond<Traitements>,
}

impl SortiesEnFond {
    /// `nouvelles` fabrique la source : chaque question a la sienne, sur son propre fil.
    pub fn nouvelles<S: SortiesAudio + 'static>(nouvelles: impl Fn() -> S) -> Self {
        let (a, b) = (nouvelles(), nouvelles());
        SortiesEnFond {
            sorties: EnFond::nouveau(move || a.sorties()),
            traitements: EnFond::nouveau(move || b.traitements()),
        }
    }
}

impl SortiesAudio for SortiesEnFond {
    fn sortie_par_defaut(&self) -> Option<InfoSortie> {
        self.sorties().into_iter().find(|s| s.par_defaut)
    }

    fn sorties(&self) -> Vec<InfoSortie> {
        self.sorties.lire()
    }

    fn traitements(&self) -> Traitements {
        self.traitements.lire()
    }
}

/// Les applis ouvertes, lues sans jamais faire attendre l'interface.
pub struct ApplicationsEnFond<A> {
    ouvertes: EnFond<Vec<String>>,
    source: A,
}

impl<A: Applications + 'static> ApplicationsEnFond<A> {
    /// `nouvelles` fabrique la source : une pour le fil de lecture, une pour fermer.
    pub fn nouvelles(nouvelles: impl Fn() -> A) -> Self {
        let lue = nouvelles();
        ApplicationsEnFond {
            ouvertes: EnFond::nouveau(move || lue.ouvertes()),
            source: nouvelles(),
        }
    }
}

impl<A: Applications> Applications for ApplicationsEnFond<A> {
    fn ouvertes(&self) -> Vec<String> {
        self.ouvertes.lire()
    }

    fn fermer(&self, executable: &str, forcer: bool) {
        self.source.fermer(executable, forcer);
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::time::Instant;

    #[test]
    fn une_reponse_rapide_est_toujours_a_jour() {
        let compteur = AtomicU32::new(0);
        let question = EnFond::nouveau(move || compteur.fetch_add(1, Ordering::Relaxed) + 1);
        assert_eq!(question.lire(), 1);
        assert_eq!(question.lire(), 2);
    }

    #[test]
    fn un_systeme_bloque_ne_fige_pas_l_appelant_et_la_derniere_reponse_reste() {
        let (debloquer, bloque) = mpsc::channel::<()>();
        let premiere = Cell::new(true);
        let question = EnFond::nouveau(move || {
            if !premiere.replace(false) {
                let _ = bloque.recv();
            }
            7
        });
        assert_eq!(question.lire(), 7);
        let debut = Instant::now();
        for _ in 0..5 {
            assert_eq!(question.lire(), 7);
        }
        // Cinq lectures de 50 ms au plus, avec de la marge pour une machine chargée.
        assert!(debut.elapsed() < Duration::from_secs(2));
        // Et fermer l'appli n'attend pas le fil bloqué.
        drop(question);
        drop(debloquer);
    }
}
