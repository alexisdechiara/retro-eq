//! Les touches choisies pour les raccourcis globaux (ADR-0015).
//!
//! Rien ici ne parle au système : ce fichier dit ce qu'est une combinaison, laquelle sert à
//! quoi, et lesquelles on refuse. L'enregistrement auprès de Windows est dans l'appli.
//!
//! Une combinaison s'écrit comme on la lit, « Ctrl+Alt+Enter » ou « Numpad1 », avec les noms
//! de touches du standard W3C (`KeyboardEvent.code`) que la bibliothèque de raccourcis comprend.
//! Une lettre désigne la lettre tapée, pas l'emplacement : `KeyA` est le A d'un clavier AZERTY.

use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

/// Ce qu'un raccourci déclenche. L'ordre est celui de l'écran Réglages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Commande {
    A,
    Pareil,
    B,
    PlusTard,
    Annuler,
    Demarrer,
    /// Choisir un profil : la touche du premier, les trois autres suivent (1, 2, 3, 4).
    Profils,
    Egaliseur,
}

impl Commande {
    pub const TOUTES: [Commande; 8] = [
        Commande::A,
        Commande::Pareil,
        Commande::B,
        Commande::PlusTard,
        Commande::Annuler,
        Commande::Demarrer,
        Commande::Profils,
        Commande::Egaliseur,
    ];

    /// Les cinq qui ne sont prises au système que pendant un test (ADR-0008).
    pub const REPONSES: [Commande; 5] = [
        Commande::A,
        Commande::Pareil,
        Commande::B,
        Commande::PlusTard,
        Commande::Annuler,
    ];
}

/// Une touche, seule ou avec Ctrl, Alt, Maj.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Combinaison {
    pub ctrl: bool,
    pub alt: bool,
    pub maj: bool,
    /// Le nom W3C de la touche : « F6 », « Digit0 », « KeyA », « Numpad1 »…
    pub code: String,
}

impl Combinaison {
    pub fn seule(code: &str) -> Combinaison {
        Combinaison {
            ctrl: false,
            alt: false,
            maj: false,
            code: code.to_string(),
        }
    }

    pub fn ctrl_alt(code: &str) -> Combinaison {
        Combinaison {
            ctrl: true,
            alt: true,
            ..Combinaison::seule(code)
        }
    }

    pub fn ctrl_maj(code: &str) -> Combinaison {
        Combinaison {
            ctrl: true,
            maj: true,
            ..Combinaison::seule(code)
        }
    }

    /// Le chiffre de la touche, pour la rangée du haut comme pour le pavé numérique.
    fn chiffre(&self) -> Option<u8> {
        let reste = self
            .code
            .strip_prefix("Digit")
            .or_else(|| self.code.strip_prefix("Numpad"))?;
        reste.parse().ok()
    }

    /// La même combinaison avec le chiffre `n` : de Ctrl+Maj+1 à Ctrl+Maj+3, par exemple.
    pub fn avec_chiffre(&self, n: u8) -> Combinaison {
        let famille = if self.code.starts_with("Numpad") {
            "Numpad"
        } else {
            "Digit"
        };
        Combinaison {
            code: format!("{famille}{n}"),
            ..self.clone()
        }
    }

    /// Le caractère qu'AltGr et cette touche écrivent sur un clavier français. Windows ne
    /// distingue pas AltGr de Ctrl+Alt : prendre cette combinaison empêche de taper ce
    /// caractère, partout, tant que le raccourci est actif.
    pub fn caractere_perdu(&self) -> Option<char> {
        if !(self.ctrl && self.alt) || self.maj {
            return None;
        }
        Some(match self.code.as_str() {
            "Digit2" => '~',
            "Digit3" => '#',
            "Digit4" => '{',
            "Digit5" => '[',
            "Digit6" => '|',
            "Digit7" => '`',
            "Digit8" => '\\',
            "Digit9" => '^',
            "Digit0" => '@',
            "KeyE" => '€',
            _ => return None,
        })
    }
}

