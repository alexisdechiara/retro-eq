//! D'où vient le son d'un test (ADR-0011) : ce qui joue déjà sur le PC, un passage d'un
//! fichier de l'utilisateur, ou des échantillons préparés, un par zone.

use crate::zone::Zone;
use serde::{Deserialize, Serialize};

/// Les 14 échantillons préparés : deux par zone. Le son lui-même est fabriqué ailleurs
/// (`retro-dsp::synthese`), ici on ne dit que ce qu'il fait travailler.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Echantillon {
    NappeGrave,
    ExplosionAuLoin,
    GrosseCaisseEtBasse,
    MoteurDeVehicule,
    VoixGrave,
    Violoncelle,
    GuitareAcoustique,
    VoixParlee,
    VoixDeFemme,
    PasSurGravier,
    CharlestonEtCymbales,
    Sifflantes,
    PluieFine,
    TriangleEtClochettes,
}

impl Echantillon {
    /// Tous, des graves vers l'air, les deux d'une même zone côte à côte.
    pub const TOUS: [Echantillon; 14] = [
        Echantillon::NappeGrave,
        Echantillon::ExplosionAuLoin,
        Echantillon::GrosseCaisseEtBasse,
        Echantillon::MoteurDeVehicule,
        Echantillon::VoixGrave,
        Echantillon::Violoncelle,
        Echantillon::GuitareAcoustique,
        Echantillon::VoixParlee,
        Echantillon::VoixDeFemme,
        Echantillon::PasSurGravier,
        Echantillon::CharlestonEtCymbales,
        Echantillon::Sifflantes,
        Echantillon::PluieFine,
        Echantillon::TriangleEtClochettes,
    ];

    /// Sa place dans [`Echantillon::TOUS`].
    pub fn index(self) -> usize {
        Echantillon::TOUS
            .iter()
            .position(|&e| e == self)
            .unwrap_or_default()
    }

    /// La zone qu'il fait travailler.
    pub fn zone(self) -> Zone {
        Zone::TOUTES[self.index() / 2]
    }

    /// Les deux échantillons d'une zone.
    pub fn de_zone(zone: Zone) -> [Echantillon; 2] {
        let i = zone.index() * 2;
        [Echantillon::TOUS[i], Echantillon::TOUS[i + 1]]
    }

    /// L'autre échantillon de la même zone.
    pub fn autre(self) -> Echantillon {
        Echantillon::TOUS[self.index() ^ 1]
    }
}

/// Le son que Retro EQ joue lui-même pendant un test. Sans cela, on écoute ce qui joue sur
/// le PC. Noté dans le journal : un test repris rejoue le même son.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SourceSon {
    /// Un passage d'un fichier de l'utilisateur, en boucle.
    Fichier {
        chemin: String,
        debut_ms: u64,
        fin_ms: u64,
    },
    /// Un seul échantillon, en boucle.
    Echantillon(Echantillon),
    /// Le parcours complet : un échantillon par zone, dans l'ordre de [`Zone::TOUTES`].
    Parcours([Echantillon; 7]),
}

impl SourceSon {
    /// Le parcours tel qu'il est proposé : le premier échantillon de chaque zone.
    pub fn parcours() -> SourceSon {
        SourceSon::Parcours(Zone::TOUTES.map(|z| Echantillon::de_zone(z)[0]))
    }

    /// L'échantillon à jouer pour un duel sur `zone` (`None` : duel de contrôle isolé ou de
    /// vérification). Rien pour un fichier.
    pub fn echantillon(&self, zone: Option<Zone>) -> Option<Echantillon> {
        match self {
            SourceSon::Fichier { .. } => None,
            SourceSon::Echantillon(e) => Some(*e),
            // La vérification juge toute la courbe : un son du milieu, au spectre large.
            SourceSon::Parcours(sons) => Some(sons[zone.unwrap_or(Zone::Mediums).index()]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deux_echantillons_par_zone_dans_l_ordre_du_spectre() {
        for zone in Zone::TOUTES {
            let [a, b] = Echantillon::de_zone(zone);
            assert_eq!((a.zone(), b.zone()), (zone, zone));
            assert_eq!((a.autre(), b.autre()), (b, a));
        }
    }

    #[test]
    fn le_parcours_suit_la_zone_du_duel() {
        let parcours = SourceSon::parcours();
        for zone in Zone::TOUTES {
            assert_eq!(
                parcours.echantillon(Some(zone)).map(|e| e.zone()),
                Some(zone)
            );
        }
        assert!(parcours.echantillon(None).is_some());
    }
}
