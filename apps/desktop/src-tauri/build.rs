fn main() {
    #[cfg(windows)]
    if std::env::var_os("RC").is_none() {
        let kits = std::path::Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
        if let Ok(entries) = std::fs::read_dir(kits) {
            let mut candidates: Vec<_> = entries
                .flatten()
                .map(|e| e.path().join("x64").join("rc.exe"))
                .filter(|p| p.is_file())
                .collect();
            candidates.sort();
            if let Some(latest) = candidates.last() {
                std::env::set_var("RC", latest);
            }
        }
    }
    tauri_build::build();
}
