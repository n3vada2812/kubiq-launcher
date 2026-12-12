fn main() {
    // CurseForge API key: from the environment (CI secret) or the git-ignored file
    // src-tauri/.keys/curseforge.key. Never in the repo. Without it the CurseForge source is
    // simply switched off in the app.
    println!("cargo:rerun-if-changed=.keys/curseforge.key");
    println!("cargo:rerun-if-env-changed=KUBIQ_CURSEFORGE_KEY");
    let key = std::env::var("KUBIQ_CURSEFORGE_KEY")
        .ok()
        .or_else(|| std::fs::read_to_string(".keys/curseforge.key").ok())
        .map(|k| k.trim().to_string())
        .filter(|k| !k.is_empty() && !k.contains(['\n', '\r', '"']));
    if let Some(key) = key {
        println!("cargo:rustc-env=KUBIQ_CURSEFORGE_KEY={key}");
    }
    tauri_build::build()
}
