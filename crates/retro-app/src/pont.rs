//! Le pont : le seul module qui connaît à la fois Slint et le contrôleur.
//!
//! Dans un sens, il branche chaque fonction de l'interface (`callback` des fichiers
//! `.slint`) sur une intention du contrôleur. Dans l'autre, il recopie les « vues » du
//! contrôleur dans les propriétés de l'interface ([`synchroniser`]).
//!
//! Tout se passe sur le fil de l'interface. L'état est dans un `Rc<RefCell<…>>` : `Rc`
//! parce que chaque fonction branchée en garde une référence (comme une variable capturée
//! par plusieurs écouteurs d'événements en JavaScript), `RefCell` parce que Rust veut la
//! preuve qu'une seule d'entre elles le modifie à la fois, et la vérifie ici à l'exécution.
//! Le son capté, lui, arrive d'un autre fil par un canal, vidé 30 fois par seconde.

use crate::autotest::{self, Cible};
use crate::barre::{Barre, EvenementBarre};
use crate::controleur::{
    AvantApres, ChoixTest, Controleur, EtatBaseAutoEq, EtatTestVue, Proposition, VueArchive,
    VueConnaissance, VueCorbeille, VueDuels, VueVerification, VueZone,
};
use crate::courbes::{chemin_de_points, chemin_en_tirets, chemin_svg, place_de_zone};
use crate::http::{ClientHttp, ClientUreq, ErreurHttp};
use crate::lecture::Lecture;
use crate::mini::Mini;
use crate::niveaux::SuiviNiveau;
use crate::raccourcis::{Action, Raccourcis};
use crate::textes;
use crate::*;
use retro_audio::lecteur::Lecteur;
use retro_audio::{
    Applications, Bip, Capture, DetecteurAppel, Mesure, PleinEcran, PremierPlan, SortiesAudio,
    Trame,
};
use retro_core::mises_a_jour::ReponseApi;
use retro_core::{IssueEssai, Langue, Place, Reponse, Stimulus, Zone};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, Sender, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub mod conflits;
mod pave;
mod touches;

/// Nombre de barres du visualiseur.
const BANDES: usize = 32;
/// Le minuteur de l'interface : 30 images par seconde.
const PERIODE: Duration = Duration::from_millis(33);
/// Durée d'affichage d'une annonce, en ms (une erreur reste plus longtemps).
const DUREE_ANNONCE_MS: u64 = 6_000;
const DUREE_ERREUR_MS: u64 = 12_000;

/// Ce que l'appli observe du système. Des traits, pour tourner pareil sous Windows (vraies
/// API) et ailleurs (versions simulées).
pub struct Systeme {
    pub capture: Box<dyn Capture>,
    pub premier_plan: Box<dyn PremierPlan>,
    pub appel: Box<dyn DetecteurAppel>,
    pub plein_ecran: Box<dyn PleinEcran>,
    pub sorties: Box<dyn SortiesAudio>,
    pub bip: Box<dyn Bip>,
    pub applications: Box<dyn Applications>,
}

impl Systeme {
    pub fn reel() -> Systeme {
        use retro_audio::systeme;
        Systeme {
            capture: systeme::capture(),
            premier_plan: systeme::premier_plan(),
            appel: systeme::detecteur_appel(),
            plein_ecran: systeme::plein_ecran(),
            sorties: systeme::sorties(),
            bip: systeme::bip(),
            applications: systeme::applications(),
        }
    }
}

mod sons;

/// Les listes affichées. On garde les mêmes modèles d'un bout à l'autre et on ne change
/// que les lignes qui diffèrent : remplacer tout un modèle recréerait ses éléments à
/// l'écran, et un fader en train d'être glissé serait lâché.
struct Modeles {
    gains: Rc<VecModel<f32>>,
    bandes: Rc<VecModel<f32>>,
    journal: Rc<VecModel<LigneJournal>>,
    profils: Rc<VecModel<LigneProfil>>,
    versions: Rc<VecModel<LigneVersion>>,
    archives: Rc<VecModel<LigneRangee>>,
    corbeille: Rc<VecModel<LigneRangee>>,
    zones: Rc<VecModel<LigneZone>>,
    applis: Rc<VecModel<LigneAppli>>,
    controles: Rc<VecModel<LigneControle>>,
    raccourcis: Rc<VecModel<LigneRaccourci>>,
    jeux: Rc<VecModel<LigneJeu>>,
    autoeq: Rc<VecModel<LigneAutoEq>>,
    barres: Rc<VecModel<f32>>,
    parcours: Rc<VecModel<i32>>,
    echantillons: Rc<VecModel<LigneEchantillon>>,
    modes: Rc<VecModel<LigneMode>>,
}

fn maj<T: Clone + PartialEq + 'static>(modele: &Rc<VecModel<T>>, lignes: Vec<T>) {
    if modele.row_count() != lignes.len() {
        modele.set_vec(lignes);
        return;
    }
    for (i, ligne) in lignes.into_iter().enumerate() {
        if modele.row_data(i).as_ref() != Some(&ligne) {
            modele.set_row_data(i, ligne);
        }
    }
}

/// Les cassettes de l'écran « Tester ». `chiffres` donne les duels et les minutes d'un test,
/// ou (0, 0) s'il n'existe pas encore.
pub fn lignes_de_modes(langue: Langue, chiffres: impl Fn(&str) -> (u32, u32)) -> Vec<LigneMode> {
    textes::modes(langue)
        .into_iter()
        .map(|mode| {
            let (duels, minutes) = chiffres(mode.id);
            LigneMode {
                id: mode.id.into(),
                groupe: mode.groupe.into(),
                nom: mode.nom.into(),
                description: mode.description.into(),
                source: mode.source.into(),
                duels: duels as i32,
                minutes: minutes as i32,
                disponible: mode.disponible,
            }
        })
        .collect()
}

fn textes_modele(lignes: Vec<String>) -> ModelRc<SharedString> {
    ModelRc::new(VecModel::from(
        lignes
            .into_iter()
            .map(SharedString::from)
            .collect::<Vec<_>>(),
    ))
}

/// L'heure du système, en millisecondes depuis 1970.
fn horloge_systeme() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Ce que rend le fil de vérification des mises à jour.
type ReponseMaj = Result<ReponseApi, ErreurHttp>;

/// Ce dont dépend l'Empreinte affichée : le profil ouvert, la langue, et le nom et la taille
/// de chaque journal.
type SourceEmpreinte = (String, Langue, Vec<(String, u64)>);

/// Tout l'état vivant de l'appli, côté interface.
pub struct Pont {
    pub controleur: Controleur,
    systeme: Systeme,
    /// Les sons que l'appli joue elle-même (voir `lecture.rs` et `pont/sons.rs`).
    lecture: Lecture,
    raccourcis: Raccourcis,
    /// La touche en train d'être choisie dans les Réglages.
    saisie: Option<touches::Saisie>,
    barre: Option<Barre>,
    mini: Option<Mini>,
    modeles: Modeles,
    mesure: Mesure,
    suivi: SuiviNiveau,
    trames: Option<Receiver<Trame>>,
    /// Avance ajoutée à l'heure du système : seul un scénario d'essai s'en sert, pour
    /// faire défiler un test sans attendre.
    avance_ms: u64,
    images: u64,
    annonce_jusqua_ms: u64,
    choix: Option<ChoixTest>,
    controles: Vec<autotest::Controle>,
    dossier_moteur: Option<PathBuf>,
    sortie_signalee: Option<String>,
    dernier_premier_plan: Option<String>,
    dernier_appel: bool,
    /// La langue dont les textes sont en ce moment dans l'interface : tant qu'elle diffère de
    /// celle du contrôleur, `synchroniser` rechange les textes (voir `appliquer_langue`).
    langue_appliquee: Option<Langue>,
    /// Ce dont l'Empreinte affichée a été tirée : le profil ouvert, la langue et la liste des
    /// journaux. Tant que rien n'y change, on ne relit pas les journaux.
    empreinte_de: Option<SourceEmpreinte>,
    /// De même pour la carte « Ce que tes oreilles ont déjà dit » de l'accueil.
    connaissance_de: Option<SourceEmpreinte>,
    /// Et pour les archives et la corbeille, qui comptent les tests de chaque profil jeté.
    rangement_de: Option<(Vec<(String, Place)>, Langue)>,
    /// La vérification des mises à jour : le client HTTP, et le canal par lequel le fil qui
    /// fait la requête rend sa réponse (vidé par le minuteur, sur le fil de l'interface).
    client_http: Arc<dyn ClientHttp>,
    reponses_maj: (Sender<ReponseMaj>, Receiver<ReponseMaj>),
}

impl Pont {
    pub fn nouveau(
        controleur: Controleur,
        systeme: Systeme,
        lecteur: Lecteur,
        raccourcis: Raccourcis,
        mini: Option<Mini>,
        dossier_moteur: Option<PathBuf>,
    ) -> Pont {
        let modele = || Rc::new(VecModel::default());
        let barre = Barre::nouvelle(controleur.vue_appli().egaliseur_actif, controleur.langue());
        let lecture = Lecture::nouvelle(lecteur);
        Pont {
            controleur,
            systeme,
            lecture,
            raccourcis,
            saisie: None,
            barre,
            mini,
            modeles: Modeles {
                gains: Rc::new(VecModel::from(vec![0.0; 10])),
                bandes: Rc::new(VecModel::from(vec![0.0; BANDES])),
                journal: Rc::new(VecModel::default()),
                profils: modele(),
                versions: Rc::new(VecModel::default()),
                archives: Rc::new(VecModel::default()),
                corbeille: Rc::new(VecModel::default()),
                zones: Rc::new(VecModel::default()),
                applis: Rc::new(VecModel::default()),
                controles: Rc::new(VecModel::default()),
                raccourcis: Rc::new(VecModel::default()),
                jeux: Rc::new(VecModel::default()),
                autoeq: Rc::new(VecModel::default()),
                barres: Rc::new(VecModel::default()),
                parcours: Rc::new(VecModel::default()),
                echantillons: Rc::new(VecModel::default()),
                modes: Rc::new(VecModel::default()),
            },
            mesure: Mesure::new(BANDES),
            // 30 images par seconde pendant 30 secondes.
            suivi: SuiviNiveau::nouveau(900),
            trames: None,
            avance_ms: 0,
            images: 0,
            annonce_jusqua_ms: 0,
            choix: None,
            controles: Vec::new(),
            dossier_moteur,
            sortie_signalee: None,
            dernier_premier_plan: None,
            dernier_appel: false,
            langue_appliquee: None,
            empreinte_de: None,
            connaissance_de: None,
            rangement_de: None,
            client_http: Arc::new(ClientUreq::nouveau()),
            reponses_maj: std::sync::mpsc::channel(),
        }
    }

