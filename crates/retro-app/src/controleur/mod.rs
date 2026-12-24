//! Le contrôleur : l'état de l'appli et les intentions de l'utilisateur, en Rust pur.
//!
//! **Il ne connaît pas Slint.** Ses méthodes publiques sont ce que l'utilisateur veut faire
//! (`regler_bande`, `demarrer_test`, `repondre`…) et ses « vues » décrivent ce que chaque
//! écran doit montrer. C'est ce qui permet de le tester en entier sans fenêtre, sans Windows
//! et sans casque : un moteur simulé, un dossier temporaire, et l'heure passée en argument.
//! Le pont (`pont.rs`) fait le lien avec l'interface.
//!
//! Aucune méthode ne panique ni ne rend d'erreur à l'appelant : un échec devient une
//! [`Annonce`] (le message en bas de la fenêtre), que le pont vient chercher.

mod autoeq;
mod avant_apres;
mod conflits;
mod dates;
mod debut;
mod essai;
mod mises_a_jour;
mod pave;
mod rangement;
mod sons;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_mises_a_jour;
mod verification;
mod vues;

pub use autoeq::EtatBaseAutoEq;
pub use avant_apres::AvantApres;
// Seul l'essai réel (`http.rs`) nomme ce type : le pont, lui, le fait voyager sans le nommer.
#[cfg(test)]
pub use mises_a_jour::DemandeVerification;
pub use sons::{BasculeMusique, CleSon, Poignee, SonVoulu};
pub use verification::Proposition;
pub use vues::*;

use crate::http::ErreurReseau;
use crate::textes;
use retro_core::autoeq_base::ErreurBase;
use retro_core::formats::{self, ErreurFormat, Format};
use retro_core::{
    duel_verification, duels_clos_du_journal, duels_pour_empreinte, empreinte,
    plan_avec_historique, prochaine_zone, zones_connues, ContexteReprise, Cote, Depot, Deroulement,
    DuelClos, Effet, Entree, ErreurDepot, ErreurProfil, ErreurReprise, EtatAbx, EtatMoteurSauve,
    EtatTest, Evenement, EvenementAbx, FadersEtSupplementaires, HasardGraine, HasardReel,
    HistoriquePlan, Journal, Langue, Mode, Navigation, Origine, ParametresTest, Profil,
    RaisonPause, ReglagesAppli, ReglagesTest, ReglagesVariantes, Reponse, ResultatTest, SourceSon,
    Stimulus, Sujet, Touches, Tour, Version, Zone, DUELS_TOURNOI, ESSAIS_PAVE,
};
use retro_dsp::{Courbe, Spectre};
use retro_engine::{ErreurMoteur, EtatMoteur, Moteur, SortieAudio};
use std::path::{Path, PathBuf};
use thiserror::Error;

/// Gain le plus fort d'un fader, en dB (dans les deux sens).
const GAIN_MAX_DB: f64 = 12.0;
/// Préampli manuel le plus bas, en dB.
const PREAMPLI_MIN_DB: f64 = -24.0;
/// Nombre de points du spectre par défaut (bruit rose).
const POINTS_SPECTRE: usize = 96;
/// Délai entre deux tentatives de remettre une référence que le moteur a refusée, en ms.
const DELAI_NOUVELLE_TENTATIVE_MS: u64 = 1_000;

