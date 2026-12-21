//! Les fonctions de Windows utilisées, liées sans bibliothèque d'import (raw-dylib).
#![allow(non_snake_case, clippy::upper_case_acronyms)]

use core::ffi::c_void;

pub type HANDLE = isize;
pub const INVALID: HANDLE = -1;

#[repr(C)]
pub struct SystemTime {
    pub year: u16,
    pub month: u16,
    pub day_of_week: u16,
    pub day: u16,
    pub hour: u16,
    pub minute: u16,
    pub second: u16,
    pub ms: u16,
}

#[repr(C)]
pub struct MemoryInfo {
    pub base: usize,
    pub allocation_base: usize,
    pub allocation_protect: u32,
    pub partition: u16,
    pub region_size: usize,
    pub state: u32,
    pub protect: u32,
    pub kind: u32,
}

pub const MEM_COMMIT: u32 = 0x1000;
pub const MEM_RESERVE: u32 = 0x2000;
pub const MEM_FREE: u32 = 0x10000;
pub const PAGE_READWRITE: u32 = 0x04;
pub const PAGE_EXECUTE_READ: u32 = 0x20;
pub const PAGE_EXECUTE_READWRITE: u32 = 0x40;
pub const PAGE_NOACCESS: u32 = 0x01;
pub const PAGE_GUARD: u32 = 0x100;

#[link(name = "kernel32", kind = "raw-dylib")]
unsafe extern "system" {
    pub fn GetModuleHandleW(name: *const u16) -> usize;
    pub fn GetModuleHandleExW(flags: u32, name: *const u16, module: *mut usize) -> i32;
    pub fn GetModuleFileNameW(module: usize, buf: *mut u16, n: u32) -> u32;
    pub fn GetProcAddress(module: usize, name: *const u8) -> usize;
    pub fn LoadLibraryW(name: *const u16) -> usize;
    pub fn GetSystemDirectoryW(buf: *mut u16, n: u32) -> u32;
    pub fn GetTempPathW(n: u32, buf: *mut u16) -> u32;

    pub fn VirtualAlloc(addr: usize, n: usize, kind: u32, protect: u32) -> usize;
    pub fn VirtualProtect(addr: usize, n: usize, protect: u32, old: *mut u32) -> i32;
    pub fn VirtualQuery(addr: usize, info: *mut MemoryInfo, n: usize) -> usize;
    pub fn FlushInstructionCache(process: HANDLE, addr: usize, n: usize) -> i32;
    pub fn GetCurrentProcess() -> HANDLE;
    pub fn GetCurrentThreadId() -> u32;

    pub fn CreateFileW(name: *const u16, access: u32, share: u32, sec: *mut c_void, disp: u32, flags: u32, tpl: HANDLE) -> HANDLE;
    pub fn ReadFile(h: HANDLE, buf: *mut u8, n: u32, read: *mut u32, ov: *mut c_void) -> i32;
    pub fn WriteFile(h: HANDLE, buf: *const u8, n: u32, written: *mut u32, ov: *mut c_void) -> i32;
    pub fn GetFileSizeEx(h: HANDLE, size: *mut i64) -> i32;
    pub fn CloseHandle(h: HANDLE) -> i32;

    pub fn GetLocalTime(t: *mut SystemTime);
    pub fn HeapAlloc(heap: HANDLE, flags: u32, n: usize) -> *mut u8;
    pub fn HeapReAlloc(heap: HANDLE, flags: u32, p: *mut u8, n: usize) -> *mut u8;
    pub fn HeapFree(heap: HANDLE, flags: u32, p: *mut u8) -> i32;
    pub fn GetProcessHeap() -> HANDLE;
    pub fn AcquireSRWLockExclusive(lock: *mut usize);
    pub fn ReleaseSRWLockExclusive(lock: *mut usize);


    pub fn ExitProcess(code: u32) -> !;
}

#[link(name = "msvcrt", kind = "raw-dylib")]
unsafe extern "C" {
    /// `va` : pointeur sur les arguments variables rangés comme le veut la convention x64.
    pub fn _vsnprintf(buf: *mut u8, n: usize, fmt: *const u8, va: *const u64) -> i32;
}

#[link(name = "user32", kind = "raw-dylib")]
unsafe extern "system" {
    pub fn RegisterClassW(class: *const WndClass) -> u16;
    pub fn CreateWindowExW(ex: u32, class: *const u16, title: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: usize, menu: usize, inst: usize, param: *mut c_void) -> usize;
    pub fn DestroyWindow(w: usize) -> i32;
    pub fn DefWindowProcW(w: usize, msg: u32, wp: usize, lp: isize) -> isize;
}

#[repr(C)]
pub struct WndClass {
    pub style: u32,
    pub proc_: unsafe extern "system" fn(usize, u32, usize, isize) -> isize,
    pub cls_extra: i32,
    pub wnd_extra: i32,
    pub instance: usize,
    pub icon: usize,
    pub cursor: usize,
    pub background: usize,
    pub menu: *const u16,
    pub name: *const u16,
}

#[link(name = "d3d11", kind = "raw-dylib")]
unsafe extern "system" {
    pub fn D3D11CreateDeviceAndSwapChain(
        adapter: usize,
        driver: u32,
        software: usize,
        flags: u32,
        levels: *const u32,
        n_levels: u32,
        sdk: u32,
        desc: *const SwapChainDesc,
        swapchain: *mut usize,
        device: *mut usize,
        level: *mut u32,
        context: *mut usize,
    ) -> i32;
}

#[repr(C)]
#[derive(Default)]
pub struct SwapChainDesc {
    pub width: u32,
    pub height: u32,
    pub refresh_num: u32,
    pub refresh_den: u32,
    pub format: u32,
    pub scanline: u32,
    pub scaling: u32,
    pub sample_count: u32,
    pub sample_quality: u32,
    pub usage: u32,
    pub buffer_count: u32,
    pub window: usize,
    pub windowed: i32,
    pub swap_effect: u32,
    pub flags: u32,
}

/// Texte UTF-8 -> UTF-16 terminé par un zéro.
pub fn wide(s: &str) -> alloc::vec::Vec<u16> {
    let mut v: alloc::vec::Vec<u16> = s.encode_utf16().collect();
    v.push(0);
    v
}

/// UTF-16 (sans le zéro final) -> UTF-8.
pub fn narrow(w: &[u16]) -> alloc::string::String {
    char::decode_utf16(w.iter().copied()).map(|c| c.unwrap_or('\u{fffd}')).collect()
}

/// Appelle `GetModuleFileNameW` et renvoie le chemin (sans zéro final).
pub fn module_path(module: usize) -> alloc::vec::Vec<u16> {
    let mut buf = alloc::vec![0u16; 1024];
    let n = unsafe { GetModuleFileNameW(module, buf.as_mut_ptr(), buf.len() as u32) } as usize;
    buf.truncate(n.min(1024));
    buf
}

/// Vrai si `[adr, adr + n)` est en mémoire lisible.
pub fn readable(adr: usize, n: usize) -> bool {
    if adr == 0 {
        return false;
    }
    let mut info: MemoryInfo = unsafe { core::mem::zeroed() };
    if unsafe { VirtualQuery(adr, &mut info, core::mem::size_of::<MemoryInfo>()) } == 0 {
        return false;
    }
    info.state == MEM_COMMIT
        && info.protect & (PAGE_NOACCESS | PAGE_GUARD) == 0
        && adr + n <= info.base + info.region_size
}
