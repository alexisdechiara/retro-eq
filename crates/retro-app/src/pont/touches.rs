//! Le choix des raccourcis globaux, dans les Réglages (ADR-0015) : les trois jeux de touches,
//! la saisie d'une touche, et les noms à montrer partout où l'interface cite une touche.

use super::{maj, textes_modele, Pont};
use crate::raccourcis::Action;
use crate::saisie::{self, Frappe};
use crate::textes::touches as t;
use crate::{Clavier, Ecran, FenetrePrincipale, LigneJeu, LigneRaccourci, Reglages};
use i_slint_backend_winit::winit::event::WindowEvent;
use i_slint_backend_winit::winit::keyboard::ModifiersState;
use i_slint_backend_winit::{EventResult, WinitWindowAccessor};
use retro_core::{Combinaison, Commande, JeuDeTouches, Touches};
use slint::ComponentHandle;
use std::cell::RefCell;
use std::rc::Rc;

/// La saisie en cours : quelle commande, et la phrase affichée sous sa ligne.
pub(super) struct Saisie {
    commande: Commande,
    message: String,
}

impl Pont {
    /// Recopie les touches dans l'interface : tableau, jeux, et noms cités ailleurs.
    pub(super) fn synchroniser_touches(&self, fenetre: &FenetrePrincipale) {
        let l = self.controleur.langue();
        let choix = self.controleur.touches();
        maj(
            &self.modeles.raccourcis,
            Commande::TOUTES
                .into_iter()
                .map(|c| LigneRaccourci {
                    touches: t::nom_commande(choix, c, l).into(),
                    action: t::action(c, l).into(),
                    conflit: self.raccourcis.en_conflit(c),
                    note: t::note_altgr(choix, c, l).into(),
                })
                .collect(),
        );
        let actuel = choix.jeu();
        maj(
            &self.modeles.jeux,
            JeuDeTouches::TOUS
                .into_iter()
                .zip(self.raccourcis.jeux_pris())
                .map(|(jeu, prises)| ligne_jeu(jeu, prises, actuel == Some(jeu), l))
                .collect(),
        );
        let reglages = fenetre.global::<Reglages>();
        let rang = |s: &Saisie| Commande::TOUTES.iter().position(|c| *c == s.commande);
        let saisie = self.saisie.as_ref();
        reglages.set_saisie(saisie.and_then(rang).map_or(-1, |i| i as i32));
        reglages.set_saisie_message(saisie.map_or("", |s| &s.message).into());
        reglages.set_touches_origine(*choix == Touches::default());

        nommer(&fenetre.global::<Clavier>(), choix, l);
        if let Some(mini) = &self.mini {
            nommer(&mini.fenetre().global::<Clavier>(), choix, l);
        }
    }

    /// « Changer » : la prochaine touche enfoncée deviendra celle de cette commande.
    pub(super) fn commencer_saisie(&mut self, rang: usize) -> Vec<Action> {
        let Some(&commande) = Commande::TOUTES.get(rang) else {
            return Vec::new();
        };
        let l = self.controleur.langue();
        let actuelle = t::nom_commande(self.controleur.touches(), commande, l);
        let prise = self.raccourcis.en_conflit(commande);
        self.saisie = Some(Saisie {
            commande,
            message: t::consigne_saisie(&actuelle, prise, l),
        });
        self.raccourcis.suspendre(true)
    }

    pub(super) fn annuler_saisie(&mut self) -> Vec<Action> {
        if self.saisie.take().is_none() {
            return Vec::new();
        }
        self.raccourcis.suspendre(false)
    }

    /// Une touche est enfoncée pendant la saisie : on la prend, ou on dit pourquoi non.
    pub(super) fn proposer_touche(&mut self, essayee: Combinaison) -> Vec<Action> {
        let Some(commande) = self.saisie.as_ref().map(|s| s.commande) else {
            return Vec::new();
        };
        let l = self.controleur.langue();
        let nom = t::nom_touche(&essayee, l);
        let mut choix = self.controleur.touches().clone();
        let probleme = match choix.changer(commande, essayee) {
            Err(refus) => Some(t::refus(&nom, refus, l)),
            Ok(()) => choix
                .toutes_de(commande)
                .iter()
                .find(|c| !self.raccourcis.libre(c))
                .map(|c| t::refus_autre_appli(&t::nom_touche(c, l), l)),
        };
        if let Some(message) = probleme {
            self.saisie = Some(Saisie { commande, message });
            return Vec::new();
        }
        self.saisie = None;
        let nom = t::nom_commande(&choix, commande, l);
        self.controleur
            .montrer_annonce(t::annonce_touche_changee(commande, &nom, l), false);
        self.appliquer_touches(choix)
    }

    pub(super) fn prendre_jeu(&mut self, rang: usize) -> Vec<Action> {
        let Some(&jeu) = JeuDeTouches::TOUS.get(rang) else {
            return Vec::new();
        };
        let l = self.controleur.langue();
        let mut choix = self.controleur.touches().clone();
        if let Err(refus) = choix.prendre_jeu(jeu) {
            let texte = t::refus(t::jeu(jeu, l).0, refus, l);
            self.controleur.montrer_annonce(texte, true);
            return Vec::new();
        }
        self.appliquer_touches(choix)
    }

