//! Les applis ouvertes, et comment leur demander de se fermer (API Win32).
//!
//! // A VERIFIER SUR LE PC : compilé seulement, jamais essayé avec le vrai Peace.

use crate::Applications;
use windows::core::BOOL;
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, WPARAM};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetWindowThreadProcessId, IsWindowVisible, PostMessageW, WM_CLOSE,
};

/// Peace est écrit en AutoIt, dont toutes les fenêtres ont une classe qui commence ainsi, y
/// compris celle, toujours cachée, qui termine le programme. Il faut l'atteindre : réduit
/// près de l'horloge, Peace n'a plus aucune fenêtre visible.
const CLASSE_AUTOIT: &str = "AutoIt v3";

pub struct ApplicationsWindows;

impl Applications for ApplicationsWindows {
    fn ouvertes(&self) -> Vec<String> {
        processus().into_iter().map(|(_, nom)| nom).collect()
    }

    fn fermer(&self, executable: &str, forcer: bool) {
        let pids: Vec<u32> = processus()
            .into_iter()
            .filter(|(_, nom)| nom.eq_ignore_ascii_case(executable))
            .map(|(pid, _)| pid)
            .collect();
        if pids.is_empty() {
            return;
        }
        if forcer {
            pids.into_iter().for_each(arreter);
        } else {
            // SAFETY: `demander` ne reçoit ce pointeur que pendant l'appel, où `pids` vit.
            // Un échec se voit tout seul : l'appli reste ouverte.
            let _ = unsafe { EnumWindows(Some(demander), LPARAM(&raw const pids as isize)) };
        }
    }
}

/// Le numéro et le nom d'exécutable (« Peace.exe ») de chaque processus.
fn processus() -> Vec<(u32, String)> {
    let mut liste = Vec::new();
    // SAFETY: appel sans pointeur ; la poignée rendue est refermée plus bas.
    let Ok(photo) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }) else {
        return liste;
    };
    let mut entree = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    // SAFETY: `entree` vit pendant les appels et annonce sa taille, comme Windows le demande.
    let mut suite = unsafe { Process32FirstW(photo, &mut entree) };
    while suite.is_ok() {
        let nom = &entree.szExeFile;
        let fin = nom.iter().position(|&c| c == 0).unwrap_or(nom.len());
        liste.push((entree.th32ProcessID, String::from_utf16_lossy(&nom[..fin])));
        // SAFETY: comme ci-dessus.
        suite = unsafe { Process32NextW(photo, &mut entree) };
    }
    // SAFETY: `photo` vient de l'appel ci-dessus et n'est refermée qu'ici.
    let _ = unsafe { CloseHandle(photo) };
    liste
}

/// Appelée par Windows pour chaque fenêtre : demande poliment à celles des processus voulus
/// de se fermer, comme le ferait leur bouton ✕.
unsafe extern "system" fn demander(fenetre: HWND, pids: LPARAM) -> BOOL {
    // SAFETY: `fermer` passe l'adresse d'un `Vec<u32>` qui vit pendant toute l'énumération.
    let pids = unsafe { &*(pids.0 as *const Vec<u32>) };
    let mut pid = 0u32;
    // SAFETY: `pid` vit pendant l'appel.
    unsafe { GetWindowThreadProcessId(fenetre, Some(&mut pid)) };
    if pids.contains(&pid) {
        let mut classe = [0u16; 64];
        // SAFETY: `classe` vit pendant l'appel, qui en connaît la taille.
        let longueur = unsafe { GetClassNameW(fenetre, &mut classe) }.max(0) as usize;
        let autoit = String::from_utf16_lossy(&classe[..longueur]).starts_with(CLASSE_AUTOIT);
        // SAFETY: appels sans pointeur. `PostMessageW` dépose le message sans attendre.
        unsafe {
            if autoit || IsWindowVisible(fenetre).as_bool() {
                let _ = PostMessageW(Some(fenetre), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }
    }
    true.into() // continuer avec la fenêtre suivante
}

/// Arrête un processus net. Refusé par Windows si l'appli tourne en administrateur.
fn arreter(pid: u32) {
    // SAFETY: appels sans pointeur ; la poignée est refermée aussitôt.
    unsafe {
        if let Ok(poignee) = OpenProcess(PROCESS_TERMINATE, false, pid) {
            let _ = TerminateProcess(poignee, 1);
            let _ = CloseHandle(poignee);
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use std::process::{Command, Stdio};

    /// Sur un vrai Windows (la CI) : un programme à nous, retrouvé par son nom puis arrêté.
    /// On en fait une copie au nom unique pour ne jamais toucher à un autre processus.
    #[test]
    fn un_programme_ouvert_est_vu_puis_arrete_de_force() {
        let nom = format!("retro-eq-essai-{}.exe", std::process::id());
        let copie = std::env::temp_dir().join(&nom);
        let systeme = std::env::var("SystemRoot").unwrap();
        std::fs::copy(format!(r"{systeme}\System32\PING.EXE"), &copie).unwrap();
        let mut enfant = Command::new(&copie)
            .args(["-n", "60", "127.0.0.1"])
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let vu = |nom: &str| ApplicationsWindows.ouvertes().iter().any(|n| n == nom);
        let present = vu(&nom);
        ApplicationsWindows.fermer(&nom.to_uppercase(), true);
        let code = enfant.wait().unwrap();
        let _ = std::fs::remove_file(&copie);
        assert!(present);
        assert_eq!(code.code(), Some(1));
        assert!(!vu(&nom));
    }
}
