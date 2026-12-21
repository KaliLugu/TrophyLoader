//! ttml : le modloader en jeu de TT3 (docs/modloader.md du dépôt tt3-decomp, format 2).
//!
//! Posé par Trophy Loader à côté de TT3.exe sous le nom `dinput8.dll` : le jeu l'importe, et
//! `DirectInput8Create` est transmise à la vraie DLL du système. Au chargement :
//!   1. lit `ttml/mods.txt` (mods actifs, ordre de priorité, DLL, options) ;
//!   2. charge tout de suite les DLL `proxy_ancien` ;
//!   3. accroche `GameStateManager::Update` (fil du jeu, une fois par mise à jour).
//!
//! Au premier passage dans `Update` : pour chaque mod, chargement de ses DLL `natif/` et appel de
//! `ttml_demarrer`, puis l'événement `moteur_pret`. Ensuite `image` à chaque passage, avec la durée
//! donnée par `GameContext::GetUnmodifiedTime`. `present` est posé dès qu'un mod s'y abonne.
//! Journal : `ttml/ttml.log`.
//!
//! Pas encore géré : la partie Lua (`demarrer` de setup.lua, appel des fonctions exposées).
#![no_std]
#![allow(static_mut_refs, clippy::missing_safety_doc)]

extern crate alloc;

#[macro_use]
pub mod journal;
mod api;
mod crochet;
mod mods;
mod present;
mod win;

use alloc::{boxed::Box, string::String, vec::Vec};
use core::{
    ffi::c_void,
    sync::atomic::{AtomicBool, AtomicUsize, Ordering::*},
};

use api::{EventFn, TtmlApi};
use win::*;

/// Propriétaire des crochets posés par le modloader lui-même.
pub const LOADER: usize = usize::MAX - 1;
const FORMAT: u32 = 2;

// ---------------------------------------------------------------- mémoire

struct Heap;
unsafe impl core::alloc::GlobalAlloc for Heap {
    unsafe fn alloc(&self, l: core::alloc::Layout) -> *mut u8 {
        // HeapAlloc aligne sur 16 octets, assez pour tout ce qu'on alloue
        unsafe { HeapAlloc(GetProcessHeap(), 0, l.size().max(1)) }
    }
    unsafe fn dealloc(&self, p: *mut u8, _: core::alloc::Layout) {
        unsafe { HeapFree(GetProcessHeap(), 0, p) };
    }
    unsafe fn realloc(&self, p: *mut u8, _: core::alloc::Layout, n: usize) -> *mut u8 {
        unsafe { HeapReAlloc(GetProcessHeap(), 0, p, n.max(1)) }
    }
}
#[global_allocator]
static HEAP: Heap = Heap;

#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    log!("erreur interne du modloader : {info}");
    unsafe { ExitProcess(0xDEAD) }
}

#[unsafe(no_mangle)]
pub static _fltused: i32 = 0;

// ---------------------------------------------------------------- état

pub struct Mod {
    pub desc: mods::ModDesc,
    /// `ttml\mods\<id>\` en UTF-16, sans zéro final.
    folder_w: Vec<u16>,
    /// Le même en UTF-8, terminé par un zéro (champ `dossier` de l'API).
    folder: Vec<u8>,
    api: Box<TtmlApi>,
    build_ok: bool,
    active: AtomicBool,
}

/// Rempli une fois dans DllMain, jamais agrandi ensuite : les pointeurs donnés aux DLL restent valables.
pub static mut MODS: Vec<Mod> = Vec::new();
static mut MODULE: usize = 0;
static mut EXE: usize = 0;
static mut BUILD: Vec<u8> = Vec::new();
static mut CURRENT_DLL: String = String::new();

pub fn module() -> usize {
    unsafe { MODULE }
}
pub fn exe() -> usize {
    unsafe { EXE }
}
pub fn current_dll() -> String {
    unsafe { CURRENT_DLL.clone() }
}

fn is_active(owner: usize) -> bool {
    owner == LOADER || unsafe { MODS.get(owner) }.is_some_and(|m| m.active.load(Acquire))
}

/// Désactive un mod : ses crochets et ses événements sont retirés, le jeu continue.
fn disable(m: usize, why: &str) {
    let Some(md) = (unsafe { MODS.get(m) }) else { return };
    md.active.store(false, Release);
    unsafe { crochet::remove_owner(m) };
    log!("{} désactivé : {why}", md.desc.id);
}

