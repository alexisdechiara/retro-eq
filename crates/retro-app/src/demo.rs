//! Données d'exemple reprises de la maquette. `--demo` remplit l'interface avec,
//! pour travailler un écran ou le capturer sans moteur ni test en cours. Les phrases viennent
//! de `textes`, comme dans l'appli : la démo existe dans les deux langues.

use crate::controleur::{VueArchive, VueConnaissance, VueCorbeille, VueZone};
use crate::courbes::{chemin_en_tirets, chemin_svg};
use crate::pont::{
    ligne_zone, lignes_archives, lignes_corbeille, lignes_de_modes, pousser_connaissance,
};
use crate::textes;
use crate::*;
use retro_core::{
    courbe_10_bandes, BilanControles, Commande, ComptesSens, Confiance, Cote, DuelClos, DuelFini,
    GoutsAppli, JeuDeTouches, Langue, Origine, Preference, Reponse, ResultatZone, Sens, Sujet,
    TendanceAppli, Touches, Zone,
};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

fn modele<T: Clone + 'static>(lignes: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(lignes))
}

fn textes(lignes: &[&str]) -> ModelRc<SharedString> {
    modele(lignes.iter().map(|t| SharedString::from(*t)).collect())
}

const COURBE_A: &str = "M 0 150 C 120 150 180 96 300 104 S 480 150 600 132 S 820 70 1000 96";

/// Un duel du journal, tel que l'interface le montre pendant le test : toutes les lignes se
/// ressemblent, seule la réponse change.
fn ligne_journal(numero: u32, reponse: Reponse, langue: Langue) -> LigneJournal {
    let duel = DuelFini {
        numero,
        sujet: Sujet::Controle,
        reponse: Some(reponse),
        reference: Cote::A,
        preference: Some(Preference::Aucune),
    };
    let (titre, detail) = textes::ligne_journal(&duel, false, langue);
    LigneJournal {
        titre: titre.into(),
        cote: textes::cote_reponse(duel.reponse),
        detail: detail.into(),
    }
}

/// Une zone du résultat, avec ses réponses sens par sens.
fn zone_resultat(
    zone: Zone,
    gain_db: f64,
    plus: (u32, u32, u32),
    moins: (u32, u32, u32),
    indice: Option<Sens>,
    langue: Langue,
) -> LigneZone {
    let comptes = |(variante, reference, pareil)| ComptesSens {
        variante,
        reference,
        pareil,
    };
    let (plus, moins) = (comptes(plus), comptes(moins));
    let confiance = if gain_db == 0.0 {
        Confiance::Indice
    } else {
        Confiance::Probable
    };
    let resultat = ResultatZone {
        zone,
        gain_db,
        duels: plus.total() + moins.total(),
        pour_variante: plus.variante + moins.variante,
        pour_reference: plus.reference + moins.reference,
        pareil: plus.pareil + moins.pareil,
        confiance,
        contradictoire: false,
        indice,
        plus,
        moins,
    };
    ligne_zone(VueZone {
        zone,
        nom: textes::nom_zone(zone, langue).into(),
        plage: textes::plage_zone(zone, langue),
        gain_db,
        change: resultat.est_changee(),
        confiance: textes::niveau_confiance(confiance),
        duels: textes::duels_de_zone(&resultat, langue),
        conclusion: textes::conclusion_de_zone(&resultat, false, langue),
    })
}

