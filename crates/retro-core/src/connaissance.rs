//! Ce qu'on sait déjà des sept zones d'un profil, et laquelle tester ensuite : c'est la carte
//! « Ce que tes oreilles ont déjà dit » de l'accueil.
//!
//! La confiance d'une zone est celle du **dernier** test qui l'a posée, telle que l'écran
//! Résultat l'a montrée. On n'additionne pas les tests : d'un test à l'autre la référence
//! change, donc les duels ne comparent pas la même chose.

use crate::confiance::Confiance;
use crate::resultat::ResultatZone;
use crate::zone::Zone;

/// Où en est une zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ZoneConnue {
    pub zone: Zone,
    /// `None` : aucun test terminé n'a posé de question sur cette zone.
    pub confiance: Option<Confiance>,
    /// Fin du test qui l'a dit (millisecondes depuis 1970) ; 0 si jamais testée.
    pub fin_ms: u64,
}

/// L'état des sept zones, dans l'ordre du spectre, d'après les tests terminés (leurs zones et
/// leur heure de fin), donnés dans n'importe quel ordre.
pub fn zones_connues<'a>(
    tests: impl IntoIterator<Item = (&'a [ResultatZone], u64)>,
) -> [ZoneConnue; 7] {
    let mut etat = Zone::TOUTES.map(|zone| ZoneConnue {
        zone,
        confiance: None,
        fin_ms: 0,
    });
    for (zones, fin_ms) in tests {
        for resultat in zones.iter().filter(|z| z.duels > 0) {
            let connue = &mut etat[resultat.zone.index()];
            if connue.confiance.is_none() || fin_ms >= connue.fin_ms {
                connue.confiance = Some(resultat.confiance);
                connue.fin_ms = fin_ms;
            }
        }
    }
    etat
}

/// La zone à tester ensuite : la première jamais testée, sinon la moins sûre, et à égalité
/// celle qu'on n'a pas testée depuis le plus longtemps. `None` quand les sept sont sûres.
pub fn prochaine_zone(etat: &[ZoneConnue; 7]) -> Option<Zone> {
    etat.iter()
        .filter(|z| z.confiance != Some(Confiance::Sur))
        // `None` est plus petit que `Some(…)` : les zones jamais testées passent devant.
        // `min_by_key` rend le premier en cas d'égalité, donc l'ordre du spectre est gardé.
        .min_by_key(|z| (z.confiance, z.fin_ms))
        .map(|z| z.zone)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resultat(zone: Zone, confiance: Confiance) -> ResultatZone {
        ResultatZone {
            zone,
            gain_db: 0.0,
            duels: 2,
            pour_variante: 1,
            pour_reference: 1,
            pareil: 0,
            confiance,
            contradictoire: false,
            indice: None,
            plus: Default::default(),
            moins: Default::default(),
        }
    }

    #[test]
    fn sans_test_rien_n_est_connu_et_on_commence_par_le_bas_du_spectre() {
        let etat = zones_connues([]);
        assert!(etat.iter().all(|z| z.confiance.is_none()));
        assert_eq!(etat.map(|z| z.zone), Zone::TOUTES);
        assert_eq!(prochaine_zone(&etat), Some(Zone::SubGraves));
    }

    #[test]
    fn le_dernier_test_d_une_zone_l_emporte_quel_que_soit_l_ordre_de_lecture() {
        let recent = [resultat(Zone::Graves, Confiance::Indice)];
        let ancien = [
            resultat(Zone::Graves, Confiance::Sur),
            resultat(Zone::Air, Confiance::Probable),
        ];
        let etat = zones_connues([(&recent[..], 20), (&ancien[..], 10)]);
        assert_eq!(
            etat[Zone::Graves.index()].confiance,
            Some(Confiance::Indice)
        );
        assert_eq!(etat[Zone::Air.index()].confiance, Some(Confiance::Probable));
    }

    #[test]
    fn une_zone_sans_reponse_reste_jamais_testee() {
        let mut vide = resultat(Zone::Aigus, Confiance::Indice);
        vide.duels = 0;
        let etat = zones_connues([(&[vide][..], 5)]);
        assert_eq!(etat[Zone::Aigus.index()].confiance, None);
    }

    #[test]
    fn jamais_testee_puis_moins_sure_puis_la_plus_ancienne() {
        // Tout testé sauf les aigus et l'air : les aigus d'abord.
        let cinq = Zone::TOUTES[..5]
            .iter()
            .map(|&z| resultat(z, Confiance::Indice))
            .collect::<Vec<_>>();
        assert_eq!(
            prochaine_zone(&zones_connues([(&cinq[..], 1)])),
            Some(Zone::Aigus)
        );
        // Tout testé : la moins sûre.
        let mut toutes = Zone::TOUTES.map(|z| resultat(z, Confiance::Probable));
        toutes[4].confiance = Confiance::Indice;
        assert_eq!(
            prochaine_zone(&zones_connues([(&toutes[..], 1)])),
            Some(Zone::Presence)
        );
        // À égalité, celle qu'on a laissée le plus longtemps.
        let egales = Zone::TOUTES.map(|z| resultat(z, Confiance::Probable));
        let debut = Zone::TOUTES[..3]
            .iter()
            .map(|&z| resultat(z, Confiance::Probable))
            .collect::<Vec<_>>();
        assert_eq!(
            prochaine_zone(&zones_connues([(&egales[..], 1), (&debut[..], 2)])),
            Some(Zone::Mediums)
        );
        // Tout sûr : rien à proposer.
        let sures = Zone::TOUTES.map(|z| resultat(z, Confiance::Sur));
        assert_eq!(prochaine_zone(&zones_connues([(&sures[..], 1)])), None);
    }
}
