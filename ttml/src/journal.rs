//! Le journal du modloader : `ttml/ttml.log` à côté de dinput8.dll (à défaut, `%TEMP%\ttml.log`),
//! vidé à chaque lancement. Une ligne : heure, `[id du mod]` ou `[ttml]`, message.

use core::fmt::{self, Write};

use crate::win::*;

static mut FILE: HANDLE = INVALID;
static mut LOCK: usize = 0;

/// Ouvre le journal ; `dir` est le dossier `ttml` (UTF-16 sans zéro final).
pub fn open(dir: &[u16]) {
    let mut path = dir.to_vec();
    path.extend("\\ttml.log".encode_utf16());
    path.push(0);
    let create = |p: &[u16]| unsafe {
        // GENERIC_WRITE, partage lecture + écriture, CREATE_ALWAYS
        CreateFileW(p.as_ptr(), 0x4000_0000, 3, core::ptr::null_mut(), 2, 0x80, 0)
    };
    let mut h = create(&path);
    if h == INVALID {
        let mut tmp = alloc::vec![0u16; 300];
        let n = unsafe { GetTempPathW(260, tmp.as_mut_ptr()) } as usize;
        if n > 0 && n < 260 {
            tmp.truncate(n);
            tmp.extend("ttml.log".encode_utf16());
            tmp.push(0);
            h = create(&tmp);
        }
    }
    unsafe { FILE = h };
}

/// Tampon de taille fixe pour `core::fmt` : ce qui dépasse est coupé.
pub struct Line {
    buf: [u8; 1100],
    len: usize,
}

impl Line {
    pub fn new() -> Self {
        Self { buf: [0; 1100], len: 0 }
    }
    pub fn push(&mut self, bytes: &[u8]) {
        let room = 1024usize.saturating_sub(self.len);
        let n = bytes.len().min(room);
        self.buf[self.len..self.len + n].copy_from_slice(&bytes[..n]);
        self.len += n;
    }
}

impl Write for Line {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.push(s.as_bytes());
        Ok(())
    }
}

/// Écrit une ligne : `who` est l'id du mod, ou `ttml`.
pub fn write(who: &str, msg: &[u8]) {
    unsafe {
        let mut t: SystemTime = core::mem::zeroed();
        GetLocalTime(&mut t);
        let mut line = Line::new();
        let _ = write!(line, "{:02}:{:02}:{:02}.{:03} [{}] ", t.hour, t.minute, t.second, t.ms, who);
        line.push(msg);
        let mut end = line.len;
        while end > 0 && matches!(line.buf[end - 1], b'\n' | b'\r') {
            end -= 1;
        }
        line.len = end;
        line.buf[line.len] = b'\r';
        line.buf[line.len + 1] = b'\n';
        line.len += 2;
        if FILE == INVALID {
            return;
        }
        AcquireSRWLockExclusive(&raw mut LOCK);
        let mut written = 0u32;
        WriteFile(FILE, line.buf.as_ptr(), line.len as u32, &mut written, core::ptr::null_mut());
        ReleaseSRWLockExclusive(&raw mut LOCK);
    }
}

/// Ligne du modloader lui-même.
pub fn log(args: fmt::Arguments) {
    let mut line = Line::new();
    let _ = line.write_fmt(args);
    write("ttml", &line.buf[..line.len]);
}

#[macro_export]
macro_rules! log {
    ($($t:tt)*) => { $crate::journal::log(format_args!($($t)*)) };
}