pub fn remplir(fenetre: &FenetrePrincipale, langue: Langue) {
    let l = langue;
    let en = l == Langue::En;
    let appli = fenetre.global::<Appli>();
    appli.set_langue(l.code().into());
    fenetre.global::<Reglages>().set_langue(l.code().into());
    let nom_profil = "Mon profil 24/11";
    appli.set_profil_actif(nom_profil.into());
    appli.set_niveau_db(-18.0);
    appli.set_etat_moteur(2);
    appli.set_sortie_audio("INZONE H9 II – Game".into());

    remplir_conflit(fenetre);

    let test = fenetre.global::<Test>();
    test.set_etat(EtatTest::Ecoute);
    test.set_duel(7);
    test.set_total(12);
    test.set_cote_actif(1);
    test.set_passages_a(2);
    test.set_passages_b(2);
    test.set_avancement(0.55);
    test.set_compte_a_rebours("0:12".into());
    test.set_suite(textes::suite(Cote::A, 3, l).into());
    test.set_source(textes::source_pc(l).into());
    test.set_appli("Valorant".into());
    test.set_mode(textes::nom_mode("duels-en-jeu", None, "", l).into());
    test.set_reference(
        if en {
            "ROG Delta precise"
        } else {
            "ROG Delta précis"
        }
        .into(),
    );
    test.set_duree(textes::duree_test(12, 10, l).into());
    test.set_zones(textes(
        &textes::noms_zones(l)
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
    ));
    test.set_profils(textes(&if en {
        [
            "Everyday",
            "Voice and Discord",
            "Harman (measured)",
            "ROG Delta precise",
        ]
    } else {
        [
            "Quotidien",
            "Voix et Discord",
            "Harman (mesuré)",
            "ROG Delta précis",
        ]
    }));
    // Du plus récent au plus ancien, comme pendant un vrai test.
    test.set_journal(modele(vec![
        ligne_journal(6, Reponse::B, l),
        ligne_journal(5, Reponse::A, l),
        ligne_journal(4, Reponse::Pareil, l),
        ligne_journal(3, Reponse::B, l),
        ligne_journal(2, Reponse::A, l),
        ligne_journal(1, Reponse::A, l),
    ]));
    test.set_modes(modele(lignes_de_modes(l, |mode| match mode {
        "parcours" => (21, 21),
        "duels-en-jeu" | "musique" => (12, 12),
        "abx" => (10, 5),
        "pave" => (3, 3),
        "tournoi" => (7, 7),
        "audition" => (0, 0),
        _ => (6, 6),
    })));
    remplir_alertes_test(&test);
    remplir_essai(fenetre, l);

    let resultat = fenetre.global::<Resultat>();
    resultat.set_disponible(true);
    resultat.set_titre(textes::profil_et_version(nom_profil, 3, l).into());
    resultat.set_confiance(1);
    resultat.set_resume(textes::resume_zones(2, 4, false, l).into());
    resultat.set_controles(
        textes::bilan_controles(
            &BilanControles {
                total: 2,
                repondus: 2,
                a_ou_b: 0,
                pareil: 2,
                penalise: false,
                rien_retenu: false,
            },
            l,
        )
        .into(),
    );
    resultat.set_verification(textes::verification(Some(Preference::Variante), l).into());
    let apres = courbe_10_bandes([0.0, -2.0, -4.0, -1.5, 0.0, 0.0, 1.0, 3.0, 0.5, 0.0]);
    resultat.set_courbe_reference(chemin_en_tirets(&courbe_10_bandes([0.0; 10])).into());
    resultat.set_courbe_nouvelle(chemin_svg(&apres).into());
    resultat.set_preampli_db(-4.0);
    resultat.set_zones(modele(vec![
        zone_resultat(Zone::Graves, -4.0, (0, 2, 0), (2, 0, 0), None, l),
        zone_resultat(Zone::BasMediums, 0.0, (0, 0, 1), (0, 0, 1), None, l),
        zone_resultat(Zone::Mediums, 0.0, (1, 1, 0), (0, 0, 0), None, l),
        zone_resultat(Zone::Presence, 4.0, (2, 0, 0), (0, 2, 0), None, l),
        zone_resultat(Zone::Aigus, 0.0, (0, 2, 0), (0, 0, 0), None, l),
        zone_resultat(Zone::Air, 0.0, (1, 0, 0), (0, 0, 0), Some(Sens::Plus), l),
    ]));
    resultat.set_applis(modele(vec![
        LigneAppli {
            nom: "Valorant".into(),
            duels: 8,
            preference: textes::preference_appli(Preference::Variante, l).into(),
        },
        LigneAppli {
            nom: "Discord".into(),
            duels: 1,
            preference: textes::preference_appli(Preference::Aucune, l).into(),
        },
    ]));

    remplir_ecarts_volume(fenetre, l);

    let profils = fenetre.global::<Profils>();
    let profil = |id: &str, nom: &str, actif: bool, versions: i32, date: &str, origine: Origine| {
        LigneProfil {
            id: id.into(),
            nom: nom.into(),
            actif,
            versions,
            date: date.into(),
            resume: textes::resume_profil(&origine, l).into(),
            courbe: COURBE_A.into(),
        }
    };
    let importe = |format: &str| Origine::Import {
        format: format.into(),
    };
    profils.set_liste(modele(vec![
        profil(
            "mon-profil",
            nom_profil,
            true,
            3,
            "24/11",
            Origine::Test {
                test_id: "t1".into(),
            },
        ),
        profil(
            "quotidien",
            if en { "Everyday" } else { "Quotidien" },
            false,
            1,
            "12/10",
            importe("peace"),
        ),
        profil(
            "voix",
            if en {
                "Voice and Discord"
            } else {
                "Voix et Discord"
            },
            false,
            1,
            "12/10",
            importe("peace"),
        ),
        profil(
            "harman",
            if en {
                "Harman (measured)"
            } else {
                "Harman (mesuré)"
            },
            false,
            1,
            "02/10",
            importe("autoeq"),
        ),
    ]));
    profils.set_choisi("mon-profil".into());
    profils.set_presets(textes(&[&textes::nom_preset("À plat", l)]));
    let version = |numero: i32, date: &str, origine: Origine, active: bool| LigneVersion {
        numero,
        date: date.into(),
        origine: textes::origine(&origine, l).into(),
        active,
        courbe: COURBE_A.into(),
    };
    profils.set_versions(modele(vec![
        version(
            3,
            "24/11 21:40",
            Origine::Test {
                test_id: "t1".into(),
            },
            true,
        ),
        version(2, "20/11 18:05", Origine::Manuel, false),
        version(1, "12/10 10:12", importe("peace"), false),
    ]));
    profils.set_archives(modele(lignes_archives(vec![VueArchive {
        id: "essai".into(),
        nom: if en { "Bass try" } else { "Essai basses" }.into(),
        detail: textes::detail_archive(2, "18/12", l),
    }])));
    profils.set_corbeille(modele(lignes_corbeille(vec![VueCorbeille {
        id: "test-rapide".into(),
        nom: if en { "Quick test" } else { "Test rapide" }.into(),
        detail: textes::detail_corbeille(2, 1, "22/01/2027", l),
        avertissement: textes::avertir_effacement(1, l).into(),
    }])));
    remplir_empreinte(fenetre, l);

    pousser_connaissance(
        &fenetre.global::<Profils>(),
        VueConnaissance {
            zones: textes::noms_zones(l)
                .into_iter()
                .zip([0, 1, 0, 0, 1, -1, -1])
                .collect(),
            deja_teste: true,
            titre: textes::titre_prochaine_zone(Some(Zone::Aigus), true, l),
            prochaine: Some(5),
            bouton: textes::tester_zone(Zone::Aigus, l),
        },
    );

    let egaliseur = fenetre.global::<Egaliseur>();
    let gains = [3.0, 2.0, -1.5, -2.0, 0.0, 1.0, 3.5, 2.0, -1.0, 1.5];
    egaliseur.set_gains(modele(gains.map(|g| g as f32).to_vec()));
    egaliseur.set_preampli_db(-3.5);
    egaliseur.set_courbe(chemin_svg(&courbe_10_bandes(gains)).into());
    egaliseur.set_modifie(true);
    egaliseur.set_prochaine_version(4);
    egaliseur.set_noms_bandes(modele(
        textes::noms_bandes(l).into_iter().map(Into::into).collect(),
    ));
    egaliseur.set_profil("Mon profil 24/11".into());
    egaliseur.set_filtres_supplementaires(2);

    let visualiseur = fenetre.global::<Visualiseur>();
    visualiseur.set_niveau_db(-18.0);
    visualiseur.set_crete_db(-6.0);
    visualiseur.set_moyenne_db(-21.0);
    visualiseur.set_crete_max_db(-2.5);
    visualiseur.set_mesures_pretes(true);
    visualiseur.set_volume_lufs(-21.0);
    visualiseur.set_capture_active(true);
    visualiseur.set_source("INZONE H9 II – Game".into());
    visualiseur.set_courbe(COURBE_A.into());
    visualiseur.set_bandes(modele(
        (0..32)
            .map(|i| 0.25 + 0.6 * ((i as f32 * 0.37).sin().abs()) * (1.0 - i as f32 / 48.0))
            .collect(),
    ));

    let diagnostic = fenetre.global::<Diagnostic>();
    diagnostic.set_bilan(textes::bilan_autotest(3, 2, 1, l).into());
    diagnostic.set_dossier_moteur("C:\\Program Files\\EqualizerAPO\\config".into());
    diagnostic.set_dossier_donnees("C:\\Users\\Alexis\\AppData\\Roaming\\Retro EQ".into());
    let controle = |texte: textes::TexteControle, etat: EtatControle, action: bool| LigneControle {
        titre: texte.titre.into(),
        detail: texte.detail.into(),
        etat,
        action: if action { texte.action } else { String::new() }.into(),
    };
    diagnostic.set_controles(modele(vec![
        controle(
            textes::controle_sortie(Some("INZONE H9 II – Game"), l),
            EtatControle::Ok,
            false,
        ),
        controle(
            textes::controle_moteur(2, true, Some(true), l),
            EtatControle::Ok,
            false,
        ),
        controle(
            textes::controle_logiciel_casque(Some("INZONE H9 II – Game"), l),
            EtatControle::Attention,
            false,
        ),
        controle(
            textes::controle_son_spatial(Some(true), l),
            EtatControle::Attention,
            true,
        ),
        controle(
            textes::controle_ameliorations(Some(true), l),
            EtatControle::Ok,
            false,
        ),
        controle(
            textes::controle_raccourcis(&Default::default(), &["F10".to_string()], true, l),
            EtatControle::Erreur,
            false,
        ),
    ]));

    let reglages = fenetre.global::<Reglages>();
    reglages.set_sorties(textes(&["INZONE H9 II – Game", "INZONE H9 II – Chat"]));
    reglages.set_sortie("INZONE H9 II – Game".into());
    remplir_touches(&reglages, l);

    remplir_autoeq(fenetre, l);
    remplir_mise_a_jour(fenetre, l);
}

