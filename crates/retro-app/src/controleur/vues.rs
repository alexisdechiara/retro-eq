//! Ce que le contrôleur montre : une structure par écran, en lecture seule.
//!
//! Ce sont des « photos » sans aucun type Slint. Le pont (`pont.rs`) les recopie dans les
//! propriétés de l'interface ; les tests, eux, les lisent directement.

use retro_dsp::Courbe;

/// Où en est le moteur audio, vu de l'interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EtatMoteurVue {
    Absent,
    Inactif,
    Actif,
}

impl EtatMoteurVue {
    /// Le code attendu par `Appli.etat-moteur` : 0 absent, 1 inactif, 2 actif.
    pub fn code(self) -> i32 {
        match self {
            EtatMoteurVue::Absent => 0,
            EtatMoteurVue::Inactif => 1,
            EtatMoteurVue::Actif => 2,
        }
    }
}

/// L'état général : barre de titre et accueil.
#[derive(Debug, Clone, PartialEq)]
pub struct VueAppli {
    pub profil_actif: String,
    /// Faux quand l'égaliseur est coupé (Ctrl+Maj+0).
    pub egaliseur_actif: bool,
    pub etat_moteur: EtatMoteurVue,
    /// L'utilisateur a accepté que l'appli écrive dans la configuration audio.
    pub moteur_autorise: bool,
    /// Un test est commencé et pas fini (en écoute, en attente ou en pause).
    pub test_en_cours: bool,
}

/// L'écran Égaliseur.
#[derive(Debug, Clone, PartialEq)]
pub struct VueEgaliseur {
    pub gains: [f64; 10],
    pub preampli_db: f64,
    pub preampli_auto: bool,
    /// La courbe affichée (le brouillon s'il y en a un).
    pub courbe: Courbe,
    pub filtres_supplementaires: usize,
    pub modifie: bool,
    /// Le numéro que prendra la version créée par « Enregistrer ».
    pub prochaine_version: u32,
    pub profil: String,
}

/// Une cassette de l'écran « Mes profils ».
#[derive(Debug, Clone, PartialEq)]
pub struct VueProfil {
    pub id: String,
    pub nom: String,
    pub actif: bool,
    pub versions: usize,
    pub date: String,
    pub resume: String,
    pub courbe: Courbe,
}

/// Les profils rangés : les archives et la corbeille (ADR-0014).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VueRangement {
    pub archives: Vec<VueArchive>,
    pub corbeille: Vec<VueCorbeille>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VueArchive {
    pub id: String,
    pub nom: String,
    /// « 2 versions · archivé le 18/12 »
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VueCorbeille {
    pub id: String,
    pub nom: String,
    /// « 1 version, aucun test. Effacé pour de bon le 22/01/2027. »
    pub detail: String,
    /// Ce qu'on perd, dit avant d'effacer.
    pub avertissement: String,
}

/// Une version dans le détail d'un profil.
#[derive(Debug, Clone, PartialEq)]
pub struct VueVersion {
    pub numero: u32,
    pub date: String,
    pub origine: String,
    pub active: bool,
    pub courbe: Courbe,
}

/// L'état d'un test tel que l'interface le distingue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EtatTestVue {
    Pret,
    Ecoute,
    AttenteReponse,
    Pause,
    PauseAppel,
    Termine,
}

/// Une ligne du journal affiché pendant un test.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VueLigneJournal {
    pub titre: String,
    /// 1 = A, 2 = B, 0 = aucun côté à montrer.
    pub cote: i32,
    pub detail: String,
}

/// L'écran Duels et la mini-fenêtre.
#[derive(Debug, Clone, PartialEq)]
pub struct VueDuels {
    pub etat: EtatTestVue,
    pub duel: u32,
    pub total: u32,
    /// Tournoi : 0 ailleurs, 1 quart de finale, 2 demi-finale, 3 finale.
    pub tour: i32,
    /// 0 aucun, 1 A, 2 B.
    pub cote_actif: i32,
    pub passages_a: u8,
    pub passages_b: u8,
    pub avancement: f64,
    pub compte_a_rebours: String,
    pub suite: String,
    /// Du duel le plus récent au plus ancien.
    pub journal: Vec<VueLigneJournal>,
    pub pause_conseillee: bool,
    /// La pause vient d'un délai de réponse dépassé (ADR-0012).
    pub pause_sans_reponse: bool,
    /// Les touches de réponse prises par une autre appli pendant ce test (« F8, F10 ») :
    /// elles ne répondront pas. Vide s'il n'y en a pas (ticket 30).
    pub touches_mortes: String,
    /// Le test en cours est le duel d'essai du premier lancement (ticket 25).
    pub essai: bool,
    /// Une réponse serait acceptée maintenant : les deux côtés ont été entendus (ticket 34).
    pub reponse_possible: bool,
    /// Ce que la dernière réponse a donné, juste après l'avoir donnée ; vide sinon.
    pub retour: String,
    /// Identifiant du mode du test en cours (« duels-en-jeu »…), vide pour l'essai.
    pub mode: &'static str,
}

