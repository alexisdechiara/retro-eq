//! Import et export des réglages d'égaliseur dans les formats que les gens s'échangent.
//!
//! Un module par format : [`equalizer_apo`], [`autoeq`], [`peace`] et [`wavelet`] (lecture
//! et écriture ; la lecture d'une courbe `GraphicEQ:` est une approximation par les 10 bandes).
//! Chaque lecture rend un [`Import`] : la courbe, un nom de profil éventuel et le rapport des
//! lignes ignorées.
//! [`fiche`] calcule les valeurs à recopier à la main dans une appli qui n'importe rien.
//! [`detecter_format`] devine le format d'un fichier.

mod ajustement;
pub mod autoeq;
pub mod equalizer_apo;
pub mod fiche;
pub mod peace;
pub mod wavelet;

use retro_dsp::Courbe;
use thiserror::Error;

/// Les formats de fichier que l'appli sait reconnaître.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// Fichier texte d'Equalizer APO (`Preamp:` et `Filter n:`).
    EqualizerApo,
    /// `ParametricEQ.txt` d'AutoEQ : même grammaire qu'Equalizer APO.
    AutoEq,
    /// Préréglage `.peace` de l'interface Peace.
    Peace,
    /// Courbe de points `GraphicEQ:` seulement (export pour Wavelet, ou fichier Equalizer APO
    /// sans autre réglage). Se lit par approximation : voir [`wavelet::lire`].
    Wavelet,
}

/// Pourquoi une ligne n'a pas été prise en compte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RaisonIgnoree {
    /// Ligne de commentaire (`#`).
    Commentaire,
    /// Filtre ou bande désactivé (`OFF`, ou case « désactivé » de Peace).
    Desactive,
    /// Commande qu'on ne gère pas (`Include`, `Channel`, `Device`, `GraphicEQ`…).
    CommandeNonGeree,
    /// Type de filtre qu'on ne sait pas représenter (`LP`, `HP`, `NO`…). Contient le code lu.
    TypeFiltreNonGere(String),
    /// Bande Peace sans gain : elle est à plat, elle ne change rien.
    BandeSansGain,
    /// Réglage propre à un haut-parleur précis de Peace, différent du réglage commun :
    /// on ne lit que « Tous ». (Un réglage identique au commun n'est pas signalé.)
    HautParleurParticulier,
    /// Ligne qu'on n'arrive pas à lire (valeur manquante, nombre invalide, mot inconnu…).
    Illisible,
    /// Plateau (`LS`, `HS`, ou `LSC`/`HSC` réglé par une pente en dB/octave ou sans Q) dont
    /// le sens exact n'est pas documenté assez précisément pour le convertir en `Q` sans
    /// approximation : la ligne n'est pas importée.
    PenteNonGeree,
    /// Ligne placée sous un `Channel:` qui vise des canaux précis (autres que « tous »), alors
    /// que les sections par canal ne sont pas identiques : l'appli n'a qu'une courbe pour tous.
    CanalParticulier,
    /// Ligne d'une section par canal identique à une section déjà importée (cas stéréo
    /// habituel : mêmes filtres sous `Channel: L` et `Channel: R`). Elle n'est importée
    /// qu'une fois ; c'est une simple note, rien n'est perdu.
    CanalIdentique,
    /// Ligne placée sous un `Device:` qui vise un périphérique précis (autre que « all ») : elle
    /// n'est pas appliquée, on ne sait pas si ce périphérique est celui de l'utilisateur.
    PeripheriqueParticulier,
    /// Note : le fichier commence par un seul `Device:` précis puis tout le reste est écrit
    /// pour ce périphérique. Le fichier est importé en entier ; la ligne `Device:` est seulement signalée.
    PeripheriqueUnique,
    /// Note : la ligne est importée, mais sous une forme approchée (par exemple les
    /// plateaux Peace dont Q est une pente). Rien n'est perdu, la courbe peut juste différer un peu.
    Approximation,
    /// Filtre dont la fréquence atteint ou dépasse [`FREQUENCE_MAX_HZ`] (la moitié de
    /// 44,1 kHz) : une sortie audio à cette fréquence d'échantillonnage ne peut pas le jouer,
    /// et le calcul du filtre y serait instable ou en donnerait le reflet. La ligne n'est pas importée.
    FrequenceTropHaute,
    /// Préampli, gain ou Q en dehors des limites raisonnables ([`PREAMPLI_MAX_DB`],
    /// [`GAIN_MAX_DB`], [`Q_MIN`] et [`Q_MAX`]), ou qui ne serait plus un nombre fini une fois
    /// additionné aux précédents. La ligne n'est pas importée : elle rendrait la courbe
    /// inaudible, instable, ou impossible à enregistrer.
    HorsLimites,
}

