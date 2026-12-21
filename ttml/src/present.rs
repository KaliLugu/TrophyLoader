//! Événement `present` : crochets sur `IDXGISwapChain::Present` et `IDXGISwapChain1::Present1`.
//!
//! Les vtables viennent d'une swapchain jetable créée sur une petite fenêtre cachée : la
//! swapchain du jeu est de la même classe (DXGI de Windows ou DXVK) et partage donc ces vtables.

use core::{
    ffi::c_void,
    sync::atomic::{AtomicBool, AtomicU32, Ordering::*},
};

use crate::{crochet, fire, win::*, Event, LOADER};

static INSTALLED: AtomicBool = AtomicBool::new(false);
/// Fil qui distribue `present` : un Present appelé par un abonné (2e fenêtre) n'est pas redistribué.
static BUSY: AtomicU32 = AtomicU32::new(0);
static mut ORIG: *mut c_void = core::ptr::null_mut();
static mut ORIG1: *mut c_void = core::ptr::null_mut();

const DXGI_PRESENT_TEST: u32 = 1;
const IID_SWAPCHAIN1: [u8; 16] = [
    0xf7, 0x45, 0x0a, 0x79, 0x42, 0x0d, 0x76, 0x48, 0x98, 0x3a, 0x0a, 0x55, 0xcf, 0xe6, 0xf4, 0xaa,
];

/// Distribue `present` si ce fil n'est pas déjà dans un Present (appel imbriqué, ou Present d'un
/// abonné sur sa propre swapchain). Renvoie vrai s'il faut libérer `BUSY` après l'original.
fn enter(sc: *mut c_void, flags: u32) -> bool {
    if flags & DXGI_PRESENT_TEST != 0 {
        return false;
    }
    let me = unsafe { GetCurrentThreadId() };
    if BUSY.compare_exchange(0, me, AcqRel, Relaxed).is_err() {
        return false;
    }
    fire(Event::Present, sc);
    true
}

unsafe extern "system" fn present(sc: *mut c_void, sync: u32, flags: u32) -> i32 {
    let mine = enter(sc, flags);
    let orig: unsafe extern "system" fn(*mut c_void, u32, u32) -> i32 = unsafe { core::mem::transmute(ORIG) };
    let r = unsafe { orig(sc, sync, flags) };
    if mine {
        BUSY.store(0, Release);
    }
    r
}

unsafe extern "system" fn present1(sc: *mut c_void, sync: u32, flags: u32, params: *const c_void) -> i32 {
    let mine = enter(sc, flags);
    let orig: unsafe extern "system" fn(*mut c_void, u32, u32, *const c_void) -> i32 = unsafe { core::mem::transmute(ORIG1) };
    let r = unsafe { orig(sc, sync, flags, params) };
    if mine {
        BUSY.store(0, Release);
    }
    r
}

unsafe extern "system" fn wndproc(w: usize, msg: u32, wp: usize, lp: isize) -> isize {
    unsafe { DefWindowProcW(w, msg, wp, lp) }
}

/// Méthode `index` de l'objet COM `obj`.
unsafe fn method(obj: usize, index: usize) -> usize {
    unsafe { *((*(obj as *const usize)) as *const usize).add(index) }
}

unsafe fn release(obj: usize) {
    if obj != 0 {
        let f: unsafe extern "system" fn(usize) -> u32 = unsafe { core::mem::transmute(method(obj, 2)) };
        unsafe { f(obj) };
    }
}

/// Pose les crochets, une seule fois.
pub fn install() {
    if INSTALLED.swap(true, AcqRel) {
        return;
    }
    unsafe {
        let name = wide("ttml_present");
        let class = WndClass {
            style: 0,
            proc_: wndproc,
            cls_extra: 0,
            wnd_extra: 0,
            instance: crate::module(),
            icon: 0,
            cursor: 0,
            background: 0,
            menu: core::ptr::null(),
            name: name.as_ptr(),
        };
        RegisterClassW(&class);
        let title = wide("");
        let wnd = CreateWindowExW(0, name.as_ptr(), title.as_ptr(), 0, 0, 0, 64, 64, 0, 0, crate::module(), core::ptr::null_mut());
        if wnd == 0 {
            crate::log!("present : fenêtre jetable impossible");
            return;
        }
        let desc = SwapChainDesc {
            width: 64,
            height: 64,
            format: 28, // R8G8B8A8_UNORM
            sample_count: 1,
            usage: 0x20, // RENDER_TARGET_OUTPUT
            buffer_count: 1,
            window: wnd,
            windowed: 1,
            ..Default::default()
        };
        let (mut sc, mut dev, mut ctx) = (0usize, 0usize, 0usize);
        let hr = D3D11CreateDeviceAndSwapChain(0, 1, 0, 0, core::ptr::null(), 0, 7, &desc, &mut sc, &mut dev, core::ptr::null_mut(), &mut ctx);
        if hr < 0 || sc == 0 {
            crate::log!("present : D3D11CreateDeviceAndSwapChain a échoué ({:#x})", hr as u32);
            DestroyWindow(wnd);
            return;
        }
        let vt = *(sc as *const *mut *mut c_void);
        let r = crochet::vtable(LOADER, vt, 8, present as *const () as usize, &raw mut ORIG);
        let mut sc1 = 0usize;
        let qi: unsafe extern "system" fn(usize, *const u8, *mut usize) -> i32 = core::mem::transmute(method(sc, 0));
        let r1 = if qi(sc, IID_SWAPCHAIN1.as_ptr(), &mut sc1) >= 0 && sc1 != 0 {
            let vt1 = *(sc1 as *const *mut *mut c_void);
            let r1 = crochet::vtable(LOADER, vt1, 22, present1 as *const () as usize, &raw mut ORIG1);
            release(sc1);
            r1
        } else {
            -1
        };
        crate::log!("present : Present {}, Present1 {}", if r == 0 { "accroché" } else { "refusé" }, if r1 == 0 { "accroché" } else { "absent" });
        release(ctx);
        release(dev);
        release(sc);
        DestroyWindow(wnd);
    }
}
