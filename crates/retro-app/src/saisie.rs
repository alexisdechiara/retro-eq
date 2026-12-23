//! De la touche enfoncée à la combinaison, quand on choisit un nouveau raccourci (ADR-0015).
//!
//! On écoute winit, sous Slint : l'événement clavier de Slint ne dit pas si un « 1 » vient de
//! la rangée du haut ou du pavé numérique, et ce sont deux raccourcis différents.

use i_slint_backend_winit::winit::event::{ElementState, KeyEvent};
use i_slint_backend_winit::winit::keyboard::{Key, KeyCode, ModifiersState, PhysicalKey};
use i_slint_backend_winit::winit::platform::modifier_supplement::KeyEventExtModifierSupplement;
use retro_core::Combinaison;

/// Ce qu'un événement du clavier veut dire pendant une saisie.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Frappe {
    /// Échap : garder l'ancienne touche.
    Echap,
    Touche(Combinaison),
    /// Ctrl, Alt, Maj ou Windows seuls, une répétition, un relâchement : on attend la suite.
    Rien,
}

pub fn lire(evenement: &KeyEvent, modificateurs: ModifiersState) -> Frappe {
    if evenement.state == ElementState::Released || evenement.repeat {
        return Frappe::Rien;
    }
    let PhysicalKey::Code(code) = evenement.physical_key else {
        return Frappe::Rien;
    };
    frappe(code, &evenement.key_without_modifiers(), modificateurs)
}

/// La partie pure. `logique` est ce que la touche écrit sans Ctrl, Alt ni Maj.
///
/// Pour une lettre, c'est elle qui compte : la touche `KeyQ` d'un clavier AZERTY écrit A, et
/// Windows enregistre les raccourcis par lettre. Pour le reste, c'est l'emplacement.
fn frappe(code: KeyCode, logique: &Key, m: ModifiersState) -> Frappe {
    if code == KeyCode::Escape {
        return Frappe::Echap;
    }
    if matches!(
        code,
        KeyCode::ControlLeft
            | KeyCode::ControlRight
            | KeyCode::AltLeft
            | KeyCode::AltRight
            | KeyCode::ShiftLeft
            | KeyCode::ShiftRight
            | KeyCode::SuperLeft
            | KeyCode::SuperRight
    ) {
        return Frappe::Rien;
    }
    // Les noms de `KeyCode` sont ceux du standard W3C, comme dans `Combinaison`.
    let emplacement = format!("{code:?}");
    let lettre = match logique {
        Key::Character(texte) => texte
            .chars()
            .next()
            .map(|c| c.to_ascii_uppercase())
            .filter(char::is_ascii_uppercase),
        _ => None,
    };
    let nom = match lettre {
        Some(lettre) => format!("Key{lettre}"),
        // Une touche de lettre qui écrit autre chose (le M d'un QWERTY est « , » en AZERTY).
        None if emplacement.starts_with("Key") => "Unidentified".into(),
        None => emplacement,
    };
    Frappe::Touche(Combinaison {
        ctrl: m.control_key(),
        alt: m.alt_key(),
        maj: m.shift_key(),
        code: nom,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nom(code: KeyCode, ecrit: &str, m: ModifiersState) -> String {
        match frappe(code, &Key::Character(ecrit.into()), m) {
            Frappe::Touche(c) => c.to_string(),
            autre => format!("{autre:?}"),
        }
    }

    #[test]
    fn une_lettre_suit_le_clavier_et_le_reste_l_emplacement() {
        let ctrl_alt = ModifiersState::CONTROL | ModifiersState::ALT;
        // Un clavier AZERTY : la touche KeyQ écrit A, le 1 du haut écrit &.
        assert_eq!(nom(KeyCode::KeyQ, "a", ctrl_alt), "Ctrl+Alt+KeyA");
        assert_eq!(nom(KeyCode::Semicolon, "m", ctrl_alt), "Ctrl+Alt+KeyM");
        assert_eq!(nom(KeyCode::Digit1, "&", ctrl_alt), "Ctrl+Alt+Digit1");
        assert_eq!(
            nom(KeyCode::Numpad1, "1", ModifiersState::empty()),
            "Numpad1"
        );
        assert_eq!(nom(KeyCode::F11, "", ModifiersState::SHIFT), "Shift+F11");
    }

    #[test]
    fn echap_annule_et_ctrl_seul_attend_la_suite() {
        let rien = ModifiersState::empty();
        let vide = Key::Character("".into());
        assert_eq!(frappe(KeyCode::Escape, &vide, rien), Frappe::Echap);
        assert_eq!(frappe(KeyCode::ControlLeft, &vide, rien), Frappe::Rien);
    }
}
