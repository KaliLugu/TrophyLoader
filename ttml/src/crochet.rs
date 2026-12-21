//! Crochets partagés : en ligne (saut de 5 octets vers un relais proche) et par entrée de vtable.
//!
//! Plusieurs crochets sur une même cible forment une chaîne, appelée dans l'ordre d'installation
//! (donc l'ordre de priorité des mods) : l'entrée mène au premier remplacement, le `*origine` de
//! chacun au suivant, celui du dernier au code d'origine. Retirer un maillon refait les liens.
//!
//! Le code déplacé par un crochet en ligne est décodé par un petit décodeur de longueur x64 qui
//! connaît les instructions courantes d'un prologue ; une instruction inconnue fait refuser le
//! crochet (code d'erreur) au lieu de risquer un plantage.

use alloc::{boxed::Box, vec::Vec};
use core::ffi::c_void;

use crate::win::*;

pub const OK: i32 = 0;
pub const ERR_ARGS: i32 = 1;
pub const ERR_DECODE: i32 = 2;
pub const ERR_MEMORY: i32 = 3;
pub const ERR_MODULE: i32 = 4;

enum Entry {
    /// Relais `jmp [rip+0]` + adresse : changer l'adresse redirige la cible.
    Inline { target: usize, relay_slot: usize, trampoline: usize },
    /// Case de la vtable, et sa valeur d'origine.
    Vtable { slot: usize, original: usize },
}

struct Link {
    owner: usize,
    replacement: usize,
    origin: *mut *mut c_void,
}

struct Chain {
    entry: Entry,
    links: Vec<Link>,
}

static mut CHAINS: Vec<Box<Chain>> = Vec::new();
static mut LOCK: usize = 0;

struct Guard;
impl Guard {
    fn new() -> Self {
        unsafe { AcquireSRWLockExclusive(&raw mut LOCK) };
        Guard
    }
}
impl Drop for Guard {
    fn drop(&mut self) {
        unsafe { ReleaseSRWLockExclusive(&raw mut LOCK) };
    }
}

unsafe fn write_ptr(slot: usize, value: usize) -> bool {
    let mut old = 0u32;
    if unsafe { VirtualProtect(slot, 8, PAGE_EXECUTE_READWRITE, &mut old) } == 0 {
        return false;
    }
    unsafe {
        core::ptr::write_volatile(slot as *mut usize, value);
        VirtualProtect(slot, 8, old, &mut old);
    }
    true
}

impl Chain {
    fn original(&self) -> usize {
        match self.entry {
            Entry::Inline { trampoline, .. } => trampoline,
            Entry::Vtable { original, .. } => original,
        }
    }

    /// Refait les liens, du dernier maillon vers l'entrée : un appel en cours ne voit jamais de trou.
    unsafe fn relink(&self) {
        let mut next = self.original();
        for link in self.links.iter().rev() {
            unsafe { core::ptr::write_volatile(link.origin, next as *mut c_void) };
            next = link.replacement;
        }
        match self.entry {
            Entry::Inline { relay_slot, .. } => unsafe { core::ptr::write_volatile(relay_slot as *mut usize, next) },
            Entry::Vtable { slot, .. } => unsafe {
                write_ptr(slot, next);
            },
        }
    }
}

// ---------------------------------------------------------------- mémoire proche

/// Blocs exécutables à moins de 2 Go de leur cible, découpés au fur et à mesure.
struct Block {
    base: usize,
    used: usize,
}
const BLOCK: usize = 0x10000;
static mut BLOCKS: Vec<Block> = Vec::new();

fn near(a: usize, b: usize) -> bool {
    a.abs_diff(b) < 0x7000_0000
}

