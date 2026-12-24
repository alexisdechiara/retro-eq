//! Le plan d'un test : la liste des duels prévus avant que le test ne commence.
//!
//! Le plan décide *quoi* comparer et dans quel ordre ; il ne fabrique aucune courbe (le
//! déroulement les calcule au moment de jouer, avec les pas de la version de référence).

use crate::hasard::Hasard;
use crate::profil::Version;
use crate::tournoi::{sujets_du_tournoi, Signature, DUELS_TOURNOI};
use crate::zone::{Sens, Zone};
use retro_dsp::Courbe;
use serde::{Deserialize, Serialize};

/// Un côté d'un duel : on écoute tour à tour A et B, sans savoir lequel est la référence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Cote {
    A,
    B,
}

impl Cote {
    /// L'autre côté.
    pub fn autre(self) -> Cote {
        match self {
            Cote::A => Cote::B,
            Cote::B => Cote::A,
        }
    }
}

/// La réponse donnée à la fin d'un duel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Reponse {
    A,
    Pareil,
    B,
}

/// Ce que la réponse à un duel dit, une fois traduite : qui de la variante ou de la
/// référence a été préférée.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Preference {
    /// La variante (ou l'autre profil, ou la nouvelle version) a été préférée.
    Variante,
    /// La référence a été préférée.
    Reference,
    /// « Pareil » : personne ne gagne.
    Aucune,
}

/// Ce qu'un duel oppose à la référence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sujet {
    /// Une variante : la référence plus un filtre sur `zone`, dans le `sens` donné.
    Zone { zone: Zone, sens: Sens },
    /// Duel de contrôle : les deux côtés sont la référence. Il mesure le hasard.
    Controle,
    /// Le mode « profil contre profil » : l'autre profil contre la référence.
    AutreProfil,
    /// Une rencontre du tournoi : aucun des deux côtés n'est forcément la référence. La
    /// première y tient la place de la « référence » du duel, la seconde celle de la « variante ».
    Rencontre {
        premiere: Signature,
        seconde: Signature,
    },
    /// Duel final : la référence contre la nouvelle version, avant de l'activer.
    Verification,
}

/// Un duel prévu : son sujet, qui est A, et l'ordre des 6 passages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DuelPrevu {
    pub sujet: Sujet,
    /// Vrai si la référence est le côté A (tiré à pile ou face, pour que A ne trahisse rien).
    pub reference_est_a: bool,
    /// Côté joué à chacun des 6 passages : A et B en alternance, premier côté tiré au
    /// hasard. (Un journal d'avant le ticket 34 peut contenir deux passages de suite du même
    /// côté : il se relit et se joue tel quel.)
    pub ordre_passages: [Cote; 6],
}

impl DuelPrevu {
    /// Le côté (A ou B) qui joue la référence.
    pub fn cote_reference(&self) -> Cote {
        if self.reference_est_a {
            Cote::A
        } else {
            Cote::B
        }
    }

    /// Le côté qui joue la variante.
    pub fn cote_variante(&self) -> Cote {
        self.cote_reference().autre()
    }

    /// Vrai pour un duel de contrôle.
    pub fn est_controle(&self) -> bool {
        self.sujet == Sujet::Controle
    }

    /// Traduit une réponse « A / Pareil / B » en « variante / référence / aucune » grâce à
    /// `reference_est_a`. C'est la seule façon correcte de lire une réponse.
    pub fn preference(&self, reponse: Reponse) -> Preference {
        match (reponse, self.reference_est_a) {
            (Reponse::Pareil, _) => Preference::Aucune,
            (Reponse::A, true) | (Reponse::B, false) => Preference::Reference,
            (Reponse::A, false) | (Reponse::B, true) => Preference::Variante,
        }
    }
}

/// Une façon de mener un test (ADR-0011).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Mode {
    /// Sur ce qui joue sur le PC : 12 duels (rapide) ou 30 (précis).
    DuelsEnJeu { precis: bool },
    /// Toute l'attention sur une seule zone.
    UneSeuleZone { zone: Zone, duels: u32 },
    /// Un autre profil contre la référence.
    ProfilContreProfil { autre: Courbe, duels: u32 },
    /// Les 7 zones l'une après l'autre, des graves à l'air, trois duels chacune.
    Parcours,
    /// Huit signatures, sept duels à élimination directe (ADR-0019).
    Tournoi,
}

/// Duels de chaque étape du parcours complet : un vers le haut, un vers le bas, puis un
/// troisième décidé par les deux premiers (voir [`sujet_du_troisieme`]).
pub const DUELS_PAR_ETAPE: usize = 3;

