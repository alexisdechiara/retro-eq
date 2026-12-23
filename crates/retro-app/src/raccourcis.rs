//! Les raccourcis clavier globaux : ils marchent même quand un jeu a le clavier.
//!
//! Deux familles (ADR-0008) :
//! - les cinq touches de réponse (F6 à F10 d'origine) ne sont prises **que pendant un test**.
//!   Le reste du temps elles sont rendues au système, pour ne pas les retirer aux jeux.
//! - démarrer, choisir un profil et couper l'égaliseur sont pris tant que l'appli tourne.
//!
//! Quelle combinaison sert à quoi se choisit dans les Réglages (ADR-0015, `retro_core::Touches`).
//!
//! Le système prévient par des événements « enfoncée » et « relâchée ». La partie qui en
//! fait des actions ([`Appuis`]) est du Rust pur, testé sans clavier : c'est elle qui
//! distingue l'appui court (une réponse) de l'appui maintenu (réécouter).

use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use retro_core::{Combinaison, Commande, Cote, JeuDeTouches, Reponse, Touches};
use std::collections::HashMap;

/// En dessous de cette durée, A ou B est une réponse ; au-delà, c'est une réécoute.
pub const SEUIL_MAINTIEN_MS: u64 = 350;

/// Une touche (ou combinaison) que l'appli écoute.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Touche {
    A,
    Pareil,
    B,
    PlusTard,
    Annuler,
    Demarrer,
    /// Le profil 1 à 4 de la liste.
    Profil(u8),
    Egaliseur,
}

impl Touche {
    /// La commande réglable à laquelle cette touche appartient.
    pub fn commande(self) -> Commande {
        match self {
            Touche::A => Commande::A,
            Touche::Pareil => Commande::Pareil,
            Touche::B => Commande::B,
            Touche::PlusTard => Commande::PlusTard,
            Touche::Annuler => Commande::Annuler,
            Touche::Demarrer => Commande::Demarrer,
            Touche::Profil(_) => Commande::Profils,
            Touche::Egaliseur => Commande::Egaliseur,
        }
    }

    fn cote(self) -> Option<Cote> {
        match self {
            Touche::A => Some(Cote::A),
            Touche::B => Some(Cote::B),
            _ => None,
        }
    }

    /// La combinaison choisie pour cette touche.
    fn combinaison(self, choix: &Touches) -> Combinaison {
        let choisie = choix.de(self.commande());
        match self {
            Touche::Profil(n) => choisie.avec_chiffre(n),
            _ => choisie.clone(),
        }
    }
}

/// La même combinaison, dans le type que la bibliothèque de raccourcis attend.
fn hotkey(c: &Combinaison) -> Option<HotKey> {
    let mut modificateurs = Modifiers::empty();
    modificateurs.set(Modifiers::CONTROL, c.ctrl);
    modificateurs.set(Modifiers::ALT, c.alt);
    modificateurs.set(Modifiers::SHIFT, c.maj);
    // `Code` sait lire les noms W3C : ce sont ceux de `Combinaison::code`.
    let code: Code = c.code.parse().ok()?;
    Some(HotKey::new(Some(modificateurs), code))
}

const TOUCHES_DE_TEST: [Touche; 5] = [
    Touche::A,
    Touche::Pareil,
    Touche::B,
    Touche::PlusTard,
    Touche::Annuler,
];

const TOUCHES_PERMANENTES: [Touche; 6] = [
    Touche::Demarrer,
    Touche::Egaliseur,
    Touche::Profil(1),
    Touche::Profil(2),
    Touche::Profil(3),
    Touche::Profil(4),
];

/// Ce qu'une touche demande à l'appli.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Repondre(Reponse),
    Reecouter { cote: Cote, appuye: bool },
    PlusTard,
    Annuler,
    DemarrerOuReprendre,
    ActiverProfil(usize),
    BasculerEgaliseur,
}

#[derive(Debug, Clone, Copy)]
struct Appui {
    depuis_ms: u64,
    /// La touche a déjà produit son action (réponse immédiate ou touche simple).
    consomme: bool,
    /// Une réécoute est en cours : le relâchement devra remettre la référence.
    reecoute: bool,
}

