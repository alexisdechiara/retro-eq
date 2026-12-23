//! Ce que Slint et winit (sa bibliothèque de fenêtres) ne règlent pas sous Windows pour une
//! fenêtre sans bordure : les clics que Windows intercepte, la taille une fois agrandie, et
//! le temps qui s'arrête pendant un menu.

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowRect, IsZoomed, KillTimer, SetTimer, SetWindowPos, HTCLIENT, MINMAXINFO,
    SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, WM_EXITSIZEMOVE, WM_GETMINMAXINFO, WM_NCHITTEST,
};

/// Le numéro de notre procédure sur la fenêtre (il distingue plusieurs procédures ajoutées à
/// la même fenêtre ; nous n'en ajoutons qu'une).
const ID_PROCEDURE: usize = 1;

/// Fait passer les messages de la fenêtre par [`procedure`] avant winit. Rend faux si Windows
/// refuse. Windows retire la procédure tout seul quand la fenêtre est détruite.
pub fn corriger(hwnd: HWND) -> bool {
    // SAFETY: `hwnd` est une fenêtre vivante de ce fil, et `procedure` existe pendant toute la
    // vie du programme.
    unsafe { SetWindowSubclass(hwnd, Some(procedure), ID_PROCEDURE, 0) }.as_bool()
}

/// Répond à trois messages de Windows, et laisse tous les autres à winit.
///
/// `extern "system"` : la convention d'appel de Windows, parce que c'est lui qui appelle
/// cette fonction, pas nous.
unsafe extern "system" fn procedure(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    _donnee: usize,
) -> LRESULT {
    match message {
        // « Qu'y a-t-il sous la souris ? » winit retire la barre de titre du dessin mais garde
        // son style (WS_CAPTION) : Windows croit donc que ses propres boutons sont toujours en
        // haut à droite, sous les nôtres, et prend les clics avant Slint. Ici, tout est à
        // l'appli. Déplacer la fenêtre marche toujours : c'est Slint qui le demande.
        WM_NCHITTEST => LRESULT(HTCLIENT as isize),
        // « Quelle taille une fois agrandie ? » Sans bord étirable, Windows répond l'écran
        // entier, barre des tâches comprise. On demande la zone de travail.
        WM_GETMINMAXINFO => {
            // SAFETY: on transmet le message tel quel à la procédure suivante (winit), qui
            // remplit les tailles mini et maxi.
            let resultat = unsafe { DefSubclassProc(hwnd, message, wparam, lparam) };
            // SAFETY: pour ce message, Windows garantit que `lparam` pointe sur un MINMAXINFO
            // valide et modifiable pendant l'appel.
            if let Some(info) = unsafe { (lparam.0 as *mut MINMAXINFO).as_mut() } {
                agrandir_dans_la_zone_de_travail(hwnd, info);
            }
            resultat
        }
        // « Le déplacement est fini. »
        WM_EXITSIZEMOVE => {
            // SAFETY: message transmis tel quel à la procédure suivante.
            let resultat = unsafe { DefSubclassProc(hwnd, message, wparam, lparam) };
            garder_la_barre_a_l_ecran(hwnd);
            resultat
        }
        // SAFETY: message transmis tel quel à la procédure suivante.
        _ => unsafe { DefSubclassProc(hwnd, message, wparam, lparam) },
    }
}

/// L'écran où se trouve la fenêtre : sa surface entière et sa zone de travail (sans la barre
/// des tâches).
fn ecran(hwnd: HWND) -> Option<MONITORINFO> {
    let mut ecran = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: `ecran` est valide, sa taille est renseignée, et il vit pendant l'appel.
    unsafe {
        GetMonitorInfoW(
            MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST),
            &mut ecran,
        )
    }
    .as_bool()
    .then_some(ecran)
}

fn agrandir_dans_la_zone_de_travail(hwnd: HWND, info: &mut MINMAXINFO) {
    let Some(ecran) = ecran(hwnd) else {
        return;
    };
    let (zone, tout) = (ecran.rcWork, ecran.rcMonitor);
    // La position se compte depuis le coin de l'écran où se trouve la fenêtre.
    info.ptMaxPosition.x = zone.left - tout.left;
    info.ptMaxPosition.y = zone.top - tout.top;
    info.ptMaxSize.x = zone.right - zone.left;
    info.ptMaxSize.y = zone.bottom - zone.top;
}