    /// Lance une vérification des mises à jour sur un fil à part (jamais sur celui de
    /// l'interface : une requête peut durer jusqu'à dix secondes). Sans effet si le
    /// contrôleur n'en veut pas : réglage coupé, déjà vérifié aujourd'hui, ou une
    /// vérification déjà en route.
    fn lancer_verification(&mut self, automatique: bool) {
        let t = self.maintenant();
        let Some(demande) = self.controleur.demander_verification(automatique, t) else {
            return;
        };
        let client = self.client_http.clone();
        let envoi = self.reponses_maj.0.clone();
        let lance = std::thread::Builder::new()
            .name("mises-a-jour".into())
            .spawn(move || {
                let _ = envoi.send(demande.envoyer(client.as_ref()));
            });
        if let Err(e) = lance {
            // Pas de fil disponible : on le dit comme un échec de réseau, sans planter.
            self.controleur
                .recevoir_verification(Err(ErreurHttp::Connexion(e.to_string())), t);
        }
    }

    /// Au démarrage : la vérification automatique, si elle est due.
    pub fn verifier_au_demarrage(&mut self, fenetre: &FenetrePrincipale) {
        self.lancer_verification(true);
        self.synchroniser(fenetre);
    }

    /// Reprend les réponses revenues du fil de vérification, s'il y en a.
    fn recevoir_mises_a_jour(&mut self, fenetre: &FenetrePrincipale) {
        let mut recu = false;
        while let Ok(resultat) = self.reponses_maj.1.try_recv() {
            let t = self.maintenant();
            self.controleur.recevoir_verification(resultat, t);
            recu = true;
        }
        if recu {
            self.synchroniser(fenetre);
        }
    }

    pub fn maintenant(&self) -> u64 {
        horloge_systeme() + self.avance_ms
    }

    /// Quitte l'appli : un test en plein duel est d'abord mis en pause sur la référence
    /// (voir `Controleur::avant_de_quitter`), puis la boucle d'événements s'arrête.
    pub fn quitter(&mut self) {
        let t = self.maintenant();
        self.controleur.avant_de_quitter(t);
        let _ = slint::quit_event_loop();
    }

    /// Une icône est-elle affichée près de l'horloge ?
    pub fn a_une_icone(&self) -> bool {
        self.barre.is_some()
    }

    /// Y a-t-il une icône dans la barre des tâches pour retrouver l'appli une fois cachée ?
    fn peut_se_reduire(&self) -> bool {
        self.barre.is_some() && self.controleur.fermer_reduit()
    }

    // ----- Du contrôleur vers l'interface -----

    /// Recopie tout ce que le contrôleur montre. Appelé après chaque action de l'utilisateur.
    pub fn synchroniser(&mut self, fenetre: &FenetrePrincipale) {
        let t = self.maintenant();
        let langue = self.controleur.langue();
        if self.langue_appliquee != Some(langue) {
            self.appliquer_langue(fenetre, langue);
        }
        let c = &self.controleur;

        let vue = c.vue_appli();
        let appli = fenetre.global::<Appli>();
        appli.set_profil_actif(vue.profil_actif.into());
        appli.set_egaliseur_actif(vue.egaliseur_actif);
        appli.set_etat_moteur(vue.etat_moteur.code());
        appli.set_moteur_autorise(vue.moteur_autorise);
        appli.set_test_en_cours(vue.test_en_cours);
        if let Some(barre) = &self.barre {
            barre.regler_egaliseur(vue.egaliseur_actif);
        }

        let vue = c.vue_egaliseur();
        let egaliseur = fenetre.global::<Egaliseur>();
        maj(
            &self.modeles.gains,
            vue.gains.iter().map(|&g| g as f32).collect(),
        );
        egaliseur.set_preampli_db(vue.preampli_db as f32);
        egaliseur.set_preampli_auto(vue.preampli_auto);
        let chemin: SharedString = chemin_svg(&vue.courbe).into();
        egaliseur.set_courbe(chemin.clone());
        fenetre.global::<Visualiseur>().set_courbe(chemin);
        egaliseur.set_filtres_supplementaires(vue.filtres_supplementaires as i32);
        egaliseur.set_modifie(vue.modifie);
        egaliseur.set_prochaine_version(vue.prochaine_version as i32);
        egaliseur.set_profil(vue.profil.into());

        let profils = fenetre.global::<Profils>();
        maj(
            &self.modeles.profils,
            c.vue_profils()
                .into_iter()
                .map(|p| LigneProfil {
                    id: p.id.into(),
                    nom: p.nom.into(),
                    actif: p.actif,
                    versions: p.versions as i32,
                    date: p.date.into(),
                    resume: p.resume.into(),
                    courbe: chemin_svg(&p.courbe).into(),
                })
                .collect(),
        );
        maj(
            &self.modeles.versions,
            c.vue_versions(&profils.get_choisi())
                .into_iter()
                .map(|v| LigneVersion {
                    numero: v.numero as i32,
                    date: v.date.into(),
                    origine: v.origine.into(),
                    active: v.active,
                    courbe: chemin_svg(&v.courbe).into(),
                })
                .collect(),
        );
        // L'Empreinte du profil ouvert (ticket 28), relue dans les journaux seulement quand ils
        // ont changé : `synchroniser` est appelé à chaque mouvement de fader.
        let source = (
            profils.get_choisi().to_string(),
            langue,
            c.empreinte_journaux(),
        );
        if self.empreinte_de.as_ref() != Some(&source) {
            profils.set_empreinte(ModelRc::new(VecModel::from(
                c.vue_empreinte(&profils.get_choisi())
                    .into_iter()
                    .map(|g| LigneEmpreinte {
                        appli: g.nom.into(),
                        duels: g.duels as i32,
                        tendances: g.tendances.into(),
                        confiance: g.confiance,
                    })
                    .collect::<Vec<_>>(),
            )));
            self.empreinte_de = Some(source);
        }
        // Même économie pour la carte de l'accueil, qui suit le profil actif.
        let source = (c.id_actif(), langue, c.empreinte_journaux());
        if self.connaissance_de.as_ref() != Some(&source) {
            pousser_connaissance(&profils, c.vue_connaissance());
            self.connaissance_de = Some(source);
        }

        let source = (c.empreinte_rangement(), langue);
        if self.rangement_de.as_ref() != Some(&source) {
            let vue = c.vue_rangement();
            maj(&self.modeles.archives, lignes_archives(vue.archives));
            maj(&self.modeles.corbeille, lignes_corbeille(vue.corbeille));
            self.rangement_de = Some(source);
        }

        self.synchroniser_autoeq(fenetre);

        let resultat = fenetre.global::<Resultat>();
        match c.vue_resultat() {
            None => resultat.set_disponible(false),
            Some(vue) => {
                resultat.set_disponible(true);
                resultat.set_titre(vue.titre.into());
                resultat.set_confiance(vue.confiance);
                resultat.set_resume(vue.resume.into());
                resultat.set_controles(vue.controles.into());
                resultat.set_verification(vue.verification.into());
                resultat.set_courbe_reference(chemin_en_tirets(&vue.courbe_reference).into());
                resultat.set_courbe_nouvelle(chemin_svg(&vue.courbe_nouvelle).into());
                resultat.set_active(vue.active);
                resultat.set_ecoute(AvantApres::code(c.avant_apres()));
                resultat.set_recommandee(vue.recommandee);
                resultat.set_preampli_db(vue.preampli_db as f32);
                // Écart de volume mesuré (ticket 26). Un modèle neuf à chaque fois : ces
                // lignes ne contiennent rien qu'on puisse saisir ou faire défiler.
                resultat.set_volume(vue.volume.into());
                resultat.set_ecarts_volume(ModelRc::new(VecModel::from(
                    vue.ecarts_volume
                        .into_iter()
                        .map(|e| LigneEcartVolume {
                            titre: e.titre.into(),
                            ecart: e.ecart.into(),
                            detail: e.detail.into(),
                        })
                        .collect::<Vec<_>>(),
                )));
                // Ouverte d'office : la première zone qui change, sinon la première testée.
                let marquante = vue.zones.iter().position(|z| z.change).unwrap_or(0);
                resultat.set_zone_marquante(marquante as i32);
                maj(
                    &self.modeles.zones,
                    vue.zones.into_iter().map(ligne_zone).collect(),
                );
                maj(
                    &self.modeles.applis,
                    vue.applis
                        .into_iter()
                        .map(|a| LigneAppli {
                            nom: a.nom.into(),
                            duels: a.duels as i32,
                            preference: a.preference.into(),
                        })
                        .collect(),
                );
            }
        }

        let vue = c.vue_reglages();
        let reglages = fenetre.global::<Reglages>();
        reglages.set_langue(vue.langue.into());
        appli.set_langue(vue.langue.into());
        reglages.set_rail(vue.rail);
        reglages.set_fermer_reduit(vue.fermer_reduit);
        reglages.set_mini_fenetre(vue.mini_fenetre);
        reglages.set_bip(vue.bip);
        reglages.set_pause_appels(vue.pause_appels);
        reglages.set_intervalle_s(vue.intervalle_s as i32);
        reglages.set_verifier_mises_a_jour(vue.verifier_mises_a_jour);
        let maj_vue = c.vue_mise_a_jour(t);
        let vue_maj = fenetre.global::<MiseAJour>();
        vue_maj.set_en_cours(maj_vue.en_cours);
        vue_maj.set_etat(maj_vue.etat);
        vue_maj.set_verification(maj_vue.verification.as_str().into());
        vue_maj.set_version(maj_vue.version.as_str().into());
        vue_maj.set_date(maj_vue.date.as_str().into());
        vue_maj.set_notes(maj_vue.notes.as_str().into());
        vue_maj.set_page(maj_vue.page.as_str().into());
        vue_maj.set_installateur(maj_vue.installateur.as_str().into());
        vue_maj.set_probleme(maj_vue.probleme.as_str().into());
        vue_maj.set_disponible(maj_vue.disponible());
        self.synchroniser_touches(fenetre);

        self.synchroniser_nouveau_test(fenetre);
        self.synchroniser_test(fenetre, t);
    }

