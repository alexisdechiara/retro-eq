//! Le « Test à l'aveugle » (ABX, `retro_core::abx`) : vérifier qu'on entend vraiment ce
//! qu'un test a changé, ou ce que fait son profil.
//!
//! Il partage les intentions des autres tests (`repondre`, `reecouter`, `mettre_en_pause`…) :
//! les mêmes touches et les mêmes boutons marchent donc, et ces méthodes commencent par
//! regarder si une vérification est en cours. F7, qui répond « Pareil » ailleurs, fait ici
//! jouer X : il n'y a pas de « pareil » quand la question a une bonne réponse.
//!
//! Aucun journal n'est écrit : une vérification dure quelques minutes par changement. Après
//! un arrêt brutal, `etat-moteur.json` remet la courbe du jour et on la refait.

use super::{
    Controleur, ErreurControleur, EtatTestVue, Issue, VueDuels, VueScore, VueVerification,
    DELAI_NOUVELLE_TENTATIVE_MS,
};
use crate::textes;
use retro_core::{
    courbe_avec_zones, variante, Abx, BilanAbx, Cote, EffetAbx, EtatAbx, EvenementAbx, Origine,
    RaisonPause, ReglagesTest, Reponse, Sens, Stimulus, SujetAbx, ESSAIS_PAR_SUJET,
};
use retro_dsp::{Courbe, Spectre};

/// Une vérification lancée.
pub(super) struct VerificationEnCours {
    abx: Abx,
    /// Vrai si elle porte sur les zones du dernier résultat.
    du_resultat: bool,
    /// Ce qu'on dit juste après une réponse, et quand.
    retour: Option<(String, u64)>,
}

impl VerificationEnCours {
    pub(super) fn maj_spectre(&mut self, spectre: Spectre) {
        self.abx.maj_spectre(spectre);
    }
}

/// Le bilan de la dernière vérification finie, gardé le temps de la session.
pub(super) struct DernierBilan {
    bilan: BilanAbx,
    du_resultat: bool,
    /// La proposition de fin a été acceptée.
    applique: bool,
}

/// Une entrée de la liste « À vérifier ».
struct ChoixVerification {
    nom: String,
    sujets: Vec<SujetAbx>,
    du_resultat: bool,
}

/// Ce que l'appli propose à la fin d'une vérification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Proposition {
    #[default]
    Aucune,
    /// Tout s'entend : activer la nouvelle version telle quelle.
    Activer,
    /// Une partie seulement s'entend : ne garder que celle-là.
    GarderEntendu,
    /// Rien ne s'entend : rester sur la référence.
    GarderReference,
}

impl Controleur {
    /// Ce qu'on peut vérifier : les zones changées par le dernier test, puis le profil actif
    /// contre le son sans égaliseur.
    fn choix_verification(&self) -> Vec<ChoixVerification> {
        let l = self.reglages.langue;
        let mut choix = Vec::new();
        if let Some(dernier) = &self.resultat {
            let sujets: Vec<SujetAbx> = dernier
                .resultat
                .zones
                .iter()
                .filter(|z| z.est_changee())
                .map(|z| {
                    let sens = if z.gain_db > 0.0 {
                        Sens::Plus
                    } else {
                        Sens::Moins
                    };
                    SujetAbx {
                        zone: Some(z.zone),
                        gain_db: z.gain_db,
                        sans: dernier.courbe_reference.clone(),
                        avec: variante(&dernier.courbe_reference, z.zone, sens, z.gain_db.abs()),
                    }
                })
                .collect();
            if sujets.len() > 1 {
                choix.push(ChoixVerification {
                    nom: textes::tout_le_dernier_test(sujets.len() as u32, l),
                    sujets: sujets.clone(),
                    du_resultat: true,
                });
            }
            choix.extend(sujets.into_iter().map(|s| ChoixVerification {
                nom: textes::sujet_abx(s.zone, s.gain_db, l),
                sujets: vec![s],
                du_resultat: true,
            }));
        }
        if let Ok(profil) = self.profil_actif() {
            let courbe = &profil.version_active().courbe;
            if courbe.filtres.iter().any(|f| f.gain_db != 0.0) {
                choix.push(ChoixVerification {
                    nom: textes::sujet_abx(None, 0.0, l),
                    sujets: vec![SujetAbx {
                        zone: None,
                        gain_db: 0.0,
                        sans: Courbe::default(),
                        avec: courbe.clone(),
                    }],
                    du_resultat: false,
                });
            }
        }
        choix
    }

