//! Domaine de Retro EQ : zones, profils et versions, plan de test, confiance, résultat,
//! journal et stockage, import et export.
//!
//! Rien ici ne dépend d'une API système autre que les fichiers, et le crate ne lit jamais
//! l'horloge : l'appelant passe les horodatages (sauf [`hasard::HasardReel`], qui s'en sert
//! pour sa graine).

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

pub mod abx;
pub mod analyse_son;
pub mod autoeq_base;
pub mod confiance;
pub mod conflits;
pub mod connaissance;
pub mod depot;
pub mod deroulement;
pub mod egaliseur;
pub mod empreinte;
pub mod essai;
pub mod formats;
pub mod hasard;
pub mod journal;
pub mod mesure_casque;
pub mod mises_a_jour;
pub mod pave;
pub mod plan;
pub mod presets;
pub mod profil;
pub mod reglages;
pub mod resultat;
pub mod son;
pub mod synthese;
pub mod touches;
pub mod tournoi;
pub mod zone;

pub use abx::{
    Abx, BilanAbx, EffetAbx, EtatAbx, EvenementAbx, ScoreAbx, Stimulus, SujetAbx, VueAbx,
    ESSAIS_PAR_SUJET,
};
pub use confiance::{risque_hasard, Confiance};
pub use connaissance::{prochaine_zone, zones_connues, ZoneConnue};
pub use depot::{Depot, ErreurDepot, EtatMoteurSauve, FichierIgnore, ProfilsListes};
pub use deroulement::{
    duels_clos_du_journal, duels_pour_empreinte, ContexteReprise, Deroulement, DuelClos, DuelFini,
    Effet, ErreurReprise, EtatTest, Evenement, ParametresTest, VueTest, SEUIL_ECART_VOLUME_DB,
};
pub use egaliseur::{courbe_10_bandes, FadersEtSupplementaires, BANDES_HZ, Q_BANDES};
pub use empreinte::{empreinte, GoutsAppli, TendanceAppli};
pub use essai::{duel_d_essai, BilanEssai, DuelDEssai, IssueEssai, GRAVES_EN_PLUS_DB};
pub use hasard::{Hasard, HasardGraine, HasardReel};
pub use journal::{Entree, Journal, LectureJournal, RaisonPause};
pub use pave::{Pave, PointPave, ResultatPave, ESSAIS_PAVE};
pub use plan::{
    duel_verification, plan, plan_avec_historique, retirer_duel, Cote, Couple, DuelPrevu,
    HistoriquePlan, Mode, Preference, Reponse, Sujet, DUELS_PAR_ETAPE,
};
pub use presets::{presets, Preset};
pub use profil::{ErreurProfil, Origine, Place, Profil, Version, DUREE_CORBEILLE_MS};
pub use reglages::{Langue, Navigation, ReglagesAppli, ReglagesTest};
pub use resultat::{
    calculer_resultat, courbe_avec_zones, BilanControles, BilanDuels, ComptesSens, PreferenceAppli,
    ResultatTest, ResultatZone,
};
pub use son::{Echantillon, SourceSon};
pub use touches::{Combinaison, Commande, JeuDeTouches, Refus, Touches};
pub use tournoi::{sans_preference, BilanTournoi, Signature, Tour, DUELS_TOURNOI};
pub use zone::{filtre_de_zone, variante, ReglagesVariantes, Sens, Zone};
