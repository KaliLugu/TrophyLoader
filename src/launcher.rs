//! L'entrée de Trophy Loader dans le menu des applications (Linux) ou le menu Démarrer
//! (Windows).

#[cfg_attr(windows, path = "launcher/windows.rs")]
#[cfg_attr(not(windows), path = "launcher/linux.rs")]
mod system;

use crate::self_update;
use system::Target;

pub struct Launcher {
    /// `None` : rien à proposer sur ce système.
    target: Option<Target>,
    installed: bool,
    pub error: Option<String>,
}

impl Launcher {
    /// À appeler après `SelfUpdater::start`, qui retient le chemin de l'exécutable.
    pub fn new() -> Self {
        let target = self_update::exe().ok().and_then(|exe| Target::new(exe));
        let installed = target.as_ref().is_some_and(Target::installed);
        Self { target, installed, error: None }
    }

    pub fn available(&self) -> bool {
        self.target.is_some()
    }

    /// L'entrée existe et lance cet exécutable.
    pub fn installed(&self) -> bool {
        self.installed
    }

    pub fn set(&mut self, on: bool) {
        let Some(target) = &self.target else { return };
        let result = if on { target.install() } else { target.remove() };
        self.error = result.err().map(|e| e.to_string());
        self.installed = target.installed();
    }
}
