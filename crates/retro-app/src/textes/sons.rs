//! Les textes des tests qui apportent leur propre son.

use super::choisir;
use retro_core::{Echantillon, Langue};

/// Le nom d'un échantillon préparé.
pub fn nom(e: Echantillon, l: Langue) -> &'static str {
    let (fr, en) = match e {
        Echantillon::NappeGrave => ("Nappe de synthé grave", "Deep synth pad"),
        Echantillon::ExplosionAuLoin => ("Explosion au loin", "Distant explosion"),
        Echantillon::GrosseCaisseEtBasse => ("Grosse caisse et basse", "Kick drum and bass"),
        Echantillon::MoteurDeVehicule => ("Moteur de véhicule", "Vehicle engine"),
        Echantillon::VoixGrave => ("Voix d’homme grave", "Deep male voice"),
        Echantillon::Violoncelle => ("Violoncelle", "Cello"),
        Echantillon::GuitareAcoustique => ("Guitare acoustique", "Acoustic guitar"),
        Echantillon::VoixParlee => ("Voix parlée", "Spoken voice"),
        Echantillon::VoixDeFemme => ("Voix de femme", "Female voice"),
        Echantillon::PasSurGravier => ("Pas sur du gravier", "Footsteps on gravel"),
        Echantillon::CharlestonEtCymbales => ("Charleston et cymbales", "Hi-hat and cymbals"),
        Echantillon::Sifflantes => ("Sifflantes « s » et « ch »", "Hissing “s” and “sh”"),
        Echantillon::PluieFine => ("Pluie fine", "Light rain"),
        Echantillon::TriangleEtClochettes => ("Triangle et clochettes", "Triangle and bells"),
    };
    choisir(l, fr, en)
}

/// Ce qu'il faut écouter dans cet échantillon.
pub fn a_ecouter(e: Echantillon, l: Langue) -> &'static str {
    let (fr, en) = match e {
        Echantillon::NappeGrave => (
            "La note la plus basse doit rester tenue, sans faire « bourdonner » tout le casque.",
            "The lowest note should hold steady without making the whole headset hum.",
        ),
        Echantillon::ExplosionAuLoin => (
            "Le souffle de l’explosion se sent, puis s’arrête net au lieu de traîner.",
            "You feel the blast, then it stops cleanly instead of lingering.",
        ),
        Echantillon::GrosseCaisseEtBasse => (
            "Chaque coup de grosse caisse reste distinct de la basse, sans « boum » qui traîne.",
            "Each kick stays separate from the bass, with no lingering boom.",
        ),
        Echantillon::MoteurDeVehicule => (
            "Le régime du moteur est lisible, sans masquer le reste.",
            "You can follow the engine speed without it covering everything else.",
        ),
        Echantillon::VoixGrave => (
            "De la chaleur dans la voix, sans effet « parle dans un carton ».",
            "Warmth in the voice, without sounding like it comes from a box.",
        ),
        Echantillon::Violoncelle => (
            "Le bas des notes tenues est rond, pas étouffé ni boueux.",
            "The low end of held notes is round, not muffled or muddy.",
        ),
        Echantillon::GuitareAcoustique => (
            "Le corps de la guitare sonne bois, pas nasillard.",
            "The body of the guitar sounds like wood, not nasal.",
        ),
        Echantillon::VoixParlee => (
            "La voix paraît naturelle, comme si la personne était devant toi.",
            "The voice sounds natural, as if the person were in front of you.",
        ),
        Echantillon::VoixDeFemme => (
            "La voix ressort sans effort, sans devenir criarde.",
            "The voice comes through effortlessly without turning shrill.",
        ),
        Echantillon::PasSurGravier => (
            "Chaque pas se détache, sans agressivité.",
            "Each footstep stands out without sounding harsh.",
        ),
        Echantillon::CharlestonEtCymbales => (
            "Des cymbales nettes et détaillées, jamais perçantes.",
            "Clean, detailed cymbals that are never piercing.",
        ),
        Echantillon::Sifflantes => (
            "Les « s » sont présents mais ne sifflent pas.",
            "The “s” sounds are there but don’t whistle.",
        ),
        Echantillon::PluieFine => (
            "Tu entends l’espace autour des gouttes, sans grésillement.",
            "You hear the space around the drops, without crackling.",
        ),
        Echantillon::TriangleEtClochettes => (
            "Les tintements brillent et s’éteignent lentement, sans piquer.",
            "The chimes sparkle and fade slowly, without stinging.",
        ),
    };
    choisir(l, fr, en)
}

/// « 1:07 ».
pub fn minutage(ms: u64) -> String {
    let s = ms / 1000;
    format!("{}:{:02}", s / 60, s % 60)
}

/// « Boucle 1:14 → 2:10 · 56 s ».
pub fn boucle(debut_ms: u64, fin_ms: u64, l: Langue) -> String {
    format!(
        "{} {} → {} · {} s",
        choisir(l, "Boucle", "Loop"),
        minutage(debut_ms),
        minutage(fin_ms),
        (fin_ms - debut_ms + 500) / 1000
    )
}

pub fn chargement(nom: &str, l: Langue) -> String {
    match l {
        Langue::Fr => format!("« {nom} » se charge : reprends le test dans un instant."),
        Langue::En => format!("“{nom}” is loading: resume the test in a moment."),
    }
}

pub fn illisible(nom: &str, trop_long: bool, l: Langue) -> String {
    match (trop_long, l) {
        (true, Langue::Fr) => {
            format!("« {nom} » dure plus de 15 minutes : choisis un morceau plus court.")
        }
        (true, Langue::En) => format!("“{nom}” is longer than 15 minutes: pick a shorter track."),
        (false, Langue::Fr) => {
            format!("Impossible de lire « {nom} ». Essaie un fichier MP3, M4A, FLAC ou WAV.")
        }
        (false, Langue::En) => format!("Can’t read “{nom}”. Try an MP3, M4A, FLAC or WAV file."),
    }
}

/// Le nom du filtre de la boîte « Ouvrir ».
#[cfg(windows)]
pub fn filtre(l: Langue) -> &'static str {
    choisir(l, "Fichiers audio", "Audio files")
}

pub fn aucun_morceau(l: Langue) -> &'static str {
    choisir(l, "Aucun morceau choisi", "No track picked yet")
}

pub fn source_parcours(l: Langue) -> &'static str {
    choisir(
        l,
        "Sept sons préparés, un par zone",
        "Seven prepared sounds, one per zone",
    )
}
