//! Le lecteur intégré : il joue un passage d'un [`Son`] en boucle, sur la sortie par défaut.
//! Le son passe donc par Equalizer APO comme celui de n'importe quelle appli, et les courbes
//! du test s'appliquent sans rien faire de plus.
//!
//! Le remplissage de la boucle est du calcul pur. Seule la fin du chemin (ouvrir la sortie et
//! lui donner les échantillons) dépend du système : c'est une fonction [`SortieSon`].

use crate::son::{Son, Trame16, FREQUENCE_LECTURE};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};

/// Fondu aux deux bouts de la boucle et à chaque reprise (10 ms) : assez court pour ne pas
/// s'entendre comme une baisse, assez long pour éviter un claquement.
const FONDU: usize = FREQUENCE_LECTURE as usize / 100;

/// Un passage qui tourne en boucle, et où on en est.
#[derive(Debug, Clone)]
pub struct Boucle {
    son: Arc<Son>,
    debut: usize,
    fin: usize,
    position: usize,
    /// Trames jouées depuis la dernière reprise ou le dernier saut, pour le fondu d'entrée.
    depuis_saut: usize,
}

impl Boucle {
    /// `debut_ms..fin_ms` est ramené dans le son ; un passage vide devient le son entier.
    fn nouvelle(son: Arc<Son>, debut_ms: u64, fin_ms: u64) -> Boucle {
        let total = son.trames().len();
        let trame = |ms: u64| (ms * u64::from(FREQUENCE_LECTURE) / 1000).min(total as u64) as usize;
        let (mut debut, mut fin) = (trame(debut_ms), trame(fin_ms));
        if fin <= debut {
            (debut, fin) = (0, total);
        }
        Boucle {
            son,
            debut,
            fin,
            position: debut,
            depuis_saut: 0,
        }
    }

    fn revenir_au_debut(&mut self) {
        self.position = self.debut;
        self.depuis_saut = 0;
    }

    fn position_ms(&self) -> u64 {
        self.position as u64 * 1000 / u64::from(FREQUENCE_LECTURE)
    }

    /// Remplit `sortie` avec la suite de la boucle.
    pub fn remplir(&mut self, sortie: &mut [Trame16]) {
        for case in sortie {
            if self.position >= self.fin {
                self.position = self.debut;
            }
            let Some(&trame) = self.son.trames().get(self.position) else {
                *case = [0; 2];
                continue;
            };
            let bord = (self.position - self.debut)
                .min(self.fin - 1 - self.position)
                .min(self.depuis_saut);
            *case = if bord < FONDU {
                attenuer(trame, bord, FONDU)
            } else {
                trame
            };
            self.position += 1;
            self.depuis_saut = self.depuis_saut.saturating_add(1);
        }
    }

    /// Dernier bloc avant de se taire : la suite de la boucle, en fondu de sortie.
    pub fn remplir_et_taire(&mut self, sortie: &mut [Trame16]) {
        self.remplir(sortie);
        let n = sortie.len().min(FONDU);
        for (i, t) in sortie.iter_mut().enumerate() {
            *t = attenuer(*t, n.saturating_sub(i), n.max(1));
        }
        self.depuis_saut = 0;
    }
}

fn attenuer(t: Trame16, i: usize, sur: usize) -> Trame16 {
    t.map(|x| (i64::from(x) * i as i64 / sur as i64) as i16)
}

/// Ce que partagent l'appli et le fil qui joue.
#[derive(Clone)]
pub struct Partage {
    boucle: Arc<Mutex<Boucle>>,
    arret: Arc<AtomicBool>,
    muet: Arc<AtomicBool>,
}

impl Partage {
    /// La boucle à jouer. À ne garder que le temps d'un remplissage.
    pub fn boucle(&self) -> MutexGuard<'_, Boucle> {
        // Un verrou « empoisonné » veut dire qu'un autre fil a paniqué en le tenant. La boucle
        // n'a que des nombres toujours cohérents : on continue avec.
        self.boucle.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn arret_demande(&self) -> bool {
        self.arret.load(Ordering::Relaxed)
    }

    /// Le fil dit si la sortie audio est, ou non, utilisable en ce moment.
    pub fn signaler_muet(&self, muet: bool) {
        self.muet.store(muet, Ordering::Relaxed);
    }
}

/// Joue la boucle jusqu'à ce que l'arrêt soit demandé. Appelée sur son propre fil.
pub type SortieSon = fn(Partage);

pub struct Lecteur {
    sortie: SortieSon,
    partage: Option<Partage>,
    fil: Option<JoinHandle<()>>,
}

impl Lecteur {
    pub fn new(sortie: SortieSon) -> Self {
        Self {
            sortie,
            partage: None,
            fil: None,
        }
    }

