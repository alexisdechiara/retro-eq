//! Les sons que Retro EQ joue lui-même : les lire (ou les fabriquer) sur un fil à part, les
//! garder, et faire jouer au lecteur ce que le contrôleur demande.

use crate::controleur::{CleSon, SonVoulu};
use retro_audio::lecteur::Lecteur;
use retro_audio::son::Son;
use retro_audio::{systeme, ErreurAudio};
use retro_core::analyse_son::{spectre_echantillon, AnalyseSon};
use retro_core::{synthese, Echantillon};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

/// Nombre de barres de la forme d'onde.
const BARRES: usize = 110;

/// Ce qu'un fil de travail rend quand il a fini.
enum Pret {
    Fichier(PathBuf, Result<(Son, AnalyseSon), ErreurAudio>),
    Echantillon(Echantillon, Son),
}

pub struct Lecture {
    lecteur: Lecteur,
    /// Un seul morceau à la fois : un fichier de 15 min pèse 170 Mo en mémoire.
    fichier: Option<(PathBuf, Arc<Son>)>,
    /// `None` : en cours de fabrication.
    echantillons: HashMap<Echantillon, Option<Arc<Son>>>,
    canal: (Sender<Pret>, Receiver<Pret>),
    /// Le son et le duel suivis à l'image d'avant.
    suivi: Option<(CleSon, Option<u32>)>,
}

impl Lecture {
    pub fn nouvelle(lecteur: Lecteur) -> Lecture {
        Lecture {
            lecteur,
            fichier: None,
            echantillons: HashMap::new(),
            canal: channel(),
            suivi: None,
        }
    }

    /// Lit et analyse un morceau. Le résultat revient par [`Lecture::recevoir`].
    pub fn lire(&mut self, chemin: PathBuf) {
        let envoi = self.canal.0.clone();
        let copie = chemin.clone();
        let lance = std::thread::Builder::new()
            .name("lecture-fichier".into())
            .spawn(move || {
                let resultat = lire_fichier(&copie);
                let _ = envoi.send(Pret::Fichier(copie, resultat));
            });
        if let Err(e) = lance {
            let erreur = ErreurAudio::Systeme(e.to_string());
            let _ = self.canal.0.send(Pret::Fichier(chemin, Err(erreur)));
        }
    }

    /// Fabrique d'avance ces échantillons, et leur spectre dont le test aura besoin.
    pub fn preparer(&mut self, sons: &[Echantillon]) {
        let manquants: Vec<Echantillon> = sons
            .iter()
            .copied()
            .filter(|e| !self.echantillons.contains_key(e))
            .collect();
        if manquants.is_empty() {
            return;
        }
        let envoi = self.canal.0.clone();
        let a_faire = manquants.clone();
        let lance = std::thread::Builder::new()
            .name("echantillons".into())
            .spawn(move || {
                for e in a_faire {
                    let son = Son::depuis_mono(&synthese::fabriquer(e));
                    let _ = envoi.send(Pret::Echantillon(e, son));
                    spectre_echantillon(e);
                }
            });
        // Sans fil disponible, on réessaiera à la prochaine demande.
        if lance.is_ok() {
            self.echantillons
                .extend(manquants.into_iter().map(|e| (e, None)));
        }
    }

    /// Range ce que les fils ont fini, et rend les analyses de fichiers pour le contrôleur.
    pub fn recevoir(&mut self) -> Vec<(PathBuf, Result<AnalyseSon, ErreurAudio>)> {
        let mut fichiers = Vec::new();
        while let Ok(pret) = self.canal.1.try_recv() {
            match pret {
                Pret::Echantillon(e, son) => {
                    self.echantillons.insert(e, Some(Arc::new(son)));
                }
                Pret::Fichier(chemin, resultat) => {
                    let analyse = resultat.map(|(son, analyse)| {
                        self.fichier = Some((chemin.clone(), Arc::new(son)));
                        analyse
                    });
                    fichiers.push((chemin, analyse));
                }
            }
        }
        fichiers
    }