impl Mode {
    /// Nombre de duels du plan, contrôles compris. Il appartient au mode, pas au nombre de zones.
    pub fn nombre_duels(&self) -> u32 {
        match self {
            Mode::DuelsEnJeu { precis: false } => 12,
            Mode::DuelsEnJeu { precis: true } => 30,
            Mode::UneSeuleZone { duels, .. } | Mode::ProfilContreProfil { duels, .. } => *duels,
            Mode::Parcours => (Zone::TOUTES.len() * DUELS_PAR_ETAPE) as u32,
            Mode::Tournoi => DUELS_TOURNOI as u32,
        }
    }
}

/// Nombre de duels de contrôle : un sur six, arrondi au plus proche (la moitié vers le haut).
/// Cela donne au moins 1 dès 3 duels ; on plafonne à la moitié des duels pour pouvoir
/// toujours les séparer.
fn nombre_controles(total: usize) -> usize {
    ((total + 3) / 6).min(total / 2)
}

/// Un couple (zone, sens) : ce qu'un duel sur une zone compare à la référence.
pub type Couple = (Zone, Sens);

/// Ce que les tests précédents d'un profil apprennent au plan suivant.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct HistoriquePlan {
    /// Les couples déjà testés, du plus ancien au plus récent (un couple peut y figurer
    /// plusieurs fois : la dernière fois compte).
    pub couples: Vec<Couple>,
    /// Les indices du dernier test (une seule victoire, voir
    /// [`crate::resultat::ResultatTest::indices`]) : ils passent en tête du plan.
    pub indices: Vec<Couple>,
}

impl HistoriquePlan {
    /// L'historique quand on ne connaît que les zones testées (du plus ancien test au
    /// plus récent) : chaque zone compte pour ses deux sens, et il n'y a pas d'indice.
    pub fn depuis_zones(zones: &[Zone]) -> HistoriquePlan {
        HistoriquePlan {
            couples: zones
                .iter()
                .flat_map(|&z| [(z, Sens::Plus), (z, Sens::Moins)])
                .collect(),
            indices: Vec::new(),
        }
    }

    /// Ajoute un test terminé : les sujets réellement joués, et les indices de son résultat
    /// (`resultat.indices`), qui remplacent ceux du test d'avant. Un test sans duel de zone
    /// (tournoi, profil contre profil) n'apprend rien ici, et ne fait rien oublier.
    pub fn ajouter_test(&mut self, joues: impl IntoIterator<Item = Sujet>, indices: &[Couple]) {
        let avant = self.couples.len();
        self.couples
            .extend(joues.into_iter().filter_map(|sujet| match sujet {
                Sujet::Zone { zone, sens } => Some((zone, sens)),
                _ => None,
            }));
        if self.couples.len() > avant {
            self.indices = indices.to_vec();
        }
    }
}

/// Les 14 couples dans l'ordre où le plan les prend : d'abord les indices du dernier test,
/// puis les couples jamais testés (dans un ordre tiré au hasard), puis les autres, du testé le
/// moins récemment au plus récemment.
fn couples_par_priorite(historique: &HistoriquePlan, hasard: &mut impl Hasard) -> Vec<Couple> {
    let mut tous = tous_les_couples();
    hasard.melanger(&mut tous);
    let derniere_fois = |c: Couple| historique.couples.iter().rposition(|&x| x == c);
    let mut ordre: Vec<Couple> = Vec::new();
    for &c in &historique.indices {
        if !ordre.contains(&c) {
            ordre.push(c);
        }
    }
    let mut reste: Vec<(Option<usize>, Couple)> = tous
        .into_iter()
        .filter(|c| !ordre.contains(c))
        .map(|c| (derniere_fois(c), c))
        .collect();
    // Tri stable : `None` (jamais testé) passe avant tout `Some`, et le tirage
    // départage les jamais testés.
    reste.sort_by_key(|(rang, _)| *rang);
    ordre.extend(reste.into_iter().map(|(_, c)| c));
    ordre
}

/// Les 14 couples, des graves à l'air.
fn tous_les_couples() -> Vec<Couple> {
    Zone::TOUTES
        .into_iter()
        .flat_map(|z| [(z, Sens::Plus), (z, Sens::Moins)])
        .collect()
}

/// Victoires après lesquelles un couple est acquis : on passe à autre chose. Deux suffisent
/// à retenir un changement (ADR-0005) ; la troisième, jouée s'il reste des duels, rattrape
/// le hasard qu'on ajoute en essayant plus de couples (ADR-0020).
const VICTOIRES_ACQUISES: usize = 3;