/// Fréquence (Hz, exclue) au-delà de laquelle un filtre n'est pas importé : Nyquist de
/// 44,1 kHz, la plus basse des fréquences d'échantillonnage courantes d'une sortie audio.
pub const FREQUENCE_MAX_HZ: f64 = 22_050.0;

/// Préampli total le plus fort admis à l'import, en valeur absolue (dB). Au-delà de -60 dB on
/// n'entend plus rien ; aucun fichier réel ne demande +60 dB.
pub const PREAMPLI_MAX_DB: f64 = 60.0;

/// Gain d'un filtre le plus fort admis à l'import, en valeur absolue (dB). Les curseurs de
/// Peace s'arrêtent à ±30 dB, et les corrections d'AutoEQ restent bien en deçà.
pub const GAIN_MAX_DB: f64 = 30.0;

/// Plus petit Q admis à l'import : une cloche de plus de dix octaves de large.
pub const Q_MIN: f64 = 0.01;

/// Plus grand Q admis à l'import : une cloche d'environ un centième d'octave.
pub const Q_MAX: f64 = 100.0;

/// Vrai si `q` est dans [`Q_MIN`, `Q_MAX`] (faux pour NaN).
pub(crate) fn q_dans_les_limites(q: f64) -> bool {
    (Q_MIN..=Q_MAX).contains(&q)
}

/// Vrai si `gain_db` est dans [-`GAIN_MAX_DB`, `GAIN_MAX_DB`] (faux pour NaN).
pub(crate) fn gain_dans_les_limites(gain_db: f64) -> bool {
    (-GAIN_MAX_DB..=GAIN_MAX_DB).contains(&gain_db)
}

/// Vrai si `preampli_db` est dans [-`PREAMPLI_MAX_DB`, `PREAMPLI_MAX_DB`] (faux pour NaN).
pub(crate) fn preampli_dans_les_limites(preampli_db: f64) -> bool {
    (-PREAMPLI_MAX_DB..=PREAMPLI_MAX_DB).contains(&preampli_db)
}

impl RaisonIgnoree {
    /// Cette ligne laissée de côté change-t-elle le son par rapport au fichier d'origine ?
    ///
    /// Faux pour les commentaires, les lignes éteintes, les bandes sans gain et les simples
    /// notes (`CanalIdentique`, `PeripheriqueUnique`, `Approximation`). Sert à calculer
    /// [`Import::partiel`].
    pub fn change_le_son(&self) -> bool {
        match self {
            RaisonIgnoree::Commentaire
            | RaisonIgnoree::Desactive
            | RaisonIgnoree::BandeSansGain
            | RaisonIgnoree::CanalIdentique
            | RaisonIgnoree::PeripheriqueUnique
            | RaisonIgnoree::Approximation => false,
            RaisonIgnoree::CommandeNonGeree
            | RaisonIgnoree::TypeFiltreNonGere(_)
            | RaisonIgnoree::HautParleurParticulier
            | RaisonIgnoree::Illisible
            | RaisonIgnoree::PenteNonGeree
            | RaisonIgnoree::CanalParticulier
            | RaisonIgnoree::PeripheriqueParticulier
            | RaisonIgnoree::FrequenceTropHaute
            | RaisonIgnoree::HorsLimites => true,
        }
    }
}

/// Une ligne du fichier à signaler à l'utilisateur : laissée de côté, ou importée
/// avec une réserve (voir [`RaisonIgnoree::change_le_son`] pour les distinguer).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LigneIgnoree {
    /// Numéro de la ligne dans le fichier, en partant de 1.
    pub numero: usize,
    /// Texte de la ligne, sans espaces autour.
    pub texte: String,
    pub raison: RaisonIgnoree,
}

/// Le résultat d'une lecture : la courbe et ce qui a été écarté.
#[derive(Debug, Clone, PartialEq)]
pub struct Import {
    pub courbe: Courbe,
    /// Nom de profil déduit du fichier, quand le format permet d'en trouver un.
    pub nom: Option<String>,
    /// Le rapport : les lignes laissées de côté et les simples notes.
    pub ignores: Vec<LigneIgnoree>,
    /// Vrai quand le profil importé n'est pas tout le fichier : au moins une ligne qui change
    /// le son n'a pas été prise en compte (par exemple un réglage propre à un canal).
    /// L'interface doit alors prévenir l'utilisateur.
    pub partiel: bool,
    /// `Some` quand la courbe n'est qu'une approximation du fichier (courbe `GraphicEQ:`
    /// ramenée aux 10 bandes) : le plus grand écart (dB, positif) entre les points du fichier
    /// et la courbe importée. L'interface doit le dire. `None` : la courbe est celle du fichier.
    pub ecart_max_db: Option<f64>,
}

