fn main() {
    // Keep both remote commands under the app ACL. Native plugin methods stay private.
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&["trava_biometrica", "salvar_arquivo", "mobile_draft"]),
    ))
    .expect("tauri-build failed");
}