/// Les raccourcis des Réglages. F10 est déjà prise par une autre appli : de quoi voir l'état
/// « conflit », et une saisie en cours sur sa ligne.
fn remplir_touches(reglages: &Reglages, l: Langue) {
    use textes::touches as t;
    let choix = Touches::default();
    let prise = choix.de(Commande::Annuler).clone();
    reglages.set_raccourcis(modele(
        Commande::TOUTES
            .into_iter()
            .map(|c| LigneRaccourci {
                touches: t::nom_commande(&choix, c, l).into(),
                action: t::action(c, l).into(),
                conflit: c == Commande::Annuler,
                note: t::note_altgr(&choix, c, l).into(),
            })
            .collect(),
    ));
    reglages.set_rubrique(2);
    reglages.set_saisie(4);
    reglages.set_saisie_message(t::consigne_saisie("F10", true, l).into());
    reglages.set_jeux(modele(
        JeuDeTouches::TOUS
            .into_iter()
            .enumerate()
            .map(|(i, jeu)| {
                let prises = if i == 0 { vec![prise.clone()] } else { vec![] };
                let (titre, note) = t::jeu(jeu, l);
                LigneJeu {
                    titre: titre.into(),
                    note: note.into(),
                    etat: t::etat_jeu(&prises, l).into(),
                    libre: prises.is_empty(),
                    choisi: i == 0,
                    touches: modele(
                        t::noms_touches(&jeu.touches(), l)
                            .into_iter()
                            .map(Into::into)
                            .collect(),
                    ),
                }
            })
            .collect(),
    ));
}