/// `n` octets exécutables (RWX) à portée d'un rel32 de `target`.
unsafe fn alloc_near(target: usize, n: usize) -> usize {
    let n = (n + 15) & !15;
    unsafe {
        for b in BLOCKS.iter_mut() {
            if near(b.base, target) && near(b.base + BLOCK, target) && b.used + n <= BLOCK {
                let p = b.base + b.used;
                b.used += n;
                return p;
            }
        }
        // cherche une zone libre en descendant puis en montant depuis la cible
        let gran = 0x10000usize;
        let start = target & !(gran - 1);
        for dir in [-1isize, 1] {
            let mut adr = start;
            for _ in 0..0x7000 {
                adr = if dir < 0 { adr.wrapping_sub(gran) } else { adr + gran };
                if adr == 0 || !near(adr, target) {
                    break;
                }
                let mut info: MemoryInfo = core::mem::zeroed();
                if VirtualQuery(adr, &mut info, core::mem::size_of::<MemoryInfo>()) == 0 {
                    continue;
                }
                if info.state != MEM_FREE {
                    continue;
                }
                let p = VirtualAlloc(adr, BLOCK, MEM_RESERVE | MEM_COMMIT, PAGE_EXECUTE_READWRITE);
                if p != 0 && near(p, target) {
                    BLOCKS.push(Block { base: p, used: n });
                    return p;
                }
            }
        }
    }
    0
}

// ---------------------------------------------------------------- décodeur de longueur

/// Une instruction décodée : longueur, et ce qu'il faut corriger si on la déplace.
struct Insn {
    len: usize,
    /// Position d'un déplacement rip-relatif (disp32) ou d'un rel32 de saut/appel.
    rel32_at: Option<usize>,
    /// Fin de flot (ret, jmp) : rien après n'appartient forcément à la fonction.
    ends: bool,
}

fn modrm_len(code: &[u8], at: usize, rip_rel: &mut Option<usize>) -> Option<usize> {
    let m = *code.get(at)?;
    let (md, rm) = (m >> 6, m & 7);
    let mut len = 1;
    if md == 3 {
        return Some(len);
    }
    if rm == 4 {
        let sib = *code.get(at + 1)?;
        len += 1;
        if md == 0 && sib & 7 == 5 {
            len += 4;
        }
    } else if md == 0 && rm == 5 {
        *rip_rel = Some(at + 1);
        len += 4;
    }
    len += match md {
        1 => 1,
        2 => 4,
        _ => 0,
    };
    Some(len)
}

fn decode(code: &[u8]) -> Option<Insn> {
    let mut i = 0;
    let mut opsize16 = false;
    let mut rex_w = false;
    loop {
        match *code.get(i)? {
            0x66 => opsize16 = true,
            0x67 | 0xF2 | 0xF3 | 0x2E | 0x3E | 0x26 | 0x36 | 0x64 | 0x65 | 0xF0 => {}
            _ => break,
        }
        i += 1;
    }
    if let 0x40..=0x4F = code[i] {
        rex_w = code[i] & 8 != 0;
        i += 1;
    }
    let op = *code.get(i)?;
    i += 1;
    let imm_z = if opsize16 { 2 } else { 4 };
    let mut rip = None;
    let mut ends = false;
    let mut rel = None;
    let modrm = |i: &mut usize, rip: &mut Option<usize>| -> Option<()> {
        *i += modrm_len(code, *i, rip)?;
        Some(())
    };
    match op {
        0x50..=0x5F | 0x90..=0x99 | 0x9C | 0x9D => {}
        0xC3 => ends = true,
        0x00..=0x03 | 0x08..=0x0B | 0x10..=0x13 | 0x18..=0x1B | 0x20..=0x23 | 0x28..=0x2B | 0x30..=0x33
        | 0x38..=0x3B | 0x63 | 0x84..=0x8B | 0x8D | 0x8F | 0xD0..=0xD3 | 0xFE => modrm(&mut i, &mut rip)?,
        0x04 | 0x0C | 0x14 | 0x1C | 0x24 | 0x2C | 0x34 | 0x3C | 0x6A | 0xA8 | 0xB0..=0xB7 => i += 1,
        0x05 | 0x0D | 0x15 | 0x1D | 0x25 | 0x2D | 0x35 | 0x3D | 0x68 | 0xA9 => i += imm_z,
        0xB8..=0xBF => i += if rex_w { 8 } else { imm_z },
        0x69 | 0x81 | 0xC7 => {
            modrm(&mut i, &mut rip)?;
            i += imm_z;
        }
        0x6B | 0x80 | 0x83 | 0xC0 | 0xC1 | 0xC6 => {
            modrm(&mut i, &mut rip)?;
            i += 1;
        }
        0xF6 | 0xF7 => {
            let reg = (*code.get(i)? >> 3) & 7;
            modrm(&mut i, &mut rip)?;
            if reg < 2 {
                i += if op == 0xF6 { 1 } else { imm_z };
            }
        }
        0xFF => {
            let reg = (*code.get(i)? >> 3) & 7;
            modrm(&mut i, &mut rip)?;
            ends = reg == 4 || reg == 5;
        }
        0xE8 | 0xE9 => {
            rel = Some(i);
            i += 4;
            ends = op == 0xE9;
        }
        0x0F => {
            let op2 = *code.get(i)?;
            i += 1;
            match op2 {
                0x80..=0x8F => {
                    rel = Some(i);
                    i += 4;
                }
                0x38 => {
                    i += 1;
                    modrm(&mut i, &mut rip)?;
                }
                0x3A => {
                    i += 1;
                    modrm(&mut i, &mut rip)?;
                    i += 1;
                }
                0x70..=0x73 | 0xC2 | 0xC4..=0xC6 | 0xBA => {
                    modrm(&mut i, &mut rip)?;
                    i += 1;
                }
                0x10..=0x17 | 0x1F | 0x28..=0x2F | 0x40..=0x4F | 0x51..=0x6F | 0x74..=0x76 | 0x7E | 0x7F
                | 0x90..=0x9F | 0xA3 | 0xAB | 0xAF | 0xB6 | 0xB7 | 0xBE | 0xBF | 0xB3 | 0xBB | 0xBC | 0xBD
                | 0xD0..=0xFE => modrm(&mut i, &mut rip)?,
                _ => return None,
            }
        }
        _ => return None,
    }
    Some(Insn { len: i, rel32_at: rel.or(rip), ends })
}

