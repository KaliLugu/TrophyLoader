//! La structure `TtmlApi` donnée à chaque DLL (docs/modloader.md, format 2), et ses fonctions.
//!
//! Plusieurs fonctions dépendent du mod qui appelle (journal préfixé de son id, ses options, ses
//! crochets retirés s'il échoue). La structure ne dit pas qui appelle : chaque mod reçoit donc ses
//! propres pointeurs, de petits relais générés qui posent son numéro dans r11 et sautent à une entrée
//! commune écrite en assembleur, qui le passe en premier argument.

use alloc::{string::String, vec::Vec};
use core::ffi::c_void;

use crate::{crochet, journal, win::*, Event, LOADER, MODS};

pub type EventFn = unsafe extern "C" fn(data: *mut c_void, user: *mut c_void);
pub type ExposedFn = unsafe extern "C" fn(args: *const i64, n: i32) -> i64;

#[repr(C)]
pub struct TtmlApi {
    pub size: u32,
    pub format: u32,
    pub build: *const u8,
    pub base: usize,
    pub folder: *const u8,
    pub journal: usize,
    pub export_: unsafe extern "C" fn(name: *const u8) -> *mut c_void,
    pub motif: unsafe extern "C" fn(pattern: *const u8, offset: isize) -> *mut c_void,
    pub option: usize,
    pub crochet: usize,
    pub crochet_vtable: usize,
    pub sur: usize,
    pub exposer: usize,
}

// ---------------------------------------------------------------- relais par mod

/// `mov r11, mod ; mov rax, entrée ; jmp rax`
fn thunk(at: usize, m: usize, entry: usize) {
    let mut code = [0u8; 22];
    code[0..2].copy_from_slice(&[0x49, 0xBB]);
    code[2..10].copy_from_slice(&(m as u64).to_le_bytes());
    code[10..12].copy_from_slice(&[0x48, 0xB8]);
    code[12..20].copy_from_slice(&(entry as u64).to_le_bytes());
    code[20..22].copy_from_slice(&[0xFF, 0xE0]);
    unsafe { core::ptr::copy_nonoverlapping(code.as_ptr(), at as *mut u8, code.len()) };
}

/// Remplit les pointeurs propres au mod `m`. Renvoie faux si la mémoire manque.
pub fn make(m: usize, api: &mut TtmlApi) -> bool {
    let page = unsafe { VirtualAlloc(0, 0x1000, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE) };
    if page == 0 {
        return false;
    }
    let entries = [
        journal_entry as *const () as usize,
        option_entry as *const () as usize,
        crochet_entry as *const () as usize,
        crochet_vtable_entry as *const () as usize,
        sur_entry as *const () as usize,
        exposer_entry as *const () as usize,
    ];
    for (k, e) in entries.iter().enumerate() {
        thunk(page + k * 32, m, *e);
    }
    let mut old = 0;
    unsafe {
        VirtualProtect(page, 0x1000, PAGE_EXECUTE_READ, &mut old);
        FlushInstructionCache(GetCurrentProcess(), page, 0x1000);
    }
    api.journal = page;
    api.option = page + 32;
    api.crochet = page + 64;
    api.crochet_vtable = page + 96;
    api.sur = page + 128;
    api.exposer = page + 160;
    true
}

// ---------------------------------------------------------------- entrées communes

/// `journal(fmt, ...)` : les arguments variables sont rangés dans l'espace réservé par l'appelant,
/// ce qui en fait une `va_list` de Windows x64 juste après `fmt`.
#[unsafe(naked)]
unsafe extern "C" fn journal_entry() {
    core::arch::naked_asm!(
        "mov [rsp+8], rcx",
        "mov [rsp+16], rdx",
        "mov [rsp+24], r8",
        "mov [rsp+32], r9",
        "lea r8, [rsp+16]",
        "mov rdx, rcx",
        "mov rcx, r11",
        "sub rsp, 40",
        "call {f}",
        "add rsp, 40",
        "ret",
        f = sym journal_impl,
    )
}

#[unsafe(naked)]
unsafe extern "C" fn option_entry() {
    core::arch::naked_asm!("mov rdx, rcx", "mov rcx, r11", "jmp {f}", f = sym option_impl)
}

#[unsafe(naked)]
unsafe extern "C" fn crochet_entry() {
    core::arch::naked_asm!("mov r9, r8", "mov r8, rdx", "mov rdx, rcx", "mov rcx, r11", "jmp {f}", f = sym crochet_impl)
}

#[unsafe(naked)]
unsafe extern "C" fn crochet_vtable_entry() {
    core::arch::naked_asm!(
        "sub rsp, 56",
        "mov [rsp+32], r9",
        "mov r9, r8",
        "mov r8, rdx",
        "mov rdx, rcx",
        "mov rcx, r11",
        "call {f}",
        "add rsp, 56",
        "ret",
        f = sym crochet_vtable_impl,
    )
}

#[unsafe(naked)]
unsafe extern "C" fn sur_entry() {
    core::arch::naked_asm!("mov r9, r8", "mov r8, rdx", "mov rdx, rcx", "mov rcx, r11", "jmp {f}", f = sym sur_impl)
}

#[unsafe(naked)]
unsafe extern "C" fn exposer_entry() {
    core::arch::naked_asm!("mov r8, rdx", "mov rdx, rcx", "mov rcx, r11", "jmp {f}", f = sym exposer_impl)
}

// ---------------------------------------------------------------- implémentations

pub unsafe fn cstr<'a>(p: *const u8) -> &'a [u8] {
    if p.is_null() {
        return &[];
    }
    let mut n = 0;
    while unsafe { *p.add(n) } != 0 && n < 4096 {
        n += 1;
    }
    unsafe { core::slice::from_raw_parts(p, n) }
}