/// Les noms des touches qu'on accepte d'écouter : ce qui n'est pas ici est refusé.
fn famille(code: &str) -> Option<Famille> {
    let numero = |prefixe: &str| code.strip_prefix(prefixe)?.parse::<u8>().ok();
    if let Some(n) = numero("F") {
        return (1..=24).contains(&n).then_some(Famille::Libre);
    }
    if numero("Digit").is_some_and(|n| n <= 9) {
        return Some(Famille::Ecriture);
    }
    if numero("Numpad").is_some_and(|n| n <= 9) {
        return Some(Famille::Libre);
    }
    if let Some(lettre) = code.strip_prefix("Key") {
        let une = lettre.len() == 1 && lettre.chars().all(|c| c.is_ascii_uppercase());
        return une.then_some(Famille::Ecriture);
    }
    match code {
        "NumpadDecimal" | "NumpadAdd" | "NumpadSubtract" | "NumpadMultiply" | "NumpadDivide"
        | "Insert" | "Pause" | "ScrollLock" => Some(Famille::Libre),
        "Enter" | "Space" | "Tab" | "Backspace" | "Delete" | "Home" | "End" | "PageUp"
        | "PageDown" | "ArrowUp" | "ArrowDown" | "ArrowLeft" | "ArrowRight" => {
            Some(Famille::Ecriture)
        }
        _ => None,
    }
}

/// Ce qu'une touche fait déjà partout ailleurs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Famille {
    /// Utilisable seule : elle n'écrit rien d'indispensable.
    Libre,
    /// Sert à écrire ou à se déplacer : il faut deux touches de plus pour ne pas la voler.
    Ecriture,
}

/// Pourquoi une combinaison est refusée.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refus {
    /// La touche n'est pas de celles que Retro EQ sait écouter.
    Inconnue,
    /// Une touche d'écriture sans assez de Ctrl, Alt ou Maj.
    TropCourante,
    /// Windows s'en sert (Alt+F4, F12, Ctrl+Alt+Suppr…).
    Windows,
    /// Déjà prise par une autre commande de Retro EQ.
    Deja(Commande),
    /// Pour choisir un profil, il faut un chiffre : les quatre se suivent.
    PasUnChiffre,
}

impl fmt::Display for Combinaison {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (presente, nom) in [
            (self.ctrl, "Ctrl+"),
            (self.alt, "Alt+"),
            (self.maj, "Shift+"),
        ] {
            if presente {
                f.write_str(nom)?;
            }
        }
        f.write_str(&self.code)
    }
}

impl FromStr for Combinaison {
    type Err = String;

    fn from_str(texte: &str) -> Result<Combinaison, String> {
        let mut combinaison = Combinaison::seule("");
        let mut morceaux: Vec<&str> = texte.split('+').collect();
        let code = morceaux.pop().unwrap_or_default();
        for m in morceaux {
            match m {
                "Ctrl" => combinaison.ctrl = true,
                "Alt" => combinaison.alt = true,
                "Shift" => combinaison.maj = true,
                _ => return Err(format!("combinaison illisible : {texte:?}")),
            }
        }
        if famille(code).is_none() {
            return Err(format!("touche inconnue : {texte:?}"));
        }
        combinaison.code = code.to_string();
        Ok(combinaison)
    }
}

impl TryFrom<String> for Combinaison {
    type Error = String;
    fn try_from(texte: String) -> Result<Combinaison, String> {
        texte.parse()
    }
}

impl From<Combinaison> for String {
    fn from(c: Combinaison) -> String {
        c.to_string()
    }
}

/// Les trois jeux de touches proposés pour répondre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JeuDeTouches {
    TouchesF,
    PaveNumerique,
    CtrlAlt,
}

impl JeuDeTouches {
    pub const TOUS: [JeuDeTouches; 3] = [
        JeuDeTouches::TouchesF,
        JeuDeTouches::PaveNumerique,
        JeuDeTouches::CtrlAlt,
    ];