/// Les duels qui apprennent (ADR-0020) : le sujet du prochain duel de zone, d'après les
/// réponses déjà données.
///
/// `plan` est celui du départ, qui donne l'ordre des couples ; `joues` les duels clos. Dans l'ordre : confirmer ce qui
/// a gagné, essayer l'autre sens de ce qui a perdu, essayer un couple nouveau, redemander ce
/// qui a paru pareil. Un couple qui a perdu, ou paru pareil deux fois, ne revient pas. Deux
/// duels de suite ne portent jamais sur le même couple, sauf s'il ne reste que lui.
/// `None` : plus rien à apprendre.
pub fn sujet_apres(plan: &[DuelPrevu], joues: &[(DuelPrevu, Option<Reponse>)]) -> Option<Sujet> {
    let couple = |s: Sujet| match s {
        Sujet::Zone { zone, sens } => Some((zone, sens)),
        _ => None,
    };
    let mut ordre: Vec<Couple> = Vec::new();
    for c in plan
        .iter()
        .filter_map(|d| couple(d.sujet))
        .chain(tous_les_couples())
    {
        if !ordre.contains(&c) {
            ordre.push(c);
        }
    }
    let combien = |c: Couple, voulue: Preference| {
        joues
            .iter()
            .filter(|(d, reponse)| {
                // Un duel passé compte comme « Pareil » : on n'a rien su dire.
                let preference = reponse.map_or(Preference::Aucune, |r| d.preference(r));
                couple(d.sujet) == Some(c) && preference == voulue
            })
            .count()
    };
    let dernier = joues.last().and_then(|(d, _)| couple(d.sujet));
    ordre
        .into_iter()
        .enumerate()
        .filter_map(|(rang, c)| {
            let inverse = (c.0, c.1.oppose());
            let gagnes = combien(c, Preference::Variante);
            let pareils = combien(c, Preference::Aucune);
            let inverse_en_tete = combien(inverse, Preference::Variante) > 0
                && combien(inverse, Preference::Reference) == 0;
            if combien(c, Preference::Reference) > 0
                || gagnes >= VICTOIRES_ACQUISES
                || (gagnes == 0 && pareils >= 2)
                || (inverse_en_tete && gagnes == 0)
            {
                return None;
            }
            let priorite = if gagnes > 0 {
                0
            } else if pareils > 0 {
                3
            } else if combien(inverse, Preference::Reference) > 0 {
                1
            } else {
                2
            };
            Some(((dernier == Some(c), priorite, rang), c))
        })
        .min_by_key(|(cle, _)| *cle)
        .map(|(_, (zone, sens))| Sujet::Zone { zone, sens })
}

/// Les sujets des duels « réels » (hors contrôle), dans l'ordre de distribution.
fn sujets_reels(
    mode: &Mode,
    nombre: usize,
    historique: &HistoriquePlan,
    hasard: &mut impl Hasard,
) -> Vec<Sujet> {
    match mode {
        Mode::DuelsEnJeu { .. } => {
            // L'ordre dans lequel essayer les couples. Le premier duel suit cet ordre ; les
            // suivants dépendent aussi des réponses, voir `sujet_apres`.
            couples_par_priorite(historique, hasard)
                .into_iter()
                .cycle()
                .take(nombre)
                .map(|(zone, sens)| Sujet::Zone { zone, sens })
                .collect()
        }
        Mode::UneSeuleZone { zone, .. } => {
            let depart = if hasard.pile_ou_face() {
                Sens::Plus
            } else {
                Sens::Moins
            };
            (0..nombre)
                .map(|i| Sujet::Zone {
                    zone: *zone,
                    sens: if i % 2 == 0 { depart } else { depart.oppose() },
                })
                .collect()
        }
        Mode::ProfilContreProfil { .. } => vec![Sujet::AutreProfil; nombre],
        // Ces deux modes ont leur propre plan (voir `plan_avec_historique`).
        Mode::Parcours | Mode::Tournoi => Vec::new(),
    }
}

/// Les sujets du parcours complet : pour chaque zone, les deux sens dans un ordre tiré au
/// hasard, puis un duel de contrôle, que le déroulement remplace s'il y a mieux à faire.
fn sujets_du_parcours(hasard: &mut impl Hasard) -> Vec<Sujet> {
    Zone::TOUTES
        .into_iter()
        .flat_map(|zone| {
            let premier = if hasard.pile_ou_face() {
                Sens::Plus
            } else {
                Sens::Moins
            };
            [
                Sujet::Zone {
                    zone,
                    sens: premier,
                },
                Sujet::Zone {
                    zone,
                    sens: premier.oppose(),
                },
                Sujet::Controle,
            ]
        })
        .collect()
}

/// Le troisième duel d'une étape du parcours. Il faut deux victoires pour retenir un
/// changement (ADR-0005) : si un seul des deux sens a gagné, on le rejoue pour confirmer.
/// Sinon il n'y a rien à confirmer, et l'étape finit par un duel de contrôle.
pub fn sujet_du_troisieme(deux_premiers: &[(DuelPrevu, Option<Reponse>)]) -> Sujet {
    let mut gagnants = deux_premiers.iter().filter(|(duel, reponse)| {
        reponse.is_some_and(|r| duel.preference(r) == Preference::Variante)
    });
    match (gagnants.next(), gagnants.next()) {
        (Some((duel, _)), None) => duel.sujet,
        _ => Sujet::Controle,
    }
}

