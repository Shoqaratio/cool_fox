//! DIAG-TEMP (étape 2) : traduit les conteneurs listés dans `VICTORY_WHY_FILES`
//! (chemins séparés par `;`, nom de fichier = hash) et affiche le résultat.
//! Lancer : `cargo test -p victory-shader --test why_container -- --ignored --nocapture`

#[test]
#[ignore]
fn translate_listed_containers() {
    // comme le jeu sur l'hôte NVIDIA (journal : « host wave lanes min=32 max=32 »)
    victory_shader::emit::set_host_max_wave(32);
    victory_shader::emit::set_host_rdna(false);
    let files = std::env::var("VICTORY_WHY_FILES").unwrap_or_default();
    for path in files.split(';').map(str::trim).filter(|s| !s.is_empty()) {
 let bytes = std::fs::read(path).expect(path);
        let name = std::path::Path::new(path).file_name().unwrap().to_string_lossy().into_owned();
 let hash: String = name.chars().take(16).collect();
        let r = victory_shader::emit::with_shader(&hash, || victory_shader::emit::translate(&bytes));
        match r {
            Ok(_) => eprintln!("{hash}: OK"),
            Err(e) => eprintln!("{hash}: ERR {e:?}"),
        }
    }
}
