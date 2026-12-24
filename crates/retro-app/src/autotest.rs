//! L'autotest : ce que l'appli vérifie elle-même, et ce qu'elle demande de vérifier.
//!
//! Règle : une coche verte seulement pour ce que l'appli a réellement constaté. Les
//! réglages qu'elle ne peut pas lire (toujours pour INZONE Hub ; quand Windows ne répond pas,
//! pour le son spatial et les améliorations audio) sont montrés en « attention », avec
//! l'endroit où regarder.

use crate::textes::{self, TexteControle};
use retro_audio::{InfoSortie, Traitements};
use retro_core::conflits::{AppliGenante, Constat};
use retro_core::Langue;
use retro_engine::SortieAudio;
use std::path::{Path, PathBuf};

/// L'état d'un contrôle, sans type Slint (le pont le traduit).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Etat {
    Ok,
    Attention,
    Erreur,
}

/// Ce que fait le bouton d'action d'un contrôle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cible {
    Lien(&'static str),
    Dossier(PathBuf),
    /// Repose la question sur cette appli ; `None` : remet le profil remplacé.
    Conflit(Option<AppliGenante>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Controle {
    pub titre: String,
    pub detail: String,
    pub etat: Etat,
    pub action: String,
    pub cible: Option<Cible>,
}

/// Ce que l'autotest a besoin de savoir, rassemblé par le pont.
pub struct Contexte<'a> {
    /// Nom de la sortie audio par défaut, si le système en voit une.
    pub sortie: Option<&'a str>,
    /// Ce que Windows dit de ses propres traitements sur cette sortie.
    pub traitements: Traitements,
    /// 0 absent, 1 inactif, 2 actif.
    pub etat_moteur: i32,
    pub moteur_autorise: bool,
    /// Le dossier `config` d'Equalizer APO, s'il est connu.
    pub dossier_moteur: Option<&'a Path>,
    pub touches: &'a retro_core::Touches,
    pub conflits: &'a [String],
    pub raccourcis_disponibles: bool,
    /// La langue des phrases.
    pub langue: Langue,
    /// Les applis qui prennent le dessus, constatées en dernier.
    pub autres_applis: &'a Constat,
}

pub const LIEN_EQUALIZER_APO: &str = "https://sourceforge.net/projects/equalizerapo/";
/// Ouvre la page « Son » des Paramètres de Windows.
pub const LIEN_REGLAGES_SON: &str = "ms-settings:sound";

/// Peut-on écrire dans ce dossier ? On le constate en y créant puis en y supprimant un
/// petit fichier : c'est le seul test fiable des droits sous Windows.
pub fn dossier_inscriptible(dossier: &Path) -> bool {
    let essai = dossier.join(format!(".retro-eq-essai-{}.tmp", std::process::id()));
    let ecrit = std::fs::write(&essai, b"").is_ok();
    let _ = std::fs::remove_file(&essai);
    ecrit
}

fn ligne(texte: TexteControle, etat: Etat, cible: Option<Cible>) -> Controle {
    Controle {
        titre: texte.titre,
        detail: texte.detail,
        etat,
        action: if cible.is_some() {
            texte.action
        } else {
            String::new()
        },
        cible,
    }
}

/// Les contrôles, dans l'ordre d'affichage, et la phrase de bilan.
pub fn controles(contexte: &Contexte) -> (Vec<Controle>, String) {
    let mut liste = Vec::new();

    liste.push(ligne(
        textes::controle_sortie(contexte.sortie, contexte.langue),
        if contexte.sortie.is_some() {
            Etat::Ok
        } else {
            Etat::Erreur
        },
        None,
    ));

    // Avant l'accord de l'utilisateur, on n'écrit rien chez Equalizer APO, pas même un
    // fichier d'essai : le contrôle des droits attend.
    let inscriptible = match (contexte.dossier_moteur, contexte.moteur_autorise) {
        (Some(dossier), true) if contexte.etat_moteur != 0 => Some(dossier_inscriptible(dossier)),
        _ => None,
    };
    let (etat, cible) = match (contexte.etat_moteur, contexte.moteur_autorise, inscriptible) {
        (0, _, _) => (Etat::Erreur, Some(Cible::Lien(LIEN_EQUALIZER_APO))),
        (_, _, Some(false)) => (
            Etat::Erreur,
            contexte
                .dossier_moteur
                .map(|d| Cible::Dossier(d.to_path_buf())),
        ),
        (2, true, _) => (Etat::Ok, None),
        _ => (Etat::Attention, None),
    };
    liste.push(ligne(
        textes::controle_moteur(
            contexte.etat_moteur,
            contexte.moteur_autorise,
            inscriptible,
            contexte.langue,
        ),
        etat,
        cible,
    ));

    // Le logiciel du casque n'est jamais lisible.
    liste.push(ligne(
        textes::controle_logiciel_casque(contexte.sortie, contexte.langue),
        Etat::Attention,
        None,
    ));

    let Traitements {
        son_spatial,
        ameliorations,
    } = contexte.traitements;
    let mut traitement = |texte, bon: bool| {
        liste.push(if bon {
            ligne(texte, Etat::Ok, None)
        } else {
            ligne(texte, Etat::Attention, Some(Cible::Lien(LIEN_REGLAGES_SON)))
        });
    };
    traitement(
        textes::controle_son_spatial(son_spatial, contexte.langue),
        son_spatial == Some(false),
    );
    traitement(
        textes::controle_ameliorations(ameliorations, contexte.langue),
        ameliorations == Some(true),
    );

    let raccourcis_bons = contexte.raccourcis_disponibles && contexte.conflits.is_empty();
    liste.push(ligne(
        textes::controle_raccourcis(
            contexte.touches,
            contexte.conflits,
            contexte.raccourcis_disponibles,
            contexte.langue,
        ),
        if raccourcis_bons {
            Etat::Ok
        } else {
            Etat::Erreur
        },
        None,
    ));

    let genante = contexte.autres_applis.ouvertes.first().copied();
    let conflit = genante.is_some() || contexte.autres_applis.remplace;
    liste.push(ligne(
        textes::controle_autres_applis(genante.map(AppliGenante::nom), conflit, contexte.langue),
        if conflit { Etat::Attention } else { Etat::Ok },
        // Avant l'accord du premier lancement, il n'y a pas encore de profil à défendre.
        (conflit && contexte.moteur_autorise).then_some(Cible::Conflit(genante)),
    ));

    let compte = |etat| liste.iter().filter(|c| c.etat == etat).count();
    let bilan = textes::bilan_autotest(
        compte(Etat::Ok),
        compte(Etat::Attention),
        compte(Etat::Erreur),
        contexte.langue,
    );
    (liste, bilan)
}

/// La sortie par défaut est-elle une sortie où le moteur n'est pas installé ? Rend son nom
/// dans ce cas (dongle branché sur un autre port, par exemple).
///
/// Si le moteur ne sait pas dire où il est installé (liste vide), on ne dit rien plutôt
/// que d'alerter à tort.
pub fn nouvelle_sortie(defaut: Option<&InfoSortie>, moteur: &[SortieAudio]) -> Option<String> {
    let defaut = defaut?;
    if moteur.is_empty() {
        return None;
    }
    // Windows et Equalizer APO n'écrivent pas l'identifiant tout à fait pareil (préfixe,
    // casse) : on compare sans la casse, et l'un peut contenir l'autre.
    let id = defaut.id.to_lowercase();
    let connue = moteur.iter().filter(|s| s.moteur_installe).any(|s| {
        let autre = s.id.to_lowercase();
        !autre.is_empty() && (id.contains(&autre) || autre.contains(&id))
    });
    (!connue).then(|| defaut.nom.clone())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn contexte<'a>(dossier: Option<&'a Path>, etat: i32, autorise: bool) -> Contexte<'a> {
        Contexte {
            sortie: Some("Casque"),
            traitements: Traitements::default(),
            etat_moteur: etat,
            moteur_autorise: autorise,
            dossier_moteur: dossier,
            touches: Box::leak(Box::default()),
            conflits: &[],
            raccourcis_disponibles: true,
            langue: Langue::Fr,
            autres_applis: Box::leak(Box::default()),
        }
    }

    #[test]
    fn ce_que_l_appli_ne_peut_pas_lire_n_est_jamais_vert() {
        let dossier = tempfile::tempdir().unwrap();
        let (liste, bilan) = controles(&contexte(Some(dossier.path()), 2, true));
        assert_eq!(liste.len(), 7);
        assert_eq!(liste[0].etat, Etat::Ok);
        assert_eq!(liste[1].etat, Etat::Ok);
        for controle in &liste[2..5] {
            assert_eq!(controle.etat, Etat::Attention, "{}", controle.titre);
        }
        assert_eq!(liste[5].etat, Etat::Ok);
        assert_eq!(bilan, "4 bons · 3 à vérifier toi-même");
    }

    #[test]
    fn les_traitements_lus_dans_windows_sont_tranches() {
        let etats = |son_spatial, ameliorations| {
            let mut c = contexte(None, 2, true);
            c.traitements = Traitements {
                son_spatial: Some(son_spatial),
                ameliorations: Some(ameliorations),
            };
            let liste = controles(&c).0;
            (liste[3].clone(), liste[4].clone())
        };
        let (spatial, ameliorations) = etats(false, true);
        assert_eq!((spatial.etat, ameliorations.etat), (Etat::Ok, Etat::Ok));
        assert_eq!((spatial.cible, ameliorations.cible), (None, None));
        let (spatial, ameliorations) = etats(true, false);
        assert_eq!(spatial.etat, Etat::Attention);
        assert_eq!(ameliorations.etat, Etat::Attention);
        assert_eq!(ameliorations.cible, Some(Cible::Lien(LIEN_REGLAGES_SON)));
    }

    /// Windows range Equalizer APO parmi les améliorations audio : conseiller de les couper
    /// pouvait couper l'égaliseur lui-même.
    #[test]
    fn l_autotest_ne_conseille_jamais_de_couper_les_ameliorations() {
        for ameliorations in [None, Some(true), Some(false)] {
            let fr = textes::controle_ameliorations(ameliorations, Langue::Fr).detail;
            assert!(!fr.contains("sur « Désactivé »"), "{fr}");
        }
    }

    #[test]
    fn inzone_hub_n_est_cite_que_pour_un_casque_inzone() {
        let titre = |sortie| {
            let mut c = contexte(None, 2, true);
            c.sortie = sortie;
            controles(&c).0[2].titre.clone()
        };
        assert!(titre(Some("INZONE H9 II – Game")).contains("INZONE Hub"));
        assert_eq!(
            titre(Some("Haut-parleurs (Realtek)")),
            "Logiciel de ton casque"
        );
        assert_eq!(titre(None), "Logiciel de ton casque");
    }

    #[test]
    fn avant_l_accord_rien_n_est_ecrit_dans_le_dossier_du_moteur() {
        // Un dossier qui n'existe pas : si l'essai d'écriture avait lieu, il échouerait et
        // le contrôle passerait en erreur.
        let absent = Path::new("/dossier/qui/n/existe/pas");
        let (liste, _) = controles(&contexte(Some(absent), 1, false));
        assert_eq!(liste[1].etat, Etat::Attention);
        assert!(liste[1].titre.contains("pas encore activé"));
    }

    #[test]
    fn un_dossier_protege_est_une_erreur_avec_un_bouton_pour_l_ouvrir() {
        let absent = Path::new("/dossier/qui/n/existe/pas");
        let (liste, _) = controles(&contexte(Some(absent), 1, true));
        assert_eq!(liste[1].etat, Etat::Erreur);
        assert_eq!(liste[1].cible, Some(Cible::Dossier(absent.to_path_buf())));
    }

    #[test]
    fn l_essai_d_ecriture_ne_laisse_rien_derriere_lui() {
        let dossier = tempfile::tempdir().unwrap();
        assert!(dossier_inscriptible(dossier.path()));
        assert_eq!(std::fs::read_dir(dossier.path()).unwrap().count(), 0);
    }

    #[test]
    fn moteur_absent_et_raccourcis_pris_sont_des_erreurs() {
        let conflits = vec!["F10".to_string()];
        let (liste, bilan) = controles(&Contexte {
            sortie: None,
            touches: &Default::default(),
            conflits: &conflits,
            ..contexte(None, 0, false)
        });
        assert_eq!(liste[0].etat, Etat::Erreur);
        assert_eq!(liste[1].etat, Etat::Erreur);
        assert_eq!(liste[1].cible, Some(Cible::Lien(LIEN_EQUALIZER_APO)));
        assert_eq!(liste[5].etat, Etat::Erreur);
        assert!(liste[5].detail.contains("F10"));
        assert!(bilan.contains("3 à régler"));
    }

    #[test]
    fn une_appli_genante_ouverte_est_signalee_avec_de_quoi_agir() {
        let constat = |ouvertes: &[AppliGenante], remplace| Constat {
            ouvertes: ouvertes.iter().copied().collect(),
            remplace,
        };
        let derniere = |constat: &Constat, autorise| {
            let mut c = contexte(None, 2, autorise);
            c.autres_applis = constat;
            controles(&c).0.pop().unwrap()
        };
        let peace = derniere(&constat(&[AppliGenante::Peace], false), true);
        assert_eq!(peace.etat, Etat::Attention);
        assert!(peace.titre.contains("Peace"));
        assert_eq!(peace.cible, Some(Cible::Conflit(Some(AppliGenante::Peace))));
        let inconnue = derniere(&constat(&[], true), true);
        assert_eq!(inconnue.cible, Some(Cible::Conflit(None)));
        assert_eq!(derniere(&constat(&[], false), true).etat, Etat::Ok);
        // Avant l'accord, on le dit sans proposer d'agir.
        let avant = derniere(&constat(&[AppliGenante::Peace], false), false);
        assert_eq!(avant.cible, None);
    }

    #[test]
    fn une_sortie_inconnue_du_moteur_est_signalee() {
        let sortie = |id: &str| InfoSortie {
            id: id.to_string(),
            nom: "Dongle".to_string(),
            par_defaut: true,
        };
        let moteur = vec![SortieAudio {
            id: "{ABC-1}".to_string(),
            nom: "x".to_string(),
            moteur_installe: true,
        }];
        assert_eq!(
            nouvelle_sortie(Some(&sortie("{0.0.0}.{abc-1}")), &moteur),
            None
        );
        assert_eq!(
            nouvelle_sortie(Some(&sortie("{0.0.0}.{def-2}")), &moteur),
            Some("Dongle".to_string())
        );
        assert_eq!(nouvelle_sortie(Some(&sortie("{def-2}")), &[]), None);
        assert_eq!(nouvelle_sortie(None, &moteur), None);
    }

    #[test]
    fn l_autotest_parle_la_langue_demandee() {
        let dossier = tempfile::tempdir().unwrap();
        let en = Contexte {
            langue: Langue::En,
            ..contexte(Some(dossier.path()), 2, true)
        };
        let (liste, bilan) = controles(&en);
        assert_eq!(liste[0].titre, "Audio output detected");
        assert_eq!(bilan, "4 good · 3 to check yourself");
    }
}