/// Lâchée trop haut, la fenêtre redescend au bord de l'écran : sa barre de titre et ses
/// boutons resteraient sinon coupés (Windows ne le fait que pour une fenêtre étirable).
fn garder_la_barre_a_l_ecran(hwnd: HWND) {
    let mut r = RECT::default();
    // SAFETY: `r` vit pendant l'appel ; `hwnd` est la fenêtre qui reçoit le message.
    if unsafe { IsZoomed(hwnd).as_bool() || GetWindowRect(hwnd, &mut r).is_err() } {
        return;
    }
    if let Some(ecran) = ecran(hwnd).filter(|e| r.top < e.rcWork.top) {
        // SAFETY: déplacement simple d'une fenêtre de ce fil, sans changer taille ni ordre.
        let _ = unsafe {
            SetWindowPos(
                hwnd,
                None,
                r.left,
                ecran.rcWork.top,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            )
        };
    }
}

/// Garde les minuteurs de Slint en marche pendant que Windows occupe le fil de l'interface.
///
/// Un menu (celui de l'icône près de l'horloge), un glisser de fenêtre ou une boîte « Ouvrir »
/// font tourner leur propre boucle de messages : celle de Slint attend, et ses minuteurs avec
/// elle. Une variante a ainsi joué 19 s au lieu de 10 (ticket 33). Un minuteur de Windows, lui,
/// est servi par n'importe quelle boucle de messages : il réveille ceux de Slint. En temps
/// normal il ne change rien, un minuteur qui n'est pas dû n'est pas lancé.
///
/// À garder en vie tant que l'appli tourne : le lâcher (`Drop`) arrête le minuteur.
pub struct Relais(usize);

/// Assez court pour qu'une bascule ne se décale pas de façon audible.
const PERIODE_RELAIS_MS: u32 = 50;

impl Relais {
    pub fn nouveau() -> Relais {
        // SAFETY: sans fenêtre, le minuteur appartient au fil courant ; `au_relais` existe
        // pendant toute la vie du programme.
        Relais(unsafe { SetTimer(None, 0, PERIODE_RELAIS_MS, Some(au_relais)) })
    }
}

impl Drop for Relais {
    fn drop(&mut self) {
        if self.0 != 0 {
            // SAFETY: numéro rendu par SetTimer, sur le même fil (`Relais` ne contient rien
            // qui l'en fasse sortir dans l'appli : il vit dans `main`).
            let _ = unsafe { KillTimer(None, self.0) };
        }
    }
}