    /// Les touches, dans l'ordre de [`Commande::REPONSES`].
    pub fn touches(self) -> [Combinaison; 5] {
        match self {
            JeuDeTouches::TouchesF => ["F6", "F7", "F8", "F9", "F10"].map(Combinaison::seule),
            JeuDeTouches::PaveNumerique => {
                ["Numpad1", "Numpad2", "Numpad3", "Numpad0", "NumpadDecimal"]
                    .map(Combinaison::seule)
            }
            JeuDeTouches::CtrlAlt => {
                ["KeyA", "KeyP", "KeyB", "KeyT", "KeyZ"].map(Combinaison::ctrl_alt)
            }
        }
    }
}

/// Quelle combinaison pour quelle commande. Un champ par commande : aucune ne peut manquer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Touches {
    a: Combinaison,
    pareil: Combinaison,
    b: Combinaison,
    plus_tard: Combinaison,
    annuler: Combinaison,
    demarrer: Combinaison,
    profils: Combinaison,
    egaliseur: Combinaison,
}

impl Default for Touches {
    fn default() -> Touches {
        let [a, pareil, b, plus_tard, annuler] = JeuDeTouches::TouchesF.touches();
        Touches {
            a,
            pareil,
            b,
            plus_tard,
            annuler,
            demarrer: Combinaison::ctrl_alt("Enter"),
            // Pas Ctrl+Alt : AltGr et un chiffre n'écrirait plus @ ~ # { (ADR-0015).
            profils: Combinaison::ctrl_maj("Digit1"),
            egaliseur: Combinaison::ctrl_maj("Digit0"),
        }
    }
}

impl Touches {
    pub fn de(&self, commande: Commande) -> &Combinaison {
        match commande {
            Commande::A => &self.a,
            Commande::Pareil => &self.pareil,
            Commande::B => &self.b,
            Commande::PlusTard => &self.plus_tard,
            Commande::Annuler => &self.annuler,
            Commande::Demarrer => &self.demarrer,
            Commande::Profils => &self.profils,
            Commande::Egaliseur => &self.egaliseur,
        }
    }

    fn place(&mut self, commande: Commande) -> &mut Combinaison {
        match commande {
            Commande::A => &mut self.a,
            Commande::Pareil => &mut self.pareil,
            Commande::B => &mut self.b,
            Commande::PlusTard => &mut self.plus_tard,
            Commande::Annuler => &mut self.annuler,
            Commande::Demarrer => &mut self.demarrer,
            Commande::Profils => &mut self.profils,
            Commande::Egaliseur => &mut self.egaliseur,
        }
    }

    /// Toutes les combinaisons d'une commande : une seule, sauf pour les quatre profils.
    pub fn toutes_de(&self, commande: Commande) -> Vec<Combinaison> {
        match commande {
            Commande::Profils => (1..=4).map(|n| self.profils.avec_chiffre(n)).collect(),
            _ => vec![self.de(commande).clone()],
        }
    }

    /// Donne `nouvelle` à `commande`, ou dit pourquoi c'est refusé (rien ne change alors).
    pub fn changer(&mut self, commande: Commande, nouvelle: Combinaison) -> Result<(), Refus> {
        let genre = famille(&nouvelle.code).ok_or(Refus::Inconnue)?;
        if reservee_par_windows(&nouvelle) {
            return Err(Refus::Windows);
        }
        let ajouts = [nouvelle.ctrl, nouvelle.alt, nouvelle.maj];
        if genre == Famille::Ecriture && ajouts.iter().filter(|a| **a).count() < 2 {
            return Err(Refus::TropCourante);
        }
        let nouvelle = if commande == Commande::Profils {
            nouvelle.chiffre().ok_or(Refus::PasUnChiffre)?;
            nouvelle.avec_chiffre(1)
        } else {
            nouvelle
        };
        let mut essai = self.clone();
        *essai.place(commande) = nouvelle;
        if let Some(autre) = essai.en_double(commande) {
            return Err(Refus::Deja(autre));
        }
        *self = essai;
        Ok(())
    }

