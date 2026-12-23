//! Les noms des touches et les phrases de la saisie d'un raccourci, dans les deux langues
//! (ADR-0015).

use super::choisir;
use retro_core::{Combinaison, Commande, JeuDeTouches, Langue, Refus, Touches};

/// Le nom écrit sur la touche : « F6 », « Num 1 », « Entrée ».
pub fn nom_seul(code: &str, l: Langue) -> String {
    // « Digit0 » est la touche 0, « KeyA » la touche A.
    if let Some(reste) = code.strip_prefix("Digit").or(code.strip_prefix("Key")) {
        return reste.to_string();
    }
    let nom = match code {
        "NumpadDecimal" => choisir(l, "Num ,", "Num ."),
        "NumpadAdd" => "Num +",
        "NumpadSubtract" => "Num -",
        "NumpadMultiply" => "Num *",
        "NumpadDivide" => "Num /",
        "Enter" => choisir(l, "Entrée", "Enter"),
        "Space" => choisir(l, "Espace", "Space"),
        "Backspace" => choisir(l, "Retour arrière", "Backspace"),
        "Delete" => choisir(l, "Suppr", "Del"),
        "Insert" => choisir(l, "Inser", "Ins"),
        "Home" => choisir(l, "Origine", "Home"),
        "End" => choisir(l, "Fin", "End"),
        "PageUp" => choisir(l, "Page préc.", "Page Up"),
        "PageDown" => choisir(l, "Page suiv.", "Page Down"),
        "ScrollLock" => choisir(l, "Arrêt défil", "Scroll Lock"),
        "ArrowUp" => choisir(l, "Haut", "Up"),
        "ArrowDown" => choisir(l, "Bas", "Down"),
        "ArrowLeft" => choisir(l, "Gauche", "Left"),
        "ArrowRight" => choisir(l, "Droite", "Right"),
        _ => match code.strip_prefix("Numpad") {
            Some(chiffre) => return format!("Num {chiffre}"),
            None => code,
        },
    };
    nom.to_string()
}

/// « Ctrl+Alt+ », ou rien.
pub fn prefixe(c: &Combinaison, l: Langue) -> String {
    let mut nom = String::new();
    for (presente, morceau) in [
        (c.ctrl, "Ctrl+"),
        (c.alt, "Alt+"),
        (c.maj, choisir(l, "Maj+", "Shift+")),
    ] {
        if presente {
            nom.push_str(morceau);
        }
    }
    nom
}

/// « Ctrl+Alt+Entrée ».
pub fn nom_touche(c: &Combinaison, l: Langue) -> String {
    format!("{}{}", prefixe(c, l), nom_seul(&c.code, l))
}

pub fn noms_touches(liste: &[Combinaison], l: Langue) -> Vec<String> {
    liste.iter().map(|c| nom_touche(c, l)).collect()
}

/// Ce que montre une ligne du tableau : les quatre profils tiennent en « Ctrl+Maj+1 à 4 ».
pub fn nom_commande(touches: &Touches, commande: Commande, l: Langue) -> String {
    let nom = nom_touche(touches.de(commande), l);
    match (commande, l) {
        (Commande::Profils, Langue::Fr) => format!("{nom} à 4"),
        (Commande::Profils, Langue::En) => format!("{nom} to 4"),
        _ => nom,
    }
}

/// Ce que fait une commande, dans le tableau des raccourcis.
pub fn action(commande: Commande, l: Langue) -> &'static str {
    match commande {
        Commande::A => choisir(
            l,
            "Je préfère A (maintenir : réécouter A)",
            "I prefer A (hold: listen to A again)",
        ),
        Commande::Pareil => choisir(l, "Pareil", "Same"),
        Commande::B => choisir(
            l,
            "Je préfère B (maintenir : réécouter B)",
            "I prefer B (hold: listen to B again)",
        ),
        Commande::PlusTard => choisir(l, "Plus tard", "Later"),
        Commande::Annuler => choisir(l, "Annuler ma dernière réponse", "Undo my last answer"),
        Commande::Demarrer => choisir(l, "Démarrer ou reprendre un test", "Start or resume a test"),
        Commande::Profils => choisir(l, "Choisir un profil", "Pick a profile"),
        Commande::Egaliseur => choisir(
            l,
            "Couper ou remettre l’égaliseur",
            "Turn the equalizer off or on",
        ),
    }
}

