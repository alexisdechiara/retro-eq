//! Le pont, côté sons joués par Retro EQ : le choix du morceau, l'écoute avant le test, et
//! ce que l'écran des duels montre du son en cours.

use super::*;
use crate::controleur::{BasculeMusique, CleSon, Poignee};
use retro_core::{Echantillon, Zone};

/// Les formats que Windows sait lire partout (Media Foundation). Pas l'OGG : il demande une
/// extension du Microsoft Store.
#[cfg(windows)]
const EXTENSIONS: [&str; 7] = ["mp3", "m4a", "aac", "flac", "wav", "wma", "mp4"];

impl Pont {
    /// À chaque image : range les sons prêts, fait jouer ce qu'il faut, et avance la position.
    pub(super) fn suivre_sons(&mut self, fenetre: &FenetrePrincipale) {
        if fenetre.global::<Appli>().get_ecran() != Ecran::NouveauTest {
            self.controleur.arreter_ecoute();
        }
        if let Some(chemin) = self.controleur.fichier_a_lire() {
            self.lecture.lire(chemin);
        }
        let mut recu = false;
        for (chemin, analyse) in self.lecture.recevoir() {
            self.controleur.fichier_lu(&chemin, analyse);
            recu = true;
        }
        if recu {
            self.synchroniser(fenetre);
        }
        self.lecture.suivre(self.controleur.son_voulu());
        let sons = fenetre.global::<Sons>();
        sons.set_muet(self.lecture.muet());
        if self.lecture.joue() {
            let vue = self.controleur.vue_sons();
            let duree = vue.musique.as_ref().map_or(1, |m| m.duree_ms.max(1));
            let position = self.lecture.position_ms();
            sons.set_position((position as f64 / duree as f64) as f32);
            sons.set_position_texte(textes::sons::minutage(position).into());
        }
    }

    /// Les sons du mode choisi sont fabriqués dès l'ouverture de son écran.
    pub(super) fn preparer_sons_du_mode(&mut self, mode: &str) {
        let vue = self.controleur.vue_sons();
        match mode {
            "parcours" => {
                let sons = vue.parcours;
                self.lecture.preparer(&sons);
            }
            "echantillons" => {
                let son = vue.echantillon;
                self.lecture.preparer(&[son]);
            }
            _ => {}
        }
    }

    pub(super) fn synchroniser_sons(&self, fenetre: &FenetrePrincipale) {
        let l = self.controleur.langue();
        let vue = self.controleur.vue_sons();
        let sons = fenetre.global::<Sons>();
        sons.set_chargement(vue.chargement);
        sons.set_bascule(match vue.bascule {
            BasculeMusique::DixSecondes => 0,
            BasculeMusique::VingtSecondes => 1,
            BasculeMusique::TourDeBoucle => 2,
        });
        let ecoute = match vue.ecoute {
            Some(CleSon::Echantillon(e)) => e.index() as i32,
            _ => -1,
        };
        sons.set_ecoute(ecoute);
        sons.set_ecoute_musique(matches!(vue.ecoute, Some(CleSon::Fichier(_))));
        if let Some(m) = &vue.musique {
            let part = |ms: u64| (ms as f64 / m.duree_ms.max(1) as f64) as f32;
            sons.set_fichier(m.nom.as_str().into());
            sons.set_boucle_debut(part(m.debut_ms));
            sons.set_boucle_fin(part(m.fin_ms));
            sons.set_boucle(textes::sons::boucle(m.debut_ms, m.fin_ms, l).into());
            sons.set_duree(textes::sons::minutage(m.duree_ms).into());
            maj(&self.modeles.barres, m.barres.to_vec());
        }
        sons.set_choisi(vue.echantillon.index() as i32);
        maj(
            &self.modeles.parcours,
            vue.parcours.iter().map(|e| e.index() as i32).collect(),
        );
        maj(
            &self.modeles.echantillons,
            Echantillon::TOUS
                .iter()
                .map(|&e| LigneEchantillon {
                    nom: textes::sons::nom(e, l).into(),
                    zone: textes::nom_zone(e.zone(), l).into(),
                    plage: textes::plage_zone(e.zone(), l).into(),
                    a_ecouter: textes::sons::a_ecouter(e, l).into(),
                })
                .collect(),
        );
    }

    /// Le son du test en cours, sur l'écran des duels.
    pub(super) fn synchroniser_son_du_test(&self, fenetre: &FenetrePrincipale) {
        let vue = self.controleur.vue_son_du_test().unwrap_or_default();
        let sons = fenetre.global::<Sons>();
        sons.set_duel_nom(vue.nom.into());
        sons.set_duel_a_ecouter(vue.a_ecouter.into());
        sons.set_duel_fichier(vue.fichier);
        sons.set_etape(vue.etape as i32);
    }