unsafe extern "system" fn au_relais(_: HWND, _: u32, _: usize, _: u32) {
    // Slint ignore l'appel si ses minuteurs sont déjà en train de tourner.
    slint::platform::update_timers_and_animations();
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;
    use std::time::{Duration, Instant};
    use windows::core::w;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
        RegisterClassW, SendMessageW, ShowWindow, SystemParametersInfoW, HTMAXBUTTON, HTMINBUTTON,
        MSG, SPI_GETWORKAREA, SW_MAXIMIZE, SW_SHOWNOACTIVATE, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
        WINDOW_EX_STYLE, WM_NCCALCSIZE, WNDCLASSW, WS_CAPTION, WS_MINIMIZEBOX, WS_SYSMENU,
    };

    /// Comme winit pour une fenêtre sans bordure : toute la surface est à l'appli.
    unsafe extern "system" fn sans_bordure(
        hwnd: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if message == WM_NCCALCSIZE && wparam.0 != 0 {
            return LRESULT(0);
        }
        // SAFETY: message transmis tel quel.
        unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
    }

    /// Une fenêtre avec les styles relevés sur le PC (ticket 18) : titre, menu système et
    /// bouton réduire, sans bord étirable ni bouton agrandir.
    fn fenetre() -> HWND {
        let classe = WNDCLASSW {
            lpfnWndProc: Some(sans_bordure),
            lpszClassName: w!("RetroEqEssai"),
            ..Default::default()
        };
        // SAFETY: la classe et les textes vivent pendant les appels. Enregistrer la classe une
        // seconde fois échoue sans conséquence.
        unsafe {
            RegisterClassW(&classe);
            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("RetroEqEssai"),
                w!("essai"),
                WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
                100,
                100,
                600,
                400,
                None,
                None,
                None,
                None,
            )
            .unwrap();
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            hwnd
        }
    }

    fn rect(hwnd: HWND) -> RECT {
        let mut r = RECT::default();
        // SAFETY: `r` vit pendant l'appel.
        unsafe { GetWindowRect(hwnd, &mut r) }.unwrap();
        r
    }

    /// Ce que Windows trouve le long de la barre de titre, tous les 4 pixels.
    fn sous_la_barre(hwnd: HWND) -> Vec<u32> {
        let r = rect(hwnd);
        (r.left..r.right)
            .step_by(4)
            .map(|x| {
                let point = (((r.top + 15) as u32 & 0xFFFF) << 16) | (x as u32 & 0xFFFF);
                // SAFETY: message synchrone vers une fenêtre de ce fil, sans pointeur.
                unsafe { SendMessageW(hwnd, WM_NCHITTEST, None, Some(LPARAM(point as isize))) }.0
                    as u32
            })
            .collect()
    }

    /// La cause des défauts 1 et 2 du ticket 18, puis leur correction.
    #[test]
    fn windows_ne_garde_pas_ses_boutons_sous_les_notres() {
        let hwnd = fenetre();
        let avant = sous_la_barre(hwnd);
        assert!(
            avant.contains(&HTMINBUTTON) && avant.contains(&HTMAXBUTTON),
            "sans correction, Windows voit ses propres boutons : {avant:?}"
        );
        assert!(corriger(hwnd));
        assert!(sous_la_barre(hwnd).iter().all(|&zone| zone == HTCLIENT));
        // SAFETY: fenêtre de ce fil.
        unsafe { DestroyWindow(hwnd) }.unwrap();
    }

    #[test]
    fn agrandie_la_fenetre_occupe_exactement_la_zone_de_travail() {
        let hwnd = fenetre();
        assert!(corriger(hwnd));
        let mut zone = RECT::default();
        // SAFETY: `zone` vit pendant l'appel, seul à y écrire.
        unsafe {
            let _ = ShowWindow(hwnd, SW_MAXIMIZE);
            SystemParametersInfoW(
                SPI_GETWORKAREA,
                0,
                Some(&mut zone as *mut RECT as *mut core::ffi::c_void),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            )
            .unwrap();
        }
        assert_eq!(rect(hwnd), zone);
        // SAFETY: fenêtre de ce fil.
        unsafe { DestroyWindow(hwnd) }.unwrap();
    }

    #[test]
    fn lachee_trop_haut_la_fenetre_redescend_au_bord_de_l_ecran() {
        let hwnd = fenetre();
        assert!(corriger(hwnd));
        let haut = ecran(hwnd).unwrap().rcWork.top;
        // Lâchée à `y`, où finit-elle ?
        let lacher = |y: i32| {
            // SAFETY: fenêtre de ce fil, message synchrone sans pointeur.
            unsafe {
                SetWindowPos(hwnd, None, 100, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER).unwrap();
                SendMessageW(hwnd, WM_EXITSIZEMOVE, None, None);
            }
            (rect(hwnd).left, rect(hwnd).top)
        };
        assert_eq!(lacher(haut - 44), (100, haut));
        assert_eq!(lacher(haut + 60), (100, haut + 60));
        // SAFETY: fenêtre de ce fil.
        unsafe { DestroyWindow(hwnd) }.unwrap();
    }

    /// Une boucle de messages qui n'est pas celle de Slint, comme celle d'un menu ouvert.
    #[test]
    fn les_minuteurs_de_slint_tournent_pendant_une_boucle_etrangere() {
        i_slint_backend_testing::init_no_event_loop();
        let coups = Rc::new(Cell::new(0));
        let c = coups.clone();
        let minuteur = slint::Timer::default();
        minuteur.start(slint::TimerMode::Repeated, Duration::ZERO, move || {
            c.set(c.get() + 1);
        });
        let _relais = Relais::nouveau();
        let debut = Instant::now();
        let mut message = MSG::default();
        while coups.get() < 3 && debut.elapsed() < Duration::from_secs(5) {
            // SAFETY: `message` vit pendant les appels. GetMessageW ne reste pas bloqué : le
            // relais envoie un message toutes les 50 ms.
            unsafe {
                let _ = GetMessageW(&mut message, None, 0, 0);
                DispatchMessageW(&message);
            }
        }
        assert!(coups.get() >= 3, "{} coups", coups.get());
    }
}
