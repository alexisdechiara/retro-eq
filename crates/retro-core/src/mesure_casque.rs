//! La courbe mesurée d'un casque, lue dans le tableau `<Nom>.csv` d'AutoEQ : ce que le casque
//! fait entendre, et la cible vers laquelle AutoEQ le corrige.
//!
//! Aucun réseau ici : l'appli télécharge le fichier à la demande (ADR-0013) et donne son texte.

use thiserror::Error;

/// Moins de points que ça ne dessine pas une courbe (un vrai fichier en a près de 700).
const POINTS_MIN: usize = 10;

/// Niveau (dB) au-delà duquel une valeur est une erreur du fichier, pas une mesure.
const NIVEAU_MAX_DB: f64 = 200.0;

/// Un point de la mesure. Les deux niveaux sont relatifs à celui de 1 kHz.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PointMesure {
    pub frequence_hz: f64,
    /// Ce que le casque fait entendre, lissé.
    pub mesure_db: f64,
    /// Ce qu'AutoEQ vise pour ce casque et ce banc.
    pub cible_db: f64,
}

#[derive(Debug, Error, PartialEq, Eq)]
#[error("mesure illisible")]
pub struct MesureIllisible;

/// Lit le tableau d'AutoEQ. Les colonnes sont trouvées par leur nom, pas par leur place :
/// `frequency`, `smoothed` (à défaut `raw`) et `target`. Une ligne illisible est sautée.
/// Les points rendus sont triés par fréquence, entre 20 Hz et 20 kHz.
pub fn lire(texte: &str) -> Result<Vec<PointMesure>, MesureIllisible> {
    let mut lignes = texte.trim_start_matches('\u{feff}').lines();
    let entete: Vec<&str> = lignes
        .next()
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .collect();
    let colonne = |nom: &str| entete.iter().position(|c| *c == nom);
    let (Some(frequence), Some(mesure), Some(cible)) = (
        colonne("frequency"),
        colonne("smoothed").or_else(|| colonne("raw")),
        colonne("target"),
    ) else {
        return Err(MesureIllisible);
    };
    let mut points: Vec<PointMesure> = lignes
        .filter_map(|ligne| {
            let cases: Vec<&str> = ligne.split(',').collect();
            let nombre = |i: usize| cases.get(i)?.trim().parse::<f64>().ok();
            let point = PointMesure {
                frequence_hz: nombre(frequence)?,
                mesure_db: nombre(mesure)?,
                cible_db: nombre(cible)?,
            };
            // Les comparaisons écartent aussi NaN et l'infini.
            let lisible = (20.0..=20_000.0).contains(&point.frequence_hz)
                && point.mesure_db.abs() <= NIVEAU_MAX_DB
                && point.cible_db.abs() <= NIVEAU_MAX_DB;
            lisible.then_some(point)
        })
        .collect();
    if points.len() < POINTS_MIN {
        return Err(MesureIllisible);
    }
    points.sort_by(|a, b| a.frequence_hz.total_cmp(&b.frequence_hz));
    // Les deux courbes passent par 0 dB à 1 kHz : on compare leur forme, pas leur volume.
    let proche = |p: &PointMesure| (p.frequence_hz / 1_000.0).ln().abs();
    if let Some(repere) = points
        .iter()
        .copied()
        .min_by(|a, b| proche(a).total_cmp(&proche(b)))
    {
        for p in &mut points {
            p.mesure_db -= repere.mesure_db;
            p.cible_db -= repere.cible_db;
        }
    }
    Ok(points)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Un tableau inventé, avec les colonnes du vrai fichier.
    fn tableau(entete: &str) -> String {
        let mut t = format!("{entete}\n");
        for i in 0..20 {
            let f = 20.0 * 1.4_f64.powi(i);
            t.push_str(&format!("{f:.2},9.00,{}.00,0.00,1.00\n", i));
        }
        t
    }

    #[test]
    fn lit_les_colonnes_par_leur_nom_et_cale_1_khz_a_zero() {
        let p = lire(&tableau("frequency,raw,smoothed,error,target")).unwrap();
        // 20 × 1,4^i passe 20 kHz à partir de i = 21 : les 20 points restent.
        assert_eq!(p.len(), 20);
        assert_eq!(p[0].frequence_hz, 20.0);
        let a_1khz = p
            .iter()
            .find(|p| (900.0..1200.0).contains(&p.frequence_hz))
            .unwrap();
        assert_eq!((a_1khz.mesure_db, a_1khz.cible_db), (0.0, 0.0));
        assert!(p[0].mesure_db < 0.0);
    }

    #[test]
    fn sans_colonne_lissee_la_mesure_brute_sert() {
        let p = lire(&tableau("frequency,raw,x,error,target")).unwrap();
        assert!(p.iter().all(|p| p.mesure_db == 0.0));
    }

    #[test]
    fn les_lignes_abimees_sont_sautees() {
        let mut t = tableau("frequency,raw,smoothed,error,target");
        t.push_str("abc,1,1,1,1\n500\n600,1,NaN,1,1\n30000,1,1,1,1\n700,1,1e9,1,1\n");
        assert_eq!(lire(&t).unwrap().len(), 20);
    }

    #[test]
    fn un_autre_fichier_est_refuse_sans_plantage() {
        for t in ["", "404: Not Found", "frequency,raw\n20,1\n"] {
            assert_eq!(lire(t), Err(MesureIllisible));
        }
        assert_eq!(
            lire("frequency,smoothed,target\n20,1,1\n"),
            Err(MesureIllisible)
        );
    }
}