/// L'écart de volume mesuré de l'écran Résultat (ticket 26) : 10 duels mesurés, dont un
/// au-delà du seuil.
fn remplir_ecarts_volume(fenetre: &FenetrePrincipale, l: Langue) {
    let duel = |numero: u32, sujet: Sujet, ecart: f64| DuelClos {
        numero,
        sujet,
        reponse: Some(Reponse::B),
        preference: Some(Preference::Variante),
        appli: Some("Valorant".into()),
        ecart_volume_db: Some(ecart),
    };
    let mut duels: Vec<DuelClos> = [0.4, -0.6, 0.2, 0.9, -0.3, 0.5, -1.1, 0.7, 0.1]
        .iter()
        .enumerate()
        .map(|(i, &e)| duel(i as u32 + 1, Sujet::Controle, e))
        .collect();
    duels.push(duel(
        10,
        Sujet::Zone {
            zone: Zone::Graves,
            sens: Sens::Plus,
        },
        2.6,
    ));
    let resultat = fenetre.global::<Resultat>();
    resultat.set_volume(textes::volume_mesure(&duels, l).into());
    resultat.set_ecarts_volume(modele(
        duels
            .iter()
            .filter(|d| d.ecart_signale())
            .map(|d| {
                let (titre, ecart, detail) = textes::ecart_volume(d, l);
                LigneEcartVolume {
                    titre: titre.into(),
                    ecart: ecart.into(),
                    detail: detail.into(),
                }
            })
            .collect(),
    ));
}