/// Transforme « enfoncée / relâchée » en actions.
///
/// Pour A et B, pendant un duel (`reecoute_possible`), on attend de savoir si l'appui est
/// court (réponse, au relâchement) ou maintenu (écoute de ce côté, dès 350 ms).
#[derive(Debug, Default)]
pub struct Appuis {
    enfoncees: HashMap<Touche, Appui>,
}

impl Appuis {
    pub fn appui(&mut self, touche: Touche, t: u64, reecoute_possible: bool) -> Option<Action> {
        // Le clavier répète une touche maintenue : seul le premier « enfoncée » compte.
        if self.enfoncees.contains_key(&touche) {
            return None;
        }
        let attend = touche.cote().is_some() && reecoute_possible;
        self.enfoncees.insert(
            touche,
            Appui {
                depuis_ms: t,
                consomme: !attend,
                reecoute: false,
            },
        );
        if attend {
            return None;
        }
        Some(match touche {
            Touche::A => Action::Repondre(Reponse::A),
            Touche::B => Action::Repondre(Reponse::B),
            Touche::Pareil => Action::Repondre(Reponse::Pareil),
            Touche::PlusTard => Action::PlusTard,
            Touche::Annuler => Action::Annuler,
            Touche::Demarrer => Action::DemarrerOuReprendre,
            Touche::Profil(n) => Action::ActiverProfil(usize::from(n)),
            Touche::Egaliseur => Action::BasculerEgaliseur,
        })
    }

    pub fn relache(&mut self, touche: Touche) -> Option<Action> {
        let appui = self.enfoncees.remove(&touche)?;
        let cote = touche.cote()?;
        if appui.reecoute {
            Some(Action::Reecouter {
                cote,
                appuye: false,
            })
        } else if !appui.consomme {
            Some(Action::Repondre(match cote {
                Cote::A => Reponse::A,
                Cote::B => Reponse::B,
            }))
        } else {
            None
        }
    }

    /// À appeler régulièrement : fait démarrer la réécoute des touches maintenues assez longtemps.
    pub fn tic(&mut self, t: u64) -> Vec<Action> {
        let mut actions = Vec::new();
        for (touche, appui) in &mut self.enfoncees {
            let assez = t.saturating_sub(appui.depuis_ms) >= SEUIL_MAINTIEN_MS;
            if let (Some(cote), false, true) = (touche.cote(), appui.consomme, assez) {
                appui.consomme = true;
                appui.reecoute = true;
                actions.push(Action::Reecouter { cote, appuye: true });
            }
        }
        actions
    }

    /// Oublie tout (les touches de test viennent d'être rendues au système). Rend les
    /// réécoutes à arrêter : une variante ne doit pas rester active.
    pub fn vider(&mut self) -> Vec<Action> {
        self.enfoncees
            .drain()
            .filter(|(_, appui)| appui.reecoute)
            .filter_map(|(touche, _)| touche.cote())
            .map(|cote| Action::Reecouter {
                cote,
                appuye: false,
            })
            .collect()
    }
}

/// Les raccourcis enregistrés auprès du système.
///
/// Sous Windows, le gestionnaire doit vivre sur le fil qui fait tourner la boucle de
/// messages : c'est le fil de l'interface, et c'est là que cette structure est créée et
/// gardée. Les événements arrivent dans un canal global, lu depuis le minuteur de l'interface.
pub struct Raccourcis {
    gestionnaire: Option<GlobalHotKeyManager>,
    /// Les combinaisons choisies dans les Réglages (ADR-0015).
    choix: Touches,
    /// Identifiant système d'une combinaison → notre touche.
    touches: HashMap<u32, (Touche, HotKey)>,
    test_pris: bool,
    /// Tout est rendu au système le temps que l'utilisateur appuie sur une nouvelle touche :
    /// sans cela, Windows garderait pour nous la combinaison essayée et la fenêtre ne la
    /// verrait jamais passer.
    suspendus: bool,
    conflits: Vec<Touche>,
    /// Pour chaque jeu proposé, ses touches qu'une autre appli garde.
    jeux_pris: [Vec<Combinaison>; 3],
    appuis: Appuis,
    /// Raccourcis volontairement non enregistrés (capture d'écran) : ce n'est pas une panne.
    inertes: bool,
}

