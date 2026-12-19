//! Enregistreur des raccourcis clavier globaux des scènes, au-dessus de `tauri-plugin-global-shortcut` : les
//! combinaisons arrivent déjà au format du plugin (`studio_core::shortcut`). Un appui suit le chemin d'une adresse
//! `streamlight://scene/<id>` : demande retenue par `AppHost`, puis événement `scene-demandee` vers l'interface.

use std::sync::Arc;

use studio_app::global_shortcuts::GlobalShortcuts;
use studio_app::AppHost;
use studio_core::shortcut::Registration;
use tauri::{AppHandle, Emitter, Manager, Runtime};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

pub struct PluginShortcuts<R: Runtime> {
    app: AppHandle<R>,
}

impl<R: Runtime> PluginShortcuts<R> {
    pub fn new(app: AppHandle<R>) -> Self {
        Self { app }
    }
}

impl<R: Runtime> GlobalShortcuts for PluginShortcuts<R> {
    fn replace_all(&self, entries: &[Registration]) -> Vec<String> {
        let shortcuts = self.app.global_shortcut();
        if let Err(e) = shortcuts.unregister_all() {
            studio_engine::diag::warn(&format!("raccourcis : retrait des raccourcis globaux impossible ({e})"));
        }
        let mut refused = Vec::new();
        for entry in entries {
            let scene_id = entry.scene_id.clone();
            let registered = shortcuts.on_shortcut(entry.plugin.as_str(), move |app, _shortcut, event| {
                let Some(host) = app.try_state::<Arc<AppHost>>() else { return };
                if host.scene_shortcut_event(&scene_id, event.state == ShortcutState::Pressed) {
                    let _ = app.emit(crate::SCENE_REQUEST_EVENT, ());
                }
            });
            if let Err(e) = registered {
                studio_engine::diag::warn(&format!("raccourcis : « {} » non enregistré ({e})", entry.plugin));
                refused.push(entry.scene_id.clone());
            }
        }
        refused
    }
}