impl Import {
    /// Fabrique un import en calculant `partiel` d'après le rapport.
    pub(crate) fn nouveau(courbe: Courbe, ignores: Vec<LigneIgnoree>) -> Self {
        let partiel = ignores.iter().any(|l| l.raison.change_le_son());
        Import {
            courbe,
            nom: None,
            ignores,
            partiel,
            ecart_max_db: None,
        }
    }
}

/// Ce qui peut empêcher de lire un fichier.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum ErreurFormat {
    /// Le fichier se lit, mais ne contient ni filtre ni préampli utilisable.
    #[error("aucune ligne utilisable : ni filtre ni préampli reconnu dans ce fichier")]
    AucuneLigneUtilisable,
    /// Le contenu n'a pas la forme attendue pour ce format.
    #[error("contenu invalide : {0}")]
    ContenuInvalide(String),
}

/// Devine le format d'un fichier d'après son contenu et son nom.
///
/// Rend `None` quand rien ne ressemble à un format connu.
pub fn detecter_format(contenu: &str, nom_de_fichier: &str) -> Option<Format> {
    let contenu = contenu.trim_start_matches('\u{feff}');
    let nom = nom_de_fichier.to_lowercase();
    let lignes: Vec<&str> = contenu.lines().map(str::trim).collect();

    let a_sections_peace = lignes.iter().any(|l| {
        let l = l.to_lowercase();
        l == "[frequencies]" || l == "[gains]" || l == "[speakers]"
    });
    if nom.ends_with(".peace") || a_sections_peace {
        return Some(Format::Peace);
    }

    let commence_par = |l: &str, mot: &str| {
        l.get(..mot.len())
            .is_some_and(|d| d.eq_ignore_ascii_case(mot))
    };
    let a_parametrique = lignes
        .iter()
        .any(|l| commence_par(l, "filter") && l.contains(':') || commence_par(l, "preamp"));
    let a_graphique = lignes.iter().any(|l| commence_par(l, "graphiceq"));

    if a_parametrique {
        let est_autoeq = nom.ends_with("parametriceq.txt");
        return Some(if est_autoeq {
            Format::AutoEq
        } else {
            Format::EqualizerApo
        });
    }
    if a_graphique {
        return Some(Format::Wavelet);
    }
    None
}

/// Le nom du casque dans un fichier exporté par l'égaliseur de squig.link :
/// `Acme H9 Filters` (ou `Acme H9 Graphic Filters`) donne `Acme H9`. Ces fichiers sont écrits
/// dans la grammaire d'Equalizer APO ; seul leur nom les distingue. Un autre nom est rendu
/// tel quel.
pub fn sans_suffixe_squig(nom_sans_extension: &str) -> &str {
    [" Graphic Filters", " Filters"]
        .iter()
        .find_map(|suffixe| nom_sans_extension.strip_suffix(suffixe))
        .map(str::trim)
        .filter(|nom| !nom.is_empty())
        .unwrap_or(nom_sans_extension)
}

// ---------------------------------------------------------------------------
// Petits outils partagés par les modules de format.
// ---------------------------------------------------------------------------

/// Lit un nombre écrit à la française ou à l'anglaise (`-3,5` ou `-3.5`).
pub(crate) fn lire_nombre(texte: &str) -> Option<f64> {
    let n: f64 = texte.trim().replace(',', ".").parse().ok()?;
    n.is_finite().then_some(n)
}

/// Écrit un nombre au plus court, sans exposant, et sans « -0 ».
pub(crate) fn ecrire_nombre(valeur: f64) -> String {
    if valeur == 0.0 {
        "0".to_string()
    } else {
        format!("{valeur}")
    }
}

#[cfg(test)]
pub(crate) mod outils_de_test {
    use retro_dsp::{Courbe, Filtre, TypeFiltre};

    /// Une courbe qui mélange les trois types de filtre.
    pub fn courbe_melangee() -> Courbe {
        Courbe {
            preampli_db: -6.5,
            filtres: vec![
                Filtre {
                    type_filtre: TypeFiltre::PlateauBas,
                    frequence_hz: 105.0,
                    gain_db: 5.5,
                    q: 0.7,
                },
                Filtre {
                    type_filtre: TypeFiltre::Cloche,
                    frequence_hz: 1000.0,
                    gain_db: -3.0,
                    q: 1.41,
                },
                Filtre {
                    type_filtre: TypeFiltre::Cloche,
                    frequence_hz: 3150.5,
                    gain_db: 0.0,
                    q: 4.0,
                },
                Filtre {
                    type_filtre: TypeFiltre::PlateauHaut,
                    frequence_hz: 8000.0,
                    gain_db: -2.25,
                    q: 0.71,
                },
            ],
        }
    }