/// L'Empreinte du profil ouvert dans Mes profils (ticket 28), comme la maquette « Selon ce
/// que tu faisais ».
fn remplir_empreinte(fenetre: &FenetrePrincipale, l: Langue) {
    let tendance = |zone, sens, pour_variante, pour_reference, confiance| TendanceAppli {
        zone,
        sens,
        pour_variante,
        pour_reference,
        pareil: 0,
        confiance,
    };
    let gouts = [
        GoutsAppli {
            appli: "Valorant".into(),
            duels: 14,
            tendances: vec![
                tendance(Zone::Presence, Sens::Plus, 3, 0, Confiance::Probable),
                tendance(Zone::Graves, Sens::Moins, 2, 1, Confiance::Indice),
            ],
        },
        GoutsAppli {
            appli: "Chrome".into(),
            duels: 6,
            tendances: vec![tendance(Zone::Graves, Sens::Plus, 2, 1, Confiance::Indice)],
        },
        GoutsAppli {
            appli: "Discord".into(),
            duels: 2,
            tendances: Vec::new(),
        },
    ];
    fenetre.global::<Profils>().set_empreinte(modele(
        gouts
            .iter()
            .map(|g| LigneEmpreinte {
                appli: g.appli.as_str().into(),
                duels: g.duels as i32,
                tendances: textes::tendances_appli(g, l).into(),
                confiance: g
                    .tendances
                    .first()
                    .map_or(0, |t| textes::niveau_confiance(t.confiance)),
            })
            .collect(),
    ));
}