/// Copie les instructions qui couvrent au moins 5 octets de `target` vers `dst`, en corrigeant les
/// adresses relatives. Renvoie (octets lus, octets écrits).
unsafe fn relocate(target: usize, dst: usize) -> Option<(usize, usize)> {
    let code = unsafe { core::slice::from_raw_parts(target as *const u8, 32) };
    let mut read = 0;
    while read < 5 {
        let insn = decode(&code[read..])?;
        if insn.ends && read + insn.len < 5 {
            return None; // fonction trop courte
        }
        let out = unsafe { core::slice::from_raw_parts_mut((dst + read) as *mut u8, insn.len) };
        out.copy_from_slice(&code[read..read + insn.len]);
        if let Some(at) = insn.rel32_at {
            let disp = i32::from_le_bytes(code[read + at..read + at + 4].try_into().ok()?) as i64;
            let old_next = (target + read + insn.len) as i64;
            let new_next = (dst + read + insn.len) as i64;
            let fixed = disp + old_next - new_next;
            let fixed = i32::try_from(fixed).ok()?;
            out[at..at + 4].copy_from_slice(&fixed.to_le_bytes());
        }
        read += insn.len;
    }
    Some((read, read))
}

fn abs_jump(at: usize, to: usize) {
    let p = at as *mut u8;
    unsafe {
        // jmp qword ptr [rip+0] ; adresse
        core::ptr::copy_nonoverlapping([0xFFu8, 0x25, 0, 0, 0, 0].as_ptr(), p, 6);
        core::ptr::write_unaligned(p.add(6) as *mut usize, to);
    }
}

// ---------------------------------------------------------------- module d'une adresse

/// Nom de fichier (minuscules) du module qui contient `adr`, ou `None` hors de tout module.
pub fn module_of(adr: usize) -> Option<alloc::string::String> {
    let mut m = 0usize;
    // FROM_ADDRESS | UNCHANGED_REFCOUNT
    if unsafe { GetModuleHandleExW(6, adr as *const u16, &mut m) } == 0 || m == 0 {
        return None;
    }
    let path = module_path(m);
    let name = path.rsplit(|&c| c == b'\\' as u16 || c == b'/' as u16).next().unwrap_or(&path);
    Some(narrow(name).to_lowercase())
}

// ---------------------------------------------------------------- API