// ---------------------------------------------------------------- événements

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Event {
    EngineReady,
    Frame,
    Present,
    Quit,
}

impl Event {
    fn from_name(name: &[u8]) -> Option<Self> {
        Some(match name {
            b"moteur_pret" => Self::EngineReady,
            b"image" => Self::Frame,
            b"present" => Self::Present,
            b"quitter" => Self::Quit,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy)]
struct Sub {
    owner: usize,
    f: Option<EventFn>,
    user: *mut c_void,
}
const MAX_SUBS: usize = 128;
const NO_SUB: Sub = Sub { owner: 0, f: None, user: core::ptr::null_mut() };

/// Listes à taille fixe : un abonnement ne déplace jamais ce qu'un autre fil est en train de lire.
struct Subs {
    list: [Sub; MAX_SUBS],
    count: AtomicUsize,
}
static mut SUBS: [Subs; 4] = [const { Subs { list: [NO_SUB; MAX_SUBS], count: AtomicUsize::new(0) } }; 4];
static mut SUBS_LOCK: usize = 0;

fn subscribe(ev: Event, owner: usize, f: EventFn, user: *mut c_void) -> i32 {
    unsafe {
        AcquireSRWLockExclusive(&raw mut SUBS_LOCK);
        let s = &mut SUBS[ev as usize];
        let n = s.count.load(Acquire);
        let r = if n < MAX_SUBS {
            s.list[n] = Sub { owner, f: Some(f), user };
            s.count.store(n + 1, Release);
            0
        } else {
            3
        };
        ReleaseSRWLockExclusive(&raw mut SUBS_LOCK);
        if r == 0 && ev == Event::Present {
            present::install();
        }
        r
    }
}

pub fn fire(ev: Event, data: *mut c_void) {
    unsafe {
        let s = &SUBS[ev as usize];
        let n = s.count.load(Acquire);
        for k in 0..n {
            let sub = s.list[k];
            if let Some(f) = sub.f
                && is_active(sub.owner)
            {
                f(data, sub.user);
            }
        }
    }
}

// ---------------------------------------------------------------- chargement des mods

/// Build de TT3.exe : `TimeDateStamp-SizeOfImage` en hexadécimal.
fn build_id(exe: usize) -> String {
    unsafe {
        let pe = exe + *((exe + 0x3c) as *const u32) as usize;
        let stamp = *((pe + 8) as *const u32);
        let size = *((pe + 24 + 56) as *const u32);
        alloc::format!("{stamp:x}-{size:x}")
    }
}

fn read_file(path: &[u16]) -> Option<Vec<u8>> {
    let mut p = path.to_vec();
    p.push(0);
    unsafe {
        let h = CreateFileW(p.as_ptr(), 0x8000_0000, 1, core::ptr::null_mut(), 3, 0x80, 0);
        if h == INVALID {
            return None;
        }
        let mut size = 0i64;
        let mut data = Vec::new();
        if GetFileSizeEx(h, &mut size) != 0 && (0..1 << 24).contains(&size) {
            data.resize(size as usize, 0);
            let mut read = 0u32;
            if ReadFile(h, data.as_mut_ptr(), size as u32, &mut read, core::ptr::null_mut()) == 0 || read as i64 != size {
                data.clear();
            }
        }
        CloseHandle(h);
        Some(data)
    }
}

/// `dossier du mod` + `natif/x.dll`, avec des barres de Windows.
fn dll_path(m: &Mod, file: &str) -> Vec<u16> {
    let mut p = m.folder_w.clone();
    p.extend(file.replace('/', "\\").encode_utf16());
    p.push(0);
    p
}

fn dll_name(file: &str) -> String {
    let name = file.rsplit(['/', '\\']).next().unwrap_or(file);
    name.strip_suffix(".dll").or_else(|| name.strip_suffix(".DLL")).unwrap_or(name).into()
}

/// Lecture de `mods.txt` et préparation des mods ; `dir` est le dossier `ttml`.
fn load_list(dir: &[u16]) {
    let mut path = dir.to_vec();
    path.extend("\\mods.txt".encode_utf16());
    let Some(bytes) = read_file(&path) else {
        log!("pas de mods.txt : aucun mod à démarrer");
        return;
    };
    let text = String::from_utf8_lossy(&bytes);
    let descs = match mods::parse(&text) {
        Ok(d) => d,
        Err(e) => {
            log!("{e}");
            return;
        }
    };
    let build = unsafe { core::str::from_utf8_unchecked(&BUILD[..BUILD.len() - 1]) };
    for desc in descs {
        let mut folder_w = dir.to_vec();
        folder_w.extend(alloc::format!("\\mods\\{}\\", desc.id).encode_utf16());
        let mut folder: Vec<u8> = narrow(&folder_w).into_bytes();
        folder.push(0);
        let build_ok = desc.builds.is_empty() || desc.builds.iter().any(|b| b == build);
        if !build_ok {
            log!("{} : pas fait pour ce build de TT3.exe ({build}), ni DLL ni démarrage", desc.id);
        }
        let ok_format = desc.format <= FORMAT;
        if !ok_format {
            log!("{} : format {} inconnu du modloader (au plus {FORMAT})", desc.id, desc.format);
        }
        let api = Box::new(TtmlApi {
            size: core::mem::size_of::<TtmlApi>() as u32,
            format: desc.format,
            build: unsafe { BUILD.as_ptr() },
            base: exe(),
            folder: core::ptr::null(),
            journal: 0,
            export_: api::export_impl,
            motif: api::motif_impl,
            option: 0,
            crochet: 0,
            crochet_vtable: 0,
            sur: 0,
            exposer: 0,
        });
        let m = Mod { desc, folder_w, folder, api, build_ok, active: AtomicBool::new(build_ok && ok_format) };
        unsafe { MODS.push(m) };
    }
    // les pointeurs ne bougent plus : le vecteur est complet
    unsafe {
        for (i, m) in MODS.iter_mut().enumerate() {
            m.api.folder = m.folder.as_ptr();
            if !api::make(i, &mut m.api) {
                m.active.store(false, Release);
            }
        }
        let n = MODS.len();
        log!("{n} mod(s) dans mods.txt");
    }
}

/// Étape 1 du déroulement : les DLL `proxy_ancien`, dès le chargement.
fn load_proxies() {
    for m in unsafe { MODS.iter() } {
        if !m.active.load(Acquire) {
            continue;
        }
        for dll in m.desc.dlls.iter().filter(|d| d.proxy) {
            let path = dll_path(m, &dll.file);
            let h = unsafe { LoadLibraryW(path.as_ptr()) };
            log!("{} : {} (proxy_ancien) {}", m.desc.id, dll.file, if h != 0 { "chargée" } else { "introuvable" });
        }
    }
}

/// Étape 2 : DLL `natif/` au démarrage et `ttml_demarrer`, mod par mod.
fn start_mods() {
    for i in 0..unsafe { MODS.len() } {
        let m = unsafe { &MODS[i] };
        if !m.active.load(Acquire) {
            continue;
        }
        for dll in m.desc.dlls.iter().filter(|d| d.at_start && !d.proxy) {
            if let Err(why) = start_dll(i, m, &dll.file) {
                disable(i, &why);
                break;
            }
        }
        if m.active.load(Acquire) {
            log!("{} démarré", m.desc.id);
        }
    }
}

fn start_dll(i: usize, m: &Mod, file: &str) -> Result<(), String> {
    let path = dll_path(m, file);
    let h = unsafe { LoadLibraryW(path.as_ptr()) };
    if h == 0 {
        return Err(alloc::format!("{file} introuvable ou illisible"));
    }
    let fmt = unsafe { GetProcAddress(h, c"ttml_format".as_ptr().cast()) };
    let start = unsafe { GetProcAddress(h, c"ttml_demarrer".as_ptr().cast()) };
    if fmt == 0 || start == 0 {
        return Err(alloc::format!("{file} n'exporte pas ttml_format et ttml_demarrer"));
    }
    let fmt = unsafe { *(fmt as *const u32) };
    if fmt == 0 || fmt > FORMAT {
        return Err(alloc::format!("{file} : ttml_format = {fmt}, non géré"));
    }
    let start: unsafe extern "C" fn(*const TtmlApi) -> i32 = unsafe { core::mem::transmute(start) };
    unsafe { CURRENT_DLL = dll_name(file) };
    let r = unsafe { start(&*m.api) };
    unsafe { CURRENT_DLL.clear() };
    let _ = i;
    if r != 0 {
        return Err(alloc::format!("ttml_demarrer de {file} a renvoyé {r}"));
    }
    Ok(())
}

// ---------------------------------------------------------------- fil du jeu

static STARTED: AtomicBool = AtomicBool::new(false);
static mut UPDATE_ORIG: *mut c_void = core::ptr::null_mut();
static mut GET_TIME: usize = 0;

/// Remplace `GameStateManager::Update(this, GameContext*)`.
unsafe extern "C" fn update_hook(this: *mut c_void, ctx: *mut c_void) {
    if !STARTED.swap(true, AcqRel) {
        log!("premier passage dans GameStateManager::Update : démarrage des mods");
        start_mods();
        fire(Event::EngineReady, core::ptr::null_mut());
    }
    let mut dt = 0f32;
    unsafe {
        if GET_TIME != 0 && !ctx.is_null() {
            let f: unsafe extern "C" fn(*mut c_void) -> f32 = core::mem::transmute(GET_TIME);
            dt = f(ctx);
        }
    }
    fire(Event::Frame, (&raw mut dt).cast());
    let orig: unsafe extern "C" fn(*mut c_void, *mut c_void) = unsafe { core::mem::transmute(UPDATE_ORIG) };
    unsafe { orig(this, ctx) };
}

fn hook_update() {
    unsafe {
        let up = GetProcAddress(EXE, c"?Update@GameStateManager@Game@PlayAll@@QEAAXPEAVGameContext@23@@Z".as_ptr().cast());
        GET_TIME = GetProcAddress(EXE, c"?GetUnmodifiedTime@GameContext@Game@PlayAll@@QEBAMXZ".as_ptr().cast());
        if up == 0 {
            log!("GameStateManager::Update introuvable dans TT3.exe : aucun mod natif ne démarrera");
            return;
        }
        let r = crochet::inline(LOADER, up, update_hook as *const () as usize, &raw mut UPDATE_ORIG);
        if r == crochet::OK {
            log!("GameStateManager::Update accroché ({:#x})", up - EXE);
        } else {
            log!("crochet sur GameStateManager::Update impossible (code {r}) : aucun mod natif ne démarrera");
        }
    }
}

// ---------------------------------------------------------------- entrée

fn init(module: usize) {
    unsafe {
        MODULE = module;
        EXE = GetModuleHandleW(core::ptr::null());
        let mut b = build_id(EXE).into_bytes();
        b.push(0);
        BUILD = b;
    }
    // dossier de dinput8.dll + \ttml
    let mut dir = module_path(module);
    while let Some(&c) = dir.last() {
        if c == b'\\' as u16 || c == b'/' as u16 {
            break;
        }
        dir.pop();
    }
    dir.pop();
    dir.extend("\\ttml".encode_utf16());
    journal::open(&dir);
    let build = unsafe { core::str::from_utf8_unchecked(&BUILD[..BUILD.len() - 1]) };
    log!("ttml {} chargé ; TT3.exe build {build} ; dossier {}", env!("CARGO_PKG_VERSION"), narrow(&dir));
    load_list(&dir);
    load_proxies();
    if unsafe { MODS.iter().any(|m| m.build_ok && m.desc.dlls.iter().any(|d| !d.proxy)) } {
        hook_update();
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn DllMain(module: usize, reason: u32, reserved: *mut c_void) -> i32 {
    match reason {
        1 => init(module),
        // fin du processus (reserved non nul) : dernier événement, sur le fil qui quitte
        0 if !reserved.is_null() && STARTED.load(Acquire) => fire(Event::Quit, core::ptr::null_mut()),
        _ => {}
    }
    1
}

// ---------------------------------------------------------------- transmission de dinput8.dll

static REAL: AtomicUsize = AtomicUsize::new(0);

#[unsafe(no_mangle)]
pub unsafe extern "system" fn DirectInput8Create(inst: usize, ver: u32, riid: *const u8, out: *mut usize, unk: usize) -> i32 {
    let mut f = REAL.load(Acquire);
    if f == 0 {
        let mut path = alloc::vec![0u16; 300];
        let n = unsafe { GetSystemDirectoryW(path.as_mut_ptr(), 260) } as usize;
        path.truncate(n);
        path.extend("\\dinput8.dll".encode_utf16());
        path.push(0);
        let m = unsafe { LoadLibraryW(path.as_ptr()) };
        if m == 0 {
            log!("dinput8.dll du système introuvable");
            return 0x8007_007E_u32 as i32;
        }
        f = unsafe { GetProcAddress(m, c"DirectInput8Create".as_ptr().cast()) };
        if f == 0 {
            return 0x8007_007F_u32 as i32;
        }
        REAL.store(f, Release);
    }
    let real: unsafe extern "system" fn(usize, u32, *const u8, *mut usize, usize) -> i32 = unsafe { core::mem::transmute(f) };
    unsafe { real(inst, ver, riid, out, unk) }
}