fn mod_id(m: usize) -> &'static str {
    unsafe { MODS.get(m).map(|x| x.desc.id.as_str()).unwrap_or("?") }
}

unsafe extern "C" fn journal_impl(m: usize, fmt: *const u8, va: *const u64) {
    if fmt.is_null() {
        return;
    }
    let mut buf = [0u8; 1024];
    let n = unsafe { _vsnprintf(buf.as_mut_ptr(), buf.len() - 1, fmt, va) };
    let n = if n < 0 { buf.len() - 1 } else { n as usize };
    journal::write(mod_id(m), &buf[..n]);
}

unsafe extern "C" fn option_impl(m: usize, name: *const u8) -> *const u8 {
    let name = unsafe { cstr(name) };
    let Some(md) = (unsafe { MODS.get(m) }) else { return core::ptr::null() };
    md.desc.options.iter().find(|(n, _)| n.as_bytes() == name).map_or(core::ptr::null(), |(_, v)| v.as_ptr())
}

/// Le mod a-t-il déclaré le module qui contient `adr` dans `dll.modifiees` ?
fn may_patch(m: usize, adr: usize) -> bool {
    let Some(module) = crochet::module_of(adr) else { return true };
    let Some(md) = (unsafe { MODS.get(m) }) else { return false };
    let ok = md.desc.patched.iter().any(|p| p.to_lowercase() == module);
    if !ok {
        crate::log!("{} : crochet refusé dans {module}, absent de dll.modifiees", md.desc.id);
    }
    ok
}

unsafe extern "C" fn crochet_impl(m: usize, target: *mut c_void, replacement: *mut c_void, origin: *mut *mut c_void) -> i32 {
    if !may_patch(m, target as usize) {
        return crochet::ERR_MODULE;
    }
    let r = unsafe { crochet::inline(m, target as usize, replacement as usize, origin) };
    if r != crochet::OK {
        crate::log!("{} : crochet en {:#x} refusé (code {r})", mod_id(m), target as usize);
    }
    r
}

unsafe extern "C" fn crochet_vtable_impl(m: usize, vt: *mut *mut c_void, index: u32, replacement: *mut c_void, origin: *mut *mut c_void) -> i32 {
    if !may_patch(m, vt as usize) {
        return crochet::ERR_MODULE;
    }
    unsafe { crochet::vtable(m, vt, index, replacement as usize, origin) }
}

unsafe extern "C" fn sur_impl(m: usize, event: *const u8, f: Option<EventFn>, user: *mut c_void) -> i32 {
    let Some(f) = f else { return 1 };
    let name = unsafe { cstr(event) };
    let Some(ev) = Event::from_name(name) else {
        crate::log!("{} : événement inconnu « {} »", mod_id(m), String::from_utf8_lossy(name));
        return 2;
    };
    crate::subscribe(ev, m, f, user)
}

#[allow(dead_code)] // lu par la future partie Lua (ttm.natif)
pub struct Exposed {
    pub owner: usize,
    pub dll: String,
    pub name: String,
    pub f: ExposedFn,
}
pub static mut EXPOSED: Vec<Exposed> = Vec::new();

unsafe extern "C" fn exposer_impl(m: usize, name: *const u8, f: Option<ExposedFn>) -> i32 {
    let Some(f) = f else { return 1 };
    let name = String::from_utf8_lossy(unsafe { cstr(name) }).into_owned();
    if name.is_empty() || m == LOADER {
        return 1;
    }
    let dll = crate::current_dll();
    crate::log!("{} : {dll}.{name} exposée (appelable depuis Lua quand le modloader le gérera)", mod_id(m));
    unsafe { EXPOSED.push(Exposed { owner: m, dll, name, f }) };
    0
}

// ---------------------------------------------------------------- export_ et motif

pub unsafe extern "C" fn export_impl(name: *const u8) -> *mut c_void {
    if name.is_null() {
        return core::ptr::null_mut();
    }
    unsafe { GetProcAddress(crate::exe(), name) as *mut c_void }
}

/// La section `.text` de TT3.exe : (début, taille).
fn text_section() -> Option<(usize, usize)> {
    let base = crate::exe();
    unsafe {
        let pe = base + *((base + 0x3c) as *const u32) as usize;
        let count = *((pe + 6) as *const u16) as usize;
        let opt = *((pe + 20) as *const u16) as usize;
        let first = pe + 24 + opt;
        for k in 0..count {
            let s = first + k * 40;
            if cstr(s as *const u8).starts_with(b".text") {
                let size = *((s + 8) as *const u32) as usize;
                let rva = *((s + 12) as *const u32) as usize;
                return Some((base + rva, size));
            }
        }
    }
    None
}

pub unsafe extern "C" fn motif_impl(pattern: *const u8, offset: isize) -> *mut c_void {
    let text = String::from_utf8_lossy(unsafe { cstr(pattern) }).into_owned();
    let mut pat: Vec<Option<u8>> = Vec::new();
    for tok in text.split_ascii_whitespace() {
        if tok == "??" || tok == "?" {
            pat.push(None);
        } else if let Ok(b) = u8::from_str_radix(tok, 16) {
            pat.push(Some(b));
        } else {
            return core::ptr::null_mut();
        }
    }
    let Some((start, size)) = text_section() else { return core::ptr::null_mut() };
    if pat.is_empty() || pat.len() > size {
        return core::ptr::null_mut();
    }
    let hay = unsafe { core::slice::from_raw_parts(start as *const u8, size) };
    for i in 0..=size - pat.len() {
        if pat.iter().enumerate().all(|(k, p)| p.is_none_or(|b| hay[i + k] == b)) {
            return (start + i).wrapping_add_signed(offset) as *mut c_void;
        }
    }
    core::ptr::null_mut()
}