impl Default for VueDuels {
    /// Aucun test : l'écran Duels propose d'en commencer un.
    fn default() -> Self {
        VueDuels {
            etat: EtatTestVue::Pret,
            duel: 1,
            total: 12,
            tour: 0,
            cote_actif: 0,
            passages_a: 0,
            passages_b: 0,
            avancement: 0.0,
            compte_a_rebours: String::new(),
            suite: String::new(),
            journal: Vec::new(),
            pause_conseillee: false,
            pause_sans_reponse: false,
            touches_mortes: String::new(),
            essai: false,
            reponse_possible: false,
            retour: String::new(),
            mode: "",
        }
    }
}

/// L'écran du duel d'essai (ticket 25), en plus de [`VueDuels`] qui le montre en cours.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VueEssai {
    /// Le duel d'essai est lancé et pas fini.
    pub en_cours: bool,
    /// L'issue du dernier essai fini, `None` s'il n'y en a pas (ou s'il a été arrêté).
    pub issue: Option<retro_core::IssueEssai>,
    /// « La version aux graves était B ; tu as répondu B. », vide sans issue.
    pub detail: String,
    /// Aucune différence entendue : proposer le Diagnostic en premier.
    pub diagnostic: bool,
}

/// L'écran du test à l'aveugle (ABX), en cours ou fini.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VueVerification {
    pub en_cours: bool,
    /// Essai en cours dans ce changement, à partir de 1.
    pub essai: u32,
    /// Changement en cours, à partir de 1, et leur nombre.
    pub sujet: u32,
    pub sujets: u32,
    /// Ce qu'on vérifie : « Présence · +3 dB ».
    pub nom: String,
    pub legende_a: String,
    pub legende_b: String,
    /// 0 rien, 1 A, 2 B, 3 X.
    pub joue: i32,
    /// A, B et X déjà entendus.
    pub entendus: [bool; 3],
    /// Vide tant que le test n'est pas fini.
    pub scores: Vec<VueScore>,
    pub proposition: super::Proposition,
    /// La proposition a été acceptée.
    pub applique: bool,
}

/// Le score d'un changement vérifié.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VueScore {
    pub nom: String,
    pub bonnes: u32,
    pub essais: u32,
    pub entendu: bool,
    pub detail: String,
}

/// Le résumé de l'écran « Nouveau test ».
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VueNouveauTest {
    pub reference: String,
    pub source: String,
    pub mode: String,
    pub duree: String,
    pub zones: Vec<String>,
    /// Les autres profils, pour « profil contre profil ».
    pub profils: Vec<String>,
    /// Ce qu'on peut vérifier avec le « Test à l'aveugle ».
    pub verifications: Vec<String>,
    /// La réduction de bruit du casque : le choix en cours, sinon ce que le profil actif a
    /// retenu. `None` : jamais répondu, aucune option n'est cochée (ticket 24).
    pub reduction_bruit: Option<bool>,
}

/// Une zone du résultat.
#[derive(Debug, Clone, PartialEq)]
pub struct VueZone {
    pub zone: retro_core::Zone,
    pub nom: String,
    pub plage: String,
    pub gain_db: f64,
    pub change: bool,
    pub confiance: i32,
    /// Ce qui a été répondu, sens par sens.
    pub duels: String,
    /// Ce qu'on en conclut.
    pub conclusion: String,
}

/// Une appli du résultat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VueAppliResultat {
    pub nom: String,
    pub duels: u32,
    pub preference: String,
}

