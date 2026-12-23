//! Le lecteur intégré sous Windows : lecture des fichiers par Media Foundation (les décodeurs
//! fournis avec Windows) et sortie par WASAPI en mode partagé, comme n'importe quelle appli.
//!
//! // A VERIFIER SUR LE PC : vérifié par le compilateur, jamais exécuté sur un vrai casque.

use crate::lecteur::Partage;
use crate::son::{Son, DUREE_MAX_MS, FREQUENCE_LECTURE};
use crate::windows_impl::ComFil;
use crate::ErreurAudio;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};
use wasapi::{DeviceEnumerator, Direction, SampleType, StreamMode, WaveFormat};
use windows::core::PCWSTR;
use windows::Win32::Media::MediaFoundation::{
    IMFAttributes, IMFSourceReader, MFAudioFormat_PCM, MFCreateMediaType,
    MFCreateSourceReaderFromURL, MFMediaType_Audio, MFShutdown, MFStartup, MFSTARTUP_LITE,
    MF_MT_AUDIO_BITS_PER_SAMPLE, MF_MT_AUDIO_NUM_CHANNELS, MF_MT_AUDIO_SAMPLES_PER_SECOND,
    MF_MT_MAJOR_TYPE, MF_MT_SUBTYPE, MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED,
    MF_SOURCE_READERF_ENDOFSTREAM, MF_SOURCE_READERF_ERROR, MF_SOURCE_READER_ALL_STREAMS,
    MF_SOURCE_READER_FIRST_AUDIO_STREAM, MF_VERSION,
};

// ---------------------------------------------------------------- Sortie

/// Réserve de son demandée au système (40 ms) : assez pour ne pas craquer quand le PC est
/// chargé par un jeu, assez peu pour que pause et reprise paraissent immédiates.
const RESERVE_HNS: i64 = 400_000;
/// Attente avant de réessayer quand la sortie est absente ou vient de disparaître.
const NOUVEL_ESSAI: Duration = Duration::from_millis(500);
/// Tous les combien on regarde si la sortie par défaut a changé (casque rebranché).
const CONTROLE_SORTIE: Duration = Duration::from_secs(1);

pub(crate) fn sortie_wasapi(partage: Partage) {
    let _com = ComFil::new();
    while !partage.arret_demande() {
        // `Ok` : arrêt demandé, ou sortie par défaut changée ; on rouvre alors aussitôt.
        if jouer_sur_la_sortie(&partage).is_err() {
            partage.signaler_muet(true);
            let depuis = Instant::now();
            while depuis.elapsed() < NOUVEL_ESSAI && !partage.arret_demande() {
                thread::sleep(Duration::from_millis(20));
            }
        }
    }
}

fn jouer_sur_la_sortie(partage: &Partage) -> Result<(), ErreurAudio> {
    let enumerateur = DeviceEnumerator::new()?;
    let appareil = enumerateur.get_default_device(Direction::Render)?;
    let id = appareil.get_id()?;
    let mut client = appareil.get_iaudioclient()?;
    let format = WaveFormat::new(16, 16, SampleType::Int, FREQUENCE_LECTURE as usize, 2, None);
    client.initialize_client(
        &format,
        Direction::Render,
        StreamMode::EventsShared {
            // Windows convertit lui-même vers le format du casque.
            autoconvert: true,
            buffer_duration_hns: RESERVE_HNS,
        },
        None,
    )?;
    let evenement = client.set_get_eventhandle()?;
    let sortie = client.get_audiorenderclient()?;
    let mut trames = Vec::new();
    let mut octets = Vec::new();
    let mut ecrire = |dernier: bool| -> Result<(), ErreurAudio> {
        trames.resize(client.get_available_space_in_frames()? as usize, [0i16; 2]);
        if dernier {
            partage.boucle().remplir_et_taire(&mut trames);
        } else {
            partage.boucle().remplir(&mut trames);
        }
        octets.clear();
        octets.extend(trames.iter().flatten().flat_map(|x| x.to_le_bytes()));
        Ok(sortie.write_to_device(&octets, None)?)
    };
    // La réserve est remplie avant le départ, sinon le premier bloc serait du silence.
    ecrire(false)?;
    client.start_stream()?;
    partage.signaler_muet(false);
    let mut controle = Instant::now();
    while !partage.arret_demande() {
        // Le système signale qu'il a de la place ; après 200 ms sans nouvelle, on essaie
        // d'écrire quand même : si la sortie a disparu, c'est là que l'erreur sort.
        let _ = evenement.wait_for_event(200);
        ecrire(false)?;
        if controle.elapsed() >= CONTROLE_SORTIE {
            controle = Instant::now();
            let defaut = enumerateur.get_default_device(Direction::Render)?;
            if defaut.get_id()? != id {
                break;
            }
        }
    }
    // Un dernier bloc en fondu, le temps qu'il soit joué, puis silence.
    let _ = evenement.wait_for_event(50);
    ecrire(true)?;
    thread::sleep(Duration::from_millis(RESERVE_HNS as u64 / 10_000));
    client.stop_stream()?;
    Ok(())
}