    /// Met l'interface dans la langue du contrôleur : les textes des fichiers `.slint` (la
    /// traduction groupée avec l'appli), puis tout ce que Rust fabrique et ne donne qu'une
    /// fois (cassettes de l'écran « Tester », presets, menu de la barre des tâches,
    /// autotest). Le reste est recopié par `synchroniser`, juste après.
    fn appliquer_langue(&mut self, fenetre: &FenetrePrincipale, langue: Langue) {
        let premiere_fois = self.langue_appliquee.is_none();
        self.langue_appliquee = Some(langue);
        // Le français est écrit dans les fichiers .slint : c'est la langue « d'origine », que
        // Slint désigne par une chaîne vide. L'anglais est le dossier `lang/en`.
        let code = match langue {
            Langue::Fr => "",
            Langue::En => "en",
        };
        if let Err(erreur) = slint::select_bundled_translation(code) {
            eprintln!("langue : {erreur}");
        }
        self.synchroniser_modes(langue);
        fenetre
            .global::<Egaliseur>()
            .set_noms_bandes(textes_modele(textes::noms_bandes(langue)));
        fenetre
            .global::<Profils>()
            .set_presets(textes_modele(self.controleur.presets()));
        if let Some(barre) = &self.barre {
            barre.regler_langue(langue);
        }
        // Au premier affichage, `brancher` refait déjà l'autotest juste après.
        if premiere_fois {
            return;
        }
        self.autotester(fenetre);
    }

    /// Le panneau « Chercher mon casque » : l'état de la base et les résultats.
    fn synchroniser_autoeq(&self, fenetre: &FenetrePrincipale) {
        let vue = self.controleur.vue_autoeq();
        let autoeq = fenetre.global::<AutoEq>();
        autoeq.set_etat(match vue.etat {
            EtatBaseAutoEq::Absente => 0,
            EtatBaseAutoEq::Prete => 1,
            EtatBaseAutoEq::MiseAJour => 2,
        });
        autoeq.set_import_en_cours(vue.import_en_cours);
        autoeq.set_resume(vue.resume.into());
        autoeq.set_erreur(vue.erreur.into());
        let (mut nom, mut source) = (String::new(), String::new());
        let (mut courbe, mut cible) = (String::new(), String::new());
        if let Some(m) = vue.mesure {
            source = textes::source_et_banc(&m.source, m.plateforme.as_deref());
            nom = m.nom;
            courbe = chemin_de_points(m.points.iter().map(|p| (p.frequence_hz, p.mesure_db)));
            cible = chemin_de_points(m.points.iter().map(|p| (p.frequence_hz, p.cible_db)));
        }
        autoeq.set_mesure_nom(nom.into());
        autoeq.set_mesure_source(source.into());
        autoeq.set_mesure_courbe(courbe.into());
        autoeq.set_mesure_cible(cible.into());
        maj(
            &self.modeles.autoeq,
            vue.resultats
                .into_iter()
                .map(|r| LigneAutoEq {
                    detail: textes::detail_resultat_autoeq(
                        r.plateforme.as_deref(),
                        r.type_casque.as_deref(),
                    )
                    .into(),
                    nom: r.nom.into(),
                    source: r.source.into(),
                    hors_ligne: r.hors_ligne,
                })
                .collect(),
        );
    }

    /// Prend la réponse d'un téléchargement AutoEQ terminé, s'il y en a une. Rend vrai quand
    /// l'écran doit être remis à jour.
    fn relever_autoeq(&mut self, fenetre: &FenetrePrincipale, t: u64) -> bool {
        if !self.controleur.autoeq_occupe() {
            return false;
        }
        let id = self.controleur.autoeq_relever(t);
        if self.controleur.autoeq_occupe() {
            return false;
        }
        if let Some(id) = id {
            fenetre.global::<Profils>().set_choisi(id.into());
        }
        true
    }

    fn synchroniser_modes(&self, langue: Langue) {
        maj(
            &self.modeles.modes,
            lignes_de_modes(langue, |mode| self.controleur.chiffres_du_mode(mode)),
        );
    }

    fn synchroniser_nouveau_test(&self, fenetre: &FenetrePrincipale) {
        self.synchroniser_sons(fenetre);
        self.synchroniser_pave(fenetre);
        self.synchroniser_modes(self.controleur.langue());
        let vue = self.controleur.vue_nouveau_test();
        let test = fenetre.global::<Test>();
        test.set_reference(vue.reference.into());
        test.set_source(vue.source.into());
        test.set_mode(vue.mode.into());
        test.set_duree(vue.duree.into());
        test.set_reduction_bruit(match vue.reduction_bruit {
            None => -1,
            Some(false) => 0,
            Some(true) => 1,
        });
        // Ces deux listes ne changent presque jamais : on ne remplace le modèle que s'il le faut.
        let memes = |modele: ModelRc<SharedString>, lignes: &[String]| {
            modele.row_count() == lignes.len()
                && modele.iter().zip(lignes).all(|(a, b)| a.as_str() == b)
        };
        if !memes(test.get_zones(), &vue.zones) {
            test.set_zones(textes_modele(vue.zones));
        }
        if !memes(test.get_verifications(), &vue.verifications) {
            // La liste a changé (un test vient de finir…) : l'ancien rang ne veut plus rien dire.
            test.set_verification_choisie(0);
            test.set_verifications(textes_modele(vue.verifications));
        }
        if !memes(test.get_profils(), &vue.profils) {
            test.set_profils(textes_modele(vue.profils));
        }
    }

    /// L'écran Duels et la mini-fenêtre : recopiés à chaque image pendant un test.
    fn synchroniser_test(&mut self, fenetre: &FenetrePrincipale, t: u64) {
        let vue = self.controleur.vue_duels(t);
        pousser_duels(&fenetre.global::<Test>(), &vue);
        self.synchroniser_son_du_test(fenetre);
        fenetre
            .global::<Appli>()
            .set_test_en_cours(self.controleur.test_en_cours());
        maj(
            &self.modeles.journal,
            vue.journal
                .iter()
                .map(|l| LigneJournal {
                    titre: l.titre.as_str().into(),
                    cote: l.cote,
                    detail: l.detail.as_str().into(),
                })
                .collect(),
        );
        let essai = self.controleur.vue_essai();
        let global = fenetre.global::<Essai>();
        global.set_en_cours(essai.en_cours);
        global.set_issue(match essai.issue {
            None => 0,
            Some(IssueEssai::Reconnue) => 1,
            Some(IssueEssai::Confondue) => 2,
            Some(IssueEssai::Pareil | IssueEssai::Passe) => 3,
        });
        global.set_detail(essai.detail.into());
        let verification = self.controleur.vue_verification();
        pousser_verification(&fenetre.global::<Verification>(), &verification);
        if let Some(mini) = &mut self.mini {
            pousser_duels(&mini.fenetre().global::<Test>(), &vue);
            pousser_verification(&mini.fenetre().global::<Verification>(), &verification);
            mini.montrer(self.controleur.mini_fenetre_voulue());
        }
    }

    /// Refait l'autotest et l'affiche.
    pub fn autotester(&mut self, fenetre: &FenetrePrincipale) {
        let sortie = self.systeme.sorties.sortie_par_defaut();
        self.raccourcis.sonder();
        let langue = self.controleur.langue();
        let conflits = textes::touches::noms_touches(&self.raccourcis.conflits(), langue);
        let (controles, bilan) = autotest::controles(&autotest::Contexte {
            sortie: sortie.as_ref().map(|s| s.nom.as_str()),
            traitements: self.systeme.sorties.traitements(),
            etat_moteur: self.controleur.etat_moteur().code(),
            moteur_autorise: self.controleur.moteur_autorise(),
            dossier_moteur: self.dossier_moteur.as_deref(),
            touches: self.controleur.touches(),
            conflits: &conflits,
            raccourcis_disponibles: self.raccourcis.disponibles(),
            langue: self.controleur.langue(),
            autres_applis: self.controleur.constat_conflits(),
        });
        let diagnostic = fenetre.global::<Diagnostic>();
        diagnostic.set_bilan(bilan.into());
        diagnostic.set_en_cours(false);
        diagnostic.set_dossier_moteur(
            self.dossier_moteur
                .as_ref()
                .map(|d| d.display().to_string())
                .unwrap_or_default()
                .into(),
        );
        diagnostic.set_dossier_donnees(
            self.controleur
                .dossier_donnees()
                .display()
                .to_string()
                .into(),
        );
        maj(
            &self.modeles.controles,
            controles
                .iter()
                .map(|c| LigneControle {
                    titre: c.titre.as_str().into(),
                    detail: c.detail.as_str().into(),
                    etat: match c.etat {
                        autotest::Etat::Ok => EtatControle::Ok,
                        autotest::Etat::Attention => EtatControle::Attention,
                        autotest::Etat::Erreur => EtatControle::Erreur,
                    },
                    action: c.action.as_str().into(),
                })
                .collect(),
        );
        self.controles = controles;
        self.synchroniser_sorties(fenetre);
    }

