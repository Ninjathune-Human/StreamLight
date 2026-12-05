//! Commandes exposées à la fenêtre : des appels directs à `AppHost` et `AppCore`, sans logique.
//! Les noms et les formes JSON sont ceux de `ui/src/main/api.ts` (contrat de la tâche 12a).
//!
//! Tauri convertit les clés camelCase de JavaScript en paramètres snake_case de Rust. Une erreur
//! `CommandError` rejette la promesse avec l'objet `{ code, message }`.

use std::sync::Arc;

use studio_app::{
    AppHost, ChannelDto, ChatPairingDto, CommandError, ConfigDto, DeviceCodeDto, LoginPollDto, PreviewDto,
    SceneDto, StatsDto, StatusDto, WebcamsDto,
};
use tauri::State;

#[tauri::command]
async fn list_scenes(host: State<'_, Arc<AppHost>>) -> Result<Vec<SceneDto>, CommandError> {
    Ok(host.core()?.list_scenes())
}

#[tauri::command]
async fn apply_scene(host: State<'_, Arc<AppHost>>, name: String) -> Result<(), CommandError> {
    host.core()?.apply_scene(&name)
}

#[tauri::command]
async fn save_scene(host: State<'_, Arc<AppHost>>, scene: SceneDto) -> Result<(), CommandError> {
    host.core()?.save_scene(scene)
}

#[tauri::command]
async fn get_volume(host: State<'_, Arc<AppHost>>, channel: ChannelDto) -> Result<f32, CommandError> {
    Ok(host.core()?.get_volume(channel))
}

#[tauri::command]
async fn set_volume(host: State<'_, Arc<AppHost>>, channel: ChannelDto, v: f32) -> Result<(), CommandError> {
    host.core()?.set_volume(channel, v);
    Ok(())
}

#[tauri::command]
async fn start_stream(host: State<'_, Arc<AppHost>>) -> Result<(), CommandError> {
    host.core()?.start_stream().await
}

#[tauri::command]
async fn stop_stream(host: State<'_, Arc<AppHost>>) -> Result<(), CommandError> {
    host.core()?.stop_stream();
    Ok(())
}

/// Fermeture confirmée pendant le direct : arrête la diffusion puis quitte l'application.
/// Générique sur le moteur d'exécution pour que `install` serve aussi aux tests (exécution simulée).
#[tauri::command]
async fn quit_after_stop<R: tauri::Runtime>(
    host: State<'_, Arc<AppHost>>,
    app: tauri::AppHandle<R>,
) -> Result<(), CommandError> {
    if let Ok(core) = host.core() {
        core.stop_stream();
    }
    app.exit(0);
    Ok(())
}

#[tauri::command]
async fn get_stats(host: State<'_, Arc<AppHost>>) -> Result<StatsDto, CommandError> {
    Ok(host.core()?.get_stats())
}

#[tauri::command]
async fn get_status(host: State<'_, Arc<AppHost>>) -> Result<StatusDto, CommandError> {
    host.get_status().await
}

#[tauri::command]
async fn login_start(host: State<'_, Arc<AppHost>>) -> Result<DeviceCodeDto, CommandError> {
    host.core()?.login_start().await
}

#[tauri::command]
async fn login_poll(host: State<'_, Arc<AppHost>>) -> Result<LoginPollDto, CommandError> {
    host.login_poll().await
}

#[tauri::command]
async fn chat_pairing(host: State<'_, Arc<AppHost>>) -> Result<ChatPairingDto, CommandError> {
    host.chat_pairing().await
}

#[tauri::command]
async fn get_config(host: State<'_, Arc<AppHost>>) -> Result<ConfigDto, CommandError> {
    Ok(host.get_config())
}

#[tauri::command]
async fn set_config(
    host: State<'_, Arc<AppHost>>,
    client_id: String,
    channel_login: String,
) -> Result<(), CommandError> {
    host.inner().set_config(client_id, channel_login).await
}

#[tauri::command]
async fn update_config(
    host: State<'_, Arc<AppHost>>,
    client_id: String,
    channel_login: String,
) -> Result<bool, CommandError> {
    host.inner().update_config(client_id, channel_login).await
}

#[tauri::command]
async fn get_preview(host: State<'_, Arc<AppHost>>, item: usize, reset: bool) -> Result<PreviewDto, CommandError> {
    host.inner().get_preview(item, reset)
}

#[tauri::command]
async fn list_webcams(host: State<'_, Arc<AppHost>>) -> Result<WebcamsDto, CommandError> {
    host.inner().list_webcams()
}

#[tauri::command]
async fn set_webcam(host: State<'_, Arc<AppHost>>, name: Option<String>) -> Result<(), CommandError> {
    host.inner().set_webcam(name)
}

/// Branche l'état et les commandes sur un constructeur Tauri (réel ou simulé pour les tests).
/// Un seul appel à `invoke_handler` : les suivants remplaceraient celui-ci.
pub fn install<R: tauri::Runtime>(builder: tauri::Builder<R>, host: Arc<AppHost>) -> tauri::Builder<R> {
    builder.manage(host).invoke_handler(tauri::generate_handler![
        list_scenes,
        apply_scene,
        save_scene,
        get_volume,
        set_volume,
        start_stream,
        stop_stream,
        quit_after_stop,
        get_stats,
        get_status,
        login_start,
        login_poll,
        chat_pairing,
        get_config,
        set_config,
        update_config,
        get_preview,
        list_webcams,
        set_webcam,
    ])
}