/// Mélange les duels réels, sauf en « duels en jeu » : leur ordre est une priorité.
fn melanger_reels(mode: &Mode, mut reels: Vec<Sujet>, hasard: &mut impl Hasard) -> Vec<Sujet> {
    if !matches!(mode, Mode::DuelsEnJeu { .. }) {
        hasard.melanger(&mut reels);
    }
    reels
}

/// Insère les contrôles parmi les duels réels : jamais en premier, jamais deux à la suite.
///
/// Astuce : choisir `c` positions non adjacentes parmi `1..n` revient à choisir `c` valeurs
/// distinctes parmi `1..=n-c` puis à décaler la i-ème de `i`.
fn inserer_controles(reels: Vec<Sujet>, controles: usize, hasard: &mut impl Hasard) -> Vec<Sujet> {
    let total = reels.len() + controles;
    let mut choix: Vec<usize> = (1..=reels.len()).collect();
    hasard.melanger(&mut choix);
    choix.truncate(controles);
    choix.sort_unstable();
    let positions: Vec<usize> = choix.iter().enumerate().map(|(i, p)| p + i).collect();

    let mut reels = reels.into_iter();
    (0..total)
        .filter_map(|i| {
            if positions.contains(&i) {
                Some(Sujet::Controle)
            } else {
                reels.next()
            }
        })
        .collect()
}

/// Les ordres de passages possibles : A et B alternent, en commençant par l'un ou l'autre.
///
/// Deux passages de suite du même côté sonnaient comme un seul passage deux fois plus long,
/// alors que l'écran annonçait une bascule (ticket 34). L'aveugle n'y perd rien : il tient au
/// tirage de `reference_est_a`, pas à l'ordre de A et B, que l'écran montre de toute façon.
fn ordres_possibles() -> [[Cote; 6]; 2] {
    use Cote::{A, B};
    [[A, B, A, B, A, B], [B, A, B, A, B, A]]
}

fn duel(sujet: Sujet, ordres: &[[Cote; 6]], hasard: &mut impl Hasard) -> DuelPrevu {
    let reference_est_a = hasard.pile_ou_face();
    let ordre_passages = ordres[hasard.entier(ordres.len() as u32) as usize];
    DuelPrevu {
        sujet,
        reference_est_a,
        ordre_passages,
    }
}

/// Le plan d'un test, quand on ne connaît des tests précédents que les zones testées
/// (du plus ancien au plus récent). Voir [`plan_avec_historique`], à préférer : elle sait
/// aussi remettre en tête les indices du dernier test.
pub fn plan(
    mode: &Mode,
    version: &Version,
    historique_zones: &[Zone],
    hasard: &mut impl Hasard,
) -> Vec<DuelPrevu> {
    let historique = HistoriquePlan::depuis_zones(historique_zones);
    plan_avec_historique(mode, version, &historique, hasard)
}

/// Le plan d'un test.
///
/// Règles (ADR-0005) : un duel sur six est un contrôle, jamais le premier ni deux à la
/// suite ; en « duels en jeu », les autres suivent l'ordre de [`HistoriquePlan`] (indices du
/// dernier test, jamais testés, puis les moins récemment testés), que les réponses changent
/// en cours de route ([`sujet_apres`]) ; `reference_est_a` et l'ordre des passages sont tirés au hasard.
///
/// `_version` est réservé : le plan n'en dépend pas encore (les pas servent au déroulement).
pub fn plan_avec_historique(
    mode: &Mode,
    _version: &Version,
    historique: &HistoriquePlan,
    hasard: &mut impl Hasard,
) -> Vec<DuelPrevu> {
    let ordres = ordres_possibles();
    let plan_fixe = match mode {
        Mode::Parcours => Some(sujets_du_parcours(hasard)),
        Mode::Tournoi => Some(sujets_du_tournoi(hasard)),
        _ => None,
    };
    if let Some(sujets) = plan_fixe {
        return sujets
            .into_iter()
            .map(|sujet| duel(sujet, &ordres, hasard))
            .collect();
    }
    let total = mode.nombre_duels() as usize;
    let controles = nombre_controles(total);
    let reels = sujets_reels(mode, total - controles, historique, hasard);
    let reels = melanger_reels(mode, reels, hasard);
    let sujets = inserer_controles(reels, controles, hasard);
    sujets
        .into_iter()
        .map(|sujet| duel(sujet, &ordres, hasard))
        .collect()
}