    /// Les sorties audio vues par le système, et l'alerte « nouvelle sortie ».
    fn synchroniser_sorties(&mut self, fenetre: &FenetrePrincipale) {
        let sorties = self.systeme.sorties.sorties();
        let defaut = sorties.iter().find(|s| s.par_defaut);
        let nom = defaut.map(|s| s.nom.clone()).unwrap_or_default();
        let appli = fenetre.global::<Appli>();
        if appli.get_sortie_audio() != nom.as_str() {
            appli.set_sortie_audio(nom.as_str().into());
            fenetre
                .global::<Visualiseur>()
                .set_source(nom.as_str().into());
            let reglages = fenetre.global::<Reglages>();
            reglages.set_sortie(nom.as_str().into());
            reglages.set_sorties(textes_modele(
                sorties.iter().map(|s| s.nom.clone()).collect(),
            ));
        }
        // Une sortie par défaut où le moteur n'est pas installé : on le dit une fois.
        let nouvelle = autotest::nouvelle_sortie(defaut, &self.controleur.sorties_moteur());
        if nouvelle.is_some() && nouvelle != self.sortie_signalee {
            if let Some(nom) = &nouvelle {
                let texte = textes::annonce_nouvelle_sortie(nom, self.controleur.langue());
                self.annoncer(fenetre, &texte, false);
            }
        }
        self.sortie_signalee = nouvelle;
    }

    fn annoncer(&mut self, fenetre: &FenetrePrincipale, texte: &str, erreur: bool) {
        let appli = fenetre.global::<Appli>();
        appli.set_annonce(texte.into());
        appli.set_annonce_erreur(erreur);
        appli.set_annonce_annuler("".into());
        let duree = if erreur {
            DUREE_ERREUR_MS
        } else {
            DUREE_ANNONCE_MS
        };
        self.annonce_jusqua_ms = horloge_systeme() + duree;
    }

    /// Affiche le message que le contrôleur a laissé, puis l'efface après quelques secondes.
    fn relever_annonce(&mut self, fenetre: &FenetrePrincipale) {
        if let Some(annonce) = self.controleur.prendre_annonce() {
            self.annoncer(fenetre, &annonce.texte, annonce.erreur);
            if let Some(id) = annonce.annuler {
                // Le temps de lire, puis de viser le lien.
                fenetre.global::<Appli>().set_annonce_annuler(id.into());
                self.annonce_jusqua_ms = horloge_systeme() + DUREE_ERREUR_MS;
            }
        } else if self.annonce_jusqua_ms != 0 && horloge_systeme() > self.annonce_jusqua_ms {
            self.annonce_jusqua_ms = 0;
            fenetre.global::<Appli>().set_annonce("".into());
            fenetre.global::<Appli>().set_annonce_annuler("".into());
        }
        for _ in 0..self.controleur.prendre_bips() {
            self.systeme.bip.bip();
        }
    }

    // ----- Le minuteur : 30 fois par seconde -----

    fn image(&mut self, fenetre: &FenetrePrincipale) {
        self.images += 1;
        // La mini-fenêtre ne peut être créée et stylée qu'une fois la boucle lancée (voir mini.rs).
        if let Some(mini) = &mut self.mini {
            mini.preparer_si_besoin();
        }
        let t = self.maintenant();
        self.ecouter(fenetre);
        self.recevoir_mises_a_jour(fenetre);
        self.suivre_sons(fenetre);

        // Les raccourcis globaux.
        let mut actions = self
            .raccourcis
            .regler_touches_de_test(self.controleur.touches_de_test_actives());
        // Une touche de réponse refusée par le système au moment où le test la réserve : le
        // contrôleur le dit, une fois par test (ticket 30).
        let langue = self.controleur.langue();
        let mortes = self.raccourcis.touches_de_test_mortes();
        self.controleur
            .signaler_touches_mortes(textes::touches::noms_touches(&mortes, langue));
        self.veiller_sur_la_saisie(fenetre);
        actions.extend(
            self.raccourcis
                .actions(t, self.controleur.reecoute_possible()),
        );
        let agi = !actions.is_empty();
        if agi || self.controleur.test_en_cours() {
            self.relever_premier_plan(fenetre, t);
        }
        for action in actions {
            self.executer(fenetre, action, t);
        }

        // L'icône de la barre des tâches.
        let demandes = self
            .barre
            .as_ref()
            .map(Barre::evenements)
            .unwrap_or_default();
        for demande in demandes {
            match demande {
                EvenementBarre::Ouvrir => montrer_fenetre(fenetre),
                EvenementBarre::BasculerEgaliseur => {
                    self.controleur.basculer_egaliseur();
                    self.synchroniser(fenetre);
                }
                EvenementBarre::Quitter => self.quitter(),
            }
        }

        // Une fois par seconde : ce qui coûte un appel au système.
        if self.images.is_multiple_of(30) {
            self.observer(fenetre, t);
        }

        self.relever_choix(fenetre);
        // Quitter l'écran où l'on écoute remet la courbe du jour.
        let ecran = fenetre.global::<Appli>().get_ecran();
        if self.controleur.avant_apres().is_some()
            && !matches!(ecran, Ecran::Resultat | Ecran::Pave)
        {
            self.controleur.arreter_avant_apres(t);
            self.synchroniser(fenetre);
        }
        self.suivre_pave(fenetre, ecran, t);
        let autoeq_fini = self.relever_autoeq(fenetre, t);
        if agi || autoeq_fini {
            self.synchroniser(fenetre);
        } else if self.controleur.test_en_cours() {
            self.controleur.tic(t);
            let fini = !self.controleur.test_en_cours();
            if fini {
                // Le test vient de se terminer : le résultat et la nouvelle version sont là.
                self.synchroniser(fenetre);
            } else {
                self.synchroniser_test(fenetre, t);
            }
        } else if self.controleur.reference_a_remettre() {
            // Le test est arrêté mais le moteur a refusé la référence : on retente.
            self.controleur.tic(t);
        }
        self.relever_annonce(fenetre);
    }

    /// Vide le canal du son capté et met à jour le vumètre et le spectre.
    fn ecouter(&mut self, fenetre: &FenetrePrincipale) {
        let visualiseur = fenetre.global::<Visualiseur>();
        if self.trames.is_none() && self.images % 150 == 1 {
            // Pas de capture (aucune sortie, ou elle a changé) : on réessaie toutes les 5 s.
            // `demarrer` n'attend pas Windows : la capture ne compte comme active qu'à la
            // première trame reçue.
            self.trames = self.systeme.capture.demarrer().ok();
        }
        let Some(trames) = &self.trames else { return };
        let mut recu = false;
        loop {
            match trames.try_recv() {
                Ok(trame) => {
                    self.mesure.ajouter(&trame);
                    recu = true;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.trames = None;
                    visualiseur.set_capture_active(false);
                    break;
                }
            }
        }
        if !recu {
            return;
        }
        if self.trames.is_some() {
            visualiseur.set_capture_active(true);
        }
        let niveau = self.mesure.niveau_db();
        visualiseur.set_niveau_db(niveau);
        visualiseur.set_crete_db(self.mesure.crete_db());
        self.suivi.ajouter(niveau, self.mesure.crete_db());
        visualiseur.set_mesures_pretes(self.suivi.moyenne_db().is_some());
        visualiseur.set_moyenne_db(self.suivi.moyenne_db().unwrap_or(-60.0));
        visualiseur.set_crete_max_db(self.suivi.crete_max_db().unwrap_or(-60.0));
        fenetre.global::<Appli>().set_niveau_db(niveau);
        maj(&self.modeles.bandes, self.mesure.bandes().to_vec());
        if self.images.is_multiple_of(6) {
            visualiseur.set_volume_lufs(niveau + ecart_pondere_db(self.mesure.spectre()));
        }
    }

    /// Relève l'appli au premier plan et la donne au contrôleur si elle a changé.
    ///
    /// Un passage note l'appli connue au moment où il commence. Relevée seulement une fois
    /// par seconde, elle pouvait être celle d'avant : cliquer dans Retro EQ juste après un
    /// jeu notait encore le jeu (ticket 28, vu sur le PC). On la relève donc aussi avant tout
    /// ce qui peut lancer un passage : une action dans la fenêtre, un raccourci, une bascule.
    fn relever_premier_plan(&mut self, fenetre: &FenetrePrincipale, t: u64) {
        let appli = self.systeme.premier_plan.appli();
        if appli != self.dernier_premier_plan {
            fenetre
                .global::<Test>()
                .set_appli(appli.clone().unwrap_or_default().into());
            self.controleur.signaler_premier_plan(appli.clone(), t);
            self.dernier_premier_plan = appli;
        }
    }

    /// Ce qu'on regarde une fois par seconde : appli au premier plan, appel, plein écran,
    /// spectre pour la compensation de volume, sorties audio.
    fn observer(&mut self, fenetre: &FenetrePrincipale, t: u64) {
        if crate::instance::fenetre_demandee(self.controleur.dossier_donnees()) {
            montrer_fenetre(fenetre);
        }
        self.controleur
            .signaler_plein_ecran(self.systeme.plein_ecran.exclusif());
        self.relever_premier_plan(fenetre, t);
        if self.controleur.test_en_cours() {
            // Le volume perçu de ce qui joue, pour l'écart mesuré de chaque duel (ticket 26) :
            // le même chiffre que le « volume » du visualiseur. Le silence est écarté par le
            // déroulement lui-même.
            let volume = self.mesure.niveau_db() + ecart_pondere_db(self.mesure.spectre());
            self.controleur.signaler_volume_mesure(f64::from(volume), t);
            let appel = self.systeme.appel.appel_en_cours();
            if appel != self.dernier_appel {
                self.controleur.signaler_appel(appel, t);
                self.dernier_appel = appel;
            }
            // Un silence ne dit rien du son qui joue : on garde alors le dernier spectre utile.
            if self.mesure.niveau_db() > -70.0 {
                self.controleur.maj_spectre(self.mesure.spectre().clone());
            }
        } else {
            self.dernier_appel = false;
            // Le son qui joue sert aussi à mettre « avant » et « après » au même volume.
            // Et à garder le même volume partout sur le pavé.
            if matches!(
                fenetre.global::<Appli>().get_ecran(),
                Ecran::Resultat | Ecran::Pave
            ) && self.mesure.niveau_db() > -70.0
            {
                self.controleur.maj_spectre(self.mesure.spectre().clone());
            }
        }
        // Dès la première seconde, puis toutes les deux secondes.
        if self.images % 60 == 30 {
            self.veiller_aux_conflits(fenetre, t);
        }
        if self.images.is_multiple_of(150) {
            self.synchroniser_sorties(fenetre);
            fenetre
                .global::<Appli>()
                .set_etat_moteur(self.controleur.etat_moteur().code());
        }
    }

