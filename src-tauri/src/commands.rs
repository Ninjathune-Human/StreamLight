//! Commandes exposées à la fenêtre : des appels directs à `AppHost` et `AppCore`, sans logique.
//! Les noms et les formes JSON sont ceux de `ui/src/main/api.ts` (contrat de la tâche 12a).
//!
//! Tauri convertit les clés camelCase de JavaScript en paramètres snake_case de Rust. Une erreur
//! `CommandError` rejette la promesse avec l'objet `{ code, message }`.

use std::sync::Arc;

use studio_app::{
    AppHost, ChannelDto, ChatPairingDto, CommandError, ConfigDto, DeviceCodeDto, LevelsDto, LoginPollDto, MicrophonesDto, PreviewDto,
    PreviewWindowDto, SceneDto, StatsDto, StatusDto, WebcamsDto,
};
use tauri::{Manager, State};

/// Étiquette de la fenêtre d'aperçu natif (la fenêtre principale s'appelle `main`).
pub const PREVIEW_LABEL: &str = "apercu-natif";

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

#[tauri::command]
async fn list_microphones(host: State<'_, Arc<AppHost>>) -> Result<MicrophonesDto, CommandError> {
    host.inner().list_microphones()
}

#[tauri::command]
async fn set_microphone(host: State<'_, Arc<AppHost>>, name: Option<String>) -> Result<(), CommandError> {
    host.inner().set_microphone(name)
}

#[tauri::command]
async fn set_muted(host: State<'_, Arc<AppHost>>, channel: ChannelDto, muted: bool) -> Result<(), CommandError> {
    host.inner().set_muted(channel, muted)
}

#[tauri::command]
async fn get_levels(host: State<'_, Arc<AppHost>>) -> Result<LevelsDto, CommandError> {
    host.inner().get_levels()
}

/// Géométrie de la fenêtre d'aperçu en pixels physiques (position extérieure, taille intérieure).
fn window_geometry<R: tauri::Runtime>(w: &tauri::WebviewWindow<R>) -> Option<PreviewWindowDto> {
    let p = w.outer_position().ok()?;
    let s = w.inner_size().ok()?;
    Some(PreviewWindowDto { x: p.x, y: p.y, width: s.width, height: s.height })
}

/// Vrai si le coin haut gauche de la fenêtre tombe sur un écran connu (sinon l'écran a été débranché).
fn on_a_screen<R: tauri::Runtime>(app: &tauri::AppHandle<R>, g: &PreviewWindowDto) -> bool {
    app.available_monitors().map(|ms| {
        ms.iter().any(|m| {
            let (p, s) = (m.position(), m.size());
            g.x >= p.x - 50 && g.y >= p.y - 50 && g.x < p.x + s.width as i32 - 50 && g.y < p.y + s.height as i32 - 50
        })
    }).unwrap_or(false)
}

