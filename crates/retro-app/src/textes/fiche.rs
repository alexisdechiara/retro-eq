//! Le texte de la fiche « à recopier » : un fichier que l'on garde ouvert à côté d'une appli
//! qui n'importe aucun réglage. Les nombres viennent de [`retro_core::formats::fiche`].

use super::choisir;
use retro_core::formats::fiche::{curseurs_spotify, dix_curseurs, Curseurs};
use retro_core::Langue;
use retro_dsp::{Courbe, TypeFiltre};

/// Le suffixe du nom de fichier d'une fiche.
pub fn suffixe_fiche(l: Langue) -> &'static str {
    choisir(l, " à recopier.txt", " to copy by hand.txt")
}

/// Toute la fiche : 10 curseurs, 6 curseurs de Spotify, puis les filtres exacts.
pub fn fiche(nom: &str, courbe: &Courbe, l: Langue) -> String {
    let t = |fr: &'static str, en: &'static str| choisir(l, fr, en);
    let mut s = String::new();
    s.push_str(&match l {
        Langue::Fr => format!("RETRO EQ · {nom}\nValeurs à recopier à la main\n\n"),
        Langue::En => format!("RETRO EQ · {nom}\nValues to copy by hand\n\n"),
    });
    s.push_str(t(
        "Un seul égaliseur à la fois : si tu recopies ce réglage dans une appli qui agit\n\
         sur ce PC (INZONE Hub, Sonar…), coupe celui de Retro EQ, sinon les deux s’ajoutent.\n\n",
        "One equalizer at a time: if you copy these settings into an app that acts on this\n\
         PC (INZONE Hub, Sonar…), turn off Retro EQ’s, or the two will add up.\n\n",
    ));

    s.push_str(t(
        "1. ÉGALISEUR À 10 CURSEURS\n   INZONE Hub, Sound Connect et la plupart des égaliseurs à 10 bandes\n\n",
        "1. 10-SLIDER EQUALIZER\n   INZONE Hub, Sound Connect and most 10-band equalizers\n\n",
    ));
    s.push_str(&tableau(&dix_curseurs(courbe), l));
    s.push_str(t("\n2. SPOTIFY\n\n", "\n2. SPOTIFY\n\n"));
    s.push_str(&tableau(&curseurs_spotify(courbe), l));

    s.push_str(t(
        "\n3. ÉGALISEUR PARAMÉTRIQUE\n   Le réglage exact, pour une appli où l’on tape la fréquence, le gain et le Q\n   (SteelSeries Sonar…)\n\n",
        "\n3. PARAMETRIC EQUALIZER\n   The exact settings, for an app where you type frequency, gain and Q\n   (SteelSeries Sonar…)\n\n",
    ));
    if courbe.filtres.is_empty() {
        s.push_str(t(
            "   Aucun filtre : ce réglage est à plat.\n",
            "   No filter: these settings are flat.\n",
        ));
    }
    for f in &courbe.filtres {
        let type_filtre = match f.type_filtre {
            TypeFiltre::Cloche => t("Cloche", "Peak"),
            TypeFiltre::PlateauBas => t("Plateau bas", "Low shelf"),
            TypeFiltre::PlateauHaut => t("Plateau haut", "High shelf"),
        };
        s.push_str(&format!(
            "   {type_filtre:<13}{:>9}   {:>9}   Q {}\n",
            hertz(f.frequence_hz, l),
            format!("{} dB", signe(&format!("{:+.1}", f.gain_db), l)),
            decimales(&format!("{:.2}", f.q), l),
        ));
    }
    let preampli = signe(&format!("{:+.1}", courbe.preampli_db), l);
    s.push_str(&match l {
        Langue::Fr => format!("   Niveau général (préampli) : {preampli} dB\n"),
        Langue::En => format!("   Overall level (preamp): {preampli} dB\n"),
    });
    s
}

