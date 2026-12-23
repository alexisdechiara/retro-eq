//! Un son entier en mémoire, prêt à être joué : stéréo, 16 bits, 48 kHz. Tout ce qui est ici
//! est du calcul pur ; lire un fichier compressé est l'affaire du système (`systeme::decoder`).

use crate::ErreurAudio;
use std::f64::consts::PI;

/// Fréquence des sons gardés en mémoire et envoyés au système.
pub const FREQUENCE_LECTURE: u32 = 48_000;
/// Durée maximale d'un fichier : 15 minutes font déjà 170 Mo en mémoire.
pub const DUREE_MAX_MS: u64 = 15 * 60 * 1000;

/// Un échantillon gauche et un échantillon droit.
pub type Trame16 = [i16; 2];

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Son {
    trames: Vec<Trame16>,
}

impl Son {
    /// Depuis un signal mono calculé dans [-1, 1], à 48 kHz (échantillons préparés).
    pub fn depuis_mono(signal: &[f32]) -> Son {
        Son {
            trames: signal.iter().map(|&x| [en_16_bits(x); 2]).collect(),
        }
    }

    /// Depuis les échantillons entrelacés d'un fichier. Un fichier mono sort des deux côtés ;
    /// au-delà de deux canaux, on garde les deux premiers (gauche et droite avant).
    pub fn depuis_entrelace(
        echantillons: &[i16],
        canaux: usize,
        frequence: u32,
    ) -> Result<Son, ErreurAudio> {
        if canaux == 0 || !(8_000..=384_000).contains(&frequence) {
            return Err(ErreurAudio::FormatInconnu(format!(
                "{canaux} canaux à {frequence} Hz"
            )));
        }
        let trames: Vec<Trame16> = echantillons
            .chunks_exact(canaux)
            .map(|t| [t[0], t[canaux.min(2) - 1]])
            .collect();
        if trames.is_empty() {
            return Err(ErreurAudio::FormatInconnu("fichier sans son".into()));
        }
        if duree_ms(trames.len(), frequence) > DUREE_MAX_MS {
            return Err(ErreurAudio::TropLong);
        }
        Ok(Son {
            trames: reechantillonner(trames, frequence),
        })
    }

    pub fn trames(&self) -> &[Trame16] {
        &self.trames
    }

    pub fn duree_ms(&self) -> u64 {
        duree_ms(self.trames.len(), FREQUENCE_LECTURE)
    }

    /// Moyenne des deux canaux, dans [-1, 1], pour l'analyse.
    pub fn mono(&self) -> Vec<f32> {
        self.trames
            .iter()
            .map(|t| (f32::from(t[0]) + f32::from(t[1])) / 65_536.0)
            .collect()
    }

    /// Hauteurs (0 à 1) de `n` barres pour dessiner la forme d'onde : le sommet de chaque
    /// tranche, ramené au plus haut sommet du fichier.
    pub fn barres(&self, n: usize) -> Vec<f32> {
        let total = self.trames.len();
        let sommets: Vec<f32> = (0..n)
            .map(|i| {
                let (debut, fin) = (i * total / n, (i + 1) * total / n);
                self.trames[debut..fin]
                    .iter()
                    .flatten()
                    .map(|x| x.unsigned_abs())
                    .max()
                    .map_or(0.0, f32::from)
            })
            .collect();
        let max = sommets.iter().copied().fold(1.0, f32::max);
        sommets.into_iter().map(|s| s / max).collect()
    }
}

fn duree_ms(trames: usize, frequence: u32) -> u64 {
    trames as u64 * 1000 / u64::from(frequence)
}

fn en_16_bits(x: f32) -> i16 {
    // `as` borne tout seul aux limites de i16 (et rend 0 pour NaN).
    (x * 32_767.0).round() as i16
}

/// Demi-largeur du filtre d'interpolation, en échantillons de la fréquence la plus basse.
const DEMI_LARGEUR: f64 = 24.0;