    /// Les noms de ce qu'on peut vérifier, pour l'écran « Nouveau test ».
    pub(super) fn noms_verification(&self) -> Vec<String> {
        self.choix_verification()
            .into_iter()
            .map(|c| c.nom)
            .collect()
    }

    /// Nombre d'essais de ce qui est choisi.
    pub(super) fn essais_choisis(&self) -> u32 {
        let choix = self.choix_verification();
        let sujets = choix
            .get(self.choix.verification)
            .map_or(1, |c| c.sujets.len());
        sujets as u32 * ESSAIS_PAR_SUJET
    }

    /// Une vérification est lancée et pas finie.
    pub fn verification_en_cours(&self) -> bool {
        self.verification.is_some()
    }

    pub(super) fn etat_verification(&self) -> Option<EtatAbx> {
        self.verification.as_ref().map(|v| v.abx.etat())
    }

    /// Lance ce qui est choisi sur l'écran « Nouveau test ». `demarrer_test` a déjà vérifié
    /// que rien d'autre ne tourne et que le moteur peut recevoir une courbe.
    pub(super) fn creer_verification(&mut self) -> Issue<()> {
        let repos = self.profil_actif()?.version_active().courbe.clone();
        let choisi = self
            .choix_verification()
            .into_iter()
            .nth(self.choix.verification)
            .ok_or(ErreurControleur::RienAVerifier)?;
        let mut hasard = self.hasard();
        let reglages = ReglagesTest::nouveau(10_000, self.reglages.bip);
        let abx = Abx::nouveau(
            choisi.sujets,
            repos,
            self.spectre.clone(),
            u64::from(reglages.delai_reponse_ms()),
            reglages.bip(),
            &mut hasard,
        );
        self.bilan_verification = None;
        self.verification = Some(VerificationEnCours {
            abx,
            du_resultat: choisi.du_resultat,
            retour: None,
        });
        Ok(())
    }

    /// Transmet un événement à la vérification en cours et exécute ce qu'elle demande.
    pub(super) fn envoyer_verification(&mut self, evenement: EvenementAbx, t: u64) {
        let Some(v) = self.verification.as_mut() else {
            return;
        };
        let effets = v.abx.traiter(evenement, t);
        if !self.executer_verification(effets) {
            return;
        }
        // Le moteur a refusé une courbe : même secours que pour un test. On met en pause, et
        // si la courbe du jour ne passe pas non plus, `tic` la retentera.
        let cause = self.annonce.take().map(|a| a.texte).unwrap_or_default();
        let effets = match self.verification.as_mut() {
            Some(v) => v.abx.traiter(EvenementAbx::Pause, t),
            None => Vec::new(),
        };
        self.executer_verification(effets);
        if let Ok(profil) = self.profil_actif() {
            let courbe = profil.version_active().courbe.clone();
            if self.courbe_moteur != courbe {
                self.reference_a_remettre = Some((courbe, t + DELAI_NOUVELLE_TENTATIVE_MS));
            }
        }
        self.annonce = Some(super::Annonce {
            texte: format!(
                "{} {cause}",
                textes::annonce_pause_erreur(self.reglages.langue)
            ),
            erreur: true,
            annuler: None,
        });
    }