    /// Prend un des trois jeux pour répondre. Les autres raccourcis ne bougent pas, sauf si
    /// l'un d'eux avait pris une touche du jeu : c'est alors refusé.
    pub fn prendre_jeu(&mut self, jeu: JeuDeTouches) -> Result<(), Refus> {
        let mut essai = self.clone();
        for (commande, touche) in Commande::REPONSES.into_iter().zip(jeu.touches()) {
            *essai.place(commande) = touche;
        }
        for commande in Commande::REPONSES {
            if let Some(autre) = essai.en_double(commande) {
                return Err(Refus::Deja(autre));
            }
        }
        *self = essai;
        Ok(())
    }

    /// Le jeu actuel, ou `None` si une des cinq touches a été changée à la main.
    pub fn jeu(&self) -> Option<JeuDeTouches> {
        let actuelles = Commande::REPONSES.map(|c| self.de(c).clone());
        JeuDeTouches::TOUS
            .into_iter()
            .find(|jeu| jeu.touches() == actuelles)
    }

    /// Une autre commande qui partage une touche avec celle-ci.
    fn en_double(&self, commande: Commande) -> Option<Commande> {
        let miennes = self.toutes_de(commande);
        Commande::TOUTES
            .into_iter()
            .filter(|autre| *autre != commande)
            .find(|autre| self.toutes_de(*autre).iter().any(|c| miennes.contains(c)))
    }

    /// Relit des réglages : un fichier modifié à la main où deux commandes partagent une touche
    /// ferait taire l'une des deux. On repart alors des touches d'origine.
    pub fn verifiees(self) -> Touches {
        if Commande::TOUTES
            .iter()
            .any(|c| self.en_double(*c).is_some())
        {
            Touches::default()
        } else {
            self
        }
    }
}

