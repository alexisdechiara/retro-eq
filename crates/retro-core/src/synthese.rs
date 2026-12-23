//! Fabrique les 14 échantillons préparés par le calcul : aucun fichier à embarquer, aucun
//! droit d'auteur, et toujours exactement le même son (le hasard part d'une graine fixe).
//!
//! Ce ne sont pas des enregistrements : une voix ou une guitare calculée reste reconnaissable
//! sans être réaliste. Ce qui compte pour un duel est que chaque son porte surtout dans la
//! zone qu'il fait travailler, ce que les tests vérifient.

use crate::son::Echantillon;
use std::f32::consts::{PI, TAU};

/// Fréquence des échantillons fabriqués.
pub const FREQUENCE: u32 = 48_000;
/// Durée de chaque échantillon, joué en boucle.
pub const DUREE_MS: u64 = 10_000;

const FE: f32 = FREQUENCE as f32;
const N: usize = (DUREE_MS as usize / 1000) * FREQUENCE as usize;
/// Niveau efficace visé (−20 dBFS) : la marge qu'il faut pour monter une zone sans saturer.
const NIVEAU: f32 = 0.1;
/// Sommet à ne pas dépasser.
const SOMMET: f32 = 0.6;

/// Le son de `echantillon`, mono, dans [-1, 1]. Environ un dixième de seconde de calcul.
pub fn fabriquer(echantillon: Echantillon) -> Vec<f32> {
    use Echantillon as E;
    let brut = match echantillon {
        E::NappeGrave => nappe_grave(),
        E::ExplosionAuLoin => explosions(),
        E::GrosseCaisseEtBasse => grosse_caisse_et_basse(),
        E::MoteurDeVehicule => moteur(),
        E::VoixGrave => voix(&PHRASE, 95.0, 0.92, 700.0, 0.0),
        E::Violoncelle => violoncelle(),
        E::GuitareAcoustique => guitare(),
        E::VoixParlee => voix(&PHRASE, 135.0, 1.0, 4_500.0, 1.5),
        E::VoixDeFemme => voix(&PHRASE, 215.0, 1.17, 9_000.0, 5.0),
        E::PasSurGravier => pas_sur_gravier(),
        E::CharlestonEtCymbales => charleston(),
        E::Sifflantes => sifflantes(),
        E::PluieFine => pluie(),
        E::TriangleEtClochettes => triangle(),
    };
    normaliser(brut)
}

fn normaliser(mut s: Vec<f32>) -> Vec<f32> {
    let puissance = s.iter().map(|x| x * x).sum::<f32>() / s.len() as f32;
    let sommet = s.iter().fold(0f32, |m, x| m.max(x.abs()));
    if sommet > 0.0 {
        let gain = (NIVEAU / puissance.sqrt()).min(SOMMET / sommet);
        s.iter_mut().for_each(|x| *x *= gain);
    }
    s
}

// ---------------------------------------------------------------- Briques

/// Bruit blanc dans [-1, 1], reproductible.
struct Bruit(u32);