/// Ce qui peut empêcher une action. Le texte (`Display`) est en français et sert aux
/// journaux et aux tests ; ce que l'utilisateur lit vient de `textes::erreur`, dans sa langue.
#[derive(Debug, Error)]
pub enum ErreurControleur {
    #[error("{0}")]
    Depot(#[from] ErreurDepot),
    #[error("Le moteur audio a refusé : {0}")]
    Moteur(#[from] ErreurMoteur),
    #[error("{0}")]
    Profil(#[from] ErreurProfil),
    #[error("Fichier illisible : {0}")]
    Format(#[from] ErreurFormat),
    #[error("Réponse non enregistrée sur le disque : {0}")]
    Journal(ErreurDepot),
    #[error("Ce profil n’existe plus.")]
    ProfilInconnu,
    #[error("Aucun profil actif : choisis ou crée un profil d’abord.")]
    AucunProfil,
    #[error("C’est le profil actif : active un autre profil avant d’archiver celui-ci.")]
    ProfilActifIndispensable,
    #[error("Un test est en cours : termine-le ou arrête-le d’abord.")]
    TestEnCours,
    #[error("Enregistre ou annule d’abord tes changements dans l’égaliseur.")]
    BrouillonEnCours,
    #[error("Le moteur audio est introuvable : installe Equalizer APO pour lancer un test.")]
    MoteurAbsent,
    #[error("Égaliseur pas encore activé : termine le premier lancement pour lancer un test.")]
    MoteurNonAutorise,
    #[error("Ce test n’est pas encore disponible.")]
    ModeIndisponible,
    #[error("Choisis l’autre profil à comparer.")]
    AutreProfilManquant,
    #[error("Rien à vérifier pour l’instant : fais d’abord un test, ou règle ton égaliseur.")]
    RienAVerifier,
    #[error("Choisis une autre version que la version active à comparer.")]
    VersionAComparerInvalide,
    #[error("Choisis d’abord un morceau.")]
    MusiqueManquante,
    #[error("Fichier audio illisible : {nom}")]
    SonIllisible { nom: String, trop_long: bool },
    #[error("Format de fichier non reconnu.")]
    FormatInconnu,
    #[error("Pas de résultat de test pour l’instant.")]
    AucunResultat,
    #[error("Impossible de reprendre le test interrompu : {0}")]
    Reprise(#[from] ErreurReprise),
    #[error("{} {} : {source}", .action.verbe(), .chemin.display())]
    Fichier {
        action: ActionFichier,
        chemin: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("Téléchargement de la base AutoEQ impossible : {0}")]
    BaseAutoEqReseau(ErreurReseau),
    #[error("Téléchargement des réglages de ce casque impossible : {0}")]
    CasqueAutoEqReseau(ErreurReseau),
    #[error("Base AutoEQ inutilisable : {0}")]
    BaseAutoEq(#[from] ErreurBase),
    #[error("Ce résultat n’est plus dans la base : refais la recherche.")]
    ResultatAutoEqInconnu,
    /// La courbe mesurée d'un casque n'a pas pu être téléchargée.
    #[error("mesure d'un casque : {0}")]
    MesureAutoEqReseau(ErreurReseau),
    /// La courbe mesurée est arrivée, mais elle ne se lit pas.
    #[error("mesure d'un casque illisible")]
    MesureAutoEqIllisible,
    #[error("Le téléchargement AutoEQ s’est arrêté sur une erreur inattendue.")]
    AutoEqInterrompu,
}

/// Ce que l'appli faisait d'un fichier quand une erreur est survenue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionFichier {
    Lecture,
    Ecriture,
}

impl ActionFichier {
    /// Le verbe, en français, pour le `Display` de l'erreur (les journaux). L'utilisateur,
    /// lui, lit `textes::erreur`, qui parle sa langue.
    fn verbe(self) -> &'static str {
        match self {
            ActionFichier::Lecture => "Lecture de",
            ActionFichier::Ecriture => "Écriture de",
        }
    }
}

type Issue<T> = Result<T, ErreurControleur>;

/// Ce que l'appli fixe au lancement et que le contrôleur ne peut pas deviner.
#[derive(Debug, Clone)]
pub struct Options {
    /// Où écrire les exports (`Documents\Retro EQ`).
    pub dossier_export: PathBuf,
    /// Equalizer APO n'a pas été trouvé : le moteur donné est un simulacre, on ne lui
    /// demande rien et on le dit à l'utilisateur.
    pub moteur_absent: bool,
    /// Décalage de l'heure locale par rapport à UTC, en minutes, pour dater les versions.
    pub decalage_minutes: i32,
    /// Graine du hasard. `None` : vrai hasard. Les tests en fixent une pour être rejouables.
    pub graine: Option<u64>,
    /// La langue du système : celle que prend l'appli au tout premier lancement, tant
    /// qu'aucun réglage n'a été enregistré.
    pub langue_systeme: Langue,
    /// Une langue imposée pour cette exécution seulement (captures d'écran), sans toucher
    /// aux réglages enregistrés.
    pub langue_imposee: Option<Langue>,
}

/// Les choix de l'écran « Nouveau test ».
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChoixTest {
    /// Identifiant du mode : « duels-en-jeu », « une-zone », « profil-contre-profil ».
    pub mode: String,
    pub precis: bool,
    pub intervalle_s: u32,
    /// Indice de la zone dans `Zone::TOUTES` (mode « une seule zone »).
    pub zone: usize,
    /// Nom de l'autre profil (mode « profil contre profil »).
    pub autre_profil: String,
    /// Rang de ce qu'il faut vérifier (mode « abx »), dans la liste de `vue_nouveau_test`.
    pub verification: usize,
}

/// L'égaliseur en cours de réglage, pas encore enregistré.
#[derive(Debug, Clone, PartialEq)]
struct Brouillon {
    faders: FadersEtSupplementaires,
    preampli_auto: bool,
    /// Le préampli choisi à la main ; ignoré en automatique.
    preampli_db: f64,
}

impl Brouillon {
    fn depuis(courbe: &Courbe) -> Brouillon {
        // Une version ne dit pas si son préampli était automatique : on le reconnaît à sa valeur.
        let auto = (courbe.preampli_db - courbe.preampli_auto_db()).abs() < 0.05;
        Brouillon {
            faders: FadersEtSupplementaires::depuis_courbe(courbe),
            preampli_auto: auto,
            preampli_db: courbe.preampli_db,
        }
    }

    fn courbe(&self) -> Courbe {
        let courbe = self.faders.vers_courbe(self.preampli_db);
        if self.preampli_auto {
            courbe.avec_preampli_auto()
        } else {
            courbe
        }
    }
}

/// Un test commencé : sa machine à états, son journal ouvert, et ce qu'il faut pour le conclure.
struct TestEnCours {
    deroulement: Deroulement,
    /// Le journal sur le disque. `None` pour le duel d'essai (voir `essai.rs`) : il ne doit
    /// être ni repris après un arrêt brutal, ni lu par le plan des vrais tests.
    journal: Option<Journal>,
    /// Vrai pour le duel d'essai du premier lancement : même machine à états, mais ni
    /// version, ni résultat, ni journal.
    essai: bool,
    test_id: String,
    profil_id: String,
    reference: Version,
    mode: Mode,
    /// L'autre profil (identifiant, nom) en « profil contre profil ».
    autre: Option<(String, String)>,
    /// L'autre version du même profil, quand le test « profil contre profil » compare deux
    /// versions d'un profil (ticket 27).
    autre_version: Option<u32>,
    /// Le son que l'appli joue elle-même ; `None` : ce qui joue sur le PC (voir `sons.rs`).
    son: Option<SourceSon>,
    /// Ce que la dernière réponse a donné (« A noté »), et quand : affiché un court
    /// instant à la place du compte à rebours (ticket 34).
    retour: Option<(String, u64)>,
}

/// Durée d'affichage de « A noté » après une réponse.
const DUREE_RETOUR_MS: u64 = 2_500;

/// Le résultat du dernier test fini, avec de quoi l'activer ou revenir en arrière.
struct DernierResultat {
    resultat: ResultatTest,
    profil_id: String,
    courbe_reference: Courbe,
    version_reference: u32,
    /// La version ajoutée au profil par ce test (aucune en « profil contre profil »).
    version_nouvelle: Option<u32>,
    autre: Option<(String, String)>,
    /// L'autre version du même profil, pour une comparaison de versions (ticket 27).
    autre_version: Option<u32>,
    /// Les duels du test, relus pour l'écart de volume mesuré (ticket 26).
    duels: Vec<DuelClos>,
}

impl DernierResultat {
    fn est_tournoi(&self) -> bool {
        self.duels
            .iter()
            .any(|d| matches!(d.sujet, Sujet::Rencontre { .. }))
    }
}

/// Voir la documentation du module.
pub struct Controleur {
    depot: Depot,
    /// `Box<dyn Moteur>` : le contrôleur ne sait pas s'il parle à Equalizer APO ou à un
    /// moteur simulé, il ne connaît que le trait (ADR-0002).
    moteur: Box<dyn Moteur>,
    options: Options,
    reglages: ReglagesAppli,
    profils: Vec<Profil>,
    /// Les profils archivés ou dans la corbeille (voir `rangement.rs`).
    ranges: Vec<Profil>,
    /// Prochaine recherche de profils jetés depuis plus de 30 jours.
    corbeille_a_verifier_ms: u64,
    /// Identifiant du profil actif.
    actif: Option<String>,
    brouillon: Option<Brouillon>,
    test: Option<TestEnCours>,
    resultat: Option<DernierResultat>,
    /// Le réglage écouté sur l'écran Résultat, s'il y en a un (voir `avant_apres.rs`).
    avant_apres: Option<AvantApres>,
    /// La séance de pavé (voir `pave.rs`).
    pave: Option<pave::SeancePave>,
    /// Le spectre de ce qui joue, **sans** l'effet de notre égaliseur (ADR-0006).
    spectre: Spectre,
    /// La courbe que le moteur fait entendre en ce moment (à plat si rien n'est écrit).
    /// La capture se fait après Equalizer APO (mesuré sur le PC, ticket 16) : il faut retirer
    /// cette courbe du son capté avant de s'en servir pour la compensation.
    courbe_moteur: Courbe,
    /// Augmente à chaque courbe envoyée au moteur.
    generation_moteur: u64,
    /// `generation_moteur` au moment du dernier spectre reçu.
    generation_spectre: u64,
    /// La référence que le moteur a refusée pendant un secours, et l'heure de la prochaine
    /// tentative. Retentée à chaque `tic` jusqu'à ce qu'elle passe : une variante ne doit
    /// pas rester active parce que le fichier d'Equalizer APO était verrouillé un instant.
    reference_a_remettre: Option<(Courbe, u64)>,
    choix: ChoixTest,
    /// La version à opposer à la version active au prochain `demarrer_test`, demandée
    /// depuis Mes profils (ticket 27). Prise (et effacée) au démarrage du test.
    version_a_comparer: Option<u32>,
    /// La dernière appli vue au premier plan, test ou pas : donnée au test dès sa création
    /// pour que le premier passage soit noté lui aussi (ticket 28).
    premier_plan: Option<String>,
    plein_ecran: bool,
    annonce: Option<Annonce>,
    bips: u32,
    tirages: u64,
    /// La base AutoEQ : l'index gardé en local, la recherche et les téléchargements.
    autoeq: autoeq::Etat,
    /// La vérification des mises à jour (voir `mises_a_jour.rs`).
    maj: mises_a_jour::EtatVerification,
    /// La réduction de bruit choisie sur l'écran « Nouveau test » (identifiant du profil,
    /// activée), pas encore écrite dans le profil (voir `debut.rs`).
    reduction_bruit_choisie: Option<(String, bool)>,
    /// Les touches de réponse qu'une autre appli garde pour elle (« F8 »), signalées par le
    /// pont, et le test pour lequel on l'a déjà dit (voir `debut.rs`).
    touches_mortes: Vec<String>,
    touches_mortes_annoncees: Option<String>,
    /// Le bilan du dernier duel d'essai, gardé le temps de la session (voir `essai.rs`).
    bilan_essai: Option<retro_core::BilanEssai>,
    /// Le test à l'aveugle en cours, et le bilan du dernier (voir `verification.rs`).
    verification: Option<verification::VerificationEnCours>,
    bilan_verification: Option<verification::DernierBilan>,
    /// Le morceau et les échantillons choisis (voir `sons.rs`).
    sons: sons::Etat,
    /// Les applis qui prennent le dessus (voir `conflits.rs`).
    conflits: conflits::Etat,
}

/// Le nombre de duels d'un mode, avant de le lancer.
fn nombre_duels(mode: &str, precis: bool) -> u32 {
    match mode {
        "duels-en-jeu" | "musique" if precis => 30,
        "duels-en-jeu" | "musique" => 12,
        "parcours" => 21,
        "tournoi" => DUELS_TOURNOI as u32,
        "echantillons" => 6,
        _ if precis => 12,
        _ => 6,
    }
}

impl Controleur {
    /// Ouvre le dossier de données et remet l'appli dans l'état où elle doit être.
    ///
    /// C'est ici que se joue « une variante ne reste jamais active » : si l'utilisateur a
    /// autorisé l'écriture, la courbe notée dans `etat-moteur.json` est réécrite dans le
    /// moteur à chaque démarrage (ADR-0007), **avant** tout ce qui peut échouer (lecture des
    /// profils, création du profil à plat...). Puis un test interrompu est retrouvé et mis
    /// en pause.
    pub fn ouvrir(
        dossier: impl AsRef<Path>,
        mut moteur: Box<dyn Moteur>,
        options: Options,
        maintenant_ms: u64,
    ) -> Result<Controleur, ErreurControleur> {
        let depot = Depot::ouvrir(dossier)?;
        // Au tout premier lancement, aucun réglage n'est encore enregistré : l'appli prend
        // la langue du système. Ensuite, c'est le choix de l'utilisateur qui compte.
        let premier_lancement = !depot.dossier().join("reglages.json").exists();
        let mut annonce = None;
        let mut reglages = depot.charger_reglages().unwrap_or_else(|e| {
            let (reglages, mis_de_cote) = reprendre_reglages_illisibles(&depot, maintenant_ms);
            annonce = Some(Annonce {
                texte: textes::annonce_reglages_illisibles(
                    &e,
                    mis_de_cote.as_deref(),
                    options.langue_systeme,
                ),
                erreur: true,
                annuler: None,
            });
            reglages
        });
        if premier_lancement {
            reglages.langue = options.langue_systeme;
        }
        if let Some(langue) = options.langue_imposee {
            reglages.langue = langue;
        }
        let langue = reglages.langue;
        // La référence d'abord, quoi qu'il se soit passé avant, et avant tout `?`.
        let (remise, echec_remise) =
            remettre_courbe_sauvee(&depot, &mut *moteur, &options, &reglages);
        if let Some(e) = echec_remise {
            annonce = Some(Annonce {
                texte: textes::erreur(&e, langue),
                erreur: true,
                annuler: None,
            });
        }
        let liste = depot.lister_profils()?;
        if let Some(ignore) = liste.ignores.first() {
            annonce = Some(Annonce {
                texte: textes::annonce_profil_ignore(
                    &ignore.chemin.display().to_string(),
                    &ignore.raison,
                    langue,
                ),
                erreur: true,
                annuler: None,
            });
        }
        let (profils, ranges) = Controleur::separer(liste.profils);
        let choix = ChoixTest {
            mode: "duels-en-jeu".to_string(),
            precis: false,
            intervalle_s: reglages.intervalle_ms / 1000,
            zone: 1,
            autre_profil: String::new(),
            verification: 0,
        };
        let mut c = Controleur {
            depot,
            moteur,
            options,
            reglages,
            profils,
            ranges,
            corbeille_a_verifier_ms: 0,
            actif: None,
            brouillon: None,
            test: None,
            resultat: None,
            spectre: Spectre::rose(POINTS_SPECTRE),
            courbe_moteur: remise.clone().unwrap_or_default(),
            generation_moteur: u64::from(remise.is_some()),
            generation_spectre: 0,
            reference_a_remettre: None,
            choix,
            version_a_comparer: None,
            premier_plan: None,
            plein_ecran: false,
            annonce,
            bips: 0,
            tirages: 0,
            autoeq: autoeq::Etat::default(),
            maj: mises_a_jour::EtatVerification::default(),
            reduction_bruit_choisie: None,
            touches_mortes: Vec::new(),
            touches_mortes_annoncees: None,
            bilan_essai: None,
            avant_apres: None,
            pave: None,
            verification: None,
            bilan_verification: None,
            sons: sons::Etat::default(),
            conflits: conflits::Etat::default(),
        };
        c.vider_corbeille_perimee(maintenant_ms);
        c.charger_mises_a_jour();
        c.retrouver_profil_actif(maintenant_ms)?;
        // Si `etat-moteur.json` manquait ou ne dit plus la même chose que les profils (fichier
        // réparé à la main, profil disparu), on remet ce qu'ils disent.
        let attendue = if c.reglages.egaliseur_coupe {
            Some(Courbe::default())
        } else {
            c.courbe_du_jour()
        };
        if remise.is_none() || remise != attendue {
            if let Err(e) = c.appliquer_courbe_du_jour() {
                c.signaler(e);
            }
        }
        c.retrouver_test_interrompu(maintenant_ms);
        c.retrouver_dernier_resultat();
        Ok(c)
    }

    // ----- Démarrage -----

    /// Retrouve le profil actif d'après `etat-moteur.json`. Au tout premier lancement, crée
    /// un profil à plat : il faut une référence pour pouvoir tester.
    fn retrouver_profil_actif(&mut self, t: u64) -> Issue<()> {
        let sauve = self.depot.charger_etat_moteur().unwrap_or(None);
        let connu = sauve
            .and_then(|e| e.profil_id)
            .filter(|id| self.profils.iter().any(|p| p.id() == id));
        if let Some(id) = connu {
            self.actif = Some(id);
            return Ok(());
        }
        if self.profils.is_empty() {
            // « mon-profil » peut exister dans les archives : on n'écrase pas son fichier.
            let id = if self.ranges.iter().any(|p| p.id() == "mon-profil") {
                self.nouvel_id(t)
            } else {
                "mon-profil".to_string()
            };
            let profil = Profil::nouveau(
                id,
                textes::profil_par_defaut(self.reglages.langue),
                Courbe::default(),
                Origine::Preset,
                self.date(t),
            );
            self.depot.sauver_profil(&profil)?;
            self.profils.push(profil);
        }
        self.actif = self.profils.first().map(|p| p.id().to_string());
        self.sauver_etat_moteur()
    }

    /// Cherche un test interrompu (plantage, PC éteint) et le remet en pause, prêt à
    /// reprendre. S'il y en a plusieurs, seul le plus récent est gardé ; les autres sont
    /// notés abandonnés dans leur journal (rien n'est effacé).
    fn retrouver_test_interrompu(&mut self, t: u64) {
        let mut ids = match self.depot.tests_interrompus() {
            Ok(ids) => ids,
            Err(e) => return self.signaler(e.into()),
        };
        let Some(dernier) = ids.pop() else { return };
        for ancien in ids {
            self.noter_abandon(&ancien, t);
        }
        match self.reprendre_test(&dernier, t) {
            Ok(effets) => {
                self.executer(effets, t);
                self.annoncer(textes::annonce_test_repris(self.reglages.langue));
            }
            Err(e) => {
                self.noter_abandon(&dernier, t);
                self.signaler(e);
            }
        }
    }

    fn noter_abandon(&mut self, test_id: &str, t: u64) {
        let ecriture = self
            .depot
            .ouvrir_journal(test_id)
            .and_then(|mut journal| journal.ajouter(&Entree::TestAbandonne { horodatage_ms: t }));
        if let Err(e) = ecriture {
            self.signaler(e.into());
        }
    }

    fn reprendre_test(&mut self, test_id: &str, t: u64) -> Issue<Vec<Effet>> {
        let lecture = self.depot.lire_journal(test_id)?;
        let Some(Entree::TestDemarre {
            profil_id,
            version_reference,
            mode,
            ..
        }) = lecture.entrees.first()
        else {
            return Err(ErreurReprise::SansDemarrage.into());
        };
        let profil = self
            .profils
            .iter()
            .find(|p| p.id() == profil_id)
            .ok_or(ErreurControleur::ProfilInconnu)?;
        let reference = profil
            .version(*version_reference)
            .ok_or(ErreurProfil::VersionInconnue(*version_reference))?
            .clone();
        let verification = duel_verification(&mut self.hasard());
        let (deroulement, effets) = Deroulement::reprendre_depuis(
            &lecture.entrees,
            ContexteReprise {
                reference: reference.clone(),
                variantes: ReglagesVariantes::default(),
                spectre: self.spectre.clone(),
                verification,
            },
            t,
        )?;
        let autre = self.retrouver_autre_profil(mode, profil_id);
        let autre_version = match autre {
            None => self.retrouver_autre_version(mode, profil_id, *version_reference),
            Some(_) => None,
        };
        // Le son a pu changer en cours de test : c'est le dernier noté qui compte.
        let son = lecture.entrees.iter().rev().find_map(|e| match e {
            Entree::SonChoisi { source, .. } => Some(source.clone()),
            _ => None,
        });
        self.test = Some(TestEnCours {
            deroulement,
            journal: Some(self.depot.ouvrir_journal(test_id)?),
            essai: false,
            son,
            retour: None,
            test_id: test_id.to_string(),
            profil_id: profil_id.clone(),
            reference,
            mode: mode.clone(),
            autre,
            autre_version,
        });
        self.demander_son_du_test();
        self.donner_premier_plan_au_test();
        Ok(effets)
    }

    /// Le journal ne garde que la courbe de l'autre profil d'un test « profil contre
    /// profil » : on retrouve lequel c'était d'après sa version active. Rend (identifiant, nom).
    fn retrouver_autre_profil(&self, mode: &Mode, profil_id: &str) -> Option<(String, String)> {
        match mode {
            Mode::ProfilContreProfil { autre, .. } => self
                .profils
                .iter()
                .find(|p| p.id() != profil_id && &p.version_active().courbe == autre)
                .map(|p| (p.id().to_string(), p.nom().to_string())),
            _ => None,
        }
    }

    /// Une comparaison de deux versions d'un même profil (ticket 27) passe par le mode
    /// « profil contre profil », dont le journal ne garde que la courbe de l'autre côté :
    /// on retrouve la version du profil qui a cette courbe. Cherché seulement quand aucun
    /// autre profil n'a cette courbe : si un autre profil sonne exactement pareil, le
    /// confondre ne change rien à ce qu'on entend en l'activant.
    fn retrouver_autre_version(
        &self,
        mode: &Mode,
        profil_id: &str,
        version_reference: u32,
    ) -> Option<u32> {
        let Mode::ProfilContreProfil { autre, .. } = mode else {
            return None;
        };
        let profil = self.profils.iter().find(|p| p.id() == profil_id)?;
        profil
            .versions()
            .iter()
            .rev()
            .find(|v| v.numero != version_reference && &v.courbe == autre)
            .map(|v| v.numero)
    }

    /// Donne au test qui vient d'être créé la dernière appli vue au premier plan : sans
    /// cela, le premier passage n'en noterait aucune (elle n'est relevée qu'une fois par
    /// seconde, et seulement quand elle change).
    fn donner_premier_plan_au_test(&mut self) {
        if let (Some(appli), Some(test)) = (self.premier_plan.clone(), self.test.as_mut()) {
            // Quand Retro EQ joue le son, l'appli au premier plan n'a rien à voir avec ce
            // qu'on juge : la noter fausserait l'Empreinte.
            if test.son.is_some() {
                return;
            }
            // Aucun effet attendu : le déroulement note l'appli, rien d'autre.
            let _ = test.deroulement.traiter(Evenement::PremierPlan(appli), 0);
        }
    }

    /// Les identifiants des journaux de test présents sur le disque, triés.
    fn ids_journaux(&self) -> Vec<String> {
        let Ok(dossier) = std::fs::read_dir(self.depot.dossier().join("tests")) else {
            return Vec::new();
        };
        let mut ids: Vec<String> = dossier
            .filter_map(|e| e.ok())
            .filter_map(|e| {
                let chemin = e.path();
                (chemin.extension().and_then(|x| x.to_str()) == Some("jsonl"))
                    .then(|| chemin.file_stem().map(|s| s.to_string_lossy().into_owned()))
                    .flatten()
            })
            .collect();
        ids.sort();
        ids
    }

    /// Refait « Ton résultat » au démarrage, d'après le journal du dernier test fini du
    /// profil actif : sans cela, l'écran serait vide après chaque relance alors que le
    /// journal garde `TestTermine { resultat }`. La courbe de référence, la version de
    /// référence et l'autre profil viennent du début du journal ; la version ajoutée par le
    /// test est celle du profil dont l'origine est ce test.
    fn retrouver_dernier_resultat(&mut self) {
        let Some(actif) = self.actif.clone() else {
            return;
        };
        // (heure de fin, résultat reconstruit) du plus récent.
        let mut dernier: Option<(u64, DernierResultat)> = None;
        for id in self.ids_journaux() {
            let Ok(lecture) = self.depot.lire_journal(&id) else {
                continue;
            };
            let Some(Entree::TestDemarre {
                profil_id,
                version_reference,
                courbe_reference,
                mode,
                ..
            }) = lecture.entrees.first()
            else {
                continue;
            };
            if *profil_id != actif {
                continue;
            }
            let Some((resultat, fin_ms)) = lecture.entrees.iter().find_map(|e| match e {
                Entree::TestTermine {
                    resultat,
                    horodatage_ms,
                } => Some((resultat, *horodatage_ms)),
                _ => None,
            }) else {
                continue;
            };
            if dernier.as_ref().is_some_and(|(t, _)| *t > fin_ms) {
                continue;
            }
            let sur_zones = !matches!(mode, Mode::ProfilContreProfil { .. });
            let version_nouvelle = self.profil(&actif).ok().and_then(|p| {
                p.versions()
                    .iter()
                    .find(|v| matches!(&v.origine, Origine::Test { test_id } if *test_id == id))
                    .map(|v| v.numero)
            });
            // Un résultat « par zones » dont la version n'a jamais été enregistrée (arrêt
            // brutal juste après la fin) ne pourrait pas être activé : on ne le montre pas.
            if sur_zones && version_nouvelle.is_none() {
                continue;
            }
            let autre = self.retrouver_autre_profil(mode, &actif);
            let autre_version = match autre {
                None => self.retrouver_autre_version(mode, &actif, *version_reference),
                Some(_) => None,
            };
            dernier = Some((
                fin_ms,
                DernierResultat {
                    resultat: resultat.clone(),
                    profil_id: actif.clone(),
                    courbe_reference: courbe_reference.clone(),
                    version_reference: *version_reference,
                    version_nouvelle,
                    autre,
                    autre_version,
                    // Un journal d'avant le ticket 26 n'a pas d'écart : les duels sont là,
                    // sans mesure, et l'écran le dit.
                    duels: duels_clos_du_journal(&lecture.entrees).unwrap_or_default(),
                },
            ));
        }
        self.resultat = dernier.map(|(_, r)| r);
    }

    // ----- Petits outils -----

    fn date(&self, t: u64) -> String {
        dates::rfc3339(t, self.options.decalage_minutes)
    }

    /// Une source de hasard neuve à chaque tirage. Avec une graine fixée (tests), chaque
    /// tirage en dérive une différente, pour que deux tests de suite n'aient pas le même plan.
    fn hasard(&mut self) -> HasardSource {
        self.tirages += 1;
        match self.options.graine {
            Some(graine) => {
                HasardSource::Graine(HasardGraine::new(graine.wrapping_add(self.tirages)))
            }
            None => HasardSource::Reel(HasardReel::new()),
        }
    }

    fn annoncer(&mut self, texte: impl Into<String>) {
        // Une erreur déjà en attente ne doit pas être remplacée par une confirmation.
        if self.annonce.as_ref().is_some_and(|a| a.erreur) {
            return;
        }
        self.annonce = Some(Annonce {
            texte: texte.into(),
            erreur: false,
            annuler: None,
        });
    }

    fn signaler(&mut self, erreur: ErreurControleur) {
        self.annonce = Some(Annonce {
            texte: textes::erreur(&erreur, self.reglages.langue),
            erreur: true,
            annuler: None,
        });
    }

    /// La langue de l'interface en ce moment.
    pub fn langue(&self) -> Langue {
        self.reglages.langue
    }

    /// Exécute une action : son message de réussite devient une annonce, son erreur aussi.
    fn tenter(&mut self, action: impl FnOnce(&mut Self) -> Issue<Option<String>>) -> bool {
        match action(self) {
            Ok(Some(message)) => {
                self.annoncer(message);
                true
            }
            Ok(None) => true,
            Err(e) => {
                self.signaler(e);
                false
            }
        }
    }

    fn profil(&self, id: &str) -> Issue<&Profil> {
        self.profils
            .iter()
            .find(|p| p.id() == id)
            .ok_or(ErreurControleur::ProfilInconnu)
    }

    fn profil_mut(&mut self, id: &str) -> Issue<&mut Profil> {
        self.profils
            .iter_mut()
            .find(|p| p.id() == id)
            .ok_or(ErreurControleur::ProfilInconnu)
    }

    fn profil_actif(&self) -> Issue<&Profil> {
        let id = self.actif.as_deref().ok_or(ErreurControleur::AucunProfil)?;
        self.profil(id).map_err(|_| ErreurControleur::AucunProfil)
    }

    fn exiger_pas_de_test(&self) -> Issue<()> {
        if self.test_en_cours() {
            Err(ErreurControleur::TestEnCours)
        } else {
            Ok(())
        }
    }

    fn sauver_reglages(&mut self) {
        if let Err(e) = self.depot.sauver_reglages(&self.reglages) {
            self.signaler(e.into());
        }
    }

    /// Un identifiant de profil libre, utilisable comme nom de fichier.
    fn nouvel_id(&self, t: u64) -> String {
        let base = format!("p{t}");
        let mut id = base.clone();
        let mut n = 2;
        // Les profils rangés comptent aussi : leur fichier est toujours là.
        let pris = |id: &str| {
            self.profils
                .iter()
                .chain(&self.ranges)
                .any(|p| p.id() == id)
        };
        while pris(&id) {
            id = format!("{base}-{n}");
            n += 1;
        }
        id
    }

    fn ajouter_profil(&mut self, profil: Profil) -> Issue<()> {
        self.depot.sauver_profil(&profil)?;
        self.profils.push(profil);
        self.profils.sort_by(|a, b| a.id().cmp(b.id()));
        Ok(())
    }

    // ----- Moteur -----

    /// Le moteur peut-il recevoir une courbe ? Non s'il est absent, et non tant que
    /// l'utilisateur n'a pas donné son accord : avant, rien n'est écrit chez Equalizer APO.
    fn moteur_utilisable(&self) -> bool {
        !self.options.moteur_absent && self.reglages.moteur_autorise
    }

    fn appliquer_au_moteur(&mut self, courbe: &Courbe) -> Issue<()> {
        if self.moteur_utilisable() {
            self.moteur.appliquer(courbe)?;
            self.noter_courbe_moteur(courbe.clone());
        }
        Ok(())
    }

    /// Retient ce que le moteur fait entendre, pour le retirer du son capté.
    fn noter_courbe_moteur(&mut self, courbe: Courbe) {
        self.courbe_moteur = courbe;
        self.generation_moteur += 1;
        // Toute autre courbe met fin à l'écoute avant / après.
        self.avant_apres = None;
        // Et à une séance de pavé : son point ne s'entend plus.
        if self.pave.as_ref().is_some_and(|s| !s.finie()) {
            self.pave = None;
        }
        // Le moteur vient d'accepter ce que le contrôleur voulait : plus rien à retenter.
        self.reference_a_remettre = None;
    }

    /// Une référence refusée attend-elle encore d'être remise ?
    pub fn reference_a_remettre(&self) -> bool {
        self.reference_a_remettre.is_some()
    }

    /// Retente de remettre la référence refusée, si son heure est venue (ou tout de suite
    /// si `forcer`). En cas de nouvel échec, la tentative suivante est repoussée.
    fn retenter_reference(&mut self, t: u64, forcer: bool) {
        let Some((courbe, prochaine)) = self.reference_a_remettre.clone() else {
            return;
        };
        if !forcer && t < prochaine {
            return;
        }
        // Une réussite vide `reference_a_remettre` (voir `noter_courbe_moteur`).
        if self.appliquer_au_moteur(&courbe).is_err() {
            self.reference_a_remettre = Some((courbe, t + DELAI_NOUVELLE_TENTATIVE_MS));
        }
    }

    /// La courbe de tous les jours : le brouillon de l'égaliseur s'il y en a un, sinon la
    /// version active du profil actif.
    fn courbe_du_jour(&self) -> Option<Courbe> {
        match &self.brouillon {
            Some(b) => Some(b.courbe()),
            None => self
                .profil_actif()
                .ok()
                .map(|p| p.version_active().courbe.clone()),
        }
    }

    /// Met dans le moteur ce qui doit s'entendre hors test.
    fn appliquer_courbe_du_jour(&mut self) -> Issue<()> {
        if !self.moteur_utilisable() {
            return Ok(());
        }
        if self.reglages.egaliseur_coupe {
            self.moteur.couper()?;
            self.noter_courbe_moteur(Courbe::default());
        } else if let Some(courbe) = self.courbe_du_jour() {
            self.moteur.appliquer(&courbe)?;
            self.noter_courbe_moteur(courbe);
        }
        Ok(())
    }

    /// Note dans `etat-moteur.json` la courbe qui doit être active : c'est elle qui sera
    /// remise au prochain démarrage. Jamais une variante, jamais un brouillon.
    fn sauver_etat_moteur(&mut self) -> Issue<()> {
        let Ok(profil) = self.profil_actif() else {
            return Ok(());
        };
        let etat = EtatMoteurSauve {
            courbe: profil.version_active().courbe.clone(),
            profil_id: Some(profil.id().to_string()),
            version: Some(profil.numero_actif()),
        };
        self.depot.sauver_etat_moteur(&etat)?;
        Ok(())
    }

    /// Le bouton « Continuer » du premier lancement : l'accord pour écrire dans la
    /// configuration audio. C'est seulement à partir d'ici que le moteur reçoit une courbe.
    pub fn autoriser_moteur(&mut self) {
        if self.reglages.moteur_autorise {
            return;
        }
        self.reglages.moteur_autorise = true;
        self.sauver_reglages();
        self.tenter(|c| {
            c.appliquer_courbe_du_jour()?;
            Ok((!c.options.moteur_absent)
                .then(|| textes::annonce_moteur_autorise(c.reglages.langue).to_string()))
        });
    }

    /// « Rendre le son d'origine » : la configuration d'Equalizer APO redevient celle
    /// d'avant Retro EQ, et l'accord est retiré.
    pub fn rendre_son_origine(&mut self, t: u64) {
        if self.test_en_cours() {
            self.arreter_test(t);
        }
        self.tenter(|c| {
            if !c.options.moteur_absent {
                c.moteur.retirer()?;
                c.noter_courbe_moteur(Courbe::default());
            }
            c.reglages.moteur_autorise = false;
            c.sauver_reglages();
            // Une ancienne copie de la configuration, différente de ce qui vient d'être
            // rendu, est restée sur le disque : on dit où.
            let copie = c
                .moteur
                .copie_de_securite()
                .filter(|_| !c.options.moteur_absent);
            Ok(Some(textes::annonce_son_origine(
                copie.as_deref().map(|p| p.display().to_string()).as_deref(),
                c.reglages.langue,
            )))
        });
    }

    /// Coupe ou remet l'égaliseur (Ctrl+Maj+0). Le moteur reste en place, à plat.
    pub fn basculer_egaliseur(&mut self) {
        // Tant que l'accord n'est pas donné, il n'y a rien à couper : on le dit.
        if !self.reglages.moteur_autorise && !self.options.moteur_absent {
            self.annonce = Some(Annonce {
                texte: textes::annonce_pas_encore_active(self.reglages.langue).to_string(),
                erreur: true,
                annuler: None,
            });
            return;
        }
        self.tenter(|c| {
            c.exiger_pas_de_test()?;
            c.reglages.egaliseur_coupe = !c.reglages.egaliseur_coupe;
            c.sauver_reglages();
            c.appliquer_courbe_du_jour()?;
            Ok(Some(
                textes::annonce_egaliseur(c.reglages.egaliseur_coupe, c.reglages.langue)
                    .to_string(),
            ))
        });
    }

    /// Les sorties audio que le moteur connaît, pour l'autotest.
    pub fn sorties_moteur(&self) -> Vec<SortieAudio> {
        if self.options.moteur_absent {
            return Vec::new();
        }
        self.moteur.sorties().unwrap_or_default()
    }

    pub fn etat_moteur(&self) -> EtatMoteurVue {
        if self.options.moteur_absent {
            return EtatMoteurVue::Absent;
        }
        match self.moteur.etat() {
            EtatMoteur::Absent => EtatMoteurVue::Absent,
            EtatMoteur::Inactif => EtatMoteurVue::Inactif,
            EtatMoteur::Actif => EtatMoteurVue::Actif,
        }
    }

    // ----- Égaliseur -----

    fn brouillon_ou_actif(&self) -> Brouillon {
        match &self.brouillon {
            Some(b) => b.clone(),
            None => {
                let courbe = self
                    .profil_actif()
                    .map(|p| p.version_active().courbe.clone())
                    .unwrap_or_default();
                Brouillon::depuis(&courbe)
            }
        }
    }

    /// Change le brouillon et le fait entendre tout de suite.
    fn modifier_brouillon(&mut self, modifier: impl FnOnce(&mut Brouillon)) {
        self.tenter(|c| {
            c.exiger_pas_de_test()?;
            c.profil_actif()?;
            let mut brouillon = c.brouillon_ou_actif();
            modifier(&mut brouillon);
            c.brouillon = Some(brouillon);
            c.appliquer_courbe_du_jour()?;
            Ok(None)
        });
    }

    /// Bouge le fader `bande` (0 à 9). Le gain est borné à ±12 dB et arrondi au dixième.
    pub fn regler_bande(&mut self, bande: usize, gain_db: f64) {
        if bande >= 10 || !gain_db.is_finite() {
            return;
        }
        let gain = (gain_db.clamp(-GAIN_MAX_DB, GAIN_MAX_DB) * 10.0).round() / 10.0;
        self.modifier_brouillon(|b| b.faders.gains[bande] = gain);
    }

    /// Règle le préampli à la main (sans effet tant que l'automatique est actif).
    pub fn regler_preampli(&mut self, preampli_db: f64) {
        if !preampli_db.is_finite() {
            return;
        }
        self.modifier_brouillon(|b| {
            if !b.preampli_auto {
                b.preampli_db = preampli_db.clamp(PREAMPLI_MIN_DB, 0.0);
            }
        });
    }

    /// Passe du préampli automatique au manuel et retour. Le manuel part de la valeur
    /// automatique : basculer ne change rien à ce qu'on entend.
    pub fn basculer_preampli_auto(&mut self) {
        self.modifier_brouillon(|b| {
            if b.preampli_auto {
                b.preampli_db = b.courbe().preampli_db;
            }
            b.preampli_auto = !b.preampli_auto;
        });
    }

    /// Remet tout à plat dans le brouillon (la version enregistrée ne bouge pas).
    pub fn remettre_a_plat(&mut self) {
        self.modifier_brouillon(|b| {
            b.faders.gains = [0.0; 10];
            b.faders.supplementaires.clear();
            b.preampli_db = 0.0;
        });
    }

    /// Jette le brouillon : on réentend la version active.
    pub fn annuler_egaliseur(&mut self) {
        self.brouillon = None;
        self.tenter(|c| {
            c.appliquer_courbe_du_jour()?;
            Ok(None)
        });
    }

    /// Enregistre le brouillon comme nouvelle version du profil actif, et l'active.
    /// L'ancienne version reste là : on peut y revenir depuis « Mes profils ».
    pub fn enregistrer_egaliseur(&mut self, t: u64) {
        self.tenter(|c| {
            c.exiger_pas_de_test()?;
            let Some(brouillon) = c.brouillon.clone() else {
                return Ok(None);
            };
            let date = c.date(t);
            let id = c.profil_actif()?.id().to_string();
            let profil = c.profil_mut(&id)?;
            let pas = profil.version_active().pas_par_zone;
            let numero = profil.ajouter_version(brouillon.courbe(), Origine::Manuel, pas, date);
            profil.activer(numero)?;
            let (profil, nom) = (profil.clone(), profil.nom().to_string());
            c.depot.sauver_profil(&profil)?;
            c.brouillon = None;
            c.sauver_etat_moteur()?;
            c.appliquer_courbe_du_jour()?;
            Ok(Some(textes::annonce_version_enregistree(
                numero,
                &nom,
                c.reglages.langue,
            )))
        });
    }

    /// « Vérifier en duel » depuis l'Égaliseur : enregistre le réglage en cours comme une
    /// nouvelle version, puis la compare à l'aveugle à celle qu'elle remplace. Rend vrai si
    /// le test est parti. Si aucun test n'est possible, rien n'est enregistré : le réglage
    /// reste en cours et l'annonce dit pourquoi.
    pub fn verifier_egaliseur(&mut self, t: u64) -> bool {
        let pret = if self.test_en_cours() {
            Err(ErreurControleur::TestEnCours)
        } else if self.options.moteur_absent {
            Err(ErreurControleur::MoteurAbsent)
        } else if !self.reglages.moteur_autorise {
            Err(ErreurControleur::MoteurNonAutorise)
        } else {
            self.profil_actif()
                .map(|p| (p.id().to_string(), p.numero_actif()))
        };
        let (id, avant) = match pret {
            Ok(depart) => depart,
            Err(erreur) => {
                self.signaler(erreur);
                return false;
            }
        };
        if self.brouillon.is_some() {
            self.enregistrer_egaliseur(t);
        }
        // Rien de nouveau (enregistrement raté, ou rien n'avait changé) : pas de duel.
        if self.profil(&id).map(Profil::numero_actif).ok() == Some(avant) {
            return false;
        }
        self.comparer_version(avant, t)
    }

    /// Avant de quitter le profil ou l'appli : les changements pas encore enregistrés
    /// deviennent une version, comme si l'utilisateur avait cliqué « Enregistrer ». « Rien
    /// n'est jamais supprimé » vaut aussi pour eux. Rend la phrase qui le dit, ou `None` s'il
    /// n'y avait rien à garder (pas de brouillon, ou un brouillon revenu à la version active).
    fn garder_brouillon(&mut self, t: u64) -> Issue<Option<String>> {
        let Some(brouillon) = &self.brouillon else {
            return Ok(None);
        };
        let courbe = brouillon.courbe();
        let date = self.date(t);
        // On travaille sur une copie : si l'écriture sur le disque échoue, ni le profil en
        // mémoire ni le brouillon n'ont bougé.
        let mut profil = self.profil_actif()?.clone();
        // On compare au réglage relu dans les faders, pas à la courbe d'origine : le passage
        // par les faders peut réordonner les filtres sans rien changer au son.
        let intacte = Brouillon::depuis(&profil.version_active().courbe).courbe() == courbe;
        if intacte {
            self.brouillon = None;
            return Ok(None);
        }
        let pas = profil.version_active().pas_par_zone;
        let numero = profil.ajouter_version(courbe, Origine::Manuel, pas, date);
        profil.activer(numero)?;
        self.depot.sauver_profil(&profil)?;
        let phrase = textes::annonce_brouillon_garde(numero, profil.nom(), self.reglages.langue);
        let id = profil.id().to_string();
        *self.profil_mut(&id)? = profil;
        self.brouillon = None;
        Ok(Some(phrase))
    }

    // ----- Profils -----

    /// Active un profil : sa version active devient ce qu'on entend. Les changements en cours
    /// dans l'égaliseur sont gardés avant (voir [`Self::garder_brouillon`]).
    pub fn activer_profil(&mut self, id: &str, t: u64) {
        self.tenter(|c| {
            c.exiger_pas_de_test()?;
            let nom = c.profil(id)?.nom().to_string();
            let garde = c.garder_brouillon(t)?;
            c.actif = Some(id.to_string());
            c.sauver_etat_moteur()?;
            c.appliquer_courbe_du_jour()?;
            Ok(Some(textes::a_la_suite(
                textes::annonce_profil_active(&nom, c.reglages.langue),
                garde,
            )))
        });
    }

    /// Active le n-ième profil de la liste (Ctrl+Maj+1 à 4), à partir de 1.
    pub fn activer_profil_numero(&mut self, rang: usize, t: u64) {
        if let Some(id) = rang
            .checked_sub(1)
            .and_then(|i| self.profils.get(i))
            .map(|p| p.id().to_string())
        {
            self.activer_profil(&id, t);
        }
    }

    /// Rend active une version d'un profil. Toujours réversible : aucune version ne disparaît.
    pub fn activer_version(&mut self, id: &str, numero: u32, t: u64) {
        self.tenter(|c| {
            c.exiger_pas_de_test()?;
            // Seulement si la version demandée existe : sinon rien ne doit bouger.
            if c.profil(id)?.version(numero).is_none() {
                return Err(ErreurProfil::VersionInconnue(numero).into());
            }
            let garde = if c.actif.as_deref() == Some(id) {
                c.garder_brouillon(t)?
            } else {
                None
            };
            let profil = c.profil_mut(id)?;
            profil.activer(numero)?;
            let (profil, nom) = (profil.clone(), profil.nom().to_string());
            c.depot.sauver_profil(&profil)?;
            if c.actif.as_deref() == Some(id) {
                c.sauver_etat_moteur()?;
                c.appliquer_courbe_du_jour()?;
            }
            Ok(Some(textes::a_la_suite(
                textes::annonce_version_activee(numero, &nom, c.reglages.langue),
                garde,
            )))
        });
    }

    pub fn renommer_profil(&mut self, id: &str, nom: &str) {
        let nom = nom.trim().to_string();
        if nom.is_empty() {
            return;
        }
        self.tenter(|c| {
            let profil = c.profil_mut(id)?;
            profil.renommer(nom);
            let profil = profil.clone();
            c.depot.sauver_profil(&profil)?;
            Ok(None)
        });
    }

    /// Copie un profil : la copie part de sa version active. Rend l'identifiant de la copie.
    pub fn dupliquer_profil(&mut self, id: &str, t: u64) -> Option<String> {
        let mut nouveau = None;
        self.tenter(|c| {
            let source = c.profil(id)?;
            let version = source.version_active();
            let nom = textes::copie_de(source.nom(), c.reglages.langue);
            let copie = Profil::nouveau(
                c.nouvel_id(t),
                nom.clone(),
                version.courbe.clone(),
                version.origine.clone(),
                c.date(t),
            );
            nouveau = Some(copie.id().to_string());
            c.ajouter_profil(copie)?;
            Ok(Some(textes::annonce_profil_cree(&nom, c.reglages.langue)))
        });
        nouveau
    }

    /// Crée un profil à partir d'un preset livré avec l'appli. Rend son identifiant.
    pub fn creer_depuis_preset(&mut self, nom_preset: &str, t: u64) -> Option<String> {
        let mut nouveau = None;
        self.tenter(|c| {
            let l = c.reglages.langue;
            // Le nom reçu est celui affiché dans la langue courante (ou le nom d'origine).
            let preset = retro_core::presets()
                .into_iter()
                .find(|p| p.nom == nom_preset || textes::nom_preset(p.nom, l) == nom_preset)
                .ok_or(ErreurControleur::ProfilInconnu)?;
            let nom = textes::nom_preset(preset.nom, l);
            let profil = Profil::nouveau(
                c.nouvel_id(t),
                nom.clone(),
                preset.courbe.avec_preampli_auto(),
                Origine::Preset,
                c.date(t),
            );
            nouveau = Some(profil.id().to_string());
            c.ajouter_profil(profil)?;
            Ok(Some(textes::annonce_profil_cree(&nom, l)))
        });
        nouveau
    }

    // ----- Import et export -----

    /// À demander avant d'ouvrir la boîte de dialogue d'import : pas pendant un test. La
    /// boîte bloque la boucle d'événements tant qu'elle est ouverte ; en plein duel, plus
    /// rien ne changerait de passage ni ne mettrait le test en pause, et la variante
    /// resterait active. Rend faux (et le dit) si l'import doit attendre.
    pub fn preparer_import(&mut self) -> bool {
        self.tenter(|c| {
            c.exiger_pas_de_test()?;
            Ok(None)
        })
    }

    /// Importe un fichier Peace, Equalizer APO ou AutoEQ comme nouveau profil (pas activé).
    /// Rend l'identifiant du profil créé. Refusé pendant un test (voir `preparer_import`).
    pub fn importer(&mut self, chemin: &Path, t: u64) -> Option<String> {
        let mut nouveau = None;
        self.tenter(|c| {
            c.exiger_pas_de_test()?;
            let l = c.reglages.langue;
            let octets = std::fs::read(chemin).map_err(|source| ErreurControleur::Fichier {
                action: ActionFichier::Lecture,
                chemin: chemin.to_path_buf(),
                source,
            })?;
            // Peace écrit parfois en Windows-1252 : on lit ce qui est lisible plutôt que de refuser.
            let texte = String::from_utf8_lossy(&octets);
            let nom_fichier = chemin
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let format = formats::detecter_format(&texte, &nom_fichier)
                .ok_or(ErreurControleur::FormatInconnu)?;
            let (import, nom_format) = match format {
                Format::EqualizerApo => (formats::equalizer_apo::lire(&texte)?, "equalizer_apo"),
                Format::AutoEq => (formats::autoeq::lire(&texte, &nom_fichier)?, "autoeq"),
                Format::Peace => (formats::peace::lire(&texte)?, "peace"),
                Format::Wavelet => (formats::wavelet::lire(&texte)?, "wavelet"),
            };
            let ecart = import.ecart_max_db;
            let nom = import.nom.clone().unwrap_or_else(|| {
                chemin
                    .file_stem()
                    .map(|n| formats::sans_suffixe_squig(&n.to_string_lossy()).to_string())
                    .unwrap_or_else(|| textes::profil_importe(l).to_string())
            });
            let (id, mut annonce) = c.creer_profil_importe(import, nom, nom_format, t)?;
            if let Some(e) = ecart {
                annonce = format!("{annonce} {}", textes::annonce_ecart_import(e, l));
            }
            nouveau = Some(id);
            Ok(Some(annonce))
        });
        nouveau
    }

    /// Crée le profil d'un fichier lu (préampli automatique, origine « import ») et rend son
    /// identifiant avec le compte rendu honnête de l'import. Commun à l'import d'un fichier
    /// et à celui de la base AutoEQ : même chemin, même résumé.
    fn creer_profil_importe(
        &mut self,
        import: formats::Import,
        nom: String,
        format: &str,
        t: u64,
    ) -> Issue<(String, String)> {
        let l = self.reglages.langue;
        // Préampli automatique : un fichier venu d'ailleurs ne doit pas pouvoir saturer.
        let (fichier, auto) = (import.courbe.preampli_db, import.courbe.preampli_auto_db());
        let profil = Profil::nouveau(
            self.nouvel_id(t),
            nom.clone(),
            import.courbe.avec_preampli_auto(),
            Origine::Import {
                format: format.to_string(),
            },
            self.date(t),
        );
        let id = profil.id().to_string();
        self.ajouter_profil(profil)?;
        // Les commentaires et les lignes éteintes ne sont pas une perte : le résumé ne
        // compte que ce qui change le son, et à part ce qui a été repris de façon approchée.
        let mut laissees: Vec<(&'static str, usize)> = Vec::new();
        for ligne in import.ignores.iter().filter(|l| l.raison.change_le_son()) {
            let raison = textes::raison_ignoree(&ligne.raison, l);
            match laissees.iter_mut().find(|(r, _)| *r == raison) {
                Some((_, n)) => *n += 1,
                None => laissees.push((raison, 1)),
            }
        }
        let approchees = import
            .ignores
            .iter()
            .filter(|l| l.raison == formats::RaisonIgnoree::Approximation)
            .count();
        // Le préampli du fichier n'est pas repris : on dit quand l'écart s'entend.
        let preampli = ((fichier - auto).abs() > 0.5).then_some((fichier, auto));
        let annonce = textes::annonce_import(&nom, format, &laissees, approchees, preampli, l);
        Ok((id, annonce))
    }

    fn ecrire_export(&mut self, nom: &str, courbe: &Courbe, format: &str) -> Issue<Option<String>> {
        let l = self.reglages.langue;
        let (contenu, suffixe) = match format {
            "peace" => (formats::peace::ecrire(courbe), ".peace"),
            "apo" => (formats::equalizer_apo::ecrire(courbe), ".txt"),
            "autoeq" => (formats::autoeq::ecrire(courbe), " ParametricEQ.txt"),
            "wavelet" => (
                formats::wavelet::exporter(|f| courbe.reponse_db(f), courbe.preampli_db),
                " GraphicEQ.txt",
            ),
            "fiche" => (textes::fiche(nom, courbe, l), textes::suffixe_fiche(l)),
            _ => return Err(ErreurControleur::FormatInconnu),
        };
        // Le nom du profil devient un nom de fichier : on retire ce que Windows refuse.
        let propre: String = nom
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || " -_".contains(c) {
                    c
                } else {
                    '-'
                }
            })
            .collect();
        let dossier = self.options.dossier_export.clone();
        let chemin = dossier.join(format!("{}{suffixe}", propre.trim()));
        std::fs::create_dir_all(&dossier)
            .and_then(|_| std::fs::write(&chemin, contenu))
            .map_err(|source| ErreurControleur::Fichier {
                action: ActionFichier::Ecriture,
                chemin: chemin.clone(),
                source,
            })?;
        Ok(Some(textes::annonce_export(
            &chemin.display().to_string(),
            l,
        )))
    }

    /// Exporte la version active d'un profil. `format` : « peace », « apo », « autoeq », « wavelet »,
    /// ou « fiche » (les valeurs à recopier à la main).
    pub fn exporter_profil(&mut self, id: &str, format: &str) {
        self.tenter(|c| {
            let profil = c.profil(id)?;
            let nom = format!("{} v{}", profil.nom(), profil.numero_actif());
            let courbe = profil.version_active().courbe.clone();
            c.ecrire_export(&nom, &courbe, format)
        });
    }

    /// Exporte le profil actif (page Réglages).
    pub fn exporter_profil_actif(&mut self, format: &str) {
        match self.actif.clone() {
            Some(id) => self.exporter_profil(&id, format),
            None => self.signaler(ErreurControleur::AucunProfil),
        }
    }

    /// Exporte la courbe proposée par le dernier test.
    pub fn exporter_resultat(&mut self, format: &str) {
        self.tenter(|c| {
            let dernier = c.resultat.as_ref().ok_or(ErreurControleur::AucunResultat)?;
            let nom =
                textes::nom_export_resultat(c.profil(&dernier.profil_id)?.nom(), c.reglages.langue);
            let courbe = dernier.resultat.nouvelle_courbe.clone();
            c.ecrire_export(&nom, &courbe, format)
        });
    }

    // ----- Réglages -----

    pub fn choisir_langue(&mut self, code: &str) {
        // Un code inconnu laisse la langue en place.
        if let Some(langue) = Langue::depuis_code(code) {
            self.reglages.langue = langue;
        }
        self.sauver_reglages();
    }

    pub fn regler_rail(&mut self, rail: bool) {
        self.reglages.navigation = if rail {
            Navigation::Rail
        } else {
            Navigation::Onglets
        };
        self.sauver_reglages();
    }

    pub fn regler_fermer_reduit(&mut self, valeur: bool) {
        self.reglages.fermer_reduit = valeur;
        self.sauver_reglages();
    }

    pub fn regler_mini_fenetre(&mut self, valeur: bool) {
        self.reglages.mini_fenetre = valeur;
        self.sauver_reglages();
    }

    pub fn regler_bip(&mut self, valeur: bool) {
        self.reglages.bip = valeur;
        self.sauver_reglages();
    }

    /// Les combinaisons des raccourcis globaux (ADR-0015).
    pub fn touches(&self) -> &Touches {
        &self.reglages.touches
    }

    /// Une phrase à montrer un instant, décidée hors du contrôleur (la saisie d'un raccourci
    /// demande au système, que le contrôleur ne connaît pas).
    pub fn montrer_annonce(&mut self, texte: String, erreur: bool) {
        self.annonce = Some(Annonce {
            texte,
            erreur,
            annuler: None,
        });
    }

    pub fn regler_touches(&mut self, touches: Touches) {
        self.reglages.touches = touches;
        self.sauver_reglages();
    }

    pub fn regler_pause_appels(&mut self, valeur: bool) {
        self.reglages.pause_appels = valeur;
        self.sauver_reglages();
    }

    /// L'intervalle par défaut des prochains tests, en secondes (borné à 3 s – 2 min).
    pub fn regler_intervalle(&mut self, secondes: u32) {
        let ms = retro_core::reglages::borner_intervalle(secondes.saturating_mul(1000));
        self.reglages.intervalle_ms = ms;
        self.choix.intervalle_s = ms / 1000;
        self.sauver_reglages();
    }

    pub fn fermer_reduit(&self) -> bool {
        self.reglages.fermer_reduit
    }

    // ----- Test -----

    /// Un test est commencé et pas fini.
    pub fn test_en_cours(&self) -> bool {
        self.verification_en_cours() || self.duels_en_cours()
    }

    /// Un test par duels (ou le duel d'essai) est commencé et pas fini.
    fn duels_en_cours(&self) -> bool {
        self.test.as_ref().is_some_and(|t| {
            !matches!(
                t.deroulement.vue(0).etat,
                EtatTest::Termine | EtatTest::Abandonne
            )
        })
    }

    fn etat_test(&self) -> Option<EtatTest> {
        self.test.as_ref().map(|t| t.deroulement.vue(0).etat)
    }

    /// Les touches F6 à F10 doivent-elles être prises ? Seulement quand une réponse peut
    /// arriver : en écoute, en attente, ou pendant un appel (le test repart tout seul).
    /// En pause voulue ou une fois fini, elles sont rendues aux jeux (ADR-0008).
    pub fn touches_de_test_actives(&self) -> bool {
        if let Some(etat) = self.etat_verification() {
            return matches!(
                etat,
                EtatAbx::EnEssai | EtatAbx::EnPause(RaisonPause::Appel)
            );
        }
        matches!(
            self.etat_test(),
            Some(
                EtatTest::EnEcoute { .. }
                    | EtatTest::AttenteReponse
                    | EtatTest::EnPause {
                        raison: RaisonPause::Appel
                    }
            )
        )
    }

    /// Maintenir F6 ou F8 fait-il écouter ce côté ? Pendant tout un duel (ticket 34).
    pub fn reecoute_possible(&self) -> bool {
        if let Some(etat) = self.etat_verification() {
            return etat == EtatAbx::EnEssai;
        }
        matches!(
            self.etat_test(),
            Some(EtatTest::EnEcoute { .. } | EtatTest::AttenteReponse)
        )
    }

    /// La mini-fenêtre doit-elle être visible ?
    pub fn mini_fenetre_voulue(&self) -> bool {
        self.reglages.mini_fenetre && self.touches_de_test_actives() && !self.plein_ecran
    }

    /// Mémorise les choix de l'écran « Nouveau test » (ils servent aussi à Ctrl+Alt+Entrée).
    pub fn choisir_test(&mut self, choix: ChoixTest) {
        if choix.mode != self.choix.mode {
            self.arreter_ecoute();
        }
        self.choix = choix;
    }

    fn mode_choisi(&self) -> Issue<(Mode, Option<(String, String)>)> {
        let duels = if self.choix.precis { 12 } else { 6 };
        match self.choix.mode.as_str() {
            "duels-en-jeu" => Ok((
                Mode::DuelsEnJeu {
                    precis: self.choix.precis,
                },
                None,
            )),
            "une-zone" => {
                let zone = Zone::TOUTES
                    .get(self.choix.zone)
                    .copied()
                    .unwrap_or(Zone::Graves);
                Ok((Mode::UneSeuleZone { zone, duels }, None))
            }
            "musique" => Ok((
                Mode::DuelsEnJeu {
                    precis: self.choix.precis,
                },
                None,
            )),
            "echantillons" => Ok((
                Mode::UneSeuleZone {
                    zone: self.echantillon_choisi().zone(),
                    duels: 6,
                },
                None,
            )),
            "parcours" => Ok((Mode::Parcours, None)),
            "tournoi" => Ok((Mode::Tournoi, None)),
            "profil-contre-profil" => {
                let autre = self
                    .profils
                    .iter()
                    .find(|p| {
                        p.nom() == self.choix.autre_profil && Some(p.id()) != self.actif.as_deref()
                    })
                    .ok_or(ErreurControleur::AutreProfilManquant)?;
                Ok((
                    Mode::ProfilContreProfil {
                        autre: autre.version_active().courbe.clone(),
                        duels,
                    },
                    Some((autre.id().to_string(), autre.nom().to_string())),
                ))
            }
            _ => Err(ErreurControleur::ModeIndisponible),
        }
    }

    /// Ce que les tests finis de ce profil apprennent au suivant, du plus ancien au plus
    /// récent : les couples (zone, sens) déjà joués, et les indices du dernier test, qui
    /// passeront en tête du plan (ADR-0005). Tout est relu dans les journaux.
    fn historique_plan(&self, profil_id: &str) -> HistoriquePlan {
        let mut historique = HistoriquePlan::depuis_zones(&[]);
        let ids = self.ids_journaux();
        for id in ids {
            let Ok(lecture) = self.depot.lire_journal(&id) else {
                continue;
            };
            let Some(Entree::TestDemarre { profil_id: p, .. }) = lecture.entrees.first() else {
                continue;
            };
            let resultat = lecture.entrees.iter().find_map(|e| match e {
                Entree::TestTermine { resultat, .. } => Some(resultat),
                _ => None,
            });
            if let (true, Some(resultat)) = (p == profil_id, resultat) {
                // Les duels joués, pas ceux du plan de départ : les réponses l'ont changé
                // en route (ADR-0020).
                let joues = duels_clos_du_journal(&lecture.entrees).unwrap_or_default();
                historique.ajouter_test(joues.iter().map(|d| d.sujet), &resultat.indices);
            }
        }
        historique
    }

    /// Lance un test avec les choix mémorisés. Rend vrai si un test tourne après l'appel
    /// (le pont affiche alors l'écran Duels).
    pub fn demarrer_test(&mut self, t: u64) -> bool {
        // Une comparaison de versions demandée depuis Mes profils ne vaut que pour ce
        // démarrage-ci : on la prend tout de suite, qu'il réussisse ou non.
        let version_a_comparer = self.version_a_comparer.take();
        if self.verification_en_cours() {
            self.envoyer_verification(EvenementAbx::Reprendre, t);
            return true;
        }
        if self.test_en_cours() {
            // « Commencer » sur un test prêt ou repris : on le lance, on n'en crée pas un second.
            match self.etat_test() {
                Some(EtatTest::Pret) => self.envoyer(Evenement::Demarrer, t),
                Some(EtatTest::EnPause { .. }) => self.reprendre(t),
                _ => {}
            }
            return true;
        }
        self.tenter(|c| {
            if c.options.moteur_absent {
                return Err(ErreurControleur::MoteurAbsent);
            }
            if !c.reglages.moteur_autorise {
                return Err(ErreurControleur::MoteurNonAutorise);
            }
            if c.brouillon.is_some() {
                return Err(ErreurControleur::BrouillonEnCours);
            }
            if version_a_comparer.is_none() && c.choix.mode == "abx" {
                c.creer_verification()?;
                c.mettre_egaliseur_en_marche();
                return Ok(None);
            }
            let (mode, autre, autre_version) = match version_a_comparer {
                Some(numero) => (c.mode_version(numero)?, None, Some(numero)),
                None => {
                    let (mode, autre) = c.mode_choisi()?;
                    (mode, autre, None)
                }
            };
            // Une comparaison de versions se fait toujours sur ce qui joue sur le PC.
            let (son, intervalle_s) = match version_a_comparer {
                Some(_) => (None, c.choix.intervalle_s),
                None => (c.source_choisie()?, c.intervalle_du_mode_s(&c.choix.mode)),
            };
            let profil = c.profil_actif()?;
            let (profil_id, reference) = (profil.id().to_string(), profil.version_active().clone());
            c.retenir_reduction_bruit(&profil_id)?;
            let historique = c.historique_plan(&profil_id);
            let mut hasard = c.hasard();
            let duels = plan_avec_historique(&mode, &reference, &historique, &mut hasard);
            let verification = duel_verification(&mut hasard);
            let test_id = format!("t{t}");
            let journal = c.depot.ouvrir_journal(&test_id)?;
            let deroulement = Deroulement::nouveau(ParametresTest {
                test_id: test_id.clone(),
                profil_id: profil_id.clone(),
                reference: reference.clone(),
                mode: mode.clone(),
                plan: duels,
                reglages: ReglagesTest::nouveau(intervalle_s.saturating_mul(1000), c.reglages.bip),
                variantes: ReglagesVariantes::default(),
                spectre: c.spectre.clone(),
                verification,
            });
            c.mettre_egaliseur_en_marche();
            c.resultat = None;
            c.bilan_verification = None;
            c.test = Some(TestEnCours {
                deroulement,
                journal: Some(journal),
                essai: false,
                son,
                retour: None,
                test_id,
                profil_id,
                reference,
                mode,
                autre,
                autre_version,
            });
            c.arreter_ecoute();
            c.fixer_spectres_du_test();
            Ok(None)
        });
        if self.verification_en_cours() {
            self.envoyer_verification(EvenementAbx::Demarrer, t);
            return true;
        }
        self.donner_premier_plan_au_test();
        if self.etat_test() == Some(EtatTest::Pret) {
            self.envoyer(Evenement::Demarrer, t);
            self.journaliser_son(t);
        }
        self.test_en_cours()
    }

    /// Un test se fait égaliseur en marche.
    fn mettre_egaliseur_en_marche(&mut self) {
        if self.reglages.egaliseur_coupe {
            self.reglages.egaliseur_coupe = false;
            self.sauver_reglages();
        }
    }

    /// Le mode qui oppose la version active du profil actif à sa version `numero` : le test
    /// « profil contre profil », avec la courbe de cette version de l'autre côté (ticket 27).
    /// A et B y sont tirés au hasard comme dans tout test : la comparaison reste à l'aveugle.
    fn mode_version(&self, numero: u32) -> Issue<Mode> {
        let profil = self.profil_actif()?;
        if numero == profil.numero_actif() {
            return Err(ErreurControleur::VersionAComparerInvalide);
        }
        let version = profil
            .version(numero)
            .ok_or(ErreurControleur::VersionAComparerInvalide)?;
        let duels = if self.choix.precis { 12 } else { 6 };
        Ok(Mode::ProfilContreProfil {
            autre: version.courbe.clone(),
            duels,
        })
    }

    /// « Comparer à l'aveugle » (Mes profils) : lance un test entre la version active du
    /// profil actif et sa version `numero`. Rend vrai si un test tourne après l'appel.
    pub fn comparer_version(&mut self, numero: u32, t: u64) -> bool {
        if self.test_en_cours() {
            self.signaler(ErreurControleur::TestEnCours);
            return false;
        }
        self.version_a_comparer = Some(numero);
        self.demarrer_test(t)
    }

    /// Ctrl+Alt+Entrée : reprend le test en pause, ou en démarre un.
    pub fn demarrer_ou_reprendre(&mut self, t: u64) -> bool {
        self.demarrer_test(t)
    }

    /// Transmet un événement à la machine à états du test et exécute ce qu'elle demande.
    fn envoyer(&mut self, evenement: Evenement, t: u64) {
        let Some(test) = self.test.as_mut() else {
            return;
        };
        let effets = test.deroulement.traiter(evenement, t);
        self.executer(effets, t);
    }

    /// Exécute les effets dans l'ordre donné par la machine : c'est elle qui garantit que
    /// la réponse est journalisée avant toute autre conséquence.
    fn executer(&mut self, effets: Vec<Effet>, t: u64) {
        let mut echec_moteur = false;
        for effet in effets {
            echec_moteur |= self.executer_un(effet, t);
        }
        if echec_moteur {
            self.secourir(t);
        }
    }

    /// Exécute un effet. Rend vrai si le moteur a refusé une courbe.
    fn executer_un(&mut self, effet: Effet, t: u64) -> bool {
        match effet {
            Effet::Journaliser(entree) => {
                let ecriture = match self.test.as_mut().and_then(|t| t.journal.as_mut()) {
                    Some(journal) => journal.ajouter(&entree),
                    None => Ok(()),
                };
                if let Err(e) = ecriture {
                    self.signaler(ErreurControleur::Journal(e));
                }
            }
            Effet::Appliquer { courbe, .. } => {
                if let Err(e) = self.appliquer_au_moteur(&courbe) {
                    self.signaler(e);
                    return true;
                }
            }
            Effet::DemanderReponse => {
                // En plein écran exclusif la mini-fenêtre ne peut pas s'afficher : un bip
                // dit que c'est le moment de répondre.
                if self.plein_ecran {
                    self.bips += 1;
                }
            }
            Effet::MasquerQuestion | Effet::ConseillerPause => {}
            Effet::Bip => self.bips += 1,
            Effet::Termine(resultat) => self.conclure(resultat, t),
        }
        false
    }

    /// Le moteur a refusé une courbe en plein test : on met le test en pause et on retente
    /// de remettre la référence. Une variante ne doit pas rester active.
    fn secourir(&mut self, t: u64) {
        let Some(test) = self.test.as_mut() else {
            return;
        };
        let reference = test.reference.courbe.clone();
        let effets = test.deroulement.traiter(Evenement::Pause, t);
        let mut reference_remise = false;
        for effet in effets {
            match effet {
                Effet::Appliquer { courbe, .. } => {
                    reference_remise |= self.appliquer_au_moteur(&courbe).is_ok();
                }
                autre => {
                    self.executer_un(autre, t);
                }
            }
        }
        if !reference_remise && self.appliquer_au_moteur(&reference).is_err() {
            // Le test est en pause et plus rien ne réécrirait le moteur : on retentera à
            // chaque `tic`, et en quittant.
            self.reference_a_remettre = Some((reference, t + DELAI_NOUVELLE_TENTATIVE_MS));
        }
        // On garde le message précis du moteur s'il y en a un, complété par ce qu'on a fait.
        let cause = self.annonce.take().map(|a| a.texte).unwrap_or_default();
        self.annonce = Some(Annonce {
            texte: format!(
                "{} {cause}",
                textes::annonce_pause_erreur(self.reglages.langue)
            )
            .trim()
            .to_string(),
            erreur: true,
            annuler: None,
        });
    }

    /// Fin d'un test : la nouvelle version est ajoutée au profil. Elle n'est activée que si
    /// elle sonne exactement comme la référence (aucun changement) ; sinon c'est à
    /// l'utilisateur de le décider sur l'écran Résultat.
    fn conclure(&mut self, resultat: ResultatTest, t: u64) {
        let Some(test) = self.test.as_ref() else {
            return;
        };
        if test.essai {
            return self.conclure_essai();
        }
        let (profil_id, test_id) = (test.profil_id.clone(), test.test_id.clone());
        let reference = test.reference.clone();
        let autre = test.autre.clone();
        let autre_version = test.autre_version;
        let duels = test.deroulement.duels_clos();
        let sur_zones = !matches!(test.mode, Mode::ProfilContreProfil { .. });
        let date = self.date(t);
        let mut version_nouvelle = None;
        if sur_zones {
            let change = resultat.a_des_changements();
            self.tenter(|c| {
                let profil = c.profil_mut(&profil_id)?;
                // Sans changement, on garde la courbe de référence à l'identique (préampli
                // compris) : seule la taille des prochaines variantes évolue.
                let courbe = if change {
                    resultat.nouvelle_courbe.clone()
                } else {
                    reference.courbe.clone()
                };
                let numero = profil.ajouter_version(
                    courbe,
                    Origine::Test { test_id },
                    resultat.nouveaux_pas,
                    date,
                );
                if !change && profil.numero_actif() == reference.numero {
                    profil.activer(numero)?;
                }
                let profil = profil.clone();
                version_nouvelle = Some(numero);
                c.depot.sauver_profil(&profil)?;
                c.sauver_etat_moteur()?;
                Ok(None)
            });
        }
        self.resultat = Some(DernierResultat {
            resultat,
            profil_id,
            courbe_reference: reference.courbe,
            version_reference: reference.numero,
            version_nouvelle,
            autre,
            autre_version,
            duels,
        });
    }

    /// Le temps passe : à appeler plusieurs fois par seconde pendant un test.
    /// Retente aussi de remettre une référence refusée, test en cours ou non.
    pub fn tic(&mut self, t: u64) {
        self.retenter_reference(t, false);
        self.vider_corbeille_perimee(t);
        if self.verification_en_cours() {
            return self.tic_verification(t);
        }
        if !self.test_en_cours() {
            return;
        }
        let avant = self.etat_test();
        self.envoyer(Evenement::Tic, t);
        // Personne n'a répondu à temps : le test s'est mis en pause tout seul et la
        // référence est remise (ADR-0012). On le dit, sinon la pause surprend.
        let sans_reponse = Some(EtatTest::EnPause {
            raison: RaisonPause::SansReponse,
        });
        if avant != sans_reponse && self.etat_test() == sans_reponse {
            self.annoncer(textes::annonce_sans_reponse(self.reglages.langue));
        }
    }

    /// Répond au duel en cours. Le duel suivant part aussitôt, parfois du même côté : sans
    /// retour visible, on croit que le passage qui jouait a été rallongé (ticket 34). On dit
    /// donc que la réponse est notée, ou pourquoi elle ne l'est pas.
    pub fn repondre(&mut self, reponse: Reponse, t: u64) {
        if self.verification_en_cours() {
            return self.repondre_verification(reponse, t);
        }
        let l = self.reglages.langue;
        let retour = self.test.as_ref().and_then(|test| {
            let vue = test.deroulement.vue(t);
            match vue.etat {
                _ if vue.reponse_possible => Some(textes::reponse_notee(reponse, l)),
                EtatTest::EnEcoute { .. } => Some(textes::ecouter_les_deux(l).to_string()),
                _ => None,
            }
        });
        self.envoyer(Evenement::Reponse(reponse), t);
        if let (Some(test), Some(texte)) = (self.test.as_mut(), retour) {
            test.retour = Some((texte, t));
        }
    }

    pub fn mettre_en_pause(&mut self, t: u64) {
        if self.verification_en_cours() {
            return self.envoyer_verification(EvenementAbx::Pause, t);
        }
        self.envoyer(Evenement::Pause, t);
    }

    pub fn reprendre(&mut self, t: u64) {
        if self.verification_en_cours() {
            return self.envoyer_verification(EvenementAbx::Reprendre, t);
        }
        if self.son_du_test_pret() {
            self.envoyer(Evenement::Reprendre, t);
        }
    }

    pub fn passer_duel(&mut self, t: u64) {
        self.envoyer(Evenement::PasserDuel, t);
    }

    pub fn recommencer_duel(&mut self, t: u64) {
        self.envoyer(Evenement::RecommencerDuel, t);
    }

    pub fn plus_tard(&mut self, t: u64) {
        if self.verification_en_cours() {
            return self.envoyer_verification(EvenementAbx::Pause, t);
        }
        self.envoyer(Evenement::PlusTard, t);
    }

    pub fn annuler_reponse(&mut self, t: u64) {
        if self.verification_en_cours() {
            return self.envoyer_verification(EvenementAbx::Annuler, t);
        }
        self.envoyer(Evenement::Annuler, t);
    }

    /// Écoute d'un côté choisi : platine cliquée, ou F6 / F8 maintenue puis relâchée.
    pub fn reecouter(&mut self, cote: Cote, appuye: bool, t: u64) {
        if self.verification_en_cours() {
            if appuye {
                let stimulus = match cote {
                    Cote::A => Stimulus::A,
                    Cote::B => Stimulus::B,
                };
                self.ecouter_stimulus(stimulus, t);
            }
            return;
        }
        self.envoyer(Evenement::Reecouter { cote, appuye }, t);
    }

    /// Arrête le test : la référence est remise, aucun résultat n'est calculé. Le journal
    /// garde les réponses déjà données.
    pub fn arreter_test(&mut self, t: u64) {
        if self.verification_en_cours() {
            return self.arreter_verification(t);
        }
        if !self.test_en_cours() {
            return;
        }
        let essai = self.essai_en_cours();
        self.envoyer(Evenement::Abandonner, t);
        self.test = None;
        self.annoncer(if essai {
            textes::annonce_essai_arrete(self.reglages.langue)
        } else {
            textes::annonce_test_arrete(self.reglages.langue)
        });
    }

    /// L'appli va se fermer (« Quitter », ✕ sans icône pour revenir, fin de la boucle
    /// d'événements). Un test en plein duel est mis en pause, ce qui remet la référence
    /// (ADR-0012) : une variante ne reste jamais active une fois l'appli fermée. Le test
    /// sera proposé en pause au prochain lancement. Une référence refusée plus tôt est
    /// retentée. Sans effet sinon, et sans risque si on l'appelle deux fois.
    pub fn avant_de_quitter(&mut self, t: u64) {
        self.arreter_avant_apres(t);
        self.arreter_pave(t);
        if self.test_en_cours() {
            self.mettre_en_pause(t);
        }
        // Le moteur continue d'appliquer la dernière courbe une fois l'appli fermée : sans
        // cela, on entendrait un réglage que plus rien ne retient, perdu au lancement suivant.
        self.tenter(|c| {
            if c.garder_brouillon(t)?.is_some() {
                c.sauver_etat_moteur()?;
            }
            Ok(None)
        });
        // Une dernière chance pour une référence que le moteur avait refusée.
        self.retenter_reference(t, true);
    }

    /// Un appel vocal commence ou se termine. Sans effet si le réglage est coupé.
    pub fn signaler_appel(&mut self, en_cours: bool, t: u64) {
        if self.reglages.pause_appels || !en_cours {
            self.envoyer_verification(EvenementAbx::AppelEnCours(en_cours), t);
            self.envoyer(Evenement::AppelEnCours(en_cours), t);
        }
    }

    /// L'appli au premier plan a changé (elle est notée à chaque passage). À signaler test
    /// ou pas : la dernière connue est donnée à chaque nouveau test (ticket 28).
    pub fn signaler_premier_plan(&mut self, appli: Option<String>, t: u64) {
        self.premier_plan = appli.clone().filter(|a| !a.is_empty());
        if self.test.as_ref().is_some_and(|t| t.son.is_some()) {
            return;
        }
        self.envoyer(Evenement::PremierPlan(appli.unwrap_or_default()), t);
    }

    /// Le volume perçu mesuré sur ce qui joue (dB, pondéré K), une fois par seconde
    /// pendant un test : il donne l'écart de volume mesuré de chaque duel (ticket 26).
    pub fn signaler_volume_mesure(&mut self, volume_db: f64, t: u64) {
        self.envoyer(Evenement::VolumeMesure(volume_db), t);
    }

    /// Un jeu occupe-t-il l'écran en plein écran exclusif ? Dans ce cas la mini-fenêtre ne
    /// peut pas s'afficher et c'est un bip qui prévient.
    pub fn signaler_plein_ecran(&mut self, exclusif: bool) {
        self.plein_ecran = exclusif;
    }

    /// Le spectre capté sur la sortie, pour mettre A et B au même volume. Sert au prochain duel.
    ///
    /// La capture entend notre égaliseur : on divise donc par la courbe qui joue (ADR-0006).
    /// À appeler régulièrement (le pont le fait chaque seconde) : un spectre est ignoré si la
    /// courbe a changé depuis l'appel précédent, car il peut mêler l'ancienne et la nouvelle.
    pub fn maj_spectre(&mut self, capte: Spectre) {
        let courbe_stable = self.generation_spectre == self.generation_moteur;
        self.generation_spectre = self.generation_moteur;
        if !courbe_stable {
            return;
        }
        let spectre = capte.divise_par(&self.courbe_moteur);
        if let Some(test) = self.test.as_mut() {
            test.deroulement.maj_spectre(spectre.clone());
        }
        if let Some(v) = self.verification.as_mut() {
            v.maj_spectre(spectre.clone());
        }
        self.spectre = spectre;
    }

    // ----- Résultat -----

    /// Active ce que le test propose : la nouvelle version, ou l'autre profil s'il a gagné.
    pub fn activer_resultat(&mut self, t: u64) {
        let Some(dernier) = self.resultat.as_ref() else {
            return self.signaler(ErreurControleur::AucunResultat);
        };
        let profil_id = dernier.profil_id.clone();
        if let Some(numero) = dernier.autre_version {
            // Comparaison de versions : l'autre version devient l'active.
            self.activer_version(&profil_id, numero, t);
            if self.actif.as_deref() != Some(&profil_id) {
                self.activer_profil(&profil_id, t);
            }
            return;
        }
        match (dernier.version_nouvelle, dernier.autre.clone()) {
            (Some(numero), _) => {
                self.activer_version(&profil_id, numero, t);
                if self.actif.as_deref() != Some(&profil_id) {
                    self.activer_profil(&profil_id, t);
                }
            }
            (None, Some((autre_id, _))) => self.activer_profil(&autre_id, t),
            (None, None) => {}
        }
    }

    /// « Revenir à la référence » : la version d'avant le test redevient active.
    pub fn revenir_reference(&mut self, t: u64) {
        let Some(dernier) = self.resultat.as_ref() else {
            return self.signaler(ErreurControleur::AucunResultat);
        };
        let (profil_id, numero) = (dernier.profil_id.clone(), dernier.version_reference);
        if dernier.version_nouvelle.is_some() || dernier.autre_version.is_some() {
            self.activer_version(&profil_id, numero, t);
        }
        if self.actif.as_deref() != Some(&profil_id) {
            self.activer_profil(&profil_id, t);
        }
    }

    // ----- Ce que le pont vient chercher -----

    /// Le message à afficher, s'il y en a un nouveau. Le lire le retire.
    pub fn prendre_annonce(&mut self) -> Option<Annonce> {
        self.annonce.take()
    }

    /// Le nombre de bips à jouer depuis la dernière fois.
    pub fn prendre_bips(&mut self) -> u32 {
        std::mem::take(&mut self.bips)
    }

    pub fn dossier_donnees(&self) -> &Path {
        self.depot.dossier()
    }

    pub fn moteur_autorise(&self) -> bool {
        self.reglages.moteur_autorise
    }

    // ----- Vues -----

    pub fn vue_appli(&self) -> VueAppli {
        VueAppli {
            profil_actif: self
                .profil_actif()
                .map(|p| p.nom().to_string())
                .unwrap_or_default(),
            egaliseur_actif: !self.reglages.egaliseur_coupe,
            etat_moteur: self.etat_moteur(),
            moteur_autorise: self.reglages.moteur_autorise,
            test_en_cours: self.test_en_cours(),
        }
    }

    pub fn vue_egaliseur(&self) -> VueEgaliseur {
        let brouillon = self.brouillon_ou_actif();
        let courbe = brouillon.courbe();
        VueEgaliseur {
            gains: brouillon.faders.gains,
            preampli_db: courbe.preampli_db,
            preampli_auto: brouillon.preampli_auto,
            filtres_supplementaires: brouillon.faders.supplementaires.len(),
            courbe,
            modifie: self.brouillon.is_some(),
            prochaine_version: self
                .profil_actif()
                .ok()
                .and_then(|p| p.versions().last())
                .map_or(1, |v| v.numero + 1),
            profil: self
                .profil_actif()
                .map(|p| p.nom().to_string())
                .unwrap_or_default(),
        }
    }

    /// L'identifiant du profil actif, vide s'il n'y en a pas.
    pub fn id_actif(&self) -> String {
        self.actif.clone().unwrap_or_default()
    }

    pub fn vue_profils(&self) -> Vec<VueProfil> {
        self.profils
            .iter()
            .map(|p| {
                let version = p.version_active();
                VueProfil {
                    id: p.id().to_string(),
                    nom: p.nom().to_string(),
                    actif: self.actif.as_deref() == Some(p.id()),
                    versions: p.versions().len(),
                    date: dates::jour_mois(&version.creee_le),
                    resume: textes::resume_profil(&version.origine, self.reglages.langue),
                    courbe: version.courbe.clone(),
                }
            })
            .collect()
    }

    /// Les versions d'un profil, de la plus récente à la plus ancienne.
    pub fn vue_versions(&self, id: &str) -> Vec<VueVersion> {
        let Ok(profil) = self.profil(id) else {
            return Vec::new();
        };
        profil
            .versions()
            .iter()
            .rev()
            .map(|v| VueVersion {
                numero: v.numero,
                date: dates::jour_heure(&v.creee_le),
                origine: textes::origine(&v.origine, self.reglages.langue),
                active: v.numero == profil.numero_actif(),
                courbe: v.courbe.clone(),
            })
            .collect()
    }

    pub fn presets(&self) -> Vec<String> {
        let l = self.reglages.langue;
        retro_core::presets()
            .into_iter()
            .map(|p| textes::nom_preset(p.nom, l))
            .collect()
    }

    /// Les duels et les minutes de chaque test, pour l'écran « Tester » : ils suivent la durée
    /// d'un passage et la précision choisies. (0, 0) pour un test qui n'existe pas encore.
    pub fn chiffres_du_mode(&self, mode: &str) -> (u32, u32) {
        match mode {
            "abx" => {
                let essais = self.essais_choisis();
                (essais, textes::minutes_verification(essais))
            }
            "audition" => (0, 0),
            // Une minute par essai, d'après l'usage prévu.
            "pave" => (ESSAIS_PAVE as u32, ESSAIS_PAVE as u32),
            _ => {
                let duels = nombre_duels(mode, self.choix.precis);
                (
                    duels,
                    textes::minutes_test(duels, self.intervalle_du_mode_s(mode)),
                )
            }
        }
    }

    pub fn vue_nouveau_test(&self) -> VueNouveauTest {
        let l = self.reglages.langue;
        let zone = Zone::TOUTES.get(self.choix.zone).copied();
        let abx = self.choix.mode == "abx";
        let duels = nombre_duels(&self.choix.mode, self.choix.precis);
        let intervalle_s = self.intervalle_du_mode_s(&self.choix.mode);
        let zone = match self.choix.mode.as_str() {
            "echantillons" => Some(self.echantillon_choisi().zone()),
            _ => zone,
        };
        VueNouveauTest {
            reference: self
                .profil_actif()
                .map(|p| textes::profil_et_version(p.nom(), p.numero_actif(), l))
                .unwrap_or_default(),
            source: match self.choix.mode.as_str() {
                "musique" => self
                    .musique_choisie()
                    .unwrap_or_else(|| textes::sons::aucun_morceau(l).to_string()),
                "echantillons" => textes::sons::nom(self.echantillon_choisi(), l).to_string(),
                "parcours" => textes::sons::source_parcours(l).to_string(),
                _ => textes::source_pc(l).to_string(),
            },
            mode: textes::nom_mode(&self.choix.mode, zone, &self.choix.autre_profil, l),
            duree: if abx {
                textes::duree_verification(self.essais_choisis(), l)
            } else {
                textes::duree_test(duels, intervalle_s, l)
            },
            verifications: self.noms_verification(),
            zones: textes::noms_zones(l),
            profils: self
                .profils
                .iter()
                .filter(|p| Some(p.id()) != self.actif.as_deref())
                .map(|p| p.nom().to_string())
                .collect(),
            reduction_bruit: self.reduction_bruit_affichee(),
        }
    }

    /// L'écran Duels à l'instant `t`. Ne contient que ce que le test à l'aveugle permet de
    /// montrer : ni le sujet du duel en cours, ni qui y joue la référence.
    pub fn vue_duels(&self, t: u64) -> VueDuels {
        let l = self.reglages.langue;
        if let Some(v) = &self.verification {
            return self.duels_de_verification(v, t);
        }
        let Some(test) = self.test.as_ref() else {
            return VueDuels::default();
        };
        let vue = test.deroulement.vue(t);
        let fini = vue.etat == EtatTest::Termine;
        let etat = match vue.etat {
            EtatTest::Pret | EtatTest::Abandonne => EtatTestVue::Pret,
            EtatTest::EnEcoute { .. } => EtatTestVue::Ecoute,
            EtatTest::AttenteReponse => EtatTestVue::AttenteReponse,
            EtatTest::EnPause {
                raison: RaisonPause::Appel,
            } => EtatTestVue::PauseAppel,
            EtatTest::EnPause { .. } => EtatTestVue::Pause,
            EtatTest::Termine => EtatTestVue::Termine,
        };
        let suite = match (vue.etat, vue.cote_actif) {
            (EtatTest::EnEcoute { .. }, Some(cote)) => {
                let faits = match cote {
                    Cote::A => vue.passages_a,
                    Cote::B => vue.passages_b,
                };
                textes::suite(cote, faits + 1, l)
            }
            _ => String::new(),
        };
        VueDuels {
            etat,
            duel: vue.duel,
            total: vue.total,
            cote_actif: match vue.cote_actif {
                None => 0,
                Some(Cote::A) => 1,
                Some(Cote::B) => 2,
            },
            passages_a: vue.passages_a,
            passages_b: vue.passages_b,
            avancement: vue.progression,
            compte_a_rebours: vue
                .ms_avant_bascule
                .map(textes::compte_a_rebours)
                .unwrap_or_default(),
            suite,
            journal: vue
                .historique
                .iter()
                .rev()
                .map(|duel| {
                    let (titre, detail) = textes::ligne_journal(duel, fini, l);
                    VueLigneJournal {
                        titre,
                        cote: textes::cote_reponse(duel.reponse),
                        detail,
                    }
                })
                .collect(),
            tour: match vue.tour {
                None => 0,
                Some(Tour::Quart) => 1,
                Some(Tour::Demie) => 2,
                Some(Tour::Finale) => 3,
            },
            pause_conseillee: vue.pause_conseillee && !fini,
            pause_sans_reponse: vue.etat
                == EtatTest::EnPause {
                    raison: RaisonPause::SansReponse,
                },
            touches_mortes: self.touches_mortes_affichees(),
            essai: test.essai,
            reponse_possible: vue.reponse_possible,
            retour: retour_visible(&test.retour, t),
            mode: if test.essai {
                ""
            } else {
                match test.mode {
                    _ if matches!(test.son, Some(SourceSon::Fichier { .. })) => "musique",
                    _ if matches!(test.son, Some(SourceSon::Echantillon(_))) => "echantillons",
                    Mode::Parcours => "parcours",
                    Mode::Tournoi => "tournoi",
                    Mode::DuelsEnJeu { .. } => "duels-en-jeu",
                    Mode::UneSeuleZone { .. } => "une-zone",
                    Mode::ProfilContreProfil { .. } => "profil-contre-profil",
                }
            },
        }
    }

    pub fn vue_resultat(&self) -> Option<VueResultat> {
        let l = self.reglages.langue;
        let dernier = self.resultat.as_ref()?;
        let profil = self.profil(&dernier.profil_id).ok()?;
        let r = &dernier.resultat;
        let est_actif = self.actif.as_deref() == Some(profil.id());
        let (titre, resume, courbe_nouvelle, active) = match (&r.autre_profil, &dernier.autre) {
            // Deux versions du même profil (ticket 27).
            (Some(bilan), None) if dernier.autre_version.is_some() => {
                let numero = dernier.autre_version.unwrap_or_default();
                let courbe = profil
                    .version(numero)
                    .map(|v| v.courbe.clone())
                    .unwrap_or_else(|| dernier.courbe_reference.clone());
                (
                    textes::titre_version_contre_version(
                        profil.nom(),
                        dernier.version_reference,
                        numero,
                        l,
                    ),
                    textes::resume_autre_version(bilan, numero, l),
                    courbe,
                    est_actif && profil.numero_actif() == numero,
                )
            }
            (Some(bilan), autre) => {
                let (autre_id, autre_nom) = autre
                    .clone()
                    .unwrap_or_else(|| (String::new(), textes::l_autre_profil(l).to_string()));
                let courbe = self
                    .profil(&autre_id)
                    .map(|p| p.version_active().courbe.clone())
                    .unwrap_or_else(|_| dernier.courbe_reference.clone());
                (
                    textes::titre_profil_contre_profil(profil.nom(), &autre_nom, l),
                    textes::resume_autre_profil(bilan, &autre_nom, l),
                    courbe,
                    self.actif.as_deref() == Some(autre_id.as_str()),
                )
            }
            (None, _) => {
                let changees = r.zones.iter().filter(|z| z.est_changee()).count() as u32;
                let numero = dernier
                    .version_nouvelle
                    .unwrap_or(dernier.version_reference);
                (
                    textes::profil_et_version(profil.nom(), numero, l),
                    match &r.tournoi {
                        Some(bilan) => textes::resume_tournoi(bilan, l),
                        None if dernier.est_tournoi() => textes::tournoi_sans_finale(l),
                        None => textes::resume_zones(
                            changees,
                            r.zones.len() as u32 - changees,
                            r.controles.rien_retenu,
                            l,
                        ),
                    },
                    r.nouvelle_courbe.clone(),
                    est_actif && Some(profil.numero_actif()) == dernier.version_nouvelle,
                )
            }
        };
        Some(VueResultat {
            titre,
            confiance: textes::niveau_confiance(r.confiance),
            resume,
            controles: textes::bilan_controles(&r.controles, l),
            verification: textes::verification(r.verification_preference, l),
            zones: r
                .zones
                .iter()
                .map(|z| VueZone {
                    zone: z.zone,
                    nom: textes::nom_zone(z.zone, l).to_string(),
                    plage: textes::plage_zone(z.zone, l),
                    gain_db: z.gain_db,
                    change: z.est_changee(),
                    confiance: textes::niveau_confiance(z.confiance),
                    duels: textes::duels_de_zone(z, l),
                    conclusion: textes::conclusion_de_zone(z, r.controles.rien_retenu, l),
                })
                .collect(),
            applis: r
                .par_appli
                .iter()
                .map(|a| VueAppliResultat {
                    nom: textes::nom_appli(&a.appli),
                    duels: a.duels,
                    preference: textes::preference_appli(a.preference, l).to_string(),
                })
                .collect(),
            preampli_db: courbe_nouvelle.preampli_db,
            volume: textes::volume_mesure(&dernier.duels, l),
            ecarts_volume: dernier
                .duels
                .iter()
                .filter(|d| d.ecart_signale())
                .map(|d| {
                    let (titre, ecart, detail) = textes::ecart_volume(d, l);
                    VueEcartVolume {
                        titre,
                        ecart,
                        detail,
                    }
                })
                .collect(),
            courbe_reference: dernier.courbe_reference.clone(),
            courbe_nouvelle,
            active,
            recommandee: r.recommandee
                || r.autre_profil
                    .as_ref()
                    .is_some_and(|b| b.preference == retro_core::Preference::Variante),
        })
    }

    /// L'Empreinte d'un profil (ticket 28) : les réponses de tous ses tests terminés,
    /// regroupées par appli au premier plan. Relue dans les journaux à chaque appel.
    /// Ce dont dépend l'Empreinte, sans lire les journaux : leur nom et leur taille. Tant que
    /// cette liste ne change pas, l'Empreinte non plus ; l'interface évite ainsi de relire
    /// tous les tests du disque à chaque mouvement de fader.
    pub fn empreinte_journaux(&self) -> Vec<(String, u64)> {
        let dossier = self.depot.dossier().join("tests");
        self.ids_journaux()
            .into_iter()
            .map(|id| {
                let taille =
                    std::fs::metadata(dossier.join(format!("{id}.jsonl"))).map_or(0, |m| m.len());
                (id, taille)
            })
            .collect()
    }

    pub fn vue_empreinte(&self, profil_id: &str) -> Vec<VueGoutAppli> {
        let l = self.reglages.langue;
        let mut duels = Vec::new();
        for id in self.ids_journaux() {
            let Ok(lecture) = self.depot.lire_journal(&id) else {
                continue;
            };
            let du_profil = matches!(
                lecture.entrees.first(),
                Some(Entree::TestDemarre { profil_id: p, .. }) if p == profil_id
            );
            if du_profil {
                duels.extend(duels_pour_empreinte(&lecture.entrees));
            }
        }
        empreinte(&duels)
            .iter()
            .map(|g| VueGoutAppli {
                nom: textes::nom_appli(&g.appli),
                duels: g.duels,
                tendances: textes::tendances_appli(g, l),
                confiance: g
                    .tendances
                    .first()
                    .map_or(0, |t| textes::niveau_confiance(t.confiance)),
            })
            .collect()
    }

    /// Ce que les tests terminés du profil actif disent de chaque zone, et la zone à tester
    /// ensuite. Relu dans les journaux à chaque appel, comme l'Empreinte.
    pub fn vue_connaissance(&self) -> VueConnaissance {
        let l = self.reglages.langue;
        let mut tests = Vec::new();
        for id in self.ids_journaux() {
            let Ok(lecture) = self.depot.lire_journal(&id) else {
                continue;
            };
            let du_profil = matches!(
                lecture.entrees.first(),
                Some(Entree::TestDemarre { profil_id, .. }) if Some(profil_id) == self.actif.as_ref()
            );
            if du_profil {
                tests.extend(lecture.entrees.into_iter().filter_map(|e| match e {
                    Entree::TestTermine {
                        resultat,
                        horodatage_ms,
                    } => Some((resultat.zones, horodatage_ms)),
                    _ => None,
                }));
            }
        }
        let etat = zones_connues(tests.iter().map(|(zones, fin)| (zones.as_slice(), *fin)));
        let prochaine = prochaine_zone(&etat);
        let jamais = prochaine.is_some_and(|z| etat[z.index()].confiance.is_none());
        VueConnaissance {
            zones: etat
                .iter()
                .map(|z| {
                    let niveau = z.confiance.map_or(-1, textes::niveau_confiance);
                    (textes::nom_zone(z.zone, l).to_string(), niveau)
                })
                .collect(),
            deja_teste: etat.iter().any(|z| z.confiance.is_some()),
            titre: textes::titre_prochaine_zone(prochaine, jamais, l),
            prochaine: prochaine.map(|z| z.index()),
            bouton: prochaine.map_or_else(String::new, |z| textes::tester_zone(z, l)),
        }
    }

    pub fn vue_reglages(&self) -> VueReglages {
        VueReglages {
            langue: self.reglages.langue.code(),
            rail: self.reglages.navigation == Navigation::Rail,
            fermer_reduit: self.reglages.fermer_reduit,
            mini_fenetre: self.reglages.mini_fenetre,
            bip: self.reglages.bip,
            pause_appels: self.reglages.pause_appels,
            intervalle_s: self.reglages.intervalle_ms / 1000,
            verifier_mises_a_jour: self.reglages.verifier_mises_a_jour,
        }
    }
}

/// Au démarrage, avant tout le reste : remet dans le moteur la courbe notée dans
/// `etat-moteur.json` (ou coupe l'égaliseur si c'est le réglage). Une variante restée active
/// après un plantage, ou un « Quitter » raté, est ainsi remplacée par la référence même si
/// la suite de l'ouverture échoue. Rien n'est écrit sans l'accord de l'utilisateur.
///
/// Rend la courbe que le moteur fait entendre désormais (à plat s'il est coupé), ou aucune
/// si rien n'a été écrit, et l'erreur du moteur s'il a refusé.
fn remettre_courbe_sauvee(
    depot: &Depot,
    moteur: &mut dyn Moteur,
    options: &Options,
    reglages: &ReglagesAppli,
) -> (Option<Courbe>, Option<ErreurControleur>) {
    if options.moteur_absent || !reglages.moteur_autorise {
        return (None, None);
    }
    let ecriture = if reglages.egaliseur_coupe {
        moteur.couper().map(|_| Courbe::default())
    } else {
        match depot.charger_etat_moteur() {
            Ok(Some(sauve)) => moteur.appliquer(&sauve.courbe).map(|_| sauve.courbe),
            // Rien de noté, ou fichier illisible : les profils diront quoi remettre.
            Ok(None) | Err(_) => return (None, None),
        }
    };
    match ecriture {
        Ok(courbe) => (Some(courbe), None),
        Err(e) => (None, Some(e.into())),
    }
}

/// `reglages.json` existe mais ne se lit pas. Le fichier est mis de côté sous un autre nom
/// (rien n'est effacé, ADR-0007 : il reste réparable à la main), et l'appli repart des
/// valeurs par défaut, écrites tout de suite dans un `reglages.json` neuf.
///
/// Une exception aux valeurs par défaut : l'accord d'écrire dans le moteur. Un test
/// interrompu n'a pu commencer qu'avec cet accord ; sans lui, la référence ne serait pas
/// remise et la variante resterait active. Il est donc gardé dans ce cas.
///
/// Rend les réglages repris et le nom du fichier mis de côté (aucun si le renommage a
/// échoué : rien n'est écrit tout de suite, pour ne pas écraser le fichier d'origine).
fn reprendre_reglages_illisibles(depot: &Depot, t: u64) -> (ReglagesAppli, Option<String>) {
    let reglages = ReglagesAppli {
        moteur_autorise: depot.tests_interrompus().is_ok_and(|ids| !ids.is_empty()),
        ..ReglagesAppli::default()
    };
    let nom = format!("reglages-illisible-{t}.json");
    let source = depot.dossier().join("reglages.json");
    if std::fs::rename(&source, depot.dossier().join(&nom)).is_err() {
        return (reglages, None);
    }
    // Un échec ici sera revu à la prochaine sauvegarde ; le fichier d'origine est à l'abri.
    let _ = depot.sauver_reglages(&reglages);
    (reglages, Some(nom))
}

/// Vrai hasard ou hasard à graine, derrière un seul type : `plan` veut un type concret
/// (`impl Hasard`), pas un `Box<dyn Hasard>`.
enum HasardSource {
    Reel(HasardReel),
    Graine(HasardGraine),
}

impl retro_core::Hasard for HasardSource {
    fn entier(&mut self, borne: u32) -> u32 {
        match self {
            HasardSource::Reel(h) => h.entier(borne),
            HasardSource::Graine(h) => h.entier(borne),
        }
    }
}

/// Le mot affiché juste après une réponse, tant qu'il est récent ; vide sinon.
fn retour_visible(retour: &Option<(String, u64)>, t: u64) -> String {
    retour
        .as_ref()
        .filter(|(_, depuis)| t.saturating_sub(*depuis) < DUREE_RETOUR_MS)
        .map(|(texte, _)| texte.clone())
        .unwrap_or_default()
}