    /// Les choix de l'écran « Nouveau test » sont des propriétés que l'interface modifie
    /// seule : on les relit, et on met le résumé à jour quand ils changent.
    fn relever_choix(&mut self, fenetre: &FenetrePrincipale) {
        let test = fenetre.global::<Test>();
        let choix = ChoixTest {
            mode: test.get_mode_choisi().into(),
            precis: test.get_precis(),
            intervalle_s: test.get_intervalle_s().max(0) as u32,
            zone: test.get_zone_choisie().max(0) as usize,
            autre_profil: test.get_autre_profil().into(),
            verification: test.get_verification_choisie().max(0) as usize,
        };
        if self.choix.as_ref() != Some(&choix) {
            self.controleur.choisir_test(choix.clone());
            self.preparer_sons_du_mode(&choix.mode);
            self.choix = Some(choix);
            self.synchroniser_nouveau_test(fenetre);
        }
    }

    /// Exécute ce qu'un raccourci global demande.
    fn executer(&mut self, fenetre: &FenetrePrincipale, action: Action, t: u64) {
        let c = &mut self.controleur;
        match action {
            Action::Repondre(reponse) => c.repondre(reponse, t),
            Action::Reecouter { cote, appuye } => c.reecouter(cote, appuye, t),
            Action::PlusTard => c.plus_tard(t),
            Action::Annuler => c.annuler_reponse(t),
            Action::DemarrerOuReprendre => {
                self.relever_choix(fenetre);
                // Le pavé demande la souris : la touche ouvre son écran au lieu de lancer.
                if !self.controleur.test_en_cours()
                    && self.choix.as_ref().is_some_and(|c| c.mode == "pave")
                {
                    montrer_fenetre(fenetre);
                    fenetre.global::<Appli>().set_ecran(Ecran::Pave);
                    return;
                }
                if self.controleur.demarrer_ou_reprendre(t) {
                    fenetre.global::<Appli>().set_ecran(self.ecran_du_test());
                }
            }
            Action::ActiverProfil(rang) => c.activer_profil_numero(rang, t),
            Action::BasculerEgaliseur => c.basculer_egaliseur(),
        }
    }

    /// L'écran qui montre le test en cours : celui du duel d'essai, ou l'écran Duels.
    fn ecran_du_test(&self) -> Ecran {
        if self.controleur.essai_en_cours() {
            Ecran::Essai
        } else if self.controleur.verification_en_cours() {
            Ecran::Verification
        } else {
            Ecran::Duels
        }
    }

    // ----- Scénario d'essai -----

    /// Joue une suite d'actions écrite dans la variable `RETRO_EQ_SCENARIO`, pour vérifier
    /// l'appli sans souris ni attente (captures d'écran, essais sous Linux). Sans cette
    /// variable, rien de tout ceci ne s'exécute. Les étapes, séparées par `;` :
    ///
    /// - `consentir` : le bouton « Continuer » du premier lancement ;
    /// - `fader:<bande>:<dB>`, `enregistrer`, `annuler` : l'égaliseur ;
    /// - `mode:<id>`, `test` : choisit un mode puis lance un test (bascule toutes les 10 s) ;
    /// - `avance:<secondes>` : fait passer le temps du test, par pas de 3 s ;
    /// - `repondre:a|b|pareil`, `pause`, `reprendre`, `arreter` ;
    /// - `finir` ou `finir:<n>` : écoute et répond (A, B, Pareil à tour de rôle) jusqu'à la
    ///   fin du test, ou à n duels ; `finir::graves` répond comme quelqu'un qui préfère
    ///   plus de graves et entend bien que les duels de contrôle sont identiques ;
    /// - `pave:<n>` : commence le pavé et valide n essais ;
    /// - `couper` : coupe l'égaliseur, ou le remet ;
    /// - `musique:<chemin>` : choisit un morceau et attend qu'il soit lu ; `etape` passe
    ///   l'étape du parcours en cours ;
    /// - `activer`, `revenir` : l'écran Résultat ;
    /// - `importer:<chemin>`, `exporter:<format>` ;
    /// - `langue:fr|en` : change la langue comme le fait le choix des Réglages (les textes sont
    ///   rechangés à la fin du scénario).
    pub fn jouer_scenario(&mut self, fenetre: &FenetrePrincipale, scenario: &str) {
        for etape in scenario.split(';').map(str::trim).filter(|e| !e.is_empty()) {
            let mut morceaux = etape.splitn(3, ':');
            let (commande, a, b) = (
                morceaux.next().unwrap_or_default(),
                morceaux.next().unwrap_or_default(),
                morceaux.next().unwrap_or_default(),
            );
            let t = self.maintenant();
            match commande {
                "consentir" => self.controleur.autoriser_moteur(),
                "fader" => {
                    if let (Ok(bande), Ok(gain)) = (a.parse(), b.parse()) {
                        self.controleur.regler_bande(bande, gain);
                    }
                }
                // Une copie du profil actif, rangée aux archives, ou jetée (« ranger:corbeille »).
                "ranger" => {
                    let actif = self.controleur.id_actif();
                    if let Some(copie) = self.controleur.dupliquer_profil(&actif, t) {
                        self.controleur.archiver_profil(&copie, t);
                        if a == "corbeille" {
                            self.controleur.jeter_profil(&copie, t);
                        }
                    }
                }
                // « touche:2:Numpad1 » essaie une touche ; « touche:2 » laisse la saisie ouverte.
                "touche" => {
                    self.commencer_saisie(a.parse().unwrap_or(0));
                    if let Ok(essayee) = b.parse() {
                        self.proposer_touche(essayee);
                    }
                }
                "jeu" => {
                    self.prendre_jeu(a.parse().unwrap_or(0));
                }
                "enregistrer" => self.controleur.enregistrer_egaliseur(t),
                "annuler" => self.controleur.annuler_egaliseur(),
                "pave" => {
                    self.controleur.commencer_pave(t);
                    for _ in 0..a.parse().unwrap_or(0) {
                        self.controleur.bouger_pave(0.4, -0.2);
                        self.controleur.valider_pave(t);
                    }
                }
                "couper" => self.controleur.basculer_egaliseur(),
                "mode" => fenetre.global::<Test>().set_mode_choisi(a.into()),
                "test" => {
                    fenetre.global::<Test>().set_intervalle_s(10);
                    self.relever_choix(fenetre);
                    self.controleur.demarrer_test(t);
                }
                "avance" => self.avancer(a.parse().unwrap_or(0)),
                "repondre" => {
                    let reponse = match a {
                        "a" => Reponse::A,
                        "b" => Reponse::B,
                        _ => Reponse::Pareil,
                    };
                    self.controleur.repondre(reponse, t);
                }
                "ecouter" if self.controleur.verification_en_cours() => {
                    let code = match a {
                        "a" => 1,
                        "b" => 2,
                        _ => 3,
                    };
                    self.controleur.ecouter_stimulus(stimulus(code), t);
                }
                "ecouter" => {
                    let cote = if a == "a" {
                        retro_core::Cote::A
                    } else {
                        retro_core::Cote::B
                    };
                    self.controleur.reecouter(cote, true, t);
                }
                "pause" => self.controleur.mettre_en_pause(t),
                "reprendre" => self.controleur.reprendre(t),
                "arreter" => self.controleur.arreter_test(t),
                // Le test à l'aveugle : toujours « X, c'est A », donc environ une sur deux.
                "finir" if self.controleur.verification_en_cours() => {
                    for i in 0..200 {
                        for code in 1..=3 {
                            self.controleur.ecouter_stimulus(stimulus(code), t + i);
                        }
                        self.controleur.repondre(Reponse::A, t + i);
                    }
                }
                "finir" => {
                    let limite: u32 = a.parse().unwrap_or(u32::MAX);
                    let mut duels = 0;
                    while self.controleur.test_en_cours() && duels < limite && duels < 200 {
                        self.avancer(61);
                        let reponse = if b == "graves" {
                            self.reponse_qui_aime_les_graves()
                        } else {
                            [Reponse::A, Reponse::B, Reponse::Pareil][duels as usize % 3]
                        };
                        let t = self.maintenant();
                        self.controleur.repondre(reponse, t);
                        duels += 1;
                    }
                }
                "musique" => {
                    self.controleur.choisir_musique(a.into());
                    while self.controleur.vue_sons().chargement {
                        self.suivre_sons(fenetre);
                        std::thread::sleep(PERIODE);
                    }
                }
                "etape" => self.controleur.passer_etape(t),
                "activer" => self.controleur.activer_resultat(self.maintenant()),
                "revenir" => self.controleur.revenir_reference(self.maintenant()),
                "importer" => {
                    self.controleur.importer(std::path::Path::new(a), t);
                }
                "exporter" => self.controleur.exporter_profil_actif(a),
                "langue" => self.controleur.choisir_langue(a),
                inconnue => eprintln!("scénario : étape inconnue « {inconnue} »"),
            }
        }
        self.synchroniser(fenetre);
        self.relever_annonce(fenetre);
    }