/// Tire à nouveau l'orientation et l'ordre des passages d'un duel, sans changer son sujet.
/// Sert quand un duel interrompu est rejoué (ADR-0012).
pub fn retirer_duel(prevu: &DuelPrevu, hasard: &mut impl Hasard) -> DuelPrevu {
    duel(prevu.sujet, &ordres_possibles(), hasard)
}

/// Le duel de vérification, ajouté en fin de test : référence contre nouvelle version.
pub fn duel_verification(hasard: &mut impl Hasard) -> DuelPrevu {
    duel(Sujet::Verification, &ordres_possibles(), hasard)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hasard::HasardGraine;
    use crate::profil::Origine;

    fn version() -> Version {
        Version {
            numero: 1,
            creee_le: "2025-01-01T00:00:00Z".into(),
            courbe: Courbe::default(),
            origine: Origine::Manuel,
            pas_par_zone: [4.0; 7],
        }
    }

    fn modes_a_tester() -> Vec<Mode> {
        let mut v = vec![
            Mode::DuelsEnJeu { precis: false },
            Mode::DuelsEnJeu { precis: true },
        ];
        for duels in [1, 2, 3, 5, 6, 7, 9, 12, 15, 18, 20, 30] {
            v.push(Mode::UneSeuleZone {
                zone: Zone::Presence,
                duels,
            });
            v.push(Mode::ProfilContreProfil {
                autre: Courbe::default(),
                duels,
            });
        }
        v
    }

    fn plan_de(mode: &Mode, graine: u64, histo: &[Zone]) -> Vec<DuelPrevu> {
        plan(mode, &version(), histo, &mut HasardGraine::new(graine))
    }

    #[test]
    fn nombre_de_duels_par_mode() {
        assert_eq!(Mode::DuelsEnJeu { precis: false }.nombre_duels(), 12);
        assert_eq!(Mode::DuelsEnJeu { precis: true }.nombre_duels(), 30);
        let m = Mode::UneSeuleZone {
            zone: Zone::Air,
            duels: 8,
        };
        assert_eq!(m.nombre_duels(), 8);
    }

    #[test]
    fn le_parcours_va_des_graves_a_l_air_trois_duels_par_zone() {
        let p = plan_de(&Mode::Parcours, 3, &[]);
        assert_eq!(p.len(), 21);
        for (etape, zone) in p.chunks(DUELS_PAR_ETAPE).zip(Zone::TOUTES) {
            let sens: Vec<Sens> = etape
                .iter()
                .filter_map(|d| match d.sujet {
                    Sujet::Zone { zone: z, sens } if z == zone => Some(sens),
                    _ => None,
                })
                .collect();
            assert_eq!(sens.len(), 2);
            assert_ne!(sens[0], sens[1]);
            assert!(etape[2].est_controle());
        }
    }

    #[test]
    fn le_troisieme_duel_confirme_le_seul_gagnant() {
        let p = plan_de(&Mode::Parcours, 3, &[]);
        let gagne = |d: DuelPrevu| match d.cote_variante() {
            Cote::A => Some(Reponse::A),
            Cote::B => Some(Reponse::B),
        };
        let perd = |d: DuelPrevu| match d.cote_reference() {
            Cote::A => Some(Reponse::A),
            Cote::B => Some(Reponse::B),
        };
        let (a, b) = (p[0], p[1]);
        assert_eq!(sujet_du_troisieme(&[(a, gagne(a)), (b, perd(b))]), a.sujet);
        assert_eq!(sujet_du_troisieme(&[(a, None), (b, gagne(b))]), b.sujet);
        // Les deux, ou aucun : rien à confirmer.
        for (x, y) in [(gagne(a), gagne(b)), (perd(a), Some(Reponse::Pareil))] {
            assert_eq!(sujet_du_troisieme(&[(a, x), (b, y)]), Sujet::Controle);
        }
    }

    #[test]
    fn deux_controles_sur_12_et_cinq_sur_30() {
        let compte = |p: &[DuelPrevu]| p.iter().filter(|d| d.est_controle()).count();
        assert_eq!(
            compte(&plan_de(&Mode::DuelsEnJeu { precis: false }, 1, &[])),
            2
        );
        assert_eq!(
            compte(&plan_de(&Mode::DuelsEnJeu { precis: true }, 1, &[])),
            5
        );
    }

    #[test]
    fn proprietes_du_plan_sur_beaucoup_de_graines() {
        for mode in modes_a_tester() {
            let n = mode.nombre_duels() as usize;
            let attendu = (n as f64 / 6.0).round() as usize;
            for graine in 0..200 {
                let p = plan_de(&mode, graine, &[]);
                assert_eq!(p.len(), n, "{mode:?}");
                let controles: Vec<usize> = (0..p.len()).filter(|&i| p[i].est_controle()).collect();
                assert_eq!(controles.len(), attendu, "{mode:?} graine {graine}");
                if n >= 6 {
                    assert!(!controles.is_empty());
                }
                assert!(!controles.contains(&0), "contrôle en premier");
                assert!(
                    controles.windows(2).all(|w| w[1] - w[0] >= 2),
                    "contrôles adjacents {controles:?}"
                );
            }
        }
    }

    #[test]
    fn chaque_passage_change_de_cote() {
        for mode in modes_a_tester() {
            for graine in 0..100 {
                for d in plan_de(&mode, graine, &[]) {
                    let retire = retirer_duel(&d, &mut HasardGraine::new(graine));
                    for ordre in [d.ordre_passages, retire.ordre_passages] {
                        assert!(ordre.windows(2).all(|w| w[0] != w[1]), "{ordre:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn tous_les_ordres_et_les_deux_orientations_sortent() {
        let mut ordres = std::collections::HashSet::new();
        let mut a = 0;
        let mut total = 0;
        for graine in 0..300 {
            for d in plan_de(&Mode::DuelsEnJeu { precis: true }, graine, &[]) {
                ordres.insert(d.ordre_passages);
                total += 1;
                if d.reference_est_a {
                    a += 1;
                }
            }
        }
        assert_eq!(ordres.len(), 2);
        let part = a as f64 / total as f64;
        assert!((0.45..0.55).contains(&part), "{part}");
    }

    fn couples_de(p: &[DuelPrevu]) -> Vec<(Zone, Sens)> {
        p.iter()
            .filter_map(|d| match d.sujet {
                Sujet::Zone { zone, sens } => Some((zone, sens)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn les_duels_en_jeu_partent_de_couples_tous_differents_dans_un_ordre_tire_au_hasard() {
        let mut premiers = std::collections::HashSet::new();
        for graine in 0..200 {
            let court = couples_de(&plan_de(&Mode::DuelsEnJeu { precis: false }, graine, &[]));
            assert_eq!(court.len(), 10);
            let long = couples_de(&plan_de(&Mode::DuelsEnJeu { precis: true }, graine, &[]));
            assert_eq!(long.len(), 25);
            for (p, distincts) in [(&court, 10), (&long, 14)] {
                let vus: std::collections::HashSet<_> = p.iter().take(14).collect();
                assert_eq!(vus.len(), distincts);
            }
            premiers.insert(court[0]);
        }
        assert_eq!(premiers.len(), 14);
    }

    const GRAVES_PLUS: Couple = (Zone::Graves, Sens::Plus);
    const GRAVES_MOINS: Couple = (Zone::Graves, Sens::Moins);
    const AIR_PLUS: Couple = (Zone::Air, Sens::Plus);
    const VOIX_MOINS: Couple = (Zone::Presence, Sens::Moins);

    fn duel_de((zone, sens): Couple) -> DuelPrevu {
        DuelPrevu {
            sujet: Sujet::Zone { zone, sens },
            reference_est_a: true,
            ordre_passages: ordres_possibles()[0],
        }
    }

    /// Le couple proposé après ces réponses : `V` la variante, `R` la référence, `P` pareil.
    fn apres(joues: &[(Couple, char)]) -> Option<Couple> {
        let plan = [GRAVES_PLUS, AIR_PLUS, VOIX_MOINS].map(duel_de);
        let joues: Vec<_> = joues
            .iter()
            .map(|&(c, r)| {
                let reponse = match r {
                    'V' => Some(Reponse::B),
                    'R' => Some(Reponse::A),
                    'P' => Some(Reponse::Pareil),
                    _ => None,
                };
                (duel_de(c), reponse)
            })
            .collect();
        match sujet_apres(&plan, &joues)? {
            Sujet::Zone { zone, sens } => Some((zone, sens)),
            autre => panic!("{autre:?}"),
        }
    }

    #[test]
    fn le_duel_suivant_depend_des_reponses() {
        assert_eq!(apres(&[]), Some(GRAVES_PLUS));
        // Perdu : on essaie l'autre sens.
        assert_eq!(apres(&[(GRAVES_PLUS, 'R')]), Some(GRAVES_MOINS));
        // Gagné : on confirme, mais pas tout de suite après.
        assert_eq!(apres(&[(GRAVES_PLUS, 'V')]), Some(AIR_PLUS));
        let suite = [(GRAVES_PLUS, 'V'), (AIR_PLUS, 'P')];
        assert_eq!(apres(&suite), Some(GRAVES_PLUS));
        // Une victoire puis une défaite : ce couple est fini, l'autre sens se défend encore.
        let suite = [(GRAVES_PLUS, 'V'), (AIR_PLUS, 'P'), (GRAVES_PLUS, 'R')];
        assert_eq!(apres(&suite), Some(GRAVES_MOINS));
        // Pareil, ou passé : on essaie du nouveau d'abord.
        assert_eq!(apres(&[(GRAVES_PLUS, 'P')]), Some(AIR_PLUS));
        assert_eq!(apres(&[(GRAVES_PLUS, '-')]), Some(AIR_PLUS));
    }

    #[test]
    fn trois_victoires_suffisent_et_l_autre_sens_ne_se_joue_plus() {
        let suite = [
            (GRAVES_PLUS, 'V'),
            (AIR_PLUS, 'P'),
            (GRAVES_PLUS, 'V'),
            (VOIX_MOINS, 'P'),
            (GRAVES_PLUS, 'V'),
        ];
        let mut joues = suite.to_vec();
        while let Some(c) = apres(&joues) {
            assert_ne!(c.0, Zone::Graves);
            joues.push((c, 'P'));
        }
        // Chaque autre couple a été demandé deux fois, puis plus rien.
        assert_eq!(joues.len(), 3 + 2 * 12);
    }

    #[test]
    fn les_indices_du_test_precedent_passent_en_tete_puis_les_couples_les_plus_anciens() {
        let historique = HistoriquePlan {
            // Du plus ancien au plus récent.
            couples: vec![
                (Zone::Graves, Sens::Plus),
                (Zone::SubGraves, Sens::Plus),
                (Zone::SubGraves, Sens::Moins),
                (Zone::Air, Sens::Moins),
                (Zone::Graves, Sens::Plus),
            ],
            indices: vec![(Zone::Air, Sens::Moins), (Zone::Presence, Sens::Plus)],
        };
        let ordre = couples_par_priorite(&historique, &mut HasardGraine::new(4));
        assert_eq!(ordre.len(), 14);
        assert_eq!(ordre[0], (Zone::Air, Sens::Moins));
        assert_eq!(ordre[1], (Zone::Presence, Sens::Plus));
        // Puis les jamais testés.
        assert!(ordre[2..11].iter().all(|c| !historique.couples.contains(c)));
        // Et en dernier les testés, du plus ancien au plus récent (dernière fois).
        assert_eq!(
            ordre[11..],
            [
                (Zone::SubGraves, Sens::Plus),
                (Zone::SubGraves, Sens::Moins),
                (Zone::Graves, Sens::Plus)
            ]
        );
        for graine in 0..50 {
            let p = plan_avec_historique(
                &Mode::DuelsEnJeu { precis: false },
                &version(),
                &historique,
                &mut HasardGraine::new(graine),
            );
            assert_eq!(couples_de(&p)[..2], historique.indices);
        }
    }

    #[test]
    fn l_historique_se_construit_test_apres_test() {
        let mut h = HistoriquePlan::default();
        let p1 = plan_avec_historique(
            &Mode::DuelsEnJeu { precis: false },
            &version(),
            &h,
            &mut HasardGraine::new(1),
        );
        let c1 = couples_de(&p1);
        h.ajouter_test(p1.iter().map(|d| d.sujet), &[c1[3]]);
        assert_eq!(h.couples.len(), 10);
        assert_eq!(h.indices, vec![c1[3]]);
        let p2 = plan_avec_historique(
            &Mode::DuelsEnJeu { precis: false },
            &version(),
            &h,
            &mut HasardGraine::new(2),
        );
        let c2 = couples_de(&p2);
        // L'indice est rejoué, puis viennent les 4 couples jamais testés.
        assert_eq!(c2[0], c1[3]);
        assert!(c2[1..5].iter().all(|c| !c1.contains(c)));
        // Un tournoi n'apprend rien sur les zones, et ne fait pas oublier l'indice.
        let tournoi = plan_de(&Mode::Tournoi, 1, &[]);
        h.ajouter_test(tournoi.iter().map(|d| d.sujet), &[]);
        assert_eq!(h.indices.len(), 1);
        // Les indices sont ceux du dernier test seulement.
        h.ajouter_test(p2.iter().map(|d| d.sujet), &[]);
        assert!(h.indices.is_empty());
        assert_eq!(h.couples.len(), 20);
        let j = serde_json::to_string(&h).unwrap();
        assert_eq!(serde_json::from_str::<HistoriquePlan>(&j).unwrap(), h);
    }

    #[test]
    fn l_ancienne_signature_par_zones_marche_toujours() {
        let h = HistoriquePlan::depuis_zones(&[Zone::Graves]);
        assert_eq!(
            h.couples,
            vec![(Zone::Graves, Sens::Plus), (Zone::Graves, Sens::Moins)]
        );
        assert!(h.indices.is_empty());
        let m = Mode::DuelsEnJeu { precis: false };
        assert_eq!(
            plan_de(&m, 5, &[Zone::Graves]),
            plan_avec_historique(&m, &version(), &h, &mut HasardGraine::new(5))
        );
    }

    #[test]
    fn les_zones_de_l_historique_passent_en_dernier() {
        let histo = [Zone::Graves, Zone::Mediums];
        for graine in 0..100 {
            let p = plan_de(&Mode::DuelsEnJeu { precis: false }, graine, &histo);
            for (zone, _) in couples_de(&p) {
                assert!(!histo.contains(&zone), "{zone:?} testée trop tôt");
            }
        }
    }

    #[test]
    fn une_seule_zone_alterne_plus_et_moins_sur_cette_zone() {
        for duels in [6, 7, 12, 18] {
            for graine in 0..50 {
                let mode = Mode::UneSeuleZone {
                    zone: Zone::Aigus,
                    duels,
                };
                let p = plan_de(&mode, graine, &[Zone::Aigus]);
                let mut plus = 0i32;
                let mut moins = 0i32;
                for d in &p {
                    match d.sujet {
                        Sujet::Zone { zone, sens } => {
                            assert_eq!(zone, Zone::Aigus);
                            if sens == Sens::Plus {
                                plus += 1
                            } else {
                                moins += 1
                            }
                        }
                        Sujet::Controle => {}
                        autre => panic!("sujet inattendu {autre:?}"),
                    }
                }
                assert!((plus - moins).abs() <= 1, "{plus} {moins}");
                assert!(plus > 0 && moins > 0);
            }
        }
    }

    #[test]
    fn profil_contre_profil_n_a_que_l_autre_profil_et_des_controles() {
        let mode = Mode::ProfilContreProfil {
            autre: Courbe::default(),
            duels: 12,
        };
        for graine in 0..50 {
            let p = plan_de(&mode, graine, &[]);
            assert_eq!(p.iter().filter(|d| d.est_controle()).count(), 2);
            assert!(p
                .iter()
                .filter(|d| !d.est_controle())
                .all(|d| d.sujet == Sujet::AutreProfil));
        }
    }

    #[test]
    fn le_plan_est_deterministe_pour_une_graine_et_varie_selon_elle() {
        let m = Mode::DuelsEnJeu { precis: false };
        assert_eq!(plan_de(&m, 11, &[]), plan_de(&m, 11, &[]));
        assert_ne!(plan_de(&m, 11, &[]), plan_de(&m, 12, &[]));
    }

    #[test]
    fn un_plan_vide_ou_minuscule_ne_plante_pas() {
        for duels in 0..3 {
            let mode = Mode::UneSeuleZone {
                zone: Zone::Air,
                duels,
            };
            let p = plan_de(&mode, 1, &[]);
            assert_eq!(p.len(), duels as usize);
            assert!(p.iter().all(|d| !d.est_controle()));
        }
    }

    #[test]
    fn la_reponse_se_traduit_selon_l_orientation() {
        let ordre = [Cote::A, Cote::B, Cote::A, Cote::B, Cote::A, Cote::B];
        let ref_a = DuelPrevu {
            sujet: Sujet::Controle,
            reference_est_a: true,
            ordre_passages: ordre,
        };
        let ref_b = DuelPrevu {
            reference_est_a: false,
            ..ref_a
        };
        assert_eq!(ref_a.preference(Reponse::A), Preference::Reference);
        assert_eq!(ref_a.preference(Reponse::B), Preference::Variante);
        assert_eq!(ref_b.preference(Reponse::A), Preference::Variante);
        assert_eq!(ref_b.preference(Reponse::B), Preference::Reference);
        assert_eq!(ref_a.preference(Reponse::Pareil), Preference::Aucune);
        assert_eq!(ref_b.preference(Reponse::Pareil), Preference::Aucune);
        assert_eq!(ref_a.cote_reference(), Cote::A);
        assert_eq!(ref_a.cote_variante(), Cote::B);
        assert_eq!(ref_b.cote_reference(), Cote::B);
    }

    #[test]
    fn le_duel_de_verification_est_bien_forme() {
        let d = duel_verification(&mut HasardGraine::new(2));
        assert_eq!(d.sujet, Sujet::Verification);
        assert_eq!(
            d.ordre_passages.iter().filter(|&&c| c == Cote::A).count(),
            3
        );
    }

    #[test]
    fn le_plan_passe_par_json() {
        let p = plan_de(&Mode::DuelsEnJeu { precis: false }, 3, &[]);
        let j = serde_json::to_string(&p).unwrap();
        assert_eq!(serde_json::from_str::<Vec<DuelPrevu>>(&j).unwrap(), p);
        let m = Mode::ProfilContreProfil {
            autre: Courbe::default(),
            duels: 6,
        };
        let j = serde_json::to_string(&m).unwrap();
        assert_eq!(serde_json::from_str::<Mode>(&j).unwrap(), m);
    }
}