fn find(pred: impl Fn(&Entry) -> bool) -> Option<&'static mut Chain> {
    unsafe { CHAINS.iter_mut().find(|c| pred(&c.entry)).map(|b| &mut **b) }
}

/// Crochet en ligne sur `target`.
pub unsafe fn inline(owner: usize, target: usize, replacement: usize, origin: *mut *mut c_void) -> i32 {
    if target == 0 || replacement == 0 || origin.is_null() {
        return ERR_ARGS;
    }
    let _g = Guard::new();
    if let Some(chain) = find(|e| matches!(e, Entry::Inline { target: t, .. } if *t == target)) {
        chain.links.push(Link { owner, replacement, origin });
        unsafe { chain.relink() };
        return OK;
    }
    if !readable(target, 32) {
        return ERR_ARGS;
    }
    // trampoline (au plus 32 + 14 octets) puis relais (14 octets)
    let tramp = unsafe { alloc_near(target, 64) };
    let relay = unsafe { alloc_near(target, 16) };
    if tramp == 0 || relay == 0 {
        return ERR_MEMORY;
    }
    let Some((stolen, written)) = (unsafe { relocate(target, tramp) }) else {
        return ERR_DECODE;
    };
    abs_jump(tramp + written, target + stolen);
    abs_jump(relay, tramp);
    let relay_slot = relay + 6;

    let chain = Box::new(Chain {
        entry: Entry::Inline { target, relay_slot, trampoline: tramp },
        links: alloc::vec![Link { owner, replacement, origin }],
    });
    unsafe { chain.relink() };

    let mut old = 0u32;
    unsafe {
        if VirtualProtect(target, stolen, PAGE_EXECUTE_READWRITE, &mut old) == 0 {
            return ERR_MEMORY;
        }
        let p = target as *mut u8;
        let rel = (relay as i64 - (target as i64 + 5)) as i32;
        for k in 5..stolen {
            *p.add(k) = 0x90;
        }
        core::ptr::write_unaligned(p.add(1) as *mut i32, rel);
        core::ptr::write_volatile(p, 0xE9);
        VirtualProtect(target, stolen, old, &mut old);
        FlushInstructionCache(GetCurrentProcess(), target, stolen);
        CHAINS.push(chain);
    }
    OK
}

/// Crochet sur l'entrée `index` de `vtable`.
pub unsafe fn vtable(owner: usize, vtable: *mut *mut c_void, index: u32, replacement: usize, origin: *mut *mut c_void) -> i32 {
    if vtable.is_null() || replacement == 0 || origin.is_null() {
        return ERR_ARGS;
    }
    let slot = unsafe { vtable.add(index as usize) } as usize;
    if !readable(slot, 8) {
        return ERR_ARGS;
    }
    let _g = Guard::new();
    if let Some(chain) = find(|e| matches!(e, Entry::Vtable { slot: s, .. } if *s == slot)) {
        chain.links.push(Link { owner, replacement, origin });
        unsafe { chain.relink() };
        return OK;
    }
    let original = unsafe { core::ptr::read_volatile(slot as *const usize) };
    let chain = Box::new(Chain { entry: Entry::Vtable { slot, original }, links: alloc::vec![Link { owner, replacement, origin }] });
    unsafe {
        chain.relink();
        if core::ptr::read_volatile(slot as *const usize) != replacement {
            return ERR_MEMORY;
        }
        CHAINS.push(chain);
    }
    OK
}

/// Retire tous les crochets posés par `owner`.
pub unsafe fn remove_owner(owner: usize) {
    let _g = Guard::new();
    unsafe {
        for chain in CHAINS.iter_mut() {
            let before = chain.links.len();
            chain.links.retain(|l| l.owner != owner);
            if chain.links.len() != before {
                chain.relink();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prologue_update() {
        // GameStateManager::Update (build 675b5155-1e78000)
        let code = [0x48, 0x89, 0x5c, 0x24, 0x08, 0x48, 0x89, 0x6c, 0x24, 0x10, 0x57, 0x41, 0x56, 0, 0, 0];
        assert_eq!(decode(&code).unwrap().len, 5);
        assert_eq!(decode(&code[10..]).unwrap().len, 1);
        assert_eq!(decode(&code[11..]).unwrap().len, 2);
    }
}