/// Le panneau de recherche AutoEQ. Les résultats sont de vraies entrées de la base (relevées
/// le 25/11/2026) ; `RETRO_EQ_DEMO_AUTOEQ` (« absente », « vide », « erreur », « import », « courbe »)
/// montre les autres états pour les captures.
fn remplir_autoeq(fenetre: &FenetrePrincipale, l: Langue) {
    let autoeq = fenetre.global::<AutoEq>();
    let etat = std::env::var("RETRO_EQ_DEMO_AUTOEQ").unwrap_or_default();
    let ligne = |nom: &str, hors_ligne: bool| LigneAutoEq {
        nom: nom.into(),
        source: "Rtings".into(),
        detail: textes::detail_resultat_autoeq(Some("HMS II.3"), Some("over-ear")).into(),
        hors_ligne,
    };
    autoeq.set_requete(
        match etat.as_str() {
            "absente" => "",
            "vide" => "inzone h9 ii",
            _ => "inzone",
        }
        .into(),
    );
    autoeq.set_etat(if etat == "absente" { 0 } else { 1 });
    autoeq.set_import_en_cours(etat == "import");
    autoeq.set_resume(textes::resume_base_autoeq(8850, "25/11", l).into());
    if etat == "erreur" {
        autoeq.set_erreur(
            textes::erreur(
                &crate::controleur::ErreurControleur::CasqueAutoEqReseau(
                    crate::http::ErreurReseau::Connexion(String::new()),
                ),
                l,
            )
            .into(),
        );
    }
    let resultats = if etat == "vide" || etat == "absente" {
        Vec::new()
    } else {
        vec![
            ligne("Sony INZONE H9", true),
            ligne("Sony INZONE H7", false),
            ligne("Sony INZONE H3", false),
        ]
    };
    autoeq.set_resultats(modele(resultats));
    if etat == "courbe" {
        // Une courbe inventée : les vraies mesures ne sont pas embarquées (ADR-0013).
        let forme = |gains| {
            let c = courbe_10_bandes(gains);
            chemin_svg(&c)
        };
        autoeq.set_mesure_nom("Sony INZONE H9".into());
        autoeq.set_mesure_source("Rtings (HMS II.3)".into());
        autoeq
            .set_mesure_courbe(forme([-2.0, 1.0, 4.0, 3.0, 0.0, -4.0, 3.0, 5.0, 2.0, -3.0]).into());
        autoeq.set_mesure_cible(forme([5.0, 4.0, 1.0, -1.0, 0.0, 1.0, 6.0, 7.0, 1.0, -6.0]).into());
    }
}

/// Les alertes de l'écran Duels et de la mini-fenêtre, choisies avec la variable
/// `RETRO_EQ_DEMO_TEST` : `touches-mortes` (F8 prise par une autre appli, ticket 30),
/// `pause` (40 minutes d'écoute, ticket 29), ou rien (par défaut, comme la maquette).
fn remplir_alertes_test(test: &Test) {
    match std::env::var("RETRO_EQ_DEMO_TEST")
        .unwrap_or_default()
        .as_str()
    {
        "touches-mortes" => test.set_touches_mortes("F8".into()),
        "pause" => test.set_pause_conseillee(true),
        _ => {}
    }
}

/// La question « une autre appli prend le dessus », si `RETRO_EQ_DEMO_CONFLIT` la demande :
/// `ouvert`, `remplace`, `resiste` (Peace), `fxsound` ou `inconnu`.
fn remplir_conflit(fenetre: &FenetrePrincipale) {
    use retro_core::conflits::{AppliGenante, Etape, Question};
    let (appli, etape, remplace) = match std::env::var("RETRO_EQ_DEMO_CONFLIT")
        .unwrap_or_default()
        .as_str()
    {
        "ouvert" => (Some(AppliGenante::Peace), Etape::Demande, false),
        "remplace" => (Some(AppliGenante::Peace), Etape::Demande, true),
        "resiste" => (Some(AppliGenante::Peace), Etape::Resiste, true),
        "fxsound" => (Some(AppliGenante::FxSound), Etape::Demande, false),
        "inconnu" => (None, Etape::Demande, true),
        _ => return,
    };
    crate::pont::conflits::montrer(
        fenetre,
        Some(Question {
            appli,
            etape,
            remplace,
        }),
    );
}