/// L'écran Résultat.
#[derive(Debug, Clone, PartialEq)]
pub struct VueResultat {
    pub titre: String,
    pub confiance: i32,
    pub resume: String,
    pub controles: String,
    pub verification: String,
    pub zones: Vec<VueZone>,
    pub applis: Vec<VueAppliResultat>,
    pub courbe_reference: Courbe,
    pub courbe_nouvelle: Courbe,
    /// Vrai quand ce que le test propose est ce qui est actif en ce moment.
    pub active: bool,
    /// Faux quand rien ne pousse à activer : aucun changement retenu, ou la référence
    /// préférée au duel de vérification. L'activation reste possible, sans être mise en avant.
    pub recommandee: bool,
    pub preampli_db: f64,
    /// Le bilan de l'écart de volume mesuré entre les deux côtés des duels (ticket 26).
    pub volume: String,
    /// Les duels dont l'écart mesuré dépasse le seuil, dans l'ordre du test.
    pub ecarts_volume: Vec<VueEcartVolume>,
}

/// Un duel signalé pour son écart de volume mesuré.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VueEcartVolume {
    /// « Duel 4 · graves en plus ».
    pub titre: String,
    /// L'écart, signé : « +2,6 dB ».
    pub ecart: String,
    /// Ce que cet écart veut dire, en une phrase.
    pub detail: String,
}

/// Une appli de l'Empreinte d'un profil (ticket 28).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VueGoutAppli {
    pub nom: String,
    /// Duels sur une zone répondus dans cette appli, tous tests confondus.
    pub duels: u32,
    /// « Plus de graves (2 sur 2) · Moins d’air (3 sur 4) », ou « rien ne se dégage ».
    pub tendances: String,
    /// La confiance de la tendance la plus nette (0 = Indice, 1 = Probable, 2 = Sûr).
    pub confiance: i32,
}

/// La carte « Ce que tes oreilles ont déjà dit » de l'accueil, pour le profil actif.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VueConnaissance {
    /// Les sept zones dans l'ordre du spectre : nom, et confiance (−1 jamais testée,
    /// 0 Indice, 1 Probable, 2 Sûr).
    pub zones: Vec<(String, i32)>,
    /// Au moins un test terminé a posé une question sur une zone.
    pub deja_teste: bool,
    /// « Il reste les aigus à tester ».
    pub titre: String,
    /// La zone proposée (rang dans le spectre), `None` quand tout est sûr.
    pub prochaine: Option<usize>,
    /// « Tester les aigus », vide sans zone proposée.
    pub bouton: String,
}

/// La page Réglages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VueReglages {
    pub langue: &'static str,
    pub rail: bool,
    pub fermer_reduit: bool,
    pub mini_fenetre: bool,
    pub bip: bool,
    pub pause_appels: bool,
    pub intervalle_s: u32,
    pub verifier_mises_a_jour: bool,
}

/// La section « Mises à jour » de l'écran À propos, et la pastille de la barre de titre.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VueMiseAJour {
    /// Une vérification est partie et n'a pas encore répondu.
    pub en_cours: bool,
    /// 0 pas encore vérifié, 1 à jour, 2 mise à jour disponible, 3 aucune version publiée.
    pub etat: i32,
    /// « vérifié aujourd’hui à 19:40 » ; vide si aucune vérification n'a réussi.
    pub verification: String,
    /// La version proposée (état 2), sinon vide.
    pub version: String,
    /// Sa date, en toutes lettres, vide si GitHub ne l'a pas donnée.
    pub date: String,
    /// Ses notes, en texte brut tronqué.
    pub notes: String,
    /// La page de la version, à ouvrir dans le navigateur.
    pub page: String,
    /// « Retro-EQ-Installateur-0.2.0.exe · 11,8 Mo », vide s'il n'y en a pas.
    pub installateur: String,
    /// La dernière vérification a échoué : pourquoi, en une phrase. Vide sinon. L'état
    /// précédemment connu reste affiché à côté.
    pub probleme: String,
}

impl VueMiseAJour {
    /// Une mise à jour est à proposer : la pastille s'allume.
    pub fn disponible(&self) -> bool {
        self.etat == 2
    }
}

/// Le message court affiché en bas de la fenêtre.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Annonce {
    pub texte: String,
    pub erreur: bool,
    /// Le profil qu'« Annuler » fera ressortir (voir `rangement.rs`).
    pub annuler: Option<String>,
}