    /// Joue `debut_ms..fin_ms` de ce son en boucle. Après une pause, le même passage reprend où
    /// il en était ; déjà en lecture, il continue sans coupure.
    pub fn jouer(&mut self, son: &Arc<Son>, debut_ms: u64, fin_ms: u64) {
        let mut voulue = Boucle::nouvelle(Arc::clone(son), debut_ms, fin_ms);
        if let Some(partage) = &self.partage {
            let mut actuelle = partage.boucle();
            // `ptr_eq` compare les adresses : est-ce le même son en mémoire, sans tout relire.
            if Arc::ptr_eq(&actuelle.son, son) {
                if (actuelle.debut, actuelle.fin) == (voulue.debut, voulue.fin) {
                    voulue = actuelle.clone();
                } else if (voulue.debut..voulue.fin).contains(&actuelle.position) {
                    voulue.position = actuelle.position;
                }
            }
            if self.en_lecture() {
                *actuelle = voulue;
                return;
            }
        }
        self.arreter_fil();
        let partage = Partage {
            boucle: Arc::new(Mutex::new(voulue)),
            arret: Arc::default(),
            muet: Arc::default(),
        };
        let (sortie, copie) = (self.sortie, partage.clone());
        self.fil = thread::Builder::new()
            .name("lecteur".into())
            .spawn(move || sortie(copie))
            .ok();
        partage.signaler_muet(self.fil.is_none());
        self.partage = Some(partage);
    }

    /// Repart du début du passage, en lecture comme en pause.
    pub fn revenir_au_debut(&mut self) {
        if let Some(partage) = &self.partage {
            partage.boucle().revenir_au_debut();
        }
    }

    /// Se tait et retient où il en était.
    pub fn pause(&mut self) {
        self.arreter_fil();
    }

    /// Se tait et rend la mémoire du son.
    pub fn oublier(&mut self) {
        self.arreter_fil();
        self.partage = None;
    }

    pub fn en_lecture(&self) -> bool {
        self.fil.as_ref().is_some_and(|f| !f.is_finished())
    }

    /// En lecture, mais aucune sortie audio ne veut du son.
    pub fn muet(&self) -> bool {
        self.partage
            .as_ref()
            .is_some_and(|p| p.muet.load(Ordering::Relaxed))
    }

    /// Où on en est dans le son entier.
    pub fn position_ms(&self) -> Option<u64> {
        self.partage.as_ref().map(|p| p.boucle().position_ms())
    }

    fn arreter_fil(&mut self) {
        if let Some(partage) = &self.partage {
            partage.arret.store(true, Ordering::Relaxed);
        }
        if let Some(fil) = self.fil.take() {
            let _ = fil.join();
        }
    }
}

impl Drop for Lecteur {
    fn drop(&mut self) {
        self.arreter_fil();
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// Un son dont chaque trame dit sa place, en milliers d'échantillons constants.
    fn son(ms: usize, valeur: f32) -> Arc<Son> {
        Arc::new(Son::depuis_mono(&vec![valeur; ms * 48]))
    }

    fn jouees(b: &mut Boucle, n: usize) -> Vec<Trame16> {
        let mut sortie = vec![[0; 2]; n];
        b.remplir(&mut sortie);
        sortie
    }

    #[test]
    fn la_boucle_reste_dans_le_passage() {
        let mut signal = vec![0.0; 48 * 100];
        signal.extend(vec![0.5; 48 * 100]);
        signal.extend(vec![-0.5; 48 * 100]);
        let mut b = Boucle::nouvelle(Arc::new(Son::depuis_mono(&signal)), 100, 200);
        // Trois tours et demi : jamais rien d'avant ni d'après le passage.
        let s = jouees(&mut b, 48 * 350);
        assert!(s.iter().all(|t| t[0] >= 0));
        assert!(s.iter().any(|t| t[0] > 16_000));
        assert_eq!(b.position_ms(), 150);
    }

    #[test]
    fn aucun_claquement_au_bouclage_ni_a_la_reprise() {
        let mut b = Boucle::nouvelle(son(100, 0.8), 0, 100);
        let mut s = jouees(&mut b, 48 * 250);
        let mut fin = vec![[0; 2]; 48 * 20];
        b.remplir_et_taire(&mut fin);
        s.extend(fin);
        s.extend(jouees(&mut b, 48 * 30));
        assert_eq!(s[0], [0, 0]);
        let saut = s
            .windows(2)
            .map(|p| (i32::from(p[1][0]) - i32::from(p[0][0])).abs())
            .max();
        // Un fondu de 10 ms fait des marches de 0,2 % au plus.
        assert!(saut < Some(120), "{saut:?}");
    }

    #[test]
    fn un_passage_hors_du_son_joue_le_son_entier() {
        let b = Boucle::nouvelle(son(50, 0.5), 80, 90);
        assert_eq!((b.debut, b.fin), (0, 50 * 48));
        let mut vide = Boucle::nouvelle(Arc::default(), 0, 10);
        assert_eq!(jouees(&mut vide, 3), [[0; 2]; 3]);
    }

    #[test]
    fn la_pause_retient_la_position_et_la_reprise_y_revient() {
        let mut l = Lecteur::new(crate::simule::sortie_simulee);
        let s = son(60_000, 0.1);
        assert_eq!(l.position_ms(), None);
        l.jouer(&s, 10_000, 40_000);
        assert!(l.en_lecture());
        thread::sleep(Duration::from_millis(120));
        l.pause();
        let position = l.position_ms().unwrap();
        assert!(position > 10_000 && !l.en_lecture());
        l.jouer(&s, 10_000, 40_000);
        assert!(l.position_ms().unwrap() >= position);
        // Un autre passage qui contient la position ne coupe pas la lecture.
        l.jouer(&s, 0, 30_000);
        assert!(l.position_ms().unwrap() >= position);
        // Un autre son repart de son début.
        l.jouer(&son(5_000, 0.2), 0, 5_000);
        assert!(l.position_ms().unwrap() < 1_000);
        l.revenir_au_debut();
        l.oublier();
        assert_eq!(l.position_ms(), None);
    }
}