    /// Pour le scénario `finir::graves` seulement : la réponse d'un auditeur idéal qui
    /// préfère plus de graves. Elle triche en lisant le plan dans le journal du test, ce
    /// que l'interface ne fait jamais (le test doit rester à l'aveugle) : c'est un outil
    /// pour fabriquer un résultat lisible sur une capture, rien d'autre.
    fn reponse_qui_aime_les_graves(&self) -> Reponse {
        use retro_core::{Entree, LectureJournal, Sens, Signature, Sujet, Zone};
        let dossier = self.controleur.dossier_donnees().join("tests");
        let dernier = std::fs::read_dir(dossier)
            .ok()
            .and_then(|d| d.filter_map(|e| e.ok()).map(|e| e.path()).max());
        let Some(Ok(lecture)) = dernier.map(LectureJournal::lire) else {
            return Reponse::Pareil;
        };
        let mut duels = Vec::new();
        for entree in lecture.entrees {
            match entree {
                Entree::TestDemarre { plan, .. } => duels = plan,
                Entree::PlanEcourte { duel, .. } => duels.truncate(duel as usize),
                Entree::DuelVerificationAjoute { duel, .. } => duels.push(duel),
                Entree::DuelRetire { duel, prevu, .. } => {
                    if let Some(place) = duels.get_mut(duel as usize) {
                        *place = prevu;
                    }
                }
                _ => {}
            }
        }
        let courant = self.controleur.vue_duels(self.maintenant()).duel as usize;
        let Some(duel) = courant.checked_sub(1).and_then(|i| duels.get(i)) else {
            return Reponse::Pareil;
        };
        let variante = match duel.sujet {
            Sujet::Zone {
                zone: Zone::Graves,
                sens,
            } => sens == Sens::Plus,
            Sujet::Verification => true,
            // Au tournoi, il ne départage que la signature « graves en avant ».
            Sujet::Rencontre {
                seconde: Signature::Graves,
                ..
            } => true,
            Sujet::Rencontre {
                premiere: Signature::Graves,
                ..
            } => false,
            _ => return Reponse::Pareil,
        };
        match (variante, duel.reference_est_a) {
            (true, true) | (false, false) => Reponse::B,
            _ => Reponse::A,
        }
    }

    /// Fait passer `secondes` de temps de test, par pas de 3 s (le plus court passage).
    fn avancer(&mut self, secondes: u64) {
        let mut reste = secondes * 1000;
        while reste > 0 {
            let pas = reste.min(3_000);
            self.avance_ms += pas;
            reste -= pas;
            let t = self.maintenant();
            self.controleur.tic(t);
        }
    }
}

/// Écart entre le niveau brut et le niveau pondéré K (celui de la norme de mesure du volume
/// perçu), d'après le spectre : une estimation, pas une mesure LUFS normalisée.
fn ecart_pondere_db(spectre: &retro_dsp::Spectre) -> f32 {
    let (mut pondere, mut brut) = (0.0, 0.0);
    for (&f, &p) in spectre.frequences_hz.iter().zip(&spectre.puissances) {
        pondere += p * 10f64.powf(retro_dsp::ponderation_k_db(f) / 10.0);
        brut += p;
    }
    if pondere > 0.0 && brut > 0.0 {
        (10.0 * (pondere / brut).log10()) as f32
    } else {
        0.0
    }
}

/// Les cartes « Archives » et « Corbeille » (partagées avec `--demo`).
pub fn lignes_archives(vues: Vec<VueArchive>) -> Vec<LigneRangee> {
    vues.into_iter()
        .map(|v| LigneRangee {
            id: v.id.into(),
            nom: v.nom.into(),
            detail: v.detail.into(),
            avertissement: "".into(),
        })
        .collect()
}

pub fn lignes_corbeille(vues: Vec<VueCorbeille>) -> Vec<LigneRangee> {
    vues.into_iter()
        .map(|v| LigneRangee {
            id: v.id.into(),
            nom: v.nom.into(),
            detail: v.detail.into(),
            avertissement: v.avertissement.into(),
        })
        .collect()
}

/// La carte « Ce que tes oreilles ont déjà dit » (partagée avec `--demo`).
pub fn pousser_connaissance(profils: &Profils, vue: VueConnaissance) {
    profils.set_zones_connues(ModelRc::new(VecModel::from(
        vue.zones
            .into_iter()
            .map(|(nom, niveau)| LigneConnue {
                nom: nom.into(),
                niveau,
            })
            .collect::<Vec<_>>(),
    )));
    profils.set_deja_teste(vue.deja_teste);
    profils.set_prochain_titre(vue.titre.into());
    profils.set_prochain_bouton(vue.bouton.into());
    profils.set_prochaine_zone(vue.prochaine.map_or(-1, |rang| rang as i32));
}

/// Une colonne du graphe de l'écran Résultat.
pub fn ligne_zone(z: VueZone) -> LigneZone {
    let (debut, fin) = place_de_zone(z.zone);
    let rang = Zone::TOUTES.iter().position(|autre| *autre == z.zone);
    LigneZone {
        rang: rang.map_or(-1, |r| r as i32),
        debut,
        fin,
        nom: z.nom.into(),
        plage: z.plage.into(),
        gain_db: z.gain_db as f32,
        change: z.change,
        confiance: z.confiance,
        duels: z.duels.into(),
        conclusion: z.conclusion.into(),
    }
}

fn pousser_duels(test: &Test, vue: &VueDuels) {
    test.set_etat(match vue.etat {
        EtatTestVue::Pret => crate::EtatTest::Pret,
        EtatTestVue::Ecoute => crate::EtatTest::Ecoute,
        EtatTestVue::AttenteReponse => crate::EtatTest::AttenteReponse,
        EtatTestVue::Pause => crate::EtatTest::Pause,
        EtatTestVue::PauseAppel => crate::EtatTest::PauseAppel,
        EtatTestVue::Termine => crate::EtatTest::Termine,
    });
    test.set_duel(vue.duel as i32);
    test.set_total(vue.total as i32);
    test.set_tour(vue.tour);
    test.set_cote_actif(vue.cote_actif);
    test.set_passages_a(i32::from(vue.passages_a));
    test.set_passages_b(i32::from(vue.passages_b));
    test.set_avancement(vue.avancement as f32);
    test.set_compte_a_rebours(vue.compte_a_rebours.as_str().into());
    test.set_suite(vue.suite.as_str().into());
    test.set_pause_conseillee(vue.pause_conseillee);
    test.set_pause_sans_reponse(vue.pause_sans_reponse);
    test.set_touches_mortes(vue.touches_mortes.as_str().into());
    test.set_essai(vue.essai);
    test.set_reponse_possible(vue.reponse_possible);
    test.set_retour(vue.retour.as_str().into());
    test.set_mode_en_cours(vue.mode.into());
}

fn pousser_verification(global: &Verification, vue: &VueVerification) {
    global.set_en_cours(vue.en_cours);
    global.set_essai(vue.essai as i32);
    global.set_sujet(vue.sujet as i32);
    global.set_sujets(vue.sujets as i32);
    global.set_nom(vue.nom.as_str().into());
    global.set_legende_a(vue.legende_a.as_str().into());
    global.set_legende_b(vue.legende_b.as_str().into());
    global.set_joue(vue.joue);
    let [a, b, x] = vue.entendus;
    global.set_entendu_a(a);
    global.set_entendu_b(b);
    global.set_entendu_x(x);
    // Appelé à chaque image : on ne remplace la liste que si sa taille ou son début change.
    let scores: Vec<LigneScore> = vue
        .scores
        .iter()
        .map(|s| LigneScore {
            nom: s.nom.as_str().into(),
            bonnes: s.bonnes as i32,
            essais: s.essais as i32,
            entendu: s.entendu,
            detail: s.detail.as_str().into(),
        })
        .collect();
    if !global.get_scores().iter().eq(scores.iter().cloned()) {
        global.set_scores(ModelRc::new(VecModel::from(scores)));
    }
    global.set_proposition(match vue.proposition {
        Proposition::Aucune => 0,
        Proposition::Activer => 1,
        Proposition::GarderEntendu => 2,
        Proposition::GarderReference => 3,
    });
    global.set_applique(vue.applique);
}

/// Ramène la fenêtre principale devant, depuis l'icône de la barre des tâches.
fn montrer_fenetre(fenetre: &FenetrePrincipale) {
    use i_slint_backend_winit::WinitWindowAccessor;
    let _ = fenetre.show();
    fenetre.window().set_minimized(false);
    fenetre.window().with_winit_window(|w| w.focus_window());
}

/// Ouvre un lien ou un dossier avec l'appli par défaut du système. Seuls les liens web et
/// les pages de réglages de Windows sont acceptés : rien d'autre ne doit pouvoir être lancé.
fn ouvrir_lien(lien: &str) {
    if ["https://", "http://", "ms-settings:"]
        .iter()
        .any(|debut| lien.starts_with(debut))
    {
        let _ = open::that_detached(lien);
    }
}

/// Demande un fichier à importer. Sous Windows, la boîte « Ouvrir » du système. Ailleurs,
/// il n'y a pas de boîte de dialogue : le chemin vient de la variable `RETRO_EQ_IMPORT`
/// (essais seulement).
fn choisir_fichier(langue: Langue) -> Option<PathBuf> {
    #[cfg(windows)]
    {
        rfd::FileDialog::new()
            .add_filter(textes::filtre_fichiers(langue), &["peace", "txt"])
            .pick_file()
    }
    #[cfg(not(windows))]
    {
        let _ = langue;
        std::env::var_os("RETRO_EQ_IMPORT").map(PathBuf::from)
    }
}