impl Raccourcis {
    /// Enregistre les raccourcis permanents et vérifie que les touches de réponse sont libres.
    /// Un raccourci déjà pris par une autre appli est noté comme conflit ; rien ne plante.
    pub fn nouveau(choix: Touches) -> Raccourcis {
        let mut r = Raccourcis {
            gestionnaire: GlobalHotKeyManager::new().ok(),
            inertes: false,
            ..Raccourcis::inertes(choix)
        };
        r.tout_enregistrer();
        r.sonder();
        r
    }

    /// Des raccourcis inertes : pour les captures d'écran et les essais sans clavier.
    pub fn inertes(choix: Touches) -> Raccourcis {
        Raccourcis {
            gestionnaire: None,
            choix,
            touches: HashMap::new(),
            test_pris: false,
            suspendus: false,
            conflits: Vec::new(),
            jeux_pris: Default::default(),
            appuis: Appuis::default(),
            inertes: true,
        }
    }

    fn enregistrer(&mut self, touche: Touche) -> bool {
        let Some(gestionnaire) = &self.gestionnaire else {
            return false;
        };
        let combinaison = hotkey(&touche.combinaison(&self.choix));
        match combinaison.filter(|c| gestionnaire.register(*c).is_ok()) {
            Some(combinaison) => {
                self.touches.insert(combinaison.id(), (touche, combinaison));
                self.conflits.retain(|c| *c != touche);
                true
            }
            None => {
                if !self.conflits.contains(&touche) {
                    self.conflits.push(touche);
                }
                false
            }
        }
    }

    fn liberer(&mut self, touche: Touche) {
        let gestionnaire = self.gestionnaire.as_ref();
        self.touches.retain(|_, (t, combinaison)| {
            if *t != touche {
                return true;
            }
            if let Some(g) = gestionnaire {
                let _ = g.unregister(*combinaison);
            }
            false
        });
    }

    /// Prend ce qui doit l'être en ce moment : les permanents, et les réponses pendant un test.
    fn tout_enregistrer(&mut self) {
        for touche in TOUCHES_PERMANENTES {
            self.enregistrer(touche);
        }
        if self.test_pris {
            for touche in TOUCHES_DE_TEST {
                self.enregistrer(touche);
            }
        }
    }

    /// Rend tout au système. Rend aussi les réécoutes à arrêter.
    fn tout_liberer(&mut self) -> Vec<Action> {
        for touche in TOUCHES_PERMANENTES.into_iter().chain(TOUCHES_DE_TEST) {
            self.liberer(touche);
        }
        self.appuis.vider()
    }

    /// Remplace les combinaisons, tout de suite : pas besoin de relancer l'appli.
    pub fn regler_choix(&mut self, choix: Touches) -> Vec<Action> {
        let actions = self.tout_liberer();
        self.choix = choix;
        self.suspendus = false;
        self.conflits.clear();
        self.tout_enregistrer();
        self.sonder();
        actions
    }

    /// Rend tout au système le temps d'une saisie, ou reprend tout après.
    pub fn suspendre(&mut self, suspendre: bool) -> Vec<Action> {
        if suspendre == self.suspendus {
            return Vec::new();
        }
        self.suspendus = suspendre;
        if suspendre {
            return self.tout_liberer();
        }
        self.tout_enregistrer();
        Vec::new()
    }

    /// Le système nous laisserait-il prendre cette combinaison ? On la prend et on la rend
    /// aussitôt. Une combinaison déjà à nous est libre ; sans gestionnaire, on ne sait pas et
    /// on répond oui.
    pub fn libre(&self, combinaison: &Combinaison) -> bool {
        let Some(gestionnaire) = &self.gestionnaire else {
            return true;
        };
        let Some(h) = hotkey(combinaison) else {
            return false;
        };
        if self.touches.contains_key(&h.id()) {
            return true;
        }
        let libre = gestionnaire.register(h).is_ok();
        if libre {
            let _ = gestionnaire.unregister(h);
        }
        libre
    }

