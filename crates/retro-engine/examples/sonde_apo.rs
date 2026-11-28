//! Sonde d'essai pour Equalizer APO sur un vrai PC Windows (tickets 15 et 16).
//!
//! Elle écoute la sortie par défaut en loopback pendant que le vrai moteur `EqualizerApo`
//! change la courbe, et mesure ce qui arrive vraiment au son :
//!
//! - `wav <fichier> <sinus|bruit|multi>` : fabrique un son d'essai de 60 s (niveau modéré) ;
//! - `delai <dossier config>` : bascule le préampli entre 0 et −12 dB et mesure le délai
//!   entre l'écriture du fichier et le changement de niveau capté ;
//! - `fondu <dossier config> <paliers> <pause ms>` : même chose avec le fondu par paliers,
//!   et affiche le niveau capté toutes les 20 ms autour de chaque bascule ;
//! - `clic <dossier config> [paliers] [pause ms]` : avec le sinus de 1 kHz, cherche une
//!   cassure de la forme d'onde quand le préampli passe de 0 à −12 dB et retour ;
//! - `clic-filtre <dossier config> <cloche|plateau|duel> [paliers] [pause ms]` : la même
//!   recherche quand ce sont des filtres qui changent, comme à la bascule A/B d'un duel :
//!   `cloche` (+6 dB à 1 kHz, Q 1,41 : le niveau du sinus change), `plateau` (plateau bas
//!   +6 dB à 100 Hz, Q 0,71 : le niveau à 1 kHz ne bouge presque pas), `duel` (une référence
//!   à quelques filtres contre sa variante de +3 dB sur la zone Médiums, volumes égalisés) ;
//! - `reponse <dossier config>` : compare le spectre capté à plat et avec un plateau bas de
//!   +6 dB à 100 Hz, Q 0,71 (ou haut à 8 kHz avec `SONDE_HAUT`), et le confronte à la courbe
//!   calculée par `retro-dsp`.
//! - `rafale <dossier config> <nombre> <pause ms>` : enchaîne `nombre` écritures de courbe
//!   (deux courbes en alternance, `pause ms` entre deux, 0 accepté) pour voir si le
//!   renommage final est parfois refusé pendant qu'Equalizer APO relit le fichier. Compte
//!   réussites et échecs, regroupe les échecs par message, et donne la durée d'une écriture.
//!
//! Un son doit jouer sur la sortie par défaut pendant la mesure (le `.wav` fabriqué plus
//! haut, en boucle). À la fin, le moteur est retiré (`retirer`), même en cas d'erreur.
//!
//! Lancer : `cargo run -p retro-engine --example sonde_apo -- delai "C:\Program Files\EqualizerAPO\config"`

