//! Donne son icône au .exe sous Windows (explorateur, barre des tâches épinglée).

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let result = winresource::WindowsResource::new().set_icon("assets/icon.ico").compile();
        if let Err(error) = result {
            println!("cargo:warning=icône non intégrée au .exe : {error}");
        }
    }
}