    /// Regarde si les touches de réponse et les jeux proposés sont libres, sans rien garder.
    pub fn sonder(&mut self) {
        self.jeux_pris = JeuDeTouches::TOUS.map(|jeu| {
            let mut touches = jeu.touches().to_vec();
            touches.retain(|c| !self.libre(c));
            touches
        });
        if self.test_pris || self.suspendus {
            return;
        }
        for touche in TOUCHES_DE_TEST {
            if self.enregistrer(touche) {
                self.liberer(touche);
            }
        }
    }

    /// Prend les touches de réponse quand un test en attend, les rend sinon. Rend les actions
    /// à exécuter au passage (arrêt d'une réécoute restée en cours).
    pub fn regler_touches_de_test(&mut self, actives: bool) -> Vec<Action> {
        if actives == self.test_pris {
            return Vec::new();
        }
        self.test_pris = actives;
        if self.suspendus {
            return Vec::new();
        }
        if actives {
            for touche in TOUCHES_DE_TEST {
                self.enregistrer(touche);
            }
            Vec::new()
        } else {
            for touche in TOUCHES_DE_TEST {
                self.liberer(touche);
            }
            self.appuis.vider()
        }
    }

    /// Lit les événements arrivés depuis la dernière fois et rend les actions à exécuter.
    pub fn actions(&mut self, t: u64, reecoute_possible: bool) -> Vec<Action> {
        let mut actions = Vec::new();
        if self.gestionnaire.is_none() {
            return actions;
        }
        while let Ok(evenement) = GlobalHotKeyEvent::receiver().try_recv() {
            let Some(&(touche, _)) = self.touches.get(&evenement.id) else {
                continue;
            };
            let action = match evenement.state {
                HotKeyState::Pressed => self.appuis.appui(touche, t, reecoute_possible),
                HotKeyState::Released => self.appuis.relache(touche),
            };
            actions.extend(action);
        }
        actions.extend(self.appuis.tic(t));
        actions
    }

    /// Le système a-t-il accepté de nous laisser enregistrer des raccourcis ?
    pub fn disponibles(&self) -> bool {
        self.gestionnaire.is_some() || self.inertes
    }

    /// Les combinaisons choisies qu'une autre appli garde pour elle.
    pub fn conflits(&self) -> Vec<Combinaison> {
        let combinaison = |t: &Touche| t.combinaison(&self.choix);
        self.conflits.iter().map(combinaison).collect()
    }

    /// Les touches de réponse qu'une autre appli garde pour elle **pendant un test** : nous
    /// les avons demandées au système et il a refusé. Hors test, la liste est vide : rien
    /// n'est réservé, donc rien n'est mort (ticket 30).
    pub fn touches_de_test_mortes(&self) -> Vec<Combinaison> {
        if !self.test_pris {
            return Vec::new();
        }
        touches_de_test_parmi(&self.conflits)
            .into_iter()
            .map(|t| t.combinaison(&self.choix))
            .collect()
    }

    /// Cette commande a-t-elle une touche prise par une autre appli ?
    pub fn en_conflit(&self, commande: Commande) -> bool {
        self.conflits.iter().any(|t| t.commande() == commande)
    }

    /// Pour chaque jeu proposé, ses touches déjà prises par une autre appli.
    pub fn jeux_pris(&self) -> &[Vec<Combinaison>; 3] {
        &self.jeux_pris
    }
}

