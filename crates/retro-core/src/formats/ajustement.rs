//! Approcher une courbe par des cloches à fréquences et Q fixes, plus un préampli, au sens des
//! moindres carrés. Sert à lire une courbe `GraphicEQ:` ([`super::wavelet`]) et à calculer
//! les curseurs à recopier ([`super::fiche`]).

use super::{GAIN_MAX_DB, PREAMPLI_MAX_DB};
use retro_dsp::{frequences_log, Filtre, TypeFiltre};

/// Nombre de fréquences, de 20 Hz à 20 kHz en échelle logarithmique, sur lesquelles les
/// cloches sont ajustées à la cible (24 par octave).
const POINTS_D_AJUSTEMENT: usize = 240;

/// Itérations de Gauss-Newton : la réponse d'une cloche en dB n'est pas tout à fait
/// proportionnelle à son gain, quelques corrections suffisent à converger.
const ITERATIONS: usize = 8;

/// Le résultat d'un ajustement : un gain par cloche, et le préampli.
pub(super) struct Ajustement {
    pub gains_db: Vec<f64>,
    pub preampli_db: f64,
}

/// La cloche d'un curseur.
pub(super) fn cloche(frequence_hz: f64, gain_db: f64, q: f64) -> Filtre {
    Filtre {
        type_filtre: TypeFiltre::Cloche,
        frequence_hz,
        gain_db,
        q,
    }
}

/// Les gains des cloches `bandes_hz` (toutes de même `q`), plus un préampli, qui approchent le
/// mieux `cible` de 20 Hz à 20 kHz.
pub(super) fn ajuster_cloches(cible: &dyn Fn(f64) -> f64, bandes_hz: &[f64], q: f64) -> Ajustement {
    let nb = bandes_hz.len();
    let n = nb + 1; // les gains, puis le préampli
    let grille = frequences_log(POINTS_D_AJUSTEMENT);
    let voulu: Vec<f64> = grille.iter().map(|&f| cible(f)).collect();
    let bande = |i: usize, gain_db: f64, f: f64| cloche(bandes_hz[i], gain_db, q).gain_db_a(f);
    let modele = |x: &[f64], f: f64| x[nb] + (0..nb).map(|i| bande(i, x[i], f)).sum::<f64>();

    let mut x = vec![0.0; n];
    for _ in 0..ITERATIONS {
        // Jacobienne : dérivée de chaque point par rapport à chaque gain (différence
        // centrée), et 1 pour le préampli.
        let pas = 0.01;
        let mut jtj = vec![vec![0.0; n]; n];
        let mut jtr = vec![0.0; n];
        for (&f, &v) in grille.iter().zip(&voulu) {
            let mut ligne = vec![1.0; n];
            for (i, d) in ligne.iter_mut().take(nb).enumerate() {
                *d = (bande(i, x[i] + pas, f) - bande(i, x[i] - pas, f)) / (2.0 * pas);
            }
            let r = v - modele(&x, f);
            for a in 0..n {
                jtr[a] += ligne[a] * r;
                for b in 0..n {
                    jtj[a][b] += ligne[a] * ligne[b];
                }
            }
        }
        // Un léger amortissement garde le système inversible même pour une cible plate.
        for (a, ligne) in jtj.iter_mut().enumerate() {
            ligne[a] += 1e-9;
        }
        let Some(delta) = resoudre(jtj, jtr) else {
            break;
        };
        for (xi, di) in x.iter_mut().zip(delta) {
            *xi += di;
        }
        for g in x.iter_mut().take(nb) {
            *g = g.clamp(-GAIN_MAX_DB, GAIN_MAX_DB);
        }
        x[nb] = x[nb].clamp(-PREAMPLI_MAX_DB, PREAMPLI_MAX_DB);
    }
    let preampli_db = x.pop().unwrap_or(0.0);
    Ajustement {
        gains_db: x,
        preampli_db,
    }
}

/// Résout `a · x = b` par élimination de Gauss avec pivot partiel. `None` si le système est
/// singulier ou si un nombre n'est pas fini.
fn resoudre(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let n = b.len();
    for col in 0..n {
        let pivot = (col..n).max_by(|&i, &j| a[i][col].abs().total_cmp(&a[j][col].abs()))?;
        // NaN compris : un pivot qui n'est pas nettement non nul arrête tout.
        if a[pivot][col].abs().partial_cmp(&1e-300) != Some(std::cmp::Ordering::Greater) {
            return None;
        }
        a.swap(col, pivot);
        b.swap(col, pivot);
        let (pivot_ligne, pivot_b) = (a[col].clone(), b[col]);
        for ligne in col + 1..n {
            let k = a[ligne][col] / pivot_ligne[col];
            for (case, p) in a[ligne].iter_mut().zip(&pivot_ligne).skip(col) {
                *case -= k * p;
            }
            b[ligne] -= k * pivot_b;
        }
    }
    let mut x = vec![0.0; n];
    for ligne in (0..n).rev() {
        let somme: f64 = (ligne + 1..n).map(|c| a[ligne][c] * x[c]).sum();
        x[ligne] = (b[ligne] - somme) / a[ligne][ligne];
    }
    x.iter().all(|v| v.is_finite()).then_some(x)
}