/// Branche l'interface sur le pont, lance le minuteur, et rend le pont partagé.
///
/// Le minuteur rendu doit être gardé en vie par l'appelant : le lâcher l'arrête.
pub fn brancher(fenetre: &FenetrePrincipale, pont: Pont) -> (Rc<RefCell<Pont>>, slint::Timer) {
    // Les modèles sont donnés une fois pour toutes à l'interface.
    {
        let m = &pont.modeles;
        fenetre
            .global::<Egaliseur>()
            .set_gains(m.gains.clone().into());
        fenetre
            .global::<Visualiseur>()
            .set_bandes(m.bandes.clone().into());
        let test = fenetre.global::<Test>();
        test.set_journal(m.journal.clone().into());
        test.set_modes(m.modes.clone().into());
        let sons = fenetre.global::<Sons>();
        sons.set_barres(m.barres.clone().into());
        sons.set_parcours(m.parcours.clone().into());
        sons.set_echantillons(m.echantillons.clone().into());
        let profils = fenetre.global::<Profils>();
        profils.set_liste(m.profils.clone().into());
        profils.set_versions(m.versions.clone().into());
        profils.set_archives(m.archives.clone().into());
        profils.set_corbeille(m.corbeille.clone().into());
        if let Some(actif) = pont.controleur.vue_profils().into_iter().find(|p| p.actif) {
            profils.set_choisi(actif.id.into());
        }
        fenetre
            .global::<AutoEq>()
            .set_resultats(m.autoeq.clone().into());
        let resultat = fenetre.global::<Resultat>();
        resultat.set_zones(m.zones.clone().into());
        resultat.set_applis(m.applis.clone().into());
        fenetre
            .global::<Diagnostic>()
            .set_controles(m.controles.clone().into());
        fenetre
            .global::<Reglages>()
            .set_raccourcis(m.raccourcis.clone().into());
        fenetre.global::<Reglages>().set_jeux(m.jeux.clone().into());
        let vue = pont.controleur.vue_reglages();
        fenetre.global::<Appli>().set_rail(vue.rail);
        fenetre
            .global::<Test>()
            .set_intervalle_s(vue.intervalle_s as i32);
    }

    let pont = Rc::new(RefCell::new(pont));

    // `agir` fabrique la fonction à brancher : elle retrouve la fenêtre et le pont, exécute
    // l'action, puis remet l'interface d'accord avec le contrôleur. `try_borrow_mut` : si le
    // pont est déjà en train de travailler (ce qui ne devrait pas arriver), on ignore l'appel
    // au lieu de faire planter l'appli.
    macro_rules! agir {
        (|$p:ident, $f:ident $(, $arg:ident)*| $corps:block) => {{
            let faible = fenetre.as_weak();
            let pont = pont.clone();
            move |$($arg),*| {
                let (Some($f), Ok(mut emprunt)) = (faible.upgrade(), pont.try_borrow_mut()) else {
                    return;
                };
                let $p: &mut Pont = &mut emprunt;
                let $f: &FenetrePrincipale = &$f;
                let t = $p.maintenant();
                $p.relever_premier_plan($f, t);
                $corps
                $p.synchroniser($f);
                $p.relever_annonce($f);
            }
        }};
    }

    fenetre
        .global::<Visualiseur>()
        .on_remettre_a_zero(agir!(|p, f| {
            p.suivi.remettre_a_zero();
        }));
    let appli = fenetre.global::<Appli>();
    appli.on_autoriser_moteur(agir!(|p, f| {
        p.controleur.autoriser_moteur();
        p.autotester(f);
    }));
    appli.on_basculer_egaliseur(agir!(|p, f| {
        p.controleur.basculer_egaliseur();
    }));
    appli.on_ouvrir_lien(|lien| ouvrir_lien(&lien));
    appli.on_fermer(agir!(|p, f| {
        fermer(p, f);
    }));
    {
        let pont = pont.clone();
        let faible = fenetre.as_weak();
        fenetre.window().on_close_requested(move || {
            match pont.try_borrow_mut() {
                Ok(mut p) if !p.peut_se_reduire() => p.quitter(),
                Ok(_) => {}
                // Le pont est occupé : on quitte quand même, `main` remet la référence
                // une fois la boucle arrêtée.
                Err(_) => {
                    let _ = slint::quit_event_loop();
                }
            }
            let _ = faible.upgrade();
            slint::CloseRequestResponse::HideWindow
        });
    }

    let egaliseur = fenetre.global::<Egaliseur>();
    egaliseur.on_regler(agir!(|p, f, bande, gain| {
        p.controleur
            .regler_bande(bande.max(0) as usize, f64::from(gain));
    }));
    egaliseur.on_regler_preampli(agir!(|p, f, db| {
        p.controleur.regler_preampli(f64::from(db));
    }));
    egaliseur.on_basculer_preampli_auto(agir!(|p, f| {
        p.controleur.basculer_preampli_auto();
    }));
    egaliseur.on_remettre_a_plat(agir!(|p, f| {
        p.controleur.remettre_a_plat();
    }));
    egaliseur.on_annuler(agir!(|p, f| {
        p.controleur.annuler_egaliseur();
    }));
    egaliseur.on_enregistrer(agir!(|p, f| {
        let t = p.maintenant();
        p.controleur.enregistrer_egaliseur(t);
    }));
    egaliseur.on_verifier(agir!(|p, f| {
        let t = p.maintenant();
        if p.controleur.verifier_egaliseur(t) {
            f.global::<Appli>().set_ecran(Ecran::Duels);
        }
    }));

    let profils = fenetre.global::<Profils>();
    profils.on_choisir(agir!(|p, f, id| {
        f.global::<Profils>().set_choisi(id);
    }));
    profils.on_activer(agir!(|p, f, id| {
        let t = p.maintenant();
        p.controleur.activer_profil(&id, t);
    }));
    profils.on_activer_version(agir!(|p, f, id, numero| {
        let t = p.maintenant();
        p.controleur.activer_version(&id, numero.max(0) as u32, t);
    }));
    // « Comparer à l'aveugle » une version avec la version active (ticket 27). La référence
    // d'un test est le profil actif : on l'active d'abord s'il ne l'est pas.
    profils.on_comparer_version(agir!(|p, f, id, numero| {
        let deja = p
            .controleur
            .vue_profils()
            .iter()
            .any(|v| v.actif && v.id == id.as_str());
        if !deja {
            let t = p.maintenant();
            p.controleur.activer_profil(&id, t);
        }
        let t = p.maintenant();
        if p.controleur.comparer_version(numero.max(0) as u32, t) {
            f.global::<Appli>().set_ecran(Ecran::Duels);
        }
    }));
    profils.on_renommer(agir!(|p, f, id, nom| {
        p.controleur.renommer_profil(&id, &nom);
    }));
    profils.on_dupliquer(agir!(|p, f, id| {
        let t = p.maintenant();
        if let Some(nouveau) = p.controleur.dupliquer_profil(&id, t) {
            f.global::<Profils>().set_choisi(nouveau.into());
        }
    }));
    profils.on_archiver(agir!(|p, f, id| {
        let t = p.maintenant();
        p.controleur.archiver_profil(&id, t);
        f.global::<Profils>().set_choisi("".into());
    }));
    profils.on_jeter(agir!(|p, f, id| {
        let t = p.maintenant();
        p.controleur.jeter_profil(&id, t);
    }));
    profils.on_ressortir(agir!(|p, f, id| {
        p.controleur.ressortir_profil(&id);
    }));
    profils.on_effacer(agir!(|p, f, id| {
        p.controleur.effacer_profil(&id);
    }));
    profils.on_creer_depuis_preset(agir!(|p, f, nom| {
        let t = p.maintenant();
        if let Some(nouveau) = p.controleur.creer_depuis_preset(&nom, t) {
            f.global::<Profils>().set_choisi(nouveau.into());
        }
    }));
    profils.on_importer(agir!(|p, f| {
        importer(p, f);
    }));

    // Base AutoEQ : le panneau « Chercher mon casque » (ADR-0013). Le réseau tourne sur un
    // fil de travail ; la réponse est relevée à chaque image (`relever_autoeq`).
    let autoeq = fenetre.global::<AutoEq>();
    autoeq.on_ouvrir(agir!(|p, f| {
        p.controleur.autoeq_ouvrir();
        f.global::<AutoEq>().set_ouvert(true);
    }));
    autoeq.on_fermer(agir!(|p, f| {
        f.global::<AutoEq>().set_ouvert(false);
    }));
    autoeq.on_mettre_a_jour(agir!(|p, f| {
        p.controleur.autoeq_mettre_a_jour();
    }));
    autoeq.on_chercher(agir!(|p, f, requete| {
        p.controleur.autoeq_chercher(&requete);
    }));
    autoeq.on_voir_courbe(agir!(|p, f, rang| {
        p.controleur.autoeq_voir_courbe(rang.max(0) as usize);
    }));
    autoeq.on_choisir(agir!(|p, f, rang| {
        let t = p.maintenant();
        if let Some(id) = p.controleur.autoeq_choisir(rang.max(0) as usize, t) {
            f.global::<Profils>().set_choisi(id.into());
        }
    }));
    profils.on_exporter(agir!(|p, f, id, format| {
        p.controleur.exporter_profil(&id, &format);
    }));
    profils.on_tester(agir!(|p, f, id| {
        // La référence d'un test est le profil actif : on l'active d'abord s'il ne l'est pas.
        let deja = p
            .controleur
            .vue_profils()
            .iter()
            .any(|v| v.actif && v.id == id.as_str());
        if !deja {
            let t = p.maintenant();
            p.controleur.activer_profil(&id, t);
        }
        f.global::<Appli>().set_ecran(Ecran::Tester);
    }));

    let test = fenetre.global::<Test>();
    test.on_demarrer(agir!(|p, f| {
        p.relever_choix(f);
        let t = p.maintenant();
        if p.controleur.demarrer_test(t) {
            f.global::<Appli>().set_ecran(p.ecran_du_test());
        }
    }));
    fenetre.global::<Essai>().on_demarrer(agir!(|p, f| {
        let t = p.maintenant();
        p.controleur.demarrer_essai(t);
        f.global::<Appli>().set_ecran(Ecran::Essai);
    }));
    test.on_choisir_reduction_bruit(agir!(|p, f, activee| {
        p.controleur.choisir_reduction_bruit(activee);
    }));
    test.on_pause(agir!(|p, f| {
        let t = p.maintenant();
        p.controleur.mettre_en_pause(t);
    }));
    test.on_reprendre(agir!(|p, f| {
        let t = p.maintenant();
        p.controleur.reprendre(t);
    }));
    test.on_passer(agir!(|p, f| {
        let t = p.maintenant();
        p.controleur.passer_duel(t);
    }));
    test.on_recommencer(agir!(|p, f| {
        let t = p.maintenant();
        p.controleur.recommencer_duel(t);
    }));
    test.on_arreter(agir!(|p, f| {
        let t = p.maintenant();
        // Un essai arrêté reste sur son écran : on peut le relancer ou le passer.
        let ecran = if p.controleur.essai_en_cours() {
            Ecran::Essai
        } else {
            Ecran::Tester
        };
        p.controleur.arreter_test(t);
        f.global::<Appli>().set_ecran(ecran);
    }));
    test.on_repondre(agir!(|p, f, choix| {
        let t = p.maintenant();
        let reponse = match choix {
            1 => Reponse::A,
            2 => Reponse::B,
            _ => Reponse::Pareil,
        };
        p.controleur.repondre(reponse, t);
    }));
    test.on_ecouter(agir!(|p, f, cote| {
        let t = p.maintenant();
        let cote = if cote == 1 {
            retro_core::Cote::A
        } else {
            retro_core::Cote::B
        };
        p.controleur.reecouter(cote, true, t);
    }));
    test.on_plus_tard(agir!(|p, f| {
        let t = p.maintenant();
        p.controleur.plus_tard(t);
    }));
    test.on_annuler_reponse(agir!(|p, f| {
        let t = p.maintenant();
        p.controleur.annuler_reponse(t);
    }));

    sons::brancher(fenetre, &pont);

    let verification = fenetre.global::<Verification>();
    verification.on_ecouter(agir!(|p, f, quoi| {
        let t = p.maintenant();
        p.controleur.ecouter_stimulus(stimulus(quoi), t);
    }));
    verification.on_appliquer(agir!(|p, f| {
        let t = p.maintenant();
        p.controleur.appliquer_verification(t);
    }));

    let resultat = fenetre.global::<Resultat>();
    resultat.on_activer(agir!(|p, f| {
        let t = p.maintenant();
        p.controleur.activer_resultat(t);
    }));
    resultat.on_revenir_reference(agir!(|p, f| {
        let t = p.maintenant();
        p.controleur.revenir_reference(t);
    }));
    let pave = fenetre.global::<Pave>();
    pave.on_commencer(agir!(|p, f| {
        let t = p.maintenant();
        p.controleur.commencer_pave(t);
    }));
    pave.on_bouger(agir!(|p, f, x, y| {
        p.controleur.bouger_pave(f64::from(x), f64::from(y));
    }));
    pave.on_valider(agir!(|p, f| {
        let t = p.maintenant();
        p.controleur.valider_pave(t);
    }));
    pave.on_abandonner(agir!(|p, f| {
        let t = p.maintenant();
        p.controleur.arreter_pave(t);
    }));
    pave.on_enregistrer(agir!(|p, f| {
        let t = p.maintenant();
        if p.controleur.enregistrer_pave(t) {
            f.global::<Appli>().set_ecran(Ecran::Accueil);
        }
    }));
    pave.on_ecouter(agir!(|p, f, lequel| {
        let t = p.maintenant();
        p.controleur
            .ecouter_avant_apres(AvantApres::depuis(lequel), t);
    }));
    resultat.on_ecouter(agir!(|p, f, lequel| {
        let t = p.maintenant();
        p.controleur
            .ecouter_avant_apres(AvantApres::depuis(lequel), t);
    }));
    resultat.on_exporter(agir!(|p, f, format| {
        p.controleur.exporter_resultat(&format);
    }));
    resultat.on_garder_ancien(agir!(|p, f| {
        let nom = p.controleur.vue_appli().profil_actif;
        let texte = textes::annonce_ancien_garde(&nom, p.controleur.langue());
        p.controleur.montrer_annonce(texte, false);
        f.global::<Appli>().set_ecran(Ecran::Accueil);
    }));
    resultat.on_nouveau_test(agir!(|p, f| {
        f.global::<Appli>().set_ecran(Ecran::Tester);
    }));

    let diagnostic = fenetre.global::<Diagnostic>();
    diagnostic.on_relancer(agir!(|p, f| {
        p.autotester(f);
    }));
    diagnostic.on_agir(agir!(|p, f, rang| {
        match p
            .controles
            .get(rang.max(0) as usize)
            .and_then(|c| c.cible.clone())
        {
            Some(Cible::Lien(lien)) => ouvrir_lien(lien),
            Some(Cible::Dossier(dossier)) => {
                let _ = open::that_detached(dossier);
            }
            Some(Cible::Conflit(Some(appli))) => {
                let t = p.maintenant();
                p.controleur.redemander_conflit(appli, t);
                p.montrer_conflit(f);
            }
            Some(Cible::Conflit(None)) => {
                let t = p.maintenant();
                p.controleur.reprendre_la_main(t);
                p.montrer_conflit(f);
                p.autotester(f);
            }
            None => {}
        }
    }));
    let conflit = fenetre.global::<Conflit>();
    conflit.on_fermer(agir!(|p, f, forcer| {
        let t = p.maintenant();
        p.fermer_appli(forcer, t);
        p.montrer_conflit(f);
    }));
    conflit.on_plus_tard(agir!(|p, f| {
        let t = p.maintenant();
        p.controleur.reporter_conflit(t);
        p.montrer_conflit(f);
    }));
    conflit.on_ignorer(agir!(|p, f| {
        let t = p.maintenant();
        p.controleur.ignorer_conflit(t);
        p.montrer_conflit(f);
    }));
    conflit.on_reprendre(agir!(|p, f| {
        let t = p.maintenant();
        p.controleur.reprendre_la_main(t);
        p.montrer_conflit(f);
        p.autotester(f);
    }));
    diagnostic.on_ouvrir_dossier(|chemin| {
        // Seulement un dossier qui existe : ce texte vient de l'interface.
        let chemin = PathBuf::from(chemin.as_str());
        if chemin.is_dir() {
            let _ = open::that_detached(chemin);
        }
    });

    let reglages = fenetre.global::<Reglages>();
    reglages.on_choisir_langue(agir!(|p, f, code| {
        p.controleur.choisir_langue(&code);
    }));
    reglages.on_regler_rail(agir!(|p, f, rail| {
        p.controleur.regler_rail(rail);
        f.global::<Appli>().set_rail(rail);
    }));
    reglages.on_regler_fermer_reduit(agir!(|p, f, v| {
        p.controleur.regler_fermer_reduit(v);
    }));
    reglages.on_regler_mini_fenetre(agir!(|p, f, v| {
        p.controleur.regler_mini_fenetre(v);
    }));
    reglages.on_regler_bip(agir!(|p, f, v| {
        p.controleur.regler_bip(v);
    }));
    reglages.on_regler_pause_appels(agir!(|p, f, v| {
        p.controleur.regler_pause_appels(v);
    }));
    reglages.on_regler_intervalle(agir!(|p, f, secondes| {
        p.controleur.regler_intervalle(secondes.max(0) as u32);
        f.global::<Test>()
            .set_intervalle_s(p.controleur.vue_reglages().intervalle_s as i32);
    }));
    // La fin commune (`finir_changement`) arrête une réécoute que l'ancienne touche tenait.
    reglages.on_changer_touche(agir!(|p, f, rang| {
        let actions = p.commencer_saisie(rang.max(0) as usize);
        p.finir_changement(f, actions);
    }));
    reglages.on_annuler_saisie(agir!(|p, f| {
        let actions = p.annuler_saisie();
        p.finir_changement(f, actions);
    }));
    reglages.on_prendre_jeu(agir!(|p, f, rang| {
        let actions = p.prendre_jeu(rang.max(0) as usize);
        p.finir_changement(f, actions);
    }));
    reglages.on_remettre_touches(agir!(|p, f| {
        let actions = p.touches_d_origine();
        p.finir_changement(f, actions);
    }));
    touches::ecouter_clavier(fenetre, &pont);
    reglages.on_importer(agir!(|p, f| {
        importer(p, f);
    }));
    reglages.on_exporter(agir!(|p, f, format| {
        p.controleur.exporter_profil_actif(&format);
    }));
    reglages.on_rendre_son_origine(agir!(|p, f| {
        let t = p.maintenant();
        p.controleur.rendre_son_origine(t);
        p.autotester(f);
    }));
    reglages.on_regler_verifier_mises_a_jour(agir!(|p, f, v| {
        p.controleur.regler_verifier_mises_a_jour(v);
    }));
    fenetre.global::<MiseAJour>().on_verifier(agir!(|p, f| {
        // À la demande de l'utilisateur : sans tenir compte du réglage ni de la règle d'un jour.
        p.lancer_verification(false);
    }));

    // Premier affichage, puis le minuteur.
    if let Ok(mut p) = pont.try_borrow_mut() {
        p.synchroniser(fenetre);
        p.autotester(fenetre);
        p.relever_annonce(fenetre);
    }
    let minuteur = slint::Timer::default();
    {
        let faible = fenetre.as_weak();
        let pont = pont.clone();
        minuteur.start(slint::TimerMode::Repeated, PERIODE, move || {
            if let (Some(fenetre), Ok(mut p)) = (faible.upgrade(), pont.try_borrow_mut()) {
                p.image(&fenetre);
            }
        });
    }
    (pont, minuteur)
}