/// Les touches de réponse présentes dans `conflits`, dans l'ordre de l'écran (l'ordre des
/// conflits, lui, dépend de l'ordre des refus). Les raccourcis permanents sont ignorés.
fn touches_de_test_parmi(conflits: &[Touche]) -> Vec<Touche> {
    TOUCHES_DE_TEST
        .into_iter()
        .filter(|t| conflits.contains(t))
        .collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn seules_les_touches_de_reponse_comptent_dans_l_ordre_de_l_ecran() {
        let conflits = [
            Touche::Annuler,
            Touche::Demarrer,
            Touche::A,
            Touche::Profil(2),
        ];
        assert_eq!(
            touches_de_test_parmi(&conflits),
            vec![Touche::A, Touche::Annuler]
        );
        assert!(touches_de_test_parmi(&[Touche::Egaliseur]).is_empty());
    }

    #[test]
    fn un_appui_court_apres_la_question_est_une_reponse_au_relachement() {
        let mut a = Appuis::default();
        assert_eq!(a.appui(Touche::A, 1_000, true), None);
        assert!(a.tic(1_200).is_empty());
        assert_eq!(a.relache(Touche::A), Some(Action::Repondre(Reponse::A)));
        assert!(a.tic(5_000).is_empty());
    }

    #[test]
    fn un_appui_maintenu_fait_reecouter_jusqu_au_relachement() {
        let mut a = Appuis::default();
        assert_eq!(a.appui(Touche::B, 1_000, true), None);
        assert!(a.tic(1_349).is_empty());
        assert_eq!(
            a.tic(1_350),
            vec![Action::Reecouter {
                cote: Cote::B,
                appuye: true
            }]
        );
        // Une seule fois, même si on continue de tenir.
        assert!(a.tic(3_000).is_empty());
        // Ce n'est jamais une réponse.
        assert_eq!(
            a.relache(Touche::B),
            Some(Action::Reecouter {
                cote: Cote::B,
                appuye: false
            })
        );
    }

    #[test]
    fn pendant_les_passages_la_reponse_part_des_l_appui() {
        let mut a = Appuis::default();
        assert_eq!(
            a.appui(Touche::A, 1_000, false),
            Some(Action::Repondre(Reponse::A))
        );
        // Tenir la touche ne déclenche rien de plus, la relâcher non plus.
        assert!(a.tic(5_000).is_empty());
        assert_eq!(a.relache(Touche::A), None);
    }

    #[test]
    fn la_repetition_du_clavier_ne_repond_pas_deux_fois() {
        let mut a = Appuis::default();
        assert_eq!(
            a.appui(Touche::Pareil, 0, true),
            Some(Action::Repondre(Reponse::Pareil))
        );
        assert_eq!(a.appui(Touche::Pareil, 30, true), None);
        assert_eq!(a.appui(Touche::Pareil, 60, true), None);
        assert_eq!(a.relache(Touche::Pareil), None);
        assert_eq!(
            a.appui(Touche::Pareil, 500, true),
            Some(Action::Repondre(Reponse::Pareil))
        );
    }

    #[test]
    fn les_autres_touches_agissent_a_l_appui() {
        let mut a = Appuis::default();
        assert_eq!(a.appui(Touche::PlusTard, 0, false), Some(Action::PlusTard));
        assert_eq!(a.appui(Touche::Annuler, 0, false), Some(Action::Annuler));
        assert_eq!(
            a.appui(Touche::Demarrer, 0, false),
            Some(Action::DemarrerOuReprendre)
        );
        assert_eq!(
            a.appui(Touche::Profil(3), 0, false),
            Some(Action::ActiverProfil(3))
        );
        assert_eq!(
            a.appui(Touche::Egaliseur, 0, false),
            Some(Action::BasculerEgaliseur)
        );
    }

    #[test]
    fn rendre_les_touches_arrete_une_reecoute_en_cours() {
        let mut a = Appuis::default();
        a.appui(Touche::A, 0, true);
        a.appui(Touche::B, 300, true);
        a.tic(400);
        assert_eq!(
            a.vider(),
            vec![Action::Reecouter {
                cote: Cote::A,
                appuye: false
            }]
        );
        assert_eq!(a.relache(Touche::A), None);
    }

    #[test]
    fn chaque_jeu_donne_onze_combinaisons_que_le_systeme_comprend() {
        for jeu in JeuDeTouches::TOUS {
            let mut choix = Touches::default();
            choix.prendre_jeu(jeu).unwrap();
            let mut ids: Vec<u32> = TOUCHES_DE_TEST
                .iter()
                .chain(&TOUCHES_PERMANENTES)
                .map(|t| hotkey(&t.combinaison(&choix)).expect("nom W3C connu").id())
                .collect();
            ids.sort_unstable();
            ids.dedup();
            assert_eq!(ids.len(), 11, "{jeu:?}");
        }
    }
}