    /// Joue ce qui est voulu, ou se tait. Appelé à chaque image : ne fait rien si rien n'a
    /// changé. Un son pas encore prêt partira dès qu'il le sera.
    pub fn suivre(&mut self, voulu: Option<SonVoulu>) {
        let Some(voulu) = voulu else {
            self.taire();
            return;
        };
        let son = match &voulu.cle {
            CleSon::Fichier(chemin) => self
                .fichier
                .as_ref()
                .filter(|(c, _)| c == chemin)
                .map(|(_, son)| Arc::clone(son)),
            CleSon::Echantillon(e) => {
                self.preparer(&[*e]);
                self.echantillons.get(e).cloned().flatten()
            }
        };
        let Some(son) = son else {
            self.taire();
            return;
        };
        let suivi = Some((voulu.cle, voulu.duel));
        self.lecteur.jouer(&son, voulu.debut_ms, voulu.fin_ms);
        // Un nouveau duel (ou un duel rejoué après une pause) commence au début du passage :
        // A et B sont ainsi jugés sur la même chose.
        if voulu.duel.is_some() && self.suivi != suivi {
            self.lecteur.revenir_au_debut();
        }
        self.suivi = suivi;
    }

    fn taire(&mut self) {
        if self.suivi.take().is_some() {
            self.lecteur.pause();
        }
    }

    /// Un son est demandé et il tourne.
    pub fn joue(&self) -> bool {
        self.suivi.is_some()
    }

    /// Un son est demandé mais la sortie audio ne répond pas.
    pub fn muet(&self) -> bool {
        self.joue() && self.lecteur.muet()
    }

    pub fn position_ms(&self) -> u64 {
        self.lecteur.position_ms().unwrap_or(0)
    }
}

fn lire_fichier(chemin: &Path) -> Result<(Son, AnalyseSon), ErreurAudio> {
    let son = systeme::decoder(chemin)?;
    let analyse = AnalyseSon::nouvelle(
        &son.mono(),
        retro_audio::son::FREQUENCE_LECTURE,
        son.barres(BARRES),
    );
    Ok((son, analyse))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use retro_audio::simule::sortie_simulee;
    use std::time::{Duration, Instant};

    fn voulu(e: Echantillon, duel: u32) -> Option<SonVoulu> {
        Some(SonVoulu {
            cle: CleSon::Echantillon(e),
            debut_ms: 0,
            fin_ms: 10_000,
            duel: Some(duel),
        })
    }

    fn attendre(l: &mut Lecture, mut pret: impl FnMut(&mut Lecture) -> bool) {
        let limite = Instant::now() + Duration::from_secs(20);
        while !pret(l) {
            assert!(Instant::now() < limite, "trop long");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn un_son_part_des_qu_il_est_pret_et_repart_du_debut_au_duel_suivant() {
        let mut l = Lecture::nouvelle(Lecteur::new(sortie_simulee));
        let e = Echantillon::Sifflantes;
        l.suivre(voulu(e, 1));
        assert!(!l.joue(), "pas encore fabriqué");
        attendre(&mut l, |l| {
            l.recevoir();
            l.suivre(voulu(e, 1));
            l.position_ms() > 200
        });
        l.suivre(voulu(e, 2));
        assert!(l.position_ms() < 200);
        l.suivre(None);
        assert!(!l.joue());
    }

    #[test]
    fn un_fichier_qui_n_existe_pas_rend_une_erreur() {
        let mut l = Lecture::nouvelle(Lecteur::new(sortie_simulee));
        l.lire("/nulle/part.wav".into());
        let mut recus = Vec::new();
        attendre(&mut l, |l| {
            recus.extend(l.recevoir());
            !recus.is_empty()
        });
        assert!(recus[0].1.is_err());
    }
}