/// Ouvre (ou ramène au premier plan) la fenêtre d'aperçu natif : une fenêtre de premier niveau dont le
/// contenu est dessiné par libobs directement depuis le GPU. Fermer cette fenêtre ne ferme jamais
/// l'application ni le direct. Journalisée étape par étape (`obs-leger.log`).
#[tauri::command]
async fn open_preview_window<R: tauri::Runtime>(
    host: State<'_, Arc<AppHost>>,
    app: tauri::AppHandle<R>,
) -> Result<(), CommandError> {
    use studio_engine::diag;
    let core = host.core()?;
    if let Some(w) = app.get_webview_window(PREVIEW_LABEL) {
        diag::info("fenêtre d'aperçu : déjà ouverte, mise au premier plan");
        let _ = w.show();
        let _ = w.set_focus();
        return Ok(());
    }
    diag::info("fenêtre d'aperçu : création");
    let w = tauri::WebviewWindowBuilder::new(&app, PREVIEW_LABEL, tauri::WebviewUrl::App("apercu.html".into()))
        .title("StreamLight : aperçu")
        .inner_size(960.0, 540.0)
        .min_inner_size(320.0, 180.0)
        .visible(false)
        .build()
        .map_err(|e| {
            diag::error(&format!("fenêtre d'aperçu : création refusée : {e}"));
            CommandError::new("apercu_natif", format!("La fenêtre d'aperçu n'a pas pu s'ouvrir : {e}"))
        })?;
    // Dernier écran et dernière taille (pixels physiques), seulement si l'écran existe encore.
    match core.preview_window_geometry().filter(|g| on_a_screen(&app, g)) {
        Some(g) => {
            diag::info(&format!("fenêtre d'aperçu : géométrie mémorisée {}x{} en ({}, {})", g.width, g.height, g.x, g.y));
            let _ = w.set_size(tauri::PhysicalSize::new(g.width, g.height));
            let _ = w.set_position(tauri::PhysicalPosition::new(g.x, g.y));
        }
        None => {
            diag::info("fenêtre d'aperçu : pas de géométrie utilisable, taille par défaut centrée");
            let _ = w.center();
        }
    }
    let attach = || -> Result<(), CommandError> {
        #[cfg(windows)]
        {
            let hwnd = w.hwnd().map_err(|e| CommandError::new("apercu_natif", format!("Fenêtre d'aperçu sans poignée : {e}")))?;
            let size = w.inner_size().map_err(|e| CommandError::new("apercu_natif", format!("Taille de la fenêtre d'aperçu illisible : {e}")))?;
            diag::info(&format!("fenêtre d'aperçu : poignée {:#x}, {}x{} px", hwnd.0 as isize, size.width, size.height));
            core.native_preview_attach(hwnd.0 as isize, size.width, size.height)
        }
        #[cfg(not(windows))]
        {
            Err(CommandError::new("apercu_natif", "L'aperçu natif n'existe que sous Windows."))
        }
    };
    if let Err(e) = attach() {
        diag::error("fenêtre d'aperçu : attache impossible, la fenêtre est refermée");
        let _ = w.destroy();
        return Err(e);
    }
    let _ = w.show();
    diag::info("fenêtre d'aperçu : affichée");
    Ok(())
}

/// Referme la fenêtre d'aperçu (sans effet si elle est fermée).
#[tauri::command]
async fn close_preview_window<R: tauri::Runtime>(app: tauri::AppHandle<R>) -> Result<(), CommandError> {
    if let Some(w) = app.get_webview_window(PREVIEW_LABEL) {
        let _ = w.close();
    }
    Ok(())
}

/// Événements des fenêtres liés à l'aperçu natif. Appelée par `on_window_event` (lib.rs).
/// - fenêtre d'aperçu : taille suivie en pixels physiques ; l'affichage libobs est retiré AVANT la
///   destruction de la fenêtre ; la géométrie est enregistrée à la fermeture ;
/// - fenêtre principale détruite : la fenêtre d'aperçu est refermée avec elle.
pub fn preview_window_event<R: tauri::Runtime>(window: &tauri::Window<R>, event: &tauri::WindowEvent, host: &AppHost) {
    use studio_engine::diag;
    use tauri::WindowEvent;
    if window.label() == "main" {
        if let WindowEvent::Destroyed = event {
            if let Some(w) = window.app_handle().get_webview_window(PREVIEW_LABEL) {
                let _ = w.close();
            }
        }
        return;
    }
    if window.label() != PREVIEW_LABEL {
        return;
    }
    let Ok(core) = host.core() else { return };
    let remember = |persist: bool| {
        if let (Ok(p), Ok(s)) = (window.outer_position(), window.inner_size()) {
            core.remember_preview_window(PreviewWindowDto { x: p.x, y: p.y, width: s.width, height: s.height }, persist);
        }
    };
    match event {
        WindowEvent::Resized(size) => {
            core.native_preview_resize(size.width, size.height);
            remember(false);
        }
        WindowEvent::ScaleFactorChanged { new_inner_size, .. } => {
            diag::info(&format!("fenêtre d'aperçu : changement d'échelle, {}x{} px", new_inner_size.width, new_inner_size.height));
            core.native_preview_resize(new_inner_size.width, new_inner_size.height);
        }
        WindowEvent::Moved(_) => remember(false),
        WindowEvent::CloseRequested { .. } => {
            diag::info("fenêtre d'aperçu : fermeture demandée");
            remember(true);
            core.native_preview_detach();
        }
        WindowEvent::Destroyed => {
            // Filet de sécurité : sans effet si l'affichage est déjà retiré.
            core.native_preview_detach();
            diag::info("fenêtre d'aperçu : détruite");
        }
        _ => {}
    }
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
        open_preview_window,
        close_preview_window,
        list_microphones,
        set_microphone,
        set_muted,
        get_levels,
    ])
}