/// Les combinaisons que Windows garde pour lui, ou qu'il serait dangereux de lui prendre.
fn reservee_par_windows(c: &Combinaison) -> bool {
    match c.code.as_str() {
        // Réservée au débogueur : Windows refuse de la donner (documentation de RegisterHotKey).
        "F12" => !(c.ctrl || c.alt || c.maj),
        "F4" => c.alt && !c.ctrl,
        "Tab" => c.alt,
        "Delete" => c.ctrl && c.alt,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lis(texte: &str) -> Combinaison {
        texte.parse().unwrap()
    }

    #[test]
    fn une_combinaison_s_ecrit_et_se_relit() {
        for texte in ["F6", "Ctrl+Alt+Enter", "Ctrl+Shift+KeyA", "NumpadDecimal"] {
            assert_eq!(lis(texte).to_string(), texte);
        }
        for faux in ["", "Ctrl+", "Win+F6", "F25", "KeyAB", "Digit10", "Escape"] {
            assert!(faux.parse::<Combinaison>().is_err(), "{faux}");
        }
    }

    #[test]
    fn les_touches_d_origine_ne_mangent_aucun_caractere() {
        let t = Touches::default();
        assert_eq!(t.jeu(), Some(JeuDeTouches::TouchesF));
        assert_eq!(t.de(Commande::Annuler), &lis("F10"));
        assert_eq!(t.toutes_de(Commande::Profils)[3], lis("Ctrl+Shift+Digit4"));
        for commande in Commande::TOUTES {
            for touche in t.toutes_de(commande) {
                assert_eq!(touche.caractere_perdu(), None, "{touche}");
            }
        }
        assert_eq!(t.clone().verifiees(), t);
    }

    #[test]
    fn changer_une_touche_quitte_le_jeu() {
        let mut t = Touches::default();
        t.changer(Commande::Annuler, lis("F11")).unwrap();
        assert_eq!(t.de(Commande::Annuler), &lis("F11"));
        assert_eq!(t.jeu(), None);
        // Reprendre sa propre touche n'est pas un doublon.
        t.changer(Commande::Annuler, lis("F11")).unwrap();
    }

    #[test]
    fn chaque_refus_a_sa_raison_et_ne_change_rien() {
        let mut t = Touches::default();
        for (commande, texte, refus) in [
            (Commande::A, "F7", Refus::Deja(Commande::Pareil)),
            (
                Commande::A,
                "Ctrl+Shift+Digit3",
                Refus::Deja(Commande::Profils),
            ),
            (Commande::A, "KeyA", Refus::TropCourante),
            (Commande::A, "Ctrl+KeyC", Refus::TropCourante),
            (Commande::A, "F12", Refus::Windows),
            (Commande::A, "Alt+F4", Refus::Windows),
            (Commande::A, "Ctrl+Alt+Delete", Refus::Windows),
            (Commande::Profils, "Ctrl+Alt+KeyA", Refus::PasUnChiffre),
        ] {
            assert_eq!(t.changer(commande, lis(texte)), Err(refus), "{texte}");
        }
        assert_eq!(
            t.changer(Commande::A, Combinaison::seule("Escape")),
            Err(Refus::Inconnue)
        );
        assert_eq!(t, Touches::default());
    }

    #[test]
    fn les_quatre_profils_suivent_le_premier() {
        let mut t = Touches::default();
        t.changer(Commande::Profils, lis("Ctrl+Shift+Numpad3"))
            .unwrap();
        let toutes = t.toutes_de(Commande::Profils);
        assert_eq!(toutes[0], lis("Ctrl+Shift+Numpad1"));
        assert_eq!(toutes[3], lis("Ctrl+Shift+Numpad4"));
    }

    #[test]
    fn prendre_un_jeu_ne_touche_que_les_reponses() {
        let mut t = Touches::default();
        t.changer(Commande::Egaliseur, lis("Pause")).unwrap();
        for jeu in JeuDeTouches::TOUS {
            t.prendre_jeu(jeu).unwrap();
            assert_eq!(t.jeu(), Some(jeu));
            assert_eq!(t.de(Commande::Egaliseur), &lis("Pause"));
        }
        t.changer(Commande::Egaliseur, lis("F6")).unwrap();
        assert_eq!(
            t.prendre_jeu(JeuDeTouches::TouchesF),
            Err(Refus::Deja(Commande::Egaliseur))
        );
        assert_eq!(t.jeu(), Some(JeuDeTouches::CtrlAlt));
    }

    #[test]
    fn ctrl_alt_et_un_chiffre_mange_un_caractere_en_azerty() {
        assert_eq!(lis("Ctrl+Alt+Digit0").caractere_perdu(), Some('@'));
        assert_eq!(lis("Ctrl+Alt+KeyE").caractere_perdu(), Some('€'));
        for sans in [
            "Ctrl+Shift+Digit0",
            "Ctrl+Alt+Numpad0",
            "Ctrl+Alt+Enter",
            "F6",
        ] {
            assert_eq!(lis(sans).caractere_perdu(), None, "{sans}");
        }
        // Les jeux proposés n'en mangent aucun.
        for jeu in JeuDeTouches::TOUS {
            assert!(jeu.touches().iter().all(|t| t.caractere_perdu().is_none()));
        }
    }

    #[test]
    fn un_fichier_ancien_ou_incoherent_garde_des_touches_utilisables() {
        assert_eq!(
            serde_json::from_str::<Touches>("{}").unwrap(),
            Touches::default()
        );
        let t: Touches = serde_json::from_str(r#"{"a":"Numpad1"}"#).unwrap();
        assert_eq!(t.de(Commande::A), &lis("Numpad1"));
        let double: Touches = serde_json::from_str(r#"{"a":"F7"}"#).unwrap();
        assert_eq!(double.verifiees(), Touches::default());
    }
}
