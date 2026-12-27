//! Garde-fou : aucune bibliothèque réseau dans l'exécutable livré.

use std::process::Command;

const FORBIDDEN: [&str; 17] = [
    "tokio",
    "axum",
    "hyper",
    "reqwest",
    "ureq",
    "curl",
    "isahc",
    "surf",
    "warp",
    "actix-web",
    "mdns-sd",
    "zeroconf",
    "tungstenite",
    "quinn",
    "rustls",
    "native-tls",
    "openssl",
];

#[test]
fn no_network_crate_in_the_dependency_tree() {
    let out = Command::new(env!("CARGO"))
        .args(["tree", "--offline", "-e", "normal", "--prefix", "none", "--format", "{p}"])
        .args(["--target", "x86_64-pc-windows-msvc"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let text = String::from_utf8_lossy(&out.stdout);
    let names: Vec<&str> = text.lines().filter_map(|l| l.split_whitespace().next()).collect();
    assert!(names.len() > 100, "arbre incomplet");
    for bad in FORBIDDEN {
        assert!(!names.contains(&bad), "dépendance réseau : {bad}");
    }
}