fn stimulus(code: i32) -> Stimulus {
    match code {
        1 => Stimulus::A,
        2 => Stimulus::B,
        _ => Stimulus::X,
    }
}

/// Le bouton ✕ : réduire dans la barre des tâches si c'est le réglage (et qu'une icône
/// existe pour revenir), sinon quitter. Réduite, l'appli continue le test ; en quittant,
/// un test en plein duel est mis en pause et la référence remise.
fn fermer(pont: &mut Pont, fenetre: &FenetrePrincipale) {
    if pont.peut_se_reduire() {
        // Fenêtre cachée, on ne saurait plus d'où vient le son.
        pont.controleur.arreter_ecoute();
        let t = pont.maintenant();
        pont.controleur.arreter_avant_apres(t);
        pont.controleur.arreter_pave(t);
        pont.synchroniser(fenetre);
        let _ = fenetre.hide();
    } else {
        pont.quitter();
    }
}

fn importer(pont: &mut Pont, fenetre: &FenetrePrincipale) {
    // Pas de boîte de dialogue pendant un test : elle bloquerait la boucle d'événements.
    if !pont.controleur.preparer_import() {
        return;
    }
    match choisir_fichier(pont.controleur.langue()) {
        Some(chemin) => {
            let t = pont.maintenant();
            if let Some(id) = pont.controleur.importer(&chemin, t) {
                fenetre.global::<Profils>().set_choisi(id.into());
            }
        }
        None if cfg!(windows) => {} // boîte de dialogue annulée
        None => {
            let texte = textes::annonce_import_indisponible(pont.controleur.langue());
            pont.annoncer(fenetre, texte, true);
        }
    }
}

#[cfg(test)]
mod tests;