    pub(super) fn touches_d_origine(&mut self) -> Vec<Action> {
        self.appliquer_touches(Touches::default())
    }

    fn appliquer_touches(&mut self, choix: Touches) -> Vec<Action> {
        self.saisie = None;
        self.controleur.regler_touches(choix.clone());
        self.raccourcis.regler_choix(choix)
    }
}

fn ligne_jeu(
    jeu: JeuDeTouches,
    prises: &[Combinaison],
    choisi: bool,
    l: retro_core::Langue,
) -> LigneJeu {
    let (titre, note) = t::jeu(jeu, l);
    LigneJeu {
        titre: titre.into(),
        note: note.into(),
        etat: t::etat_jeu(prises, l).into(),
        libre: prises.is_empty(),
        choisi,
        touches: textes_modele(t::noms_touches(&jeu.touches(), l)),
    }
}

/// Les noms des touches, pour les écrans qui les citent.
fn nommer(clavier: &Clavier, choix: &Touches, l: retro_core::Langue) {
    let nom = |c| t::nom_touche(choix.de(c), l).into();
    clavier.set_a(nom(Commande::A));
    clavier.set_pareil(nom(Commande::Pareil));
    clavier.set_b(nom(Commande::B));
    clavier.set_plus_tard(nom(Commande::PlusTard));
    clavier.set_annuler(nom(Commande::Annuler));
    clavier.set_demarrer(nom(Commande::Demarrer));
    // « Ctrl+Alt+ » devant un chiffre, ou « Ctrl+Alt+Num  ».
    let premier = t::nom_touche(choix.de(Commande::Profils), l);
    clavier.set_profils(premier.trim_end_matches('1').into());
    // La mini-fenêtre est étroite : quand ses quatre touches ont le même « Ctrl+Alt+ », elle
    // ne l'écrit qu'une fois.
    let quatre = [
        Commande::A,
        Commande::Pareil,
        Commande::B,
        Commande::PlusTard,
    ];
    let prefixe = t::prefixe(choix.de(Commande::A), l);
    let commun = quatre
        .iter()
        .all(|c| t::prefixe(choix.de(*c), l) == prefixe);
    clavier.set_mini_prefixe(if commun { prefixe.as_str() } else { "" }.into());
    let courts = quatre
        .iter()
        .map(|c| {
            let touche = choix.de(*c);
            if commun {
                t::nom_seul(&touche.code, l)
            } else {
                t::nom_touche(touche, l)
            }
        })
        .collect();
    clavier.set_mini(textes_modele(courts));
}

/// Écoute le clavier de la fenêtre, sous Slint, le temps d'une saisie.
pub(super) fn ecouter_clavier(fenetre: &FenetrePrincipale, pont: &Rc<RefCell<Pont>>) {
    let faible = fenetre.as_weak();
    // Le pont garde le minuteur et la fenêtre ses fonctions : une référence faible évite que
    // les deux se tiennent en vie l'un l'autre.
    let pont = Rc::downgrade(pont);
    let mut modificateurs = ModifiersState::empty();
    fenetre.window().on_winit_window_event(move |_, evenement| {
        if let WindowEvent::ModifiersChanged(m) = evenement {
            modificateurs = m.state();
        }
        let (Some(fenetre), Some(pont)) = (faible.upgrade(), pont.upgrade()) else {
            return EventResult::Propagate;
        };
        let Ok(mut pont) = pont.try_borrow_mut() else {
            return EventResult::Propagate;
        };
        if pont.saisie.is_none() {
            return EventResult::Propagate;
        }
        let actions = match evenement {
            // La fenêtre n'a plus le clavier : la touche suivante irait ailleurs.
            WindowEvent::Focused(false) => pont.annuler_saisie(),
            WindowEvent::KeyboardInput { event, .. } => match saisie::lire(event, modificateurs) {
                Frappe::Rien => return EventResult::PreventDefault,
                Frappe::Echap => pont.annuler_saisie(),
                Frappe::Touche(essayee) => pont.proposer_touche(essayee),
            },
            _ => return EventResult::Propagate,
        };
        pont.finir_changement(&fenetre, actions);
        match evenement {
            WindowEvent::KeyboardInput { .. } => EventResult::PreventDefault,
            _ => EventResult::Propagate,
        }
    });
}

impl Pont {
    /// Exécute ce que le changement a libéré (une réécoute à arrêter) et remet l'écran à jour.
    pub(super) fn finir_changement(&mut self, fenetre: &FenetrePrincipale, actions: Vec<Action>) {
        let t = self.maintenant();
        for action in actions {
            self.executer(fenetre, action, t);
        }
        self.synchroniser(fenetre);
        self.relever_annonce(fenetre);
    }

    /// Quitter l'écran Réglages abandonne la saisie : elle ne se verrait plus.
    pub(super) fn veiller_sur_la_saisie(&mut self, fenetre: &FenetrePrincipale) {
        let ecran = fenetre.global::<crate::Appli>().get_ecran();
        if self.saisie.is_some() && ecran != Ecran::Reglages {
            let actions = self.annuler_saisie();
            self.finir_changement(fenetre, actions);
        }
    }
}