    /// Deux courbes égales à 0,01 près sur tous les nombres.
    pub fn proches(a: &Courbe, b: &Courbe) -> bool {
        let pres = |x: f64, y: f64| (x - y).abs() <= 0.01;
        pres(a.preampli_db, b.preampli_db)
            && a.filtres.len() == b.filtres.len()
            && a.filtres.iter().zip(&b.filtres).all(|(f, g)| {
                f.type_filtre == g.type_filtre
                    && pres(f.frequence_hz, g.frequence_hz)
                    && pres(f.gain_db, g.gain_db)
                    && pres(f.q, g.q)
            })
    }
}

#[cfg(test)]
mod tests {
    use super::outils_de_test::courbe_melangee;
    use super::*;

    #[test]
    fn reconnait_equalizer_apo() {
        let texte = "Preamp: -6 dB\nFilter 1: ON PK Fc 1000 Hz Gain -3 dB Q 1.41\n";
        assert_eq!(
            detecter_format(texte, "retro-eq.txt"),
            Some(Format::EqualizerApo)
        );
        assert_eq!(detecter_format(texte, ""), Some(Format::EqualizerApo));
    }

    #[test]
    fn reconnait_autoeq_par_le_nom_du_fichier() {
        let texte = "Preamp: -6 dB\nFilter 1: ON PK Fc 1000 Hz Gain -3 dB Q 1.41\n";
        assert_eq!(
            detecter_format(texte, "Sony INZONE H9 II ParametricEQ.txt"),
            Some(Format::AutoEq)
        );
        assert_eq!(
            detecter_format(texte, "x parametriceq.TXT"),
            Some(Format::AutoEq)
        );
    }

    #[test]
    fn reconnait_peace_par_l_extension_ou_les_sections() {
        assert_eq!(detecter_format("", "casque.peace"), Some(Format::Peace));
        assert_eq!(
            detecter_format("[Frequencies]\r\nFrequency1=100\r\n", "inconnu.ini"),
            Some(Format::Peace)
        );
        assert_eq!(
            detecter_format("\u{feff}[Gains]\nGain1=1\n", "x"),
            Some(Format::Peace)
        );
    }

    #[test]
    fn reconnait_wavelet() {
        assert_eq!(
            detecter_format("GraphicEQ: 20 -1.2; 21 -1.1\n", "graphic.txt"),
            Some(Format::Wavelet)
        );
        assert_eq!(
            detecter_format(&wavelet::exporter(|_| 0.0, 0.0), "x.txt"),
            Some(Format::Wavelet)
        );
    }

    #[test]
    fn un_texte_quelconque_n_a_pas_de_format() {
        assert_eq!(detecter_format("bonjour", "note.txt"), None);
        assert_eq!(detecter_format("", "vide.txt"), None);
    }

    #[test]
    fn reconnait_ce_que_nous_ecrivons() {
        let c = courbe_melangee();
        assert_eq!(
            detecter_format(&equalizer_apo::ecrire(&c), "a.txt"),
            Some(Format::EqualizerApo)
        );
        assert_eq!(
            detecter_format(&autoeq::ecrire(&c), "a ParametricEQ.txt"),
            Some(Format::AutoEq)
        );
        assert_eq!(
            detecter_format(&peace::ecrire(&c), "a.peace"),
            Some(Format::Peace)
        );
        assert_eq!(
            detecter_format(&peace::ecrire(&c), "sans-extension"),
            Some(Format::Peace)
        );
    }

    #[test]
    fn un_export_de_squig_link_se_lit_et_perd_son_suffixe() {
        // La forme écrite par l'égaliseur de squig.link : fins de ligne Windows, Q à 3 décimales.
        let texte = "Preamp: -5.3 dB\r\nFilter 1: ON LSC Fc 105 Hz Gain 5.5 dB Q 0.707\r\n\
                     Filter 2: ON PK Fc 2200 Hz Gain -3.1 dB Q 1.400\r\n";
        assert_eq!(
            detecter_format(texte, "Acme H9 Filters.txt"),
            Some(Format::EqualizerApo)
        );
        let import = equalizer_apo::lire(texte).expect("lecture");
        assert_eq!(import.courbe.filtres.len(), 2);
        assert!(!import.partiel);
        assert_eq!(sans_suffixe_squig("Acme H9 Filters"), "Acme H9");
        assert_eq!(sans_suffixe_squig("Acme H9 Graphic Filters"), "Acme H9");
        assert_eq!(sans_suffixe_squig("Mon casque"), "Mon casque");
        assert_eq!(sans_suffixe_squig(" Filters"), " Filters");
    }

    #[test]
    fn les_erreurs_ont_un_message_clair() {
        assert!(ErreurFormat::AucuneLigneUtilisable
            .to_string()
            .contains("aucune ligne utilisable"));
    }
}