/// Le titre et la note d'un jeu de touches.
pub fn jeu(jeu: JeuDeTouches, l: Langue) -> (&'static str, &'static str) {
    match jeu {
        JeuDeTouches::TouchesF => (
            choisir(l, "Touches F", "F keys"),
            choisir(
                l,
                "Une seule touche, au milieu du clavier.",
                "A single key, in the middle of the keyboard.",
            ),
        ),
        JeuDeTouches::PaveNumerique => (
            choisir(l, "Pavé numérique", "Numeric keypad"),
            choisir(
                l,
                "Loin des touches de jeu. Demande un clavier complet, avec Verr. num. allumé.",
                "Away from the gaming keys. Needs a full keyboard, with Num Lock on.",
            ),
        ),
        JeuDeTouches::CtrlAlt => (
            "Ctrl + Alt",
            choisir(
                l,
                "Rarement prises, mais trois touches à la fois.",
                "Rarely taken, but three keys at once.",
            ),
        ),
    }
}

/// La pastille d'un jeu : libre, ou ce qui coince.
pub fn etat_jeu(prises: &[Combinaison], l: Langue) -> String {
    match (prises, l) {
        ([], Langue::Fr) => "✓ Toutes libres".into(),
        ([], Langue::En) => "✓ All available".into(),
        ([une], Langue::Fr) => format!("! {} est prise", nom_touche(une, l)),
        ([une], Langue::En) => format!("! {} is taken", nom_touche(une, l)),
        (plusieurs, Langue::Fr) => format!("! {} touches prises", plusieurs.len()),
        (plusieurs, Langue::En) => format!("! {} keys taken", plusieurs.len()),
    }
}

/// La consigne pendant une saisie.
pub fn consigne_saisie(actuelle: &str, prise: bool, l: Langue) -> String {
    match (prise, l) {
        (true, Langue::Fr) => format!(
            "{actuelle} est prise par une autre appli. Appuie sur la nouvelle touche, ou Échap pour garder {actuelle}."
        ),
        (true, Langue::En) => format!(
            "{actuelle} is taken by another app. Press the new key, or Esc to keep {actuelle}."
        ),
        (false, Langue::Fr) => format!(
            "Appuie sur la nouvelle touche, ou Échap pour garder {actuelle}. Rien ne se passe ? Une autre appli garde cette touche : essaies-en une autre."
        ),
        (false, Langue::En) => format!(
            "Press the new key, or Esc to keep {actuelle}. Nothing happens? Another app holds that key: try a different one."
        ),
    }
}

/// Pourquoi la touche essayée est refusée.
pub fn refus(essayee: &str, refus: Refus, l: Langue) -> String {
    match (refus, l) {
        (Refus::Inconnue, Langue::Fr) => {
            "Retro EQ ne sait pas écouter cette touche. Essaies-en une autre.".into()
        }
        (Refus::Inconnue, Langue::En) => {
            "Retro EQ can’t listen to that key. Try a different one.".into()
        }
        (Refus::TropCourante, Langue::Fr) => format!(
            "{essayee} sert à écrire ou à se déplacer : ajoute deux touches parmi Ctrl, Alt et Maj."
        ),
        (Refus::TropCourante, Langue::En) => format!(
            "{essayee} is used for typing or moving around: add two of Ctrl, Alt and Shift."
        ),
        (Refus::Windows, Langue::Fr) => {
            format!("Windows se sert de {essayee}. Essaie autre chose.")
        }
        (Refus::Windows, Langue::En) => format!("Windows uses {essayee}. Try something else."),
        (Refus::Deja(c), Langue::Fr) => {
            format!("{essayee} sert déjà à : {}.", action(c, l))
        }
        (Refus::Deja(c), Langue::En) => format!("{essayee} is already used for: {}.", action(c, l)),
        (Refus::PasUnChiffre, Langue::Fr) => {
            "Pour les profils, il faut un chiffre : les quatre se suivent, de 1 à 4.".into()
        }
        (Refus::PasUnChiffre, Langue::En) => {
            "Profiles need a digit: the four follow each other, from 1 to 4.".into()
        }
    }
}