impl Bruit {
    fn suivant(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
}

/// Filtre du second ordre dont la fréquence peut bouger à chaque échantillon sans claquer
/// (« filtre à variable d'état »). Il rend d'un coup le passe-bas et le passe-bande ; le
/// passe-haut est ce qui reste.
#[derive(Default, Clone, Copy)]
struct Filtre {
    a: f32,
    b: f32,
}

struct Bandes {
    bas: f32,
    milieu: f32,
    haut: f32,
}

impl Filtre {
    /// `q` : plus il est grand, plus le passe-bande est étroit (gain 1 au centre).
    fn traiter(&mut self, x: f32, hz: f32, q: f32) -> Bandes {
        let g = (PI * (hz / FE).min(0.49)).tan();
        let k = 1.0 / q;
        let a1 = 1.0 / (1.0 + g * (g + k));
        let v3 = x - self.b;
        let v1 = a1 * (self.a + g * v3);
        let v2 = self.b + g * v1;
        self.a = 2.0 * v1 - self.a;
        self.b = 2.0 * v2 - self.b;
        Bandes {
            bas: v2,
            milieu: k * v1,
            haut: x - k * v1 - v2,
        }
    }
}

/// Oscillateur en dents de scie, adouci au point de retour pour ne pas siffler (« polyBLEP »).
#[derive(Default)]
struct Scie(f32);

impl Scie {
    fn suivant(&mut self, hz: f32) -> f32 {
        let pas = hz / FE;
        self.0 = (self.0 + pas).fract();
        let p = self.0;
        let retouche = if p < pas {
            let t = p / pas;
            2.0 * t - t * t - 1.0
        } else if p > 1.0 - pas {
            let t = (p - 1.0) / pas;
            t * t + 2.0 * t + 1.0
        } else {
            0.0
        };
        2.0 * p - 1.0 - retouche
    }
}

fn secondes(i: usize) -> f32 {
    i as f32 / FE
}

/// Montée en `attaque` secondes puis extinction douce, `t` secondes après le début de la note.
fn percussion(t: f32, attaque: f32, extinction: f32) -> f32 {
    if t < 0.0 {
        0.0
    } else {
        (t / attaque).min(1.0) * (-t / extinction).exp()
    }
}

/// Note tenue de `duree` secondes, avec montée et descente en `bord` secondes.
fn tenue(t: f32, duree: f32, bord: f32) -> f32 {
    let x = (t.min(duree - t) / bord).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Fait un signal en calculant chaque échantillon à partir du temps (s).
fn signal(mut f: impl FnMut(f32) -> f32) -> Vec<f32> {
    (0..N).map(|i| f(secondes(i))).collect()
}

/// Glisse de `de` à `vers`, `x` allant de 0 à 1.
fn melange(de: f32, vers: f32, x: f32) -> f32 {
    de + (vers - de) * x.clamp(0.0, 1.0)
}

// ---------------------------------------------------------------- Les sons

fn nappe_grave() -> Vec<f32> {
    // Deux accords de cinq secondes ; dans chacun, des scies un peu désaccordées qui battent.
    let mut scies: [Scie; 4] = Default::default();
    let mut filtres = [Filtre::default(); 2];
    signal(|t| {
        let (note, base) = if t < 5.0 { (t, 36.7) } else { (t - 5.0, 41.2) };
        let hz = [base, base * 1.006, base * 1.5, base * 2.003];
        let somme: f32 = scies
            .iter_mut()
            .zip(hz)
            .zip([1.0, 1.0, 0.5, 0.25])
            .map(|((s, hz), gain)| gain * s.suivant(hz))
            .sum();
        let ouverture = 75.0 + 45.0 * (TAU * t / 5.0).sin().abs();
        let x = filtres[0].traiter(somme, ouverture, 0.7).bas;
        let grain = 0.06 * filtres[1].traiter(somme, 900.0, 0.7).bas;
        (x + grain) * tenue(note, 5.0, 0.6)
    })
}

fn explosions() -> Vec<f32> {
    let mut bruit = Bruit(11);
    let mut filtres = [Filtre::default(); 3];
    let mut phase = 0.0;
    signal(|t| {
        // Trois explosions, de force différente.
        let (depuis, force) = [(0.1, 1.0), (3.9, 0.7), (6.6, 0.9)]
            .into_iter()
            .rev()
            .find(|(debut, _)| t >= *debut)
            .map_or((-1.0, 0.0), |(debut, force)| (t - debut, force));
        let env = force * percussion(depuis, 0.03, 0.75);
        let b = bruit.suivant();
        let coupure = 40.0 + 240.0 * (-depuis.max(0.0) / 0.25).exp();
        let x = filtres[0].traiter(b, coupure, 0.8).bas;
        let souffle = 14.0 * filtres[1].traiter(x, coupure, 0.8).bas;
        let debris = 0.05 * filtres[2].traiter(b, 700.0, 0.6).milieu;
        phase += TAU * (30.0 + 28.0 * (-depuis.max(0.0) / 0.3).exp()) / FE;
        env * (souffle + 1.1 * phase.sin() + debris)
    })
}

fn grosse_caisse_et_basse() -> Vec<f32> {
    // 96 à la minute : 16 temps font exactement 10 s.
    const TEMPS: f32 = 0.625;
    const NOTES: [f32; 8] = [82.4, 82.4, 98.0, 82.4, 110.0, 98.0, 73.4, 77.8];
    let mut bruit = Bruit(5);
    let mut scie = Scie::default();
    let mut filtre = Filtre::default();
    let mut clic = Filtre::default();
    let mut phase = 0.0;
    signal(|t| {
        let depuis = t % TEMPS;
        if depuis < 1.5 / FE {
            phase = 0.0;
        }
        phase += TAU * (52.0 + 130.0 * (-depuis / 0.035).exp()) / FE;
        let caisse = 1.5 * phase.sin() * percussion(depuis, 0.002, 0.13);
        let attaque =
            clic.traiter(bruit.suivant(), 2_500.0, 1.0).milieu * percussion(depuis, 0.001, 0.008);
        // La basse joue entre les coups, en croches.
        let croche = (t / (TEMPS / 2.0)) as usize;
        let dans_note = t % (TEMPS / 2.0);
        let hz = NOTES[(croche / 4) % NOTES.len()] * if croche % 4 == 3 { 1.5 } else { 1.0 };
        let env = percussion(dans_note, 0.006, 0.35) * tenue(dans_note, TEMPS / 2.0, 0.012);
        let basse = filtre
            .traiter(
                scie.suivant(hz),
                190.0 + 500.0 * (-dans_note / 0.06).exp(),
                1.1,
            )
            .bas;
        caisse + 0.35 * attaque + 0.85 * basse * env
    })
}

fn moteur() -> Vec<f32> {
    let mut bruit = Bruit(17);
    let mut scies: [Scie; 3] = Default::default();
    let mut filtres = [Filtre::default(); 3];
    signal(|t| {
        // Le régime monte et redescend deux fois, et finit où il a commencé.
        let regime = 0.5 - 0.5 * (TAU * t / 5.0).cos();
        let hz = melange(62.0, 118.0, regime);
        let tremble = 1.0 + 0.25 * (TAU * hz / 4.0 * t.fract()).sin();
        let somme = scies[0].suivant(hz)
            + 0.6 * scies[1].suivant(hz * 1.503)
            + 0.4 * scies[2].suivant(hz * 2.01);
        let corps = filtres[0]
            .traiter(somme * tremble, 170.0 + 120.0 * regime, 1.0)
            .bas;
        let echappement = filtres[1].traiter(bruit.suivant(), 160.0, 0.8).milieu;
        let mecanique = 0.05 * filtres[2].traiter(somme, 900.0, 0.8).milieu;
        (corps + 1.6 * echappement + mecanique) * melange(0.7, 1.0, regime)
    })
}

fn violoncelle() -> Vec<f32> {
    const NOTES: [(f32, f32); 5] = [
        (130.8, 2.4),
        (155.6, 1.6),
        (196.0, 2.4),
        (174.6, 1.6),
        (146.8, 2.0),
    ];
    // Les résonances du bois, qui font le timbre plus que la corde.
    const CAISSE: [(f32, f32, f32); 4] = [
        (225.0, 3.0, 0.8),
        (310.0, 3.0, 1.3),
        (430.0, 4.0, 1.2),
        (1_300.0, 2.0, 0.25),
    ];
    let mut bruit = Bruit(23);
    let mut scie = Scie::default();
    let mut filtres = [Filtre::default(); 5];
    signal(|t| {
        let mut debut = 0.0;
        let mut note = (NOTES[0], 0.0);
        for n in NOTES {
            if t >= debut {
                note = (n, t - debut);
            }
            debut += n.1;
        }
        let ((hz, duree), dans_note) = note;
        // Le vibrato n'arrive qu'une fois la note installée.
        let vibrato = 0.006 * (dans_note - 0.3).clamp(0.0, 1.0) * (TAU * 5.4 * t).sin();
        let archet = scie.suivant(hz * (1.0 + vibrato)) + 0.05 * bruit.suivant();
        let corde = filtres[4].traiter(archet, 1_900.0, 0.7).bas;
        let caisse: f32 = CAISSE
            .iter()
            .zip(&mut filtres)
            .map(|(&(f, q, gain), filtre)| gain * filtre.traiter(corde, f, q).milieu)
            .sum();
        (caisse + 0.12 * corde) * tenue(dans_note, duree, 0.16)
    })
}

/// Corde pincée (« Karplus-Strong ») : un petit bruit qui tourne dans une ligne à retard et
/// s'adoucit à chaque tour, comme une vraie corde perd ses aigus en premier.
fn corde_pincee(sortie: &mut [f32], debut: f32, hz: f32, force: f32, bruit: &mut Bruit) {
    let periode = FE / hz - 0.5;
    let n = periode as usize;
    let reste = periode.fract();
    let mut doux = 0.0;
    let mut ligne: Vec<f32> = (0..=n)
        .map(|_| {
            doux += 0.45 * (bruit.suivant() - doux);
            doux * force
        })
        .collect();
    let mut i = 0;
    let depart = (debut * FE) as usize;
    let mut precedent = 0.0;
    // La queue de la note rejoint le début du son : la boucle ne coupe aucune corde.
    for k in 0..(3.2 * FE) as usize {
        let suivant = (i + 1) % ligne.len();
        let lu = ligne[i] * (1.0 - reste) + ligne[suivant] * reste;
        sortie[(depart + k) % N] += lu;
        ligne[i] = 0.9975 * (0.55 * lu + 0.45 * precedent);
        precedent = lu;
        i = suivant;
    }
}

fn guitare() -> Vec<f32> {
    const ACCORDS: [[f32; 4]; 4] = [
        [196.0, 293.7, 392.0, 493.9],
        [164.8, 329.6, 392.0, 587.3],
        [220.0, 329.6, 440.0, 523.3],
        [146.8, 293.7, 440.0, 587.3],
    ];
    let mut bruit = Bruit(31);
    let mut s = vec![0.0; N];
    for (mesure, accord) in ACCORDS.iter().enumerate() {
        // Huit notes par accord de 2,5 s, en arpège qui monte puis redescend.
        for (k, corde) in [0, 1, 2, 3, 2, 1, 3, 2].into_iter().enumerate() {
            let debut = 2.5 * mesure as f32 + 0.3125 * k as f32;
            let force = if k == 0 { 1.0 } else { 0.8 };
            corde_pincee(&mut s, debut, accord[corde], force, &mut bruit);
        }
    }
    let mut corps = [Filtre::default(); 3];
    for x in &mut s {
        let sec = corps[2].traiter(*x, 260.0, 0.7);
        *x = 0.35 * sec.bas
            + sec.haut
            + 1.1 * corps[0].traiter(*x, 700.0, 1.2).milieu
            + 0.8 * corps[1].traiter(*x, 1_300.0, 1.4).milieu;
    }
    s
}

/// Un morceau de parole : durée (s), les trois résonances de la bouche (Hz), part de voix et
/// part de souffle. Les résonances font la voyelle, quelle que soit la hauteur de la voix.
struct Phoneme {
    duree: f32,
    bouche: [f32; 3],
    voix: f32,
    souffle: f32,
}

const fn ph(duree: f32, bouche: [f32; 3], voix: f32, souffle: f32) -> Phoneme {
    Phoneme {
        duree,
        bouche,
        voix,
        souffle,
    }
}

const A: [f32; 3] = [720.0, 1_300.0, 2_550.0];
const E: [f32; 3] = [400.0, 2_050.0, 2_700.0];
const I: [f32; 3] = [280.0, 2_250.0, 3_050.0];
const O: [f32; 3] = [430.0, 900.0, 2_500.0];
const OU: [f32; 3] = [310.0, 790.0, 2_300.0];
const U: [f32; 3] = [290.0, 1_850.0, 2_350.0];
const AN: [f32; 3] = [600.0, 980.0, 2_600.0];
const IN: [f32; 3] = [600.0, 1_500.0, 2_600.0];
const S: [f32; 3] = [300.0, 5_500.0, 7_500.0];
const CH: [f32; 3] = [300.0, 2_700.0, 4_300.0];
const N_: [f32; 3] = [270.0, 1_500.0, 2_400.0];

/// À peu près « Bonjour, tu m'entends bien ? Oui, on y va, c'est par ici, à gauche. »
const PHRASE: [Phoneme; 36] = [
    ph(0.05, O, 0.15, 0.0),
    ph(0.20, AN, 1.0, 0.0),
    ph(0.10, CH, 0.5, 0.35),
    ph(0.24, OU, 1.0, 0.0),
    ph(0.10, A, 0.45, 0.05),
    ph(0.28, A, 0.0, 0.0),
    ph(0.04, S, 0.0, 0.5),
    ph(0.14, U, 0.9, 0.0),
    ph(0.08, N_, 0.6, 0.0),
    ph(0.22, AN, 1.0, 0.0),
    ph(0.05, S, 0.0, 0.4),
    ph(0.26, AN, 1.0, 0.0),
    ph(0.06, O, 0.15, 0.0),
    ph(0.08, I, 0.8, 0.0),
    ph(0.34, IN, 1.0, 0.0),
    ph(0.80, IN, 0.0, 0.0),
    ph(0.10, OU, 0.9, 0.0),
    ph(0.30, I, 1.0, 0.0),
    ph(0.40, I, 0.0, 0.0),
    ph(0.18, O, 0.9, 0.0),
    ph(0.08, N_, 0.6, 0.0),
    ph(0.16, I, 0.9, 0.0),
    ph(0.08, A, 0.4, 0.15),
    ph(0.36, A, 1.0, 0.0),
    ph(0.70, A, 0.0, 0.0),
    ph(0.13, S, 0.0, 0.7),
    ph(0.20, E, 1.0, 0.0),
    ph(0.05, A, 0.0, 0.2),
    ph(0.24, A, 1.0, 0.0),
    ph(0.18, I, 0.9, 0.0),
    ph(0.13, S, 0.0, 0.7),
    ph(0.36, I, 1.0, 0.0),
    ph(0.24, A, 0.9, 0.0),
    ph(0.05, O, 0.2, 0.1),
    ph(0.32, O, 1.0, 0.0),
    ph(0.26, CH, 0.0, 0.7),
];

/// Voix calculée : une source (les cordes vocales, à `hauteur` Hz) passée dans les résonances
/// de la bouche. `taille` étire les résonances (une bouche plus petite sonne plus haut) ;
/// `clarte` (Hz) est la fréquence au-delà de laquelle la voix s'assombrit ; `presence`
/// renforce les consonnes et le haut des voyelles, comme un micro tenu de près.
fn voix(phrase: &[Phoneme], hauteur: f32, taille: f32, clarte: f32, presence: f32) -> Vec<f32> {
    let total: f32 = phrase.iter().map(|p| p.duree).sum();
    let mut bruit = Bruit(41);
    let mut scie = Scie::default();
    let mut filtres = [Filtre::default(); 3];
    let mut souffles = [Filtre::default(); 2];
    let mut finition = [Filtre::default(); 3];
    let mut bouche = A;
    let (mut force, mut souffle) = (0.0, 0.0);
    // La bouche met quelques centièmes de seconde à passer d'une position à l'autre.
    let vitesse = 1.0 / (0.022 * FE);
    signal(|t| {
        let mut reste = t;
        let p = phrase
            .iter()
            .find(|p| {
                let dedans = reste < p.duree;
                if !dedans {
                    reste -= p.duree;
                }
                dedans
            })
            .filter(|_| t < total);
        let (cible, v, s) = p.map_or((bouche, 0.0, 0.0), |p| (p.bouche, p.voix, p.souffle));
        for (b, c) in bouche.iter_mut().zip(cible) {
            *b += (c - *b) * vitesse;
        }
        force += (v - force) * vitesse;
        souffle += (s - souffle) * vitesse * 1.5;
        // La mélodie descend doucement et remonte à chaque groupe de mots.
        let melodie = 1.0 + 0.10 * (TAU * t / 2.5).sin() + 0.02 * (TAU * 5.1 * t).sin();
        let b = bruit.suivant();
        let source = scie.suivant(hauteur * melodie) + 0.04 * b;
        let resonances: f32 = filtres
            .iter_mut()
            .zip(bouche)
            .zip([(5.0, 1.0), (9.0, 0.8), (11.0, 0.55)])
            .map(|((f, hz), (q, gain))| gain * f.traiter(source, hz * taille, q).milieu)
            .sum();
        let chuinte = souffles[0].traiter(b, bouche[1] * taille, 2.0).milieu
            + souffles[1].traiter(b, bouche[2] * taille, 2.0).milieu;
        let x = force * (resonances + 0.10 * source) + 0.55 * souffle * chuinte;
        let x = x + presence * finition[2].traiter(x, 1_100.0 * taille * taille, 0.7).haut;
        let sombre = finition[0].traiter(x, clarte, 0.7).bas;
        // Aucun micro de voix ne garde ce qui est sous la voix elle-même.
        finition[1].traiter(sombre, 0.7 * hauteur, 0.7).haut
    })
}

fn pas_sur_gravier() -> Vec<f32> {
    let mut bruit = Bruit(53);
    let mut filtres = [Filtre::default(); 3];
    let mut grain = 0.0f32;
    signal(|t| {
        // Deux pas par seconde ; chacun pose le talon puis la pointe.
        let depuis = t % 0.5;
        let force = if ((t / 0.5) as usize).is_multiple_of(2) {
            1.0
        } else {
            0.75
        };
        let env = force
            * (percussion(depuis - 0.02, 0.008, 0.045)
                + 0.8 * percussion(depuis - 0.12, 0.02, 0.06));
        // Des cailloux qui roulent : des grains au hasard plutôt qu'un souffle continu.
        if bruit.suivant() > 0.988 {
            grain = 1.0;
        }
        grain *= 0.988;
        let b = bruit.suivant();
        let cailloux = filtres[0].traiter(b * grain, 3_200.0, 0.9).milieu;
        let crisse = filtres[1].traiter(b, 4_300.0, 1.2).milieu;
        let sol = filtres[2].traiter(b, 180.0, 0.8).milieu;
        env * (cailloux + 0.25 * crisse + 0.25 * sol)
    })
}

fn charleston() -> Vec<f32> {
    // Six carrés sans rapport simple entre eux : c'est ce mélange qui sonne « métal ».
    const METAL: [f32; 6] = [2_051.0, 3_037.0, 3_691.0, 5_223.0, 5_407.0, 7_993.0];
    let mut bruit = Bruit(61);
    let mut scies: [Scie; 6] = Default::default();
    let mut filtres = [Filtre::default(); 3];
    signal(|t| {
        let metal: f32 = scies
            .iter_mut()
            .zip(METAL)
            .map(|(s, hz)| s.suivant(hz))
            .sum::<f32>()
            / 6.0;
        let croche = t % 0.3125;
        let ouvert = (t / 0.3125) as usize % 4 == 3;
        let ferme = percussion(croche, 0.001, if ouvert { 0.14 } else { 0.035 });
        // Une cymbale frappée toutes les cinq secondes, qui s'éteint lentement.
        let crash = percussion(t % 5.0, 0.003, 1.1);
        let b = bruit.suivant();
        let x = (0.8 * b + 1.2 * metal) * ferme + (0.55 * b + 0.5 * metal) * crash;
        let y = filtres[0].traiter(x, 5_200.0, 0.8).haut;
        let z = filtres[1].traiter(y, 5_000.0, 0.8).haut;
        filtres[2].traiter(z, 10_500.0, 0.7).bas
    })
}

fn sifflantes() -> Vec<f32> {
    // « Si ces six saucissons-ci sont chauds… » : la même voix, où les sifflantes dominent.
    const VOYELLES: [[f32; 3]; 8] = [I, E, I, O, I, O, A, OU];
    let phrase: Vec<Phoneme> = (0..24)
        .flat_map(|k| {
            let chuintante = k % 6 == 5;
            let silence = if k % 8 == 7 { 0.45 } else { 0.03 };
            [
                ph(0.17, if chuintante { CH } else { S }, 0.0, 1.0),
                ph(0.15, VOYELLES[k % 8], 0.32, 0.0),
                ph(silence, VOYELLES[k % 8], 0.0, 0.0),
            ]
        })
        .collect();
    voix(&phrase, 165.0, 1.1, 14_000.0, 1.0)
}

fn pluie() -> Vec<f32> {
    let mut bruit = Bruit(71);
    let mut filtres = [Filtre::default(); 4];
    let mut goutte = [0f32; 2];
    signal(|t| {
        // Un rideau de pluie, et par-dessus des gouttes proches tirées au hasard.
        for (g, seuil) in goutte.iter_mut().zip([0.9985, 0.9997]) {
            if bruit.suivant() > seuil {
                *g = 0.4 + 0.6 * bruit.suivant().abs();
            }
            *g *= 0.991;
        }
        let b = bruit.suivant();
        let rideau = filtres[0].traiter(b, 9_000.0, 0.6).haut;
        let fines = filtres[1].traiter(b * goutte[0], 11_500.0, 1.0).milieu;
        let grosses = filtres[2].traiter(b * goutte[1], 4_500.0, 1.5).milieu;
        let fond = filtres[3].traiter(b, 1_200.0, 0.6).milieu;
        let rafale = 1.0 + 0.15 * (TAU * t / 5.0).sin();
        rafale * (0.35 * rideau + 1.2 * fines + 0.7 * grosses + 0.03 * fond)
    })
}

fn triangle() -> Vec<f32> {
    // Partiels d'un triangle puis de clochettes : (Hz, gain, extinction en s).
    const TRIANGLE: [(f32, f32, f32); 6] = [
        (3_970.0, 0.35, 1.3),
        (6_730.0, 0.45, 1.1),
        (10_150.0, 0.8, 1.0),
        (12_400.0, 0.8, 0.8),
        (14_900.0, 0.6, 0.6),
        (17_200.0, 0.4, 0.5),
    ];
    const CLOCHETTE: [(f32, f32, f32); 4] = [
        (1.0, 0.30, 0.5),
        (2.76, 0.8, 0.35),
        (3.9, 0.6, 0.25),
        (5.4, 0.35, 0.15),
    ];
    const COUPS: [(f32, Option<f32>); 9] = [
        (0.0, None),
        (1.25, Some(4_186.0)),
        (1.7, Some(3_520.0)),
        (2.5, None),
        (3.75, Some(4_699.0)),
        (5.0, None),
        (6.25, Some(3_951.0)),
        (6.7, Some(4_186.0)),
        (7.5, None),
    ];
    let mut s = vec![0.0; N];
    for (debut, clochette) in COUPS {
        let partiels: Vec<(f32, f32, f32)> = match clochette {
            Some(hz) => CLOCHETTE
                .iter()
                .map(|&(rapport, gain, e)| (hz * rapport, 0.7 * gain, e))
                .collect(),
            None => TRIANGLE.to_vec(),
        };
        let depart = (debut * FE) as usize;
        for (hz, gain, extinction) in partiels.into_iter().filter(|p| p.0 < 20_000.0) {
            // Tourner un point sur un cercle évite de calculer un sinus par échantillon.
            let (sin, cos) = (TAU * hz / FE).sin_cos();
            let (mut x, mut y) = (1.0f32, 0.0f32);
            for k in 0..(4.0 * FE) as usize {
                let env = percussion(secondes(k), 0.0008, extinction);
                s[(depart + k) % N] += gain * env * y;
                (x, y) = (x * cos - y * sin, x * sin + y * cos);
            }
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::zone::Zone;
    use retro_dsp::analyse::Analyseur;

    /// Puissance moyenne par zone (dB), chaque zone rapportée à sa largeur en octaves : un
    /// bruit rose donne la même valeur partout.
    fn puissances(s: &[f32]) -> [f32; 7] {
        let mut analyseur = Analyseur::new(16_384, FE);
        let mut p = [0f32; 7];
        for bloc in s.as_chunks::<16_384>().0 {
            for (i, db) in analyseur.spectre(bloc).into_iter().enumerate() {
                let f = f64::from(analyseur.frequence_bin(i));
                let zone = Zone::TOUTES.iter().position(|z| {
                    let (bas, haut) = z.bornes_hz();
                    (bas..haut).contains(&f)
                });
                if let Some(z) = zone {
                    p[z] += 10f32.powf(db / 10.0);
                }
            }
        }
        std::array::from_fn(|z| {
            let (bas, haut) = Zone::TOUTES[z].bornes_hz();
            10.0 * (p[z] / (haut / bas).log2() as f32).log10()
        })
    }

    #[test]
    fn chaque_echantillon_porte_dans_sa_zone_sans_saturer() {
        for e in Echantillon::TOUS {
            let s = fabriquer(e);
            assert_eq!(s.len(), N, "{e:?}");
            assert!(s.iter().all(|x| x.abs() <= SOMMET + 1e-3), "{e:?}");
            let efficace = (s.iter().map(|x| x * x).sum::<f32>() / N as f32).sqrt();
            assert!(efficace > 0.03, "{e:?} : {efficace}");
            let p = puissances(&s);
            let max = p.iter().copied().fold(f32::MIN, f32::max);
            // Une voix ou des pas débordent forcément sur les zones voisines.
            assert!(p[e.zone().index()] > max - 6.0, "{e:?} : {p:?}");
        }
    }

    #[test]
    fn un_echantillon_est_toujours_le_meme() {
        let e = Echantillon::PasSurGravier;
        assert!(fabriquer(e) == fabriquer(e));
    }
}