/// Passe à 48 kHz par un filtre « sinus cardinal » fenêtré : la formule exacte pour relire un
/// signal numérique entre deux échantillons, coupée à une largeur raisonnable. Les deux
/// fréquences ont un rapport simple (147/160 pour 44,1 kHz) : les coefficients se répètent,
/// on ne les calcule qu'une fois par phase.
fn reechantillonner(trames: Vec<Trame16>, frequence: u32) -> Vec<Trame16> {
    if frequence == FREQUENCE_LECTURE {
        return trames;
    }
    let pgcd = pgcd(frequence, FREQUENCE_LECTURE);
    let phases = (FREQUENCE_LECTURE / pgcd) as usize;
    let pas = (frequence / pgcd) as usize;
    // En descendant en fréquence, on coupe d'abord ce que 48 kHz ne peut pas porter.
    let coupure = (f64::from(FREQUENCE_LECTURE) / f64::from(frequence)).min(1.0);
    let rayon = (DEMI_LARGEUR / coupure).ceil() as i64;
    let filtres: Vec<Vec<f32>> = (0..phases)
        .map(|phase| {
            let decalage = phase as f64 / phases as f64;
            let bruts: Vec<f64> = (1 - rayon..=rayon)
                .map(|k| noyau((k as f64 - decalage) * coupure))
                .collect();
            let somme: f64 = bruts.iter().sum();
            bruts.iter().map(|c| (c / somme) as f32).collect()
        })
        .collect();
    let n = trames.len() * phases / pas;
    (0..n)
        .map(|i| {
            let avance = i * pas;
            let (base, filtre) = ((avance / phases) as i64, &filtres[avance % phases]);
            let mut somme = [0f32; 2];
            for (c, k) in filtre.iter().zip(1 - rayon..) {
                if let Some(t) = usize::try_from(base + k).ok().and_then(|j| trames.get(j)) {
                    somme[0] += c * f32::from(t[0]);
                    somme[1] += c * f32::from(t[1]);
                }
            }
            somme.map(|s| s.round() as i16)
        })
        .collect()
}

/// Sinus cardinal adouci par une fenêtre de Blackman, nul au-delà de [`DEMI_LARGEUR`].
fn noyau(x: f64) -> f64 {
    if x.abs() >= DEMI_LARGEUR {
        return 0.0;
    }
    let sinc = if x.abs() < 1e-9 {
        1.0
    } else {
        (PI * x).sin() / (PI * x)
    };
    let angle = PI * x / DEMI_LARGEUR;
    sinc * (0.42 + 0.5 * angle.cos() + 0.08 * (2.0 * angle).cos())
}

fn pgcd(a: u32, b: u32) -> u32 {
    if b == 0 {
        a
    } else {
        pgcd(b, a % b)
    }
}