#[cfg(windows)]
fn main() {
    if let Err(e) = windows::lancer() {
        eprintln!("erreur : {e}");
        std::process::exit(1);
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Cette sonde ne sert que sous Windows, avec Equalizer APO installé.");
}

#[cfg(windows)]
mod windows {
    use retro_audio::windows_impl::CaptureLoopback;
    use retro_audio::{Capture, Trame};
    use retro_dsp::{Courbe, Filtre, Spectre, TypeFiltre};
    use retro_engine::{EqualizerApo, Moteur};
    use std::error::Error;
    use std::f64::consts::PI;
    use std::io::Write;
    use std::path::PathBuf;
    use std::sync::mpsc::Receiver;
    use std::time::{Duration, Instant};

    type Issue<T> = Result<T, Box<dyn Error>>;

    pub fn lancer() -> Issue<()> {
        let args: Vec<String> = std::env::args().skip(1).collect();
        match args.first().map(String::as_str) {
            Some("wav") => fabriquer_wav(arg(&args, 1)?, arg(&args, 2)?),
            Some("delai") => avec_moteur(arg(&args, 1)?, None, mesurer_bascules),
            Some("fondu") => {
                let paliers: u32 = arg(&args, 2)?.parse()?;
                let pause: u64 = arg(&args, 3)?.parse()?;
                avec_moteur(
                    arg(&args, 1)?,
                    Some((paliers, Duration::from_millis(pause))),
                    mesurer_bascules,
                )
            }
            Some("reponse") => avec_moteur(arg(&args, 1)?, None, mesurer_reponse),
            Some("clic") => {
                let fondu = fondu_optionnel(&args, 2)?;
                avec_moteur(arg(&args, 1)?, Some(fondu), |moteur, trames| {
                    mesurer_clics(moteur, trames, &preampli(0.0), &preampli(-12.0))
                })
            }
            Some("clic-filtre") => {
                let (depart, arrivee) = paire_de_filtres(arg(&args, 2)?)?;
                let fondu = fondu_optionnel(&args, 3)?;
                avec_moteur(arg(&args, 1)?, Some(fondu), |moteur, trames| {
                    mesurer_clics(moteur, trames, &depart, &arrivee)
                })
            }
            Some("rafale") => {
                let dossier = PathBuf::from(arg(&args, 1)?);
                let nombre: u32 = arg(&args, 2)?.parse()?;
                let pause = Duration::from_millis(arg(&args, 3)?.parse()?);
                avec_moteur(arg(&args, 1)?, None, |moteur, trames| {
                    mesurer_rafale(moteur, trames, &dossier, nombre, pause)
                })
            }
            _ => Err(USAGE.into()),
        }
    }

    const USAGE: &str = "usage : wav <fichier> <sinus|bruit|multi> | delai <dossier> \
        | fondu <dossier> <paliers> <pause ms> | clic <dossier> [paliers] [pause ms] \
        | clic-filtre <dossier> <cloche|plateau|duel> [paliers] [pause ms] | reponse <dossier> \
        | rafale <dossier> <nombre> <pause ms>";

    /// Vérifie qu'Equalizer APO suit bien le fichier en ce moment : il ne le relit que si un
    /// flux audio est actif. On passe le préampli de 0 à −12 dB et on regarde si le niveau
    /// capté baisse d'environ 12 dB. Rend l'écart mesuré.
    fn apo_suit_le_fichier(moteur: &mut EqualizerApo, trames: &Receiver<Trame>) -> Issue<f64> {
        moteur.appliquer(&preampli(0.0))?;
        std::thread::sleep(Duration::from_millis(300));
        while trames.try_recv().is_ok() {}
        let haut = mediane(lire(trames, Duration::from_millis(700)).iter().map(|n| n.1));
        moteur.appliquer(&preampli(-12.0))?;
        std::thread::sleep(Duration::from_millis(300));
        while trames.try_recv().is_ok() {}
        let bas = mediane(lire(trames, Duration::from_millis(700)).iter().map(|n| n.1));
        let ecart = haut - bas;
        if !(10.0..14.0).contains(&ecart) {
            return Err(format!(
                "Equalizer APO ne suit pas le fichier (écart capté {ecart:.1} dB au lieu de 12) : \
                 lance un son sur la sortie par défaut"
            )
            .into());
        }
        Ok(ecart)
    }

    /// Le message d'une erreur du moteur, avec le code d'erreur Windows quand il y en a un
    /// (5 = accès refusé, 32 = fichier utilisé par un autre processus…).
    fn decrire_erreur(erreur: &retro_engine::ErreurMoteur) -> String {
        match erreur {
            retro_engine::ErreurMoteur::Io { source, .. } => match source.raw_os_error() {
                Some(code) => format!("{erreur} [code Windows {code}, {:?}]", source.kind()),
                None => format!("{erreur} [{:?}]", source.kind()),
            },
            autre => autre.to_string(),
        }
    }

    /// Les noms des fichiers temporaires (`*.tmp`) restés dans le dossier config.
    fn temporaires_restants(dossier: &std::path::Path) -> Vec<String> {
        std::fs::read_dir(dossier)
            .map(|entrees| {
                entrees
                    .filter_map(Result::ok)
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .filter(|nom| nom.ends_with(".tmp"))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Enchaîne `nombre` écritures en alternant deux courbes, sans s'arrêter à la première
    /// erreur, et dit combien ont échoué et pourquoi.
    fn mesurer_rafale(
        moteur: &mut EqualizerApo,
        trames: &Receiver<Trame>,
        dossier: &std::path::Path,
        nombre: u32,
        pause: Duration,
    ) -> Issue<()> {
        // Avant : Equalizer APO relit-il bien le fichier ? Sinon la rafale ne prouverait rien.
        let ecart = apo_suit_le_fichier(moteur, trames)?;
        println!(
            "avant la rafale : changement de {ecart:.1} dB capté, Equalizer APO suit le fichier"
        );
        // Deux courbes de même forme mais de contenus différents : chaque écriture change
        // vraiment le fichier, donc Equalizer APO le relit à chaque fois.
        let courbes = [
            Courbe {
                preampli_db: -2.0,
                filtres: vec![cloche(1000.0, 2.0, 1.41)],
            },
            Courbe {
                preampli_db: -2.0,
                filtres: vec![cloche(1000.0, -2.0, 1.41)],
            },
        ];
        // `BTreeMap` : un dictionnaire trié par clé, pour un affichage stable des messages.
        let mut echecs: std::collections::BTreeMap<String, u32> = Default::default();
        let mut durees_ms: Vec<f64> = Vec::with_capacity(nombre as usize);
        for i in 0..nombre {
            let debut = Instant::now();
            let resultat = moteur.appliquer(&courbes[i as usize % 2]);
            durees_ms.push(debut.elapsed().as_secs_f64() * 1000.0);
            if let Err(e) = resultat {
                // `entry(..).or_insert(0)` : la case du message, créée à 0 si elle n'existe pas.
                *echecs.entry(decrire_erreur(&e)).or_insert(0) += 1;
            }
            // Le canal de capture se remplit pendant la rafale : on le vide pour rien perdre
            // d'important ensuite (les blocs en trop seraient de toute façon sautés).
            while trames.try_recv().is_ok() {}
            if !pause.is_zero() {
                std::thread::sleep(pause);
            }
        }
        let rates: u32 = echecs.values().sum();
        println!(
            "rafale de {nombre} écritures, pause {} ms : {} réussies, {rates} échouées",
            pause.as_millis(),
            nombre - rates
        );
        for (message, fois) in &echecs {
            println!("   {fois} × {message}");
        }
        durees_ms.sort_by(f64::total_cmp);
        println!(
            "durée d'un appliquer : min {:.2} ms, médiane {:.2} ms, max {:.2} ms",
            durees_ms[0],
            durees_ms[durees_ms.len() / 2],
            durees_ms[durees_ms.len() - 1]
        );
        let restants = temporaires_restants(dossier);
        println!(
            "fichiers .tmp restants : {}",
            if restants.is_empty() {
                "aucun".to_string()
            } else {
                restants.join(", ")
            }
        );
        // Après : Equalizer APO suit-il toujours ? (le dernier fichier écrit a bien été relu)
        let ecart = apo_suit_le_fichier(moteur, trames)?;
        println!(
            "après la rafale : changement de {ecart:.1} dB capté, Equalizer APO suit toujours"
        );
        Ok(())
    }

    /// Paliers et pause du fondu, lus à partir de l'argument `i` s'ils sont donnés :
    /// 0 palier (aucun fondu, comme l'appli aujourd'hui) et 20 ms par défaut.
    fn fondu_optionnel(args: &[String], i: usize) -> Issue<(u32, Duration)> {
        let paliers: u32 = args.get(i).map_or(Ok(0), |a| a.parse())?;
        let pause: u64 = args.get(i + 1).map_or(Ok(20), |a| a.parse())?;
        Ok((paliers, Duration::from_millis(pause)))
    }

    fn cloche(frequence_hz: f64, gain_db: f64, q: f64) -> Filtre {
        Filtre {
            type_filtre: TypeFiltre::Cloche,
            frequence_hz,
            gain_db,
            q,
        }
    }

    /// Les deux courbes entre lesquelles `clic-filtre` bascule.
    ///
    /// Pour `cloche` et `plateau`, la courbe « plate » garde le même filtre à 0 dB plutôt que
    /// de n'en avoir aucun : à 0 dB il ne change rien au son, mais les deux courbes ont alors
    /// la même disposition de filtres, seule condition pour que le fondu du moteur puisse
    /// interpoler les gains (sinon il écrit directement la courbe d'arrivée).
    ///
    /// `duel` imite une vraie paire A/B : la variante est la référence plus un filtre de zone
    /// (comme `retro_core::zone::variante`), donc elle a un filtre de plus. Le fondu n'a alors
    /// rien à interpoler : c'est exactement ce qui se passerait dans l'appli.
    fn paire_de_filtres(cas: &str) -> Issue<(Courbe, Courbe)> {
        let avec = |filtre: Filtre| Courbe {
            preampli_db: 0.0,
            filtres: vec![filtre],
        };
        match cas {
            "cloche" => Ok((
                avec(cloche(1000.0, 0.0, 1.41)),
                avec(cloche(1000.0, 6.0, 1.41)),
            )),
            "plateau" => {
                let plateau = |gain_db| Filtre {
                    type_filtre: TypeFiltre::PlateauBas,
                    frequence_hz: 100.0,
                    gain_db,
                    q: 0.71,
                };
                Ok((avec(plateau(0.0)), avec(plateau(6.0))))
            }
            "duel" => {
                // Une référence comme en donnerait l'égaliseur à 10 bandes (cloches Q 1,41).
                let reference = Courbe {
                    preampli_db: 0.0,
                    filtres: vec![
                        cloche(62.0, 2.0, 1.41),
                        cloche(250.0, -2.0, 1.41),
                        cloche(4000.0, 2.5, 1.41),
                    ],
                };
                // La variante « Médiums + » : le filtre de zone de `retro_core::zone`, une
                // cloche au centre géométrique de 500–2000 Hz (1000 Hz), Q = centre / largeur.
                let mut variante = reference.clone();
                variante
                    .filtres
                    .push(cloche(1000.0, 3.0, 1000.0 / (2000.0 - 500.0)));
                // Les volumes sont égalisés comme dans un duel sans capture (bruit rose).
                Ok(retro_dsp::egaliser_volumes(
                    &reference,
                    &variante,
                    &Spectre::rose(64),
                ))
            }
            _ => Err("cas inconnu : cloche, plateau ou duel".into()),
        }
    }

    /// Même nombre de filtres, mêmes types, fréquences et Q : la condition pour que le fondu
    /// de `EqualizerApo` interpole (voir `paliers` dans `src/equalizer_apo.rs`).
    fn meme_disposition(a: &Courbe, b: &Courbe) -> bool {
        a.filtres.len() == b.filtres.len()
            && a.filtres.iter().zip(&b.filtres).all(|(x, y)| {
                x.type_filtre == y.type_filtre && x.frequence_hz == y.frequence_hz && x.q == y.q
            })
    }

    fn arg(args: &[String], i: usize) -> Issue<&str> {
        args.get(i)
            .map(String::as_str)
            .ok_or_else(|| "argument manquant".into())
    }

    /// Lance la mesure, puis retire toujours le moteur, pour rendre `config.txt`.
    ///
    /// `mesure` est une fonction ou une fermeture (closure) appelée une fois : `impl FnOnce`
    /// accepte les deux, ce qui permet de lui passer des courbes choisies sur la ligne de
    /// commande.
    fn avec_moteur(
        dossier: &str,
        fondu: Option<(u32, Duration)>,
        mesure: impl FnOnce(&mut EqualizerApo, &Receiver<Trame>) -> Issue<()>,
    ) -> Issue<()> {
        let mut moteur = EqualizerApo::nouveau(PathBuf::from(dossier));
        if let Some((paliers, pause)) = fondu {
            moteur = moteur.avec_fondu(paliers, pause);
        }
        let mut capture = CaptureLoopback::new();
        let trames = capture.demarrer()?;
        let resultat = mesure(&mut moteur, &trames);
        capture.arreter();
        let retrait = moteur.retirer();
        println!(
            "moteur retiré : {}",
            if retrait.is_ok() { "oui" } else { "NON" }
        );
        if let Some(copie) = moteur.copie_de_securite() {
            println!("ancienne copie gardée : {}", copie.display());
        }
        resultat?;
        retrait?;
        Ok(())
    }

    fn preampli(db: f64) -> Courbe {
        Courbe {
            preampli_db: db,
            filtres: Vec::new(),
        }
    }

    fn rms_db(echantillons: &[f32]) -> f64 {
        let somme: f64 = echantillons.iter().map(|&x| f64::from(x).powi(2)).sum();
        let rms = (somme / echantillons.len().max(1) as f64).sqrt();
        20.0 * rms.max(1e-9).log10()
    }

    /// Vide le canal et rend (instant de réception, niveau) pour chaque trame arrivée.
    fn lire(trames: &Receiver<Trame>, pendant: Duration) -> Vec<(Instant, f64)> {
        let fin = Instant::now() + pendant;
        let mut niveaux = Vec::new();
        while Instant::now() < fin {
            if let Ok(t) = trames.recv_timeout(Duration::from_millis(50)) {
                niveaux.push((Instant::now(), rms_db(&t.echantillons)));
            }
        }
        niveaux
    }

    fn mesurer_bascules(moteur: &mut EqualizerApo, trames: &Receiver<Trame>) -> Issue<()> {
        moteur.appliquer(&preampli(0.0))?;
        let depart = lire(trames, Duration::from_secs(2));
        let base = mediane(depart.iter().map(|n| n.1));
        println!("niveau capté à plat : {base:.1} dB");
        if base < -70.0 {
            return Err("rien ne joue sur la sortie par défaut : lance le son d'essai".into());
        }
        let mut delais = Vec::new();
        for i in 0..8 {
            let cible = if i % 2 == 0 { -12.0 } else { 0.0 };
            let avant = Instant::now();
            moteur.appliquer(&preampli(cible))?;
            let ecrit = Instant::now();
            let niveaux = lire(trames, Duration::from_millis(2500));
            let attendu = base + cible;
            // Premier bloc à moins de 3 dB du niveau attendu.
            let arrive = niveaux.iter().find(|(_, n)| (n - attendu).abs() < 3.0);
            let fin = mediane(niveaux.iter().rev().take(20).map(|n| n.1));
            match arrive {
                Some((t, _)) => {
                    let ms = t.duration_since(avant).as_millis();
                    delais.push(ms);
                    println!(
                        "bascule {} → {cible:+.0} dB : écrit en {} ms, entendu après {ms} ms, niveau final {fin:.1} dB",
                        i + 1,
                        ecrit.duration_since(avant).as_millis()
                    );
                }
                None => println!(
                    "bascule {} → {cible:+.0} dB : AUCUN changement capté en 2,5 s (niveau final {fin:.1} dB)",
                    i + 1
                ),
            }
            if std::env::var_os("SONDE_DETAIL").is_some() {
                let t0 = avant;
                let ligne: Vec<String> = niveaux
                    .iter()
                    .take(40)
                    .map(|(t, n)| format!("{}:{n:.0}", t.duration_since(t0).as_millis()))
                    .collect();
                println!("   détail (ms:dB) {}", ligne.join(" "));
            }
        }
        if !delais.is_empty() {
            delais.sort_unstable();
            println!(
                "délai : min {} ms, médian {} ms, max {} ms (précision ≈ 20 ms, taille d'un bloc capté)",
                delais[0],
                delais[delais.len() / 2],
                delais[delais.len() - 1]
            );
        }
        moteur.appliquer(&preampli(0.0))?;
        Ok(())
    }

    /// Le plus grand « saut » d'un bloc : la différence seconde |x[n] − 2x[n−1] + x[n−2]|.
    /// Sur un sinus pur de 1 kHz elle reste petite (≈ 1,7 % de l'amplitude) ; un clic, c'est
    /// une cassure de la forme d'onde, qui la fait bondir.
    fn saut_max(e: &[f32]) -> f64 {
        e.windows(3)
            .map(|w| f64::from(w[2] - 2.0 * w[1] + w[0]).abs())
            .fold(0.0, f64::max)
    }

    /// Durée d'une fenêtre d'observation : assez pour couvrir le délai d'Equalizer APO
    /// (≈ 40 ms) et un fondu de quelques paliers, avec de la marge.
    const FENETRE: Duration = Duration::from_millis(400);

    /// Le pire saut capté pendant `pendant` (0 si aucun bloc n'est arrivé).
    fn pire_saut(trames: &Receiver<Trame>, pendant: Duration) -> f64 {
        let fin = Instant::now() + pendant;
        let mut pire: f64 = 0.0;
        while Instant::now() < fin {
            if let Ok(t) = trames.recv_timeout(Duration::from_millis(50)) {
                pire = pire.max(saut_max(&t.echantillons));
            }
        }
        pire
    }

    /// Le pire saut « ordinaire » d'une courbe, en régime établi : on l'applique, on laisse
    /// Equalizer APO la charger, puis on prend le pire saut de trois fenêtres de même durée
    /// que celles des bascules (le plus grand des trois, pour ne pas être trop sévère).
    fn saut_etabli(
        moteur: &mut EqualizerApo,
        trames: &Receiver<Trame>,
        courbe: &Courbe,
    ) -> Issue<f64> {
        moteur.appliquer(courbe)?;
        std::thread::sleep(Duration::from_millis(500));
        while trames.try_recv().is_ok() {}
        Ok((0..3)
            .map(|_| pire_saut(trames, FENETRE))
            .fold(0.0, f64::max))
    }

    /// Avec le sinus de 1 kHz en lecture : bascule 10 fois entre `depart` et `arrivee`, et
    /// compare le pire saut capté juste après chaque bascule au saut ordinaire.
    ///
    /// Le saut ordinaire dépend du niveau du sinus : à −12 dB il est 4 fois plus petit qu'à
    /// 0 dB. On le mesure donc en régime établi pour **chacune** des deux courbes, et on
    /// compare chaque bascule au plus grand des deux. Une transition sans cassure ne dépasse
    /// jamais le plus fort des deux régimes : le rapport reste ≈ 1 dans les deux sens.
    fn mesurer_clics(
        moteur: &mut EqualizerApo,
        trames: &Receiver<Trame>,
        depart: &Courbe,
        arrivee: &Courbe,
    ) -> Issue<()> {
        let fondu = if meme_disposition(depart, arrivee) {
            "possible (même disposition de filtres)"
        } else {
            "sans effet ici (dispositions de filtres différentes : écriture directe)"
        };
        println!("fondu du moteur : {fondu}");
        // Le texte exact qu'Equalizer APO lira, pour qu'on sache ce qui a été mesuré.
        for (nom, courbe) in [("départ", depart), ("arrivée", arrivee)] {
            println!("courbe de {nom} :");
            for ligne in retro_engine::texte_config(courbe).lines().skip(1) {
                println!("   {ligne}");
            }
        }
        let saut_depart = saut_etabli(moteur, trames, depart)?;
        let saut_arrivee = saut_etabli(moteur, trames, arrivee)?;
        println!(
            "saut ordinaire en régime établi : départ {saut_depart:.5}, arrivée {saut_arrivee:.5}"
        );
        let reference = saut_depart.max(saut_arrivee).max(1e-9);
        if reference < 1e-6 {
            return Err("rien ne joue sur la sortie par défaut : lance le sinus".into());
        }
        // On repart de `depart` : la 1re bascule va vers `arrivee`.
        moteur.appliquer(depart)?;
        std::thread::sleep(Duration::from_millis(500));
        let (mut aller, mut retour) = (Vec::new(), Vec::new());
        for i in 0..10 {
            let (cible, sens) = if i % 2 == 0 {
                (arrivee, "départ → arrivée")
            } else {
                (depart, "arrivée → départ")
            };
            while trames.try_recv().is_ok() {}
            moteur.appliquer(cible)?;
            let rapport = pire_saut(trames, FENETRE) / reference;
            println!(
                "bascule {} ({sens}) : pire saut {rapport:.2} × le régime établi",
                i + 1
            );
            if i % 2 == 0 {
                aller.push(rapport);
            } else {
                retour.push(rapport);
            }
            // Laisse le son se poser avant la bascule suivante.
            std::thread::sleep(Duration::from_millis(300));
        }
        for (sens, rapports) in [("départ → arrivée", aller), ("arrivée → départ", retour)]
        {
            let pire = rapports.iter().copied().fold(0.0, f64::max);
            println!(
                "{sens} : médiane {:.2} ×, pire {pire:.2} × (≈ 1 : pas de cassure ; nettement > 2 : clic)",
                mediane(rapports.into_iter())
            );
        }
        moteur.appliquer(depart)?;
        Ok(())
    }

    fn mediane(valeurs: impl Iterator<Item = f64>) -> f64 {
        let mut v: Vec<f64> = valeurs.collect();
        if v.is_empty() {
            return f64::NEG_INFINITY;
        }
        v.sort_by(f64::total_cmp);
        v[v.len() / 2]
    }

    /// Puissance moyenne à chaque fréquence (Goertzel sur des blocs de 8192 échantillons).
    fn spectre(trames: &Receiver<Trame>, pendant: Duration, frequences: &[f64]) -> Vec<f64> {
        let mut tampon: Vec<f32> = Vec::new();
        let mut fe = 48_000.0;
        let fin = Instant::now() + pendant;
        while Instant::now() < fin {
            if let Ok(t) = trames.recv_timeout(Duration::from_millis(50)) {
                fe = f64::from(t.frequence_echantillonnage);
                tampon.extend_from_slice(&t.echantillons);
            }
        }
        // 32 768 échantillons (≈ 0,7 s) : assez fin pour séparer 20 Hz de 30 Hz.
        const N: usize = 32_768;
        let (blocs, _) = tampon.as_chunks::<N>();
        frequences
            .iter()
            .map(|&f| {
                let k = 2.0 * (2.0 * PI * f / fe).cos();
                let somme: f64 = blocs
                    .iter()
                    .map(|bloc| {
                        let (mut s1, mut s2) = (0.0f64, 0.0f64);
                        for (i, &x) in bloc.iter().enumerate() {
                            // Fenêtre de Hann : limite les fuites entre fréquences voisines.
                            let w = 0.5 - 0.5 * (2.0 * PI * i as f64 / N as f64).cos();
                            let s = f64::from(x) * w + k * s1 - s2;
                            s2 = s1;
                            s1 = s;
                        }
                        s1 * s1 + s2 * s2 - k * s1 * s2
                    })
                    .sum();
                somme / blocs.len().max(1) as f64
            })
            .collect()
    }

    /// Les fréquences regardées par `reponse` (et jouées par le son `multi`).
    const FREQUENCES: [f64; 26] = [
        20.0, 30.0, 40.0, 50.0, 63.0, 80.0, 100.0, 125.0, 160.0, 200.0, 250.0, 315.0, 400.0, 500.0,
        630.0, 800.0, 1000.0, 2000.0, 3000.0, 4000.0, 5000.0, 6300.0, 8000.0, 10000.0, 12500.0,
        16000.0,
    ];

    fn mesurer_reponse(moteur: &mut EqualizerApo, trames: &Receiver<Trame>) -> Issue<()> {
        let frequences = FREQUENCES;
        // `SONDE_HAUT` : plateau haut de +6 dB à 8 kHz (zone Air) au lieu du plateau bas.
        let (type_filtre, frequence_hz) = if std::env::var_os("SONDE_HAUT").is_some() {
            (TypeFiltre::PlateauHaut, 8000.0)
        } else {
            (TypeFiltre::PlateauBas, 100.0)
        };
        let plateau = Courbe {
            preampli_db: 0.0,
            filtres: vec![Filtre {
                type_filtre,
                frequence_hz,
                gain_db: 6.0,
                q: 0.71,
            }],
        };
        let mut reference = vec![0.0; frequences.len()];
        let mut avec = vec![0.0; frequences.len()];
        // Deux allers-retours, pour moyenner les variations du bruit.
        for tour in 0..2 {
            for (courbe, cumul) in [(&preampli(0.0), &mut reference), (&plateau, &mut avec)] {
                moteur.appliquer(courbe)?;
                std::thread::sleep(Duration::from_millis(800));
                while trames.try_recv().is_ok() {}
                for (c, p) in
                    cumul
                        .iter_mut()
                        .zip(spectre(trames, Duration::from_secs(8), &frequences))
                {
                    *c += p;
                }
                print!(".");
                let _ = std::io::stdout().flush();
            }
            let _ = tour;
        }
        println!();
        println!("  f (Hz)   capté (dB)   retro-dsp (dB)   écart");
        let mut ecart_max: f64 = 0.0;
        for (i, &f) in frequences.iter().enumerate() {
            let capte = 10.0 * (avec[i] / reference[i].max(1e-30)).log10();
            let calcule = plateau.reponse_db(f);
            ecart_max = ecart_max.max((capte - calcule).abs());
            println!(
                "{f:>8.0}   {capte:>9.2}   {calcule:>13.2}   {:>6.2}",
                capte - calcule
            );
        }
        println!("écart maximal : {ecart_max:.2} dB");
        moteur.appliquer(&preampli(0.0))?;
        Ok(())
    }

    /// Un son d'essai de 60 s, 48 kHz, 16 bits, stéréo : sinus 1 kHz à −20 dBFS, ou bruit
    /// blanc à environ −20 dBFS efficaces.
    fn fabriquer_wav(chemin: &str, genre: &str) -> Issue<()> {
        const FE: u32 = 48_000;
        let n = FE as usize * 60;
        let amplitude = 0.1f64; // −20 dBFS
        let mut graine: u64 = 0x2545_F491_4F6C_DD1D;
        let mut donnees = Vec::with_capacity(n * 4);
        for i in 0..n {
            let t = i as f64 / f64::from(FE);
            let x = match genre {
                "sinus" => amplitude * (2.0 * PI * 1000.0 * t).sin() * 2f64.sqrt(),
                // Un sinus à chaque fréquence mesurée par `reponse`, phases étalées pour
                // limiter les crêtes : chaque fréquence ressort très au-dessus du bruit.
                "multi" => FREQUENCES
                    .iter()
                    .enumerate()
                    .map(|(k, &f)| 0.02 * (2.0 * PI * f * t + k as f64 * 2.4).sin())
                    .sum(),
                _ => {
                    graine ^= graine << 13;
                    graine ^= graine >> 7;
                    graine ^= graine << 17;
                    // Uniforme sur [-1, 1] : efficace = 1/√3, ramené à `amplitude`.
                    let u = (graine >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0;
                    u * amplitude * 3f64.sqrt()
                }
            };
            let s = (x * 32767.0).round().clamp(-32768.0, 32767.0) as i16;
            donnees.extend_from_slice(&s.to_le_bytes());
            donnees.extend_from_slice(&s.to_le_bytes());
        }
        let mut f = std::fs::File::create(chemin)?;
        let taille = donnees.len() as u32;
        f.write_all(b"RIFF")?;
        f.write_all(&(36 + taille).to_le_bytes())?;
        f.write_all(b"WAVEfmt ")?;
        f.write_all(&16u32.to_le_bytes())?;
        f.write_all(&1u16.to_le_bytes())?; // PCM
        f.write_all(&2u16.to_le_bytes())?; // stéréo
        f.write_all(&FE.to_le_bytes())?;
        f.write_all(&(FE * 4).to_le_bytes())?;
        f.write_all(&4u16.to_le_bytes())?;
        f.write_all(&16u16.to_le_bytes())?;
        f.write_all(b"data")?;
        f.write_all(&taille.to_le_bytes())?;
        f.write_all(&donnees)?;
        println!("écrit : {chemin}");
        Ok(())
    }
}