/// L'écran du duel d'essai (ticket 25), choisi avec la variable `RETRO_EQ_DEMO_ESSAI` :
/// en écoute (par défaut), `question`, `pret` (pas encore lancé), ou le bilan `reconnue`,
/// `confondue`, `pareil`.
fn remplir_essai(fenetre: &FenetrePrincipale, l: Langue) {
    use retro_core::{BilanEssai, IssueEssai};
    let essai = fenetre.global::<Essai>();
    let bilan = |issue, cote_graves, reponse| {
        textes::detail_essai(
            &BilanEssai {
                issue,
                cote_graves,
                reponse: Some(reponse),
            },
            l,
        )
    };
    match std::env::var("RETRO_EQ_DEMO_ESSAI")
        .unwrap_or_default()
        .as_str()
    {
        "pret" => {}
        "reconnue" => {
            essai.set_issue(1);
            essai.set_detail(bilan(IssueEssai::Reconnue, Cote::B, Reponse::B).into());
        }
        "confondue" => {
            essai.set_issue(2);
            essai.set_detail(bilan(IssueEssai::Confondue, Cote::B, Reponse::A).into());
        }
        "pareil" => {
            essai.set_issue(3);
            essai.set_detail(bilan(IssueEssai::Pareil, Cote::A, Reponse::Pareil).into());
        }
        autre => {
            essai.set_en_cours(true);
            let test = fenetre.global::<Test>();
            test.set_essai(true);
            if autre == "question" {
                test.set_etat(EtatTest::AttenteReponse);
                test.set_passages_a(3);
                test.set_passages_b(3);
            }
        }
    }
}

/// La mini-fenêtre, pour la capturer (`--ecran mini`) : le même duel que l'écran Duels.
pub fn remplir_mini(mini: &MiniFenetre) {
    let test = mini.global::<Test>();
    test.set_etat(EtatTest::Ecoute);
    test.set_duel(7);
    test.set_total(12);
    test.set_cote_actif(1);
    test.set_compte_a_rebours("0:12".into());
    remplir_alertes_test(&test);
    // `RETRO_EQ_DEMO_ESSAI=question` : la question du duel d'essai (ticket 25).
    if std::env::var("RETRO_EQ_DEMO_ESSAI").as_deref() == Ok("question") {
        test.set_essai(true);
        test.set_duel(1);
        test.set_total(1);
        test.set_etat(EtatTest::AttenteReponse);
    }
}

/// La section « Mises à jour » de l'écran À propos. Le scénario se choisit avec la variable
/// `RETRO_EQ_DEMO_MAJ` : `a-jour` (par défaut, comme la maquette), `disponible`, `aucune`
/// (aucune version publiée), `echec` (hors ligne, mise à jour connue), `jamais` (pas encore
/// vérifié) ou `en-cours`.
fn remplir_mise_a_jour(fenetre: &FenetrePrincipale, l: Langue) {
    use retro_core::mises_a_jour::RaisonInconnue;
    let scenario = std::env::var("RETRO_EQ_DEMO_MAJ").unwrap_or_default();
    let maj = fenetre.global::<MiseAJour>();
    let verification = || {
        textes::verification_faite(true, "24/11", "19:40", l)
            .as_str()
            .into()
    };
    match scenario.as_str() {
        "jamais" => {}
        "en-cours" => maj.set_en_cours(true),
        "aucune" => {
            maj.set_etat(3);
            maj.set_verification(verification());
        }
        "disponible" | "echec" => {
            maj.set_etat(2);
            maj.set_verification(verification());
            maj.set_version("0.2.0".into());
            maj.set_date(textes::date_de_version("2026-01-02", l).as_str().into());
            maj.set_notes(
                match l {
                    Langue::Fr => "Duels en conditions réelles, bascule automatique\nÉgaliseur 10 bandes et visualiseur\nImport Peace, Equalizer APO, AutoEQ",
                    Langue::En => "Real-conditions duels, automatic switching\n10-band equaliser and visualiser\nPeace, Equalizer APO and AutoEQ import",
                }
                .into(),
            );
            maj.set_page("https://github.com/alexisdechiara/retro-eq/releases/tag/v0.2.0".into());
            maj.set_installateur(
                textes::installateur("Retro-EQ-Installateur-0.2.0.exe", 12_345_678, l)
                    .as_str()
                    .into(),
            );
            maj.set_disponible(true);
            if scenario == "echec" {
                maj.set_probleme(
                    textes::probleme_de_verification(&RaisonInconnue::Reseau, l)
                        .as_str()
                        .into(),
                );
            }
        }
        _ => {
            maj.set_etat(1);
            maj.set_verification(verification());
        }
    }
}
