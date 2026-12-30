//! Compile the bundled icon set (resources/hylki.gresource.xml) into a
//! `.gresource` blob that is embedded in the binary and registered at startup
//! (see `main.rs`). The icons are named plainly, so the user's icon theme draws
//! those it has; the bundle supplies Hylki's own and any a theme lacks, so none
//! goes missing on any distribution (#260).

fn main() {
    println!("cargo:rerun-if-changed=resources/hylki.gresource.xml");
    println!("cargo:rerun-if-changed=resources/icons");
    glib_build_tools::compile_resources(
        &["resources"],
        "resources/hylki.gresource.xml",
        "hylki.gresource",
    );
    // The bundled sender logos (data/logos/, listed by tools/fetch-logos.py).
    println!("cargo:rerun-if-changed=resources/logos.gresource.xml");
    println!("cargo:rerun-if-changed=data/logos");
    glib_build_tools::compile_resources(
        &["resources"],
        "resources/logos.gresource.xml",
        "logos.gresource",
    );
    // The built-in new-mail sounds (data/sounds/).
    println!("cargo:rerun-if-changed=resources/sounds.gresource.xml");
    println!("cargo:rerun-if-changed=data/sounds");
    glib_build_tools::compile_resources(
        &["resources"],
        "resources/sounds.gresource.xml",
        "sounds.gresource",
    );
    // What Holo Mode's scenes are built by, for those kept on disk to be told
    // from what another version made (src/ui/holo/live/kept.rs).
    let mut sources = vec![std::path::PathBuf::from("src/ui/holo/live.rs")];
    let mut folders = vec![std::path::PathBuf::from("src/ui/holo/live")];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).expect("the scenes").flatten() {
            let path = entry.path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") {
                sources.push(path);
            }
        }
    }
    sources.sort();
    println!("cargo:rerun-if-changed=src/ui/holo/live.rs");
    println!("cargo:rerun-if-changed=src/ui/holo/live");
    // FNV-1a. How numbers lie in memory is part of it.
    let mut key = 0xcbf2_9ce4_8422_2325_u64;
    let target = std::env::var("TARGET").unwrap_or_default().into_bytes();
    for bytes in sources.iter().map(|path| std::fs::read(path).expect("a scene")).chain([target]) {
        for byte in bytes {
            key = (key ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
        }
    }
    println!("cargo:rustc-env=HYLKI_SCENES={key:016x}");
}
