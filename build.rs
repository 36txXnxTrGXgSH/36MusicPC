//! Icône et informations de version de l'exécutable Windows.
fn main() {
    println!("cargo:rerun-if-changed=assets/icone.ico");
    let mut r = winresource::WindowsResource::new();
    r.set_icon("assets/icone.ico").set("ProductName", "36MusicPC").set("FileDescription", "36MusicPC");
    if let Err(e) = r.compile() {
        println!("cargo:warning=icône non ajoutée : {e}");
    }
}