// ---------------------------------------------------------------- Lecture de fichiers

impl From<windows::core::Error> for ErreurAudio {
    fn from(e: windows::core::Error) -> Self {
        ErreurAudio::Systeme(e.to_string())
    }
}

/// Media Foundation se démarre et s'arrête par paires d'appels ; le `Drop` garantit l'arrêt
/// même quand une erreur fait sortir en cours de route.
struct MediaFoundation;

impl MediaFoundation {
    fn demarrer() -> Result<Self, ErreurAudio> {
        // SAFETY: appel sans pointeur, défait une seule fois dans `drop`.
        unsafe { MFStartup(MF_VERSION, MFSTARTUP_LITE) }?;
        Ok(Self)
    }
}

impl Drop for MediaFoundation {
    fn drop(&mut self) {
        // SAFETY: répond au `MFStartup` réussi de `demarrer`.
        let _ = unsafe { MFShutdown() };
    }
}

pub(crate) fn decoder(chemin: &Path) -> Result<Son, ErreurAudio> {
    let _com = ComFil::new();
    let _mf = MediaFoundation::demarrer()?;
    let large: Vec<u16> = chemin.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: `large` finit par un zéro et vit pendant l'appel.
    let lecteur =
        unsafe { MFCreateSourceReaderFromURL(PCWSTR(large.as_ptr()), None::<&IMFAttributes>) }?;
    let flux = MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;
    // SAFETY: objets COM valides ; les GUID pointés sont des constantes.
    unsafe {
        lecteur.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false)?;
        lecteur.SetStreamSelection(flux, true)?;
        // On demande du PCM 16 bits ; canaux et fréquence restent ceux du fichier.
        let voulu = MFCreateMediaType()?;
        voulu.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
        voulu.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_PCM)?;
        voulu.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
        lecteur.SetCurrentMediaType(flux, None, &voulu)?;
    }
    let mut format = format_courant(&lecteur, flux)?;
    let mut echantillons: Vec<i16> = Vec::new();
    loop {
        let mut drapeaux = 0u32;
        let mut bloc = None;
        // SAFETY: les pointeurs visent des variables locales qui vivent pendant l'appel.
        unsafe { lecteur.ReadSample(flux, 0, None, Some(&mut drapeaux), None, Some(&mut bloc)) }?;
        if drapeaux & MF_SOURCE_READERF_ERROR.0 as u32 != 0 {
            return Err(ErreurAudio::FormatInconnu("fichier abîmé".into()));
        }
        // Certains décodeurs (AAC) ne connaissent leur vrai format qu'au premier bloc.
        if drapeaux & MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED.0 as u32 != 0 {
            let nouveau = format_courant(&lecteur, flux)?;
            if nouveau != format && !echantillons.is_empty() {
                return Err(ErreurAudio::FormatInconnu(
                    "le format change en cours de fichier".into(),
                ));
            }
            format = nouveau;
        }
        if let Some(bloc) = bloc {
            // SAFETY: entre `Lock` et `Unlock`, `octets..octets + taille` est lisible.
            unsafe {
                let tampon = bloc.ConvertToContiguousBuffer()?;
                let (mut octets, mut taille) = (std::ptr::null_mut(), 0u32);
                tampon.Lock(&mut octets, None, Some(&mut taille))?;
                let lus = std::slice::from_raw_parts(octets, taille as usize);
                echantillons.extend(
                    lus.as_chunks::<2>()
                        .0
                        .iter()
                        .map(|o| i16::from_le_bytes(*o)),
                );
                tampon.Unlock()?;
            }
        }
        let (canaux, frequence) = format;
        let ms =
            echantillons.len() as u64 * 1000 / (canaux.max(1) as u64 * u64::from(frequence.max(1)));
        // Inutile de lire un fichier de trois heures pour le refuser à la fin.
        if ms > DUREE_MAX_MS {
            return Err(ErreurAudio::TropLong);
        }
        if drapeaux & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
            return Son::depuis_entrelace(&echantillons, canaux, frequence);
        }
    }
}

/// Nombre de canaux et fréquence de ce que rend le décodeur.
fn format_courant(lecteur: &IMFSourceReader, flux: u32) -> Result<(usize, u32), ErreurAudio> {
    // SAFETY: objets COM valides ; les GUID pointés sont des constantes.
    unsafe {
        let actuel = lecteur.GetCurrentMediaType(flux)?;
        Ok((
            actuel.GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS)? as usize,
            actuel.GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND)?,
        ))
    }
}