/// Un curseur par ligne, puis l'écart avec la vraie courbe.
fn tableau(c: &Curseurs, l: Langue) -> String {
    let mut s: String = c
        .reglages
        .iter()
        .map(|&(f, g)| {
            let gain = signe(&format!("{g:+}"), l);
            format!("   {:>9}   {gain:>4} dB\n", hertz(f, l))
        })
        .collect();
    let ecart = decimales(&format!("{:.1}", c.ecart_max_db), l);
    s.push_str(&match l {
        Langue::Fr => format!(
            "\n   Approximation : jusqu’à {ecart} dB d’écart avec ton réglage, peut-être plus si\n   \
             les curseurs de l’appli sont plus larges ou plus étroits que prévu.\n   \
             Si le son sature, baisse le volume de l’appli.\n"
        ),
        Langue::En => format!(
            "\n   Approximation: up to {ecart} dB away from your settings, maybe more if the\n   \
             app’s sliders are wider or narrower than expected.\n   \
             If the sound distorts, lower the app’s volume.\n"
        ),
    });
    s
}

/// « 125 Hz », « 2,4 kHz ».
fn hertz(f: f64, l: Langue) -> String {
    if f >= 1_000.0 {
        let khz = format!("{:.2}", f / 1_000.0);
        let khz = khz.trim_end_matches('0').trim_end_matches('.');
        format!("{} kHz", decimales(khz, l))
    } else {
        format!("{f:.0} Hz")
    }
}

fn decimales(nombre: &str, l: Langue) -> String {
    match l {
        Langue::Fr => nombre.replace('.', ","),
        Langue::En => nombre.to_string(),
    }
}

/// Un nombre signé (« +3 », « −2,5 »), sans signe s'il vaut zéro.
fn signe(nombre: &str, l: Langue) -> String {
    let nul = !nombre.contains(|c: char| ('1'..='9').contains(&c));
    let nombre = if nul { &nombre[1..] } else { nombre };
    decimales(nombre, l).replace('-', "−")
}

#[cfg(test)]
mod tests {
    use super::*;
    use retro_core::courbe_10_bandes;
    use retro_core::formats::detecter_format;

    fn courbe() -> Courbe {
        courbe_10_bandes([4.0, 0.0, -3.0, 0.0, 0.0, 0.0, 0.0, 0.0, 2.5, 0.0]).avec_preampli_auto()
    }

    #[test]
    fn la_fiche_donne_les_curseurs_et_les_filtres() {
        let f = fiche("Mon profil v2", &courbe(), Langue::Fr);
        assert!(f.contains("Mon profil v2"), "{f}");
        assert!(f.contains("       31 Hz     +4 dB\n"), "{f}");
        assert!(f.contains("      125 Hz     −3 dB\n"), "{f}");
        assert!(f.contains("       62 Hz      0 dB\n"), "{f}");
        assert!(f.contains("2,4 kHz"), "{f}");
        assert!(f.contains("+2,5 dB   Q 1,41\n"), "{f}");
    }

    #[test]
    fn en_anglais_les_nombres_ont_un_point() {
        let f = fiche("My profile v2", &courbe(), Langue::En);
        assert!(
            f.contains("2.4 kHz") && f.contains("+2.5 dB   Q 1.41"),
            "{f}"
        );
        assert!(!f.contains("à recopier"));
    }

    /// Réimportée par erreur, elle doit être refusée, pas lue à moitié.
    #[test]
    fn une_fiche_n_est_pas_un_fichier_a_importer() {
        for l in [Langue::Fr, Langue::En] {
            let f = fiche("x", &courbe(), l);
            assert_eq!(detecter_format(&f, "x à recopier.txt"), None);
        }
    }

    #[test]
    fn un_zero_n_a_pas_de_signe() {
        assert_eq!(signe("-0.0", Langue::Fr), "0,0");
        assert_eq!(signe("+0", Langue::En), "0");
        assert_eq!(signe("-10", Langue::En), "−10");
    }

    #[test]
    fn un_reglage_a_plat_le_dit() {
        assert!(fiche("x", &Courbe::default(), Langue::Fr).contains("à plat"));
    }
}