    fn choisir_morceau(&mut self, fenetre: &FenetrePrincipale) {
        // La boîte de dialogue bloque la boucle d'événements : jamais pendant un test.
        if !self.controleur.preparer_import() {
            return;
        }
        match demander_morceau(self.controleur.langue()) {
            Some(chemin) => self.controleur.choisir_musique(chemin),
            None if cfg!(windows) => {} // boîte de dialogue annulée
            None => {
                let texte = textes::annonce_import_indisponible(self.controleur.langue());
                self.annoncer(fenetre, texte, true);
            }
        }
    }
}

/// Demande un fichier audio. Hors Windows : la variable `RETRO_EQ_MUSIQUE` (essais seulement).
fn demander_morceau(langue: Langue) -> Option<PathBuf> {
    #[cfg(windows)]
    {
        rfd::FileDialog::new()
            .add_filter(textes::sons::filtre(langue), &EXTENSIONS)
            .pick_file()
    }
    #[cfg(not(windows))]
    {
        let _ = langue;
        std::env::var_os("RETRO_EQ_MUSIQUE").map(PathBuf::from)
    }
}

/// Une position sur la forme d'onde (0 à 1) en millisecondes dans le morceau.
fn en_ms(part: f32, duree_ms: u64) -> u64 {
    (f64::from(part.clamp(0.0, 1.0)) * duree_ms as f64) as u64
}

fn echantillon(index: i32) -> Option<Echantillon> {
    Echantillon::TOUS.get(usize::try_from(index).ok()?).copied()
}

/// Branche les fonctions de `Sons`. Même principe que la macro `agir!` de `brancher`, en
/// fonction : les écrans de son n'ont besoin que de ça.
pub(super) fn brancher(fenetre: &FenetrePrincipale, pont: &Rc<RefCell<Pont>>) {
    let agir = |action: fn(&mut Pont, &FenetrePrincipale, i32)| {
        let (faible, pont) = (fenetre.as_weak(), pont.clone());
        move |n: i32| {
            if let (Some(f), Ok(mut p)) = (faible.upgrade(), pont.try_borrow_mut()) {
                action(&mut p, &f, n);
                p.synchroniser(&f);
                p.relever_annonce(&f);
            }
        }
    };
    let sons = fenetre.global::<Sons>();
    let f = agir(|p, f, _| p.choisir_morceau(f));
    sons.on_choisir_fichier(move || f(0));
    let f = agir(|p, _, _| p.controleur.choisir_passage_riche());
    sons.on_passage_riche(move || f(0));
    let f = agir(|p, _, _| p.controleur.ecouter_musique());
    sons.on_ecouter_musique(move || f(0));
    sons.on_regler_bascule(agir(|p, _, n| {
        p.controleur.regler_bascule_musique(match n {
            0 => BasculeMusique::DixSecondes,
            1 => BasculeMusique::VingtSecondes,
            _ => BasculeMusique::TourDeBoucle,
        });
    }));
    sons.on_ecouter(agir(|p, _, n| {
        if let Some(e) = echantillon(n) {
            p.controleur.ecouter_echantillon(e);
        }
    }));
    sons.on_choisir(agir(|p, _, n| {
        if let Some(e) = echantillon(n) {
            p.controleur.choisir_echantillon(e);
            p.lecture.preparer(&[e]);
        }
    }));
    sons.on_changer_etape(agir(|p, _, n| {
        if let Some(&zone) = usize::try_from(n).ok().and_then(|n| Zone::TOUTES.get(n)) {
            p.controleur.changer_etape(zone);
            let sons = p.controleur.vue_sons().parcours;
            p.lecture.preparer(&sons);
        }
    }));
    let f = agir(|p, _, _| {
        let t = p.maintenant();
        p.controleur.changer_son_du_test(t);
    });
    sons.on_changer_son(move || f(0));
    let f = agir(|p, _, _| {
        let t = p.maintenant();
        p.controleur.passer_etape(t);
    });
    sons.on_passer_etape(move || f(0));

    // Appelée en continu pendant qu'on glisse : seuls les sons sont recopiés.
    let (faible, pont) = (fenetre.as_weak(), pont.clone());
    sons.on_regler_boucle(move |debut, fin, poignee| {
        let (Some(f), Ok(mut p)) = (faible.upgrade(), pont.try_borrow_mut()) else {
            return;
        };
        let Some(duree) = p.controleur.vue_sons().musique.map(|m| m.duree_ms) else {
            return;
        };
        let poignee = match poignee {
            1 => Poignee::Debut,
            2 => Poignee::Fin,
            _ => Poignee::Passage,
        };
        p.controleur
            .regler_boucle(en_ms(debut, duree), en_ms(fin, duree), poignee);
        p.synchroniser_nouveau_test(&f);
    });
}