pub fn refus_autre_appli(essayee: &str, l: Langue) -> String {
    match l {
        Langue::Fr => format!("{essayee} est prise par une autre appli. Essaies-en une autre."),
        Langue::En => format!("{essayee} is taken by another app. Try a different one."),
    }
}

pub fn annonce_touche_changee(commande: Commande, nom: &str, l: Langue) -> String {
    match l {
        Langue::Fr => format!("{} : {nom}.", action(commande, l)),
        Langue::En => format!("{}: {nom}.", action(commande, l)),
    }
}

/// Ce que l'utilisateur perd en gardant cette touche, ou rien : Windows confond AltGr et
/// Ctrl+Alt, et ne donne alors plus le caractère à l'appli où l'on écrit.
pub fn note_altgr(touches: &Touches, commande: Commande, l: Langue) -> String {
    let perdus: Vec<String> = touches
        .toutes_de(commande)
        .iter()
        .filter_map(Combinaison::caractere_perdu)
        .map(String::from)
        .collect();
    if perdus.is_empty() {
        return String::new();
    }
    let perdus = perdus.join(" ");
    match l {
        Langue::Fr => {
            format!("Sur un clavier français, peut empêcher de taper {perdus} avec AltGr.")
        }
        Langue::En => format!("On a French keyboard, may stop AltGr from typing {perdus}."),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn lis(texte: &str) -> Combinaison {
        texte.parse().unwrap()
    }

    #[test]
    fn les_touches_se_nomment_comme_sur_le_clavier() {
        for (texte, fr, en) in [
            ("F6", "F6", "F6"),
            ("Ctrl+Alt+Enter", "Ctrl+Alt+Entrée", "Ctrl+Alt+Enter"),
            ("Ctrl+Shift+KeyA", "Ctrl+Maj+A", "Ctrl+Shift+A"),
            ("Ctrl+Alt+Digit0", "Ctrl+Alt+0", "Ctrl+Alt+0"),
            ("Numpad1", "Num 1", "Num 1"),
            ("NumpadDecimal", "Num ,", "Num ."),
        ] {
            assert_eq!(nom_touche(&lis(texte), Langue::Fr), fr);
            assert_eq!(nom_touche(&lis(texte), Langue::En), en);
        }
        let t = Touches::default();
        assert_eq!(
            nom_commande(&t, Commande::Profils, Langue::Fr),
            "Ctrl+Maj+1 à 4"
        );
    }

    #[test]
    fn la_note_altgr_nomme_les_caracteres_perdus() {
        let mut t = Touches::default();
        assert_eq!(note_altgr(&t, Commande::Egaliseur, Langue::Fr), "");
        t.changer(Commande::Profils, lis("Ctrl+Alt+Digit1"))
            .unwrap();
        t.changer(Commande::Egaliseur, lis("Ctrl+Alt+Digit0"))
            .unwrap();
        assert!(note_altgr(&t, Commande::Egaliseur, Langue::Fr).contains("taper @ avec"));
        assert!(note_altgr(&t, Commande::Profils, Langue::Fr).contains("~ # {"));
        assert_eq!(note_altgr(&t, Commande::Demarrer, Langue::Fr), "");
    }

    #[test]
    fn un_refus_dit_a_quoi_sert_deja_la_touche() {
        let texte = refus("F7", Refus::Deja(Commande::Pareil), Langue::Fr);
        assert_eq!(texte, "F7 sert déjà à : Pareil.");
    }
}