/// Lit un WAV en PCM 16 bits. Sert hors de Windows (développement et tests) : sous Windows,
/// c'est le système qui lit tous les formats.
pub fn lire_wav(octets: &[u8]) -> Result<Son, ErreurAudio> {
    let refus = |m: &str| ErreurAudio::FormatInconnu(m.to_string());
    if octets.get(..4) != Some(b"RIFF") || octets.get(8..12) != Some(b"WAVE") {
        return Err(refus("seul le WAV est lu hors de Windows"));
    }
    let u16_a = |o: &[u8], i: usize| u16::from_le_bytes([o[i], o[i + 1]]);
    let mut format = None;
    let mut reste = &octets[12..];
    while reste.len() >= 8 {
        let taille = u32::from_le_bytes([reste[4], reste[5], reste[6], reste[7]]) as usize;
        let contenu = &reste[8..reste.len().min(8 + taille)];
        match &reste[..4] {
            b"fmt " if contenu.len() >= 16 => {
                let frequence =
                    u32::from_le_bytes([contenu[4], contenu[5], contenu[6], contenu[7]]);
                format = Some((
                    u16_a(contenu, 0),
                    u16_a(contenu, 2),
                    frequence,
                    u16_a(contenu, 14),
                ));
            }
            b"data" => {
                let Some((1, canaux, frequence, 16)) = format else {
                    return Err(refus("WAV qui n'est pas en PCM 16 bits"));
                };
                let echantillons: Vec<i16> = contenu
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|o| i16::from_le_bytes(*o))
                    .collect();
                return Son::depuis_entrelace(&echantillons, usize::from(canaux), frequence);
            }
            _ => {}
        }
        // Les blocs sont alignés sur un nombre pair d'octets.
        reste = reste.get(8 + taille + taille % 2..).unwrap_or_default();
    }
    Err(refus("WAV sans données"))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    fn sinus(frequence: u32, hz: f64, n: usize) -> Vec<i16> {
        (0..n)
            .map(|i| en_16_bits(0.5 * (TAU * hz * i as f64 / f64::from(frequence)).sin() as f32))
            .collect()
    }

    fn wav(canaux: u16, frequence: u32, donnees: &[i16]) -> Vec<u8> {
        let taille = donnees.len() as u32 * 2;
        let mut o = b"RIFF\0\0\0\0WAVE".to_vec();
        // Un bloc inconnu de taille impaire doit être sauté, octet d'alignement compris.
        o.extend(b"LIST\x03\0\0\0abc\0");
        o.extend(b"fmt \x10\0\0\0\x01\0");
        o.extend(canaux.to_le_bytes());
        o.extend(frequence.to_le_bytes());
        o.extend((frequence * u32::from(canaux) * 2).to_le_bytes());
        o.extend((canaux * 2).to_le_bytes());
        o.extend(16u16.to_le_bytes());
        o.extend(b"data");
        o.extend(taille.to_le_bytes());
        o.extend(donnees.iter().flat_map(|x| x.to_le_bytes()));
        o
    }

    #[test]
    fn un_wav_mono_sort_des_deux_cotes() {
        let son = lire_wav(&wav(1, 48_000, &[1, -2, 3])).unwrap();
        assert_eq!(son.trames(), [[1, 1], [-2, -2], [3, 3]]);
    }

    #[test]
    fn un_wav_stereo_garde_ses_cotes_et_un_5_1_ses_deux_premiers() {
        let stereo = lire_wav(&wav(2, 48_000, &[1, 2, 3, 4])).unwrap();
        assert_eq!(stereo.trames(), [[1, 2], [3, 4]]);
        let six = lire_wav(&wav(6, 48_000, &[1, 2, 3, 4, 5, 6])).unwrap();
        assert_eq!(six.trames(), [[1, 2]]);
    }

    #[test]
    fn un_fichier_abime_est_refuse_sans_paniquer() {
        let bon = wav(2, 44_100, &[1, 2, 3, 4]);
        for n in 0..bon.len() - 8 {
            assert!(lire_wav(&bon[..n]).is_err(), "coupé à {n}");
        }
        assert!(lire_wav(b"ID3 un mp3").is_err());
    }

    #[test]
    fn un_fichier_trop_long_est_refuse() {
        let long = vec![0i16; 8_000 * 60 * 15 + 8_000];
        assert!(matches!(
            Son::depuis_entrelace(&long, 1, 8_000),
            Err(ErreurAudio::TropLong)
        ));
    }

    #[test]
    fn changer_de_frequence_garde_la_note_et_le_niveau() {
        for frequence in [22_050, 44_100, 96_000] {
            let son = Son::depuis_entrelace(
                &sinus(frequence, 1_000.0, frequence as usize / 2),
                1,
                frequence,
            )
            .unwrap();
            assert_eq!(son.duree_ms(), 500);
            let attendu = sinus(48_000, 1_000.0, 24_000);
            // Les bords manquent de voisins : on compare le milieu.
            for (t, a) in son.trames()[1_000..23_000].iter().zip(&attendu[1_000..]) {
                assert!((i32::from(t[0]) - i32::from(*a)).abs() < 40, "{frequence}");
            }
        }
    }

    #[test]
    fn descendre_a_48_khz_ne_replie_pas_l_inaudible() {
        // 40 kHz dans un fichier à 96 kHz deviendrait un sifflement à 8 kHz.
        let son = Son::depuis_entrelace(&sinus(96_000, 40_000.0, 96_000), 1, 96_000).unwrap();
        let max = son.trames()[1_000..47_000]
            .iter()
            .map(|t| t[0].unsigned_abs())
            .max();
        assert!(max < Some(20), "{max:?}");
    }

    #[test]
    fn les_barres_suivent_le_volume() {
        let mut signal = vec![0.1f32; 100];
        signal.extend([0.5f32; 100]);
        let barres = Son::depuis_mono(&signal).barres(4);
        assert_eq!(barres[2..], [1.0, 1.0]);
        assert!((barres[0] - 0.2).abs() < 0.01);
        // Plus de barres que d'échantillons : pas de panique.
        assert_eq!(Son::depuis_mono(&[0.5]).barres(3).len(), 3);
    }
}