    /// Rend vrai si le moteur a refusé une courbe.
    fn executer_verification(&mut self, effets: Vec<EffetAbx>) -> bool {
        let mut echec = false;
        for effet in effets {
            match effet {
                EffetAbx::Appliquer(courbe) => {
                    if let Err(e) = self.appliquer_au_moteur(&courbe) {
                        self.signaler(e);
                        echec = true;
                    }
                }
                EffetAbx::Bip => self.bips += 1,
                EffetAbx::Termine(bilan) => {
                    let du_resultat = self.verification.take().is_some_and(|v| v.du_resultat);
                    self.bilan_verification = Some(DernierBilan {
                        bilan,
                        du_resultat,
                        applique: false,
                    });
                }
            }
        }
        echec
    }

    pub(super) fn tic_verification(&mut self, t: u64) {
        let sans_reponse = Some(EtatAbx::EnPause(RaisonPause::SansReponse));
        let avant = self.etat_verification();
        self.envoyer_verification(EvenementAbx::Tic, t);
        if avant != sans_reponse && self.etat_verification() == sans_reponse {
            self.annoncer(textes::annonce_verification_sans_reponse(
                self.reglages.langue,
            ));
        }
    }

    /// F6 et F8 répondent « X, c'est A » ou « X, c'est B » ; F7 fait jouer X.
    pub(super) fn repondre_verification(&mut self, reponse: Reponse, t: u64) {
        let evenement = match reponse {
            Reponse::A => EvenementAbx::Repondre(Cote::A),
            Reponse::B => EvenementAbx::Repondre(Cote::B),
            Reponse::Pareil => EvenementAbx::Ecouter(Stimulus::X),
        };
        if let Some(v) = self.verification.as_mut() {
            let l = self.reglages.langue;
            v.retour = match reponse {
                _ if v.abx.etat() != EtatAbx::EnEssai => None,
                Reponse::Pareil => None,
                _ if v.abx.vue().reponse_possible => Some((textes::reponse_notee(reponse, l), t)),
                _ => Some((textes::ecouter_les_trois(l).to_string(), t)),
            };
        }
        self.envoyer_verification(evenement, t);
    }

    /// Fait jouer A, B ou X pendant une vérification.
    pub fn ecouter_stimulus(&mut self, stimulus: Stimulus, t: u64) {
        self.envoyer_verification(EvenementAbx::Ecouter(stimulus), t);
    }

    pub(super) fn arreter_verification(&mut self, t: u64) {
        self.envoyer_verification(EvenementAbx::Abandonner, t);
        self.verification = None;
        self.annoncer(textes::annonce_verification_arretee(self.reglages.langue));
    }

    fn proposition(&self) -> Proposition {
        let (Some(dernier), Some(b)) = (&self.resultat, &self.bilan_verification) else {
            return Proposition::Aucune;
        };
        if !b.du_resultat || b.applique || dernier.version_nouvelle.is_none() {
            return Proposition::Aucune;
        }
        let entendus = b.bilan.scores.iter().filter(|s| s.entendu()).count();
        let changees = dernier.resultat.zones.iter().filter(|z| z.est_changee());
        if entendus == b.bilan.scores.len() {
            Proposition::Activer
        } else if entendus == 0 && changees.count() == b.bilan.scores.len() {
            Proposition::GarderReference
        } else {
            Proposition::GarderEntendu
        }
    }

    /// Accepte la proposition de fin. « Garder ce qui s'entend » ajoute une version au
    /// profil : comme toujours, aucune version existante n'est modifiée.
    pub fn appliquer_verification(&mut self, t: u64) {
        match self.proposition() {
            Proposition::Aucune => return,
            Proposition::Activer => self.activer_resultat(t),
            Proposition::GarderReference => self.revenir_reference(t),
            Proposition::GarderEntendu => {
                let date = self.date(t);
                let reussi = self.tenter(|c| {
                    let (Some(dernier), Some(b)) = (&c.resultat, &c.bilan_verification) else {
                        return Err(ErreurControleur::AucunResultat);
                    };
                    let inaudible = |zone| {
                        let mut scores = b.bilan.scores.iter();
                        scores.any(|s| s.zone == Some(zone) && !s.entendu())
                    };
                    let gardees = dernier.resultat.zones.iter().filter(|z| !inaudible(z.zone));
                    let courbe = courbe_avec_zones(&dernier.courbe_reference, gardees);
                    let pas = dernier.resultat.nouveaux_pas;
                    let profil_id = dernier.profil_id.clone();
                    let profil = c.profil_mut(&profil_id)?;
                    let numero = profil.ajouter_version(courbe, Origine::Verification, pas, date);
                    let profil = profil.clone();
                    c.depot.sauver_profil(&profil)?;
                    c.activer_version(&profil_id, numero, t);
                    if c.actif.as_deref() != Some(&profil_id) {
                        c.activer_profil(&profil_id, t);
                    }
                    Ok(None)
                });
                if !reussi {
                    return;
                }
            }
        }
        if let Some(b) = self.bilan_verification.as_mut() {
            b.applique = true;
        }
    }

    /// L'état commun à tous les tests, pour la carte de « Tester », l'accueil et la mini-fenêtre.
    pub(super) fn duels_de_verification(&self, v: &VerificationEnCours, t: u64) -> VueDuels {
        let vue = v.abx.vue();
        VueDuels {
            etat: match vue.etat {
                EtatAbx::EnPause(RaisonPause::Appel) => EtatTestVue::PauseAppel,
                EtatAbx::EnPause(_) => EtatTestVue::Pause,
                EtatAbx::EnEssai => EtatTestVue::Ecoute,
                EtatAbx::Pret => EtatTestVue::Pret,
                EtatAbx::Termine | EtatAbx::Abandonne => EtatTestVue::Termine,
            },
            duel: (vue.sujet - 1) * ESSAIS_PAR_SUJET + vue.essai,
            total: vue.sujets * ESSAIS_PAR_SUJET,
            pause_sans_reponse: vue.etat == EtatAbx::EnPause(RaisonPause::SansReponse),
            touches_mortes: self.touches_mortes_affichees(),
            reponse_possible: vue.reponse_possible,
            mode: "abx",
            retour: super::retour_visible(&v.retour, t),
            ..VueDuels::default()
        }
    }

    /// L'écran du test à l'aveugle. Pendant le test, ni score ni « juste ou faux ».
    pub fn vue_verification(&self) -> VueVerification {
        let l = self.reglages.langue;
        let mut vue = VueVerification::default();
        if let Some(v) = &self.verification {
            let abx = v.abx.vue();
            vue.en_cours = true;
            vue.essai = abx.essai;
            vue.sujet = abx.sujet;
            vue.sujets = abx.sujets;
            vue.nom = textes::sujet_abx(abx.zone, abx.gain_db, l);
            (vue.legende_a, vue.legende_b) = textes::legendes_abx(abx.zone, abx.gain_db, l);
            vue.joue = match abx.joue {
                None => 0,
                Some(Stimulus::A) => 1,
                Some(Stimulus::B) => 2,
                Some(Stimulus::X) => 3,
            };
            vue.entendus = [abx.entendu_a, abx.entendu_b, abx.entendu_x];
        } else if let Some(b) = &self.bilan_verification {
            vue.scores = b
                .bilan
                .scores
                .iter()
                .map(|s| VueScore {
                    nom: textes::sujet_abx(s.zone, s.gain_db, l),
                    bonnes: s.bonnes,
                    essais: s.essais,
                    entendu: s.entendu(),
                    detail: textes::detail_score(s.entendu(), l).to_string(),
                })
                .collect();
            vue.proposition = self.proposition();
            vue.applique = b.applique;
        }
        vue
    }
}
