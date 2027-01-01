//! Commandes exposées à la fenêtre : des appels directs à `AppHost` et `AppCore`, sans logique.
//! Les noms et les formes JSON sont ceux de `ui/src/main/api.ts` (contrat de la tâche 12a).
//!
//! Tauri convertit les clés camelCase de JavaScript en paramètres snake_case de Rust. Une erreur
//! `CommandError` rejette la promesse avec l'objet `{ code, message }`.

use std::sync::Arc;

use studio_app::{
    AppHost, ChannelDto, ChatPairingDto, CommandError, ConfigDto, DeviceCodeDto, LevelsDto, LoginPollDto, MicrophonesDto, ProfilesDto, CategoryDto, VoiceOutputsDto,
    ChatLayerFullDto, PauseMuteDto, PreviewWindowDto, StatsDto, StyledSceneDto, EtatDto, SubAlertDto, ThemeDto, UpdateDto, WebcamsDto,
};
use tauri::{Manager, State};

/// Étiquette de la fenêtre d'aperçu natif (la fenêtre principale s'appelle `main`).
pub const PREVIEW_LABEL: &str = "apercu-natif";

#[tauri::command]
async fn list_scenes(host: State<'_, Arc<AppHost>>) -> Result<Vec<StyledSceneDto>, CommandError> {
    Ok(host.core()?.list_scenes_styled())
}

#[tauri::command]
async fn apply_scene(host: State<'_, Arc<AppHost>>, name: String) -> Result<(), CommandError> {
    host.core()?.apply_scene(&name)
}

#[tauri::command]
async fn save_scene(host: State<'_, Arc<AppHost>>, scene: StyledSceneDto) -> Result<(), CommandError> {
    host.core()?.save_scene_styled(scene)
}

#[tauri::command]
async fn delete_scene(host: State<'_, Arc<AppHost>>, name: String) -> Result<(), CommandError> {
    host.core()?.delete_scene(&name)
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
        // L'affichage libobs enfant disparaît avant la fenêtre qui le porte.
        core.native_preview_detach();
    }
    app.exit(0);
    Ok(())
}

#[tauri::command]
async fn get_stats(host: State<'_, Arc<AppHost>>) -> Result<StatsDto, CommandError> {
    Ok(host.core()?.get_stats())
}

#[tauri::command]
async fn get_status(host: State<'_, Arc<AppHost>>) -> Result<EtatDto, CommandError> {
    host.get_etat().await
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

/// Rectangle du cadre « Résultat » tel que la page le mesure : pixels physiques, relatifs à la zone
/// cliente de la fenêtre principale (origine de la page web). `visible` faux : masquer l'affichage
/// (boîte de dialogue ou menu par-dessus le cadre, cadre hors écran). Sans effet quand l'aperçu est
/// détaché dans sa propre fenêtre. Le premier appel visible crée l'affichage libobs, enfant de la
/// fenêtre principale ; les suivants le déplacent.
#[tauri::command]
async fn set_result_frame<R: tauri::Runtime>(
    host: State<'_, Arc<AppHost>>,
    app: tauri::AppHandle<R>,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    visible: bool,
) -> Result<(), CommandError> {
    let core = host.core()?;
    if core.preview_detached() {
        return Ok(());
    }
    if core.native_preview_active() {
        core.native_preview_place(x, y, width, height, visible);
        return Ok(());
    }
    if !visible || width == 0 || height == 0 {
        return Ok(());
    }
    #[cfg(windows)]
    {
        use studio_engine::diag;
        let main = app
            .get_webview_window("main")
            .ok_or_else(|| CommandError::new("apercu_natif", "La fenêtre principale est introuvable."))?;
        let hwnd = main.hwnd().map_err(|e| CommandError::new("apercu_natif", format!("Fenêtre principale sans poignée : {e}")))?;
        diag::info(&format!("cadre Résultat : poignée principale {:#x}, {width}x{height} px en ({x}, {y})", hwnd.0 as isize));
        core.native_preview_attach(hwnd.0 as isize, x, y, width, height)
    }
    #[cfg(not(windows))]
    {
        let _ = &app;
        Err(CommandError::new("apercu_natif", "L'aperçu natif n'existe que sous Windows."))
    }
}

#[tauri::command]
async fn list_webcams(host: State<'_, Arc<AppHost>>) -> Result<WebcamsDto, CommandError> {
    host.inner().list_webcams()
}

#[tauri::command]
async fn set_output_format(host: State<'_, Arc<AppHost>>, format: String) -> Result<(), CommandError> {
    host.inner().set_output_format(&format)
}

#[tauri::command]
async fn set_webcam_image(host: State<'_, Arc<AppHost>>, brightness: i32, contrast: i32, warmth: i32, tint: i32) -> Result<(), CommandError> {
    host.inner().set_webcam_image(brightness, contrast, warmth, tint)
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
async fn list_profiles(host: State<'_, Arc<AppHost>>) -> Result<ProfilesDto, CommandError> {
    Ok(host.core()?.list_profiles())
}

#[tauri::command]
async fn create_profile(host: State<'_, Arc<AppHost>>) -> Result<ProfilesDto, CommandError> {
    host.core()?.create_profile().await
}

#[tauri::command]
async fn select_profile(host: State<'_, Arc<AppHost>>, id: String) -> Result<ProfilesDto, CommandError> {
    host.core()?.select_profile(&id).await
}

#[tauri::command]
async fn rename_profile(host: State<'_, Arc<AppHost>>, id: String, name: String) -> Result<ProfilesDto, CommandError> {
    host.core()?.rename_profile(&id, &name).await
}

#[tauri::command]
async fn duplicate_profile(host: State<'_, Arc<AppHost>>, id: String) -> Result<ProfilesDto, CommandError> {
    host.core()?.duplicate_profile(&id).await
}

#[tauri::command]
async fn delete_profile(host: State<'_, Arc<AppHost>>, id: String) -> Result<ProfilesDto, CommandError> {
    host.core()?.delete_profile(&id).await
}

#[tauri::command]
async fn set_profile_title(host: State<'_, Arc<AppHost>>, title: String) -> Result<ProfilesDto, CommandError> {
    host.core()?.set_profile_title(&title).await
}

#[tauri::command]
async fn set_profile_category(host: State<'_, Arc<AppHost>>, category: Option<CategoryDto>) -> Result<ProfilesDto, CommandError> {
    host.core()?.set_profile_category(category).await
}

#[tauri::command]
async fn set_profile_tags(host: State<'_, Arc<AppHost>>, tags: Vec<String>) -> Result<ProfilesDto, CommandError> {
    host.core()?.set_profile_tags(tags).await
}

#[tauri::command]
async fn send_profile(host: State<'_, Arc<AppHost>>) -> Result<ProfilesDto, CommandError> {
    Ok(host.core()?.send_profile().await)
}

#[tauri::command]
async fn search_categories(host: State<'_, Arc<AppHost>>, query: String) -> Result<Vec<CategoryDto>, CommandError> {
    host.core()?.search_categories(&query).await
}

#[tauri::command]
async fn get_box_art(host: State<'_, Arc<AppHost>>, url: String) -> Result<Option<String>, CommandError> {
    Ok(host.core()?.box_art(&url).await)
}

#[tauri::command]
async fn list_voice_outputs(host: State<'_, Arc<AppHost>>) -> Result<VoiceOutputsDto, CommandError> {
    host.inner().list_voice_outputs()
}

#[tauri::command]
async fn set_voice_output(host: State<'_, Arc<AppHost>>, name: Option<String>) -> Result<(), CommandError> {
    host.inner().set_voice_output(name)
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
async fn list_themes(host: State<'_, Arc<AppHost>>) -> Result<Vec<ThemeDto>, CommandError> {
    host.inner().list_themes()
}

#[tauri::command]
async fn import_background(host: State<'_, Arc<AppHost>>, path: String) -> Result<ThemeDto, CommandError> {
    host.inner().import_background(path).await
}

#[tauri::command]
async fn get_update(host: State<'_, Arc<AppHost>>) -> Result<UpdateDto, CommandError> {
    Ok(host.inner().get_update())
}

#[tauri::command]
async fn check_update(host: State<'_, Arc<AppHost>>) -> Result<UpdateDto, CommandError> {
    Ok(host.inner().check_update().await)
}

/// Télécharge et lance l'installateur ; l'application quitte une fois l'installateur lancé (il relance la nouvelle version).
/// Générique sur le moteur d'exécution, comme `quit_after_stop`.
#[tauri::command]
async fn install_update<R: tauri::Runtime>(host: State<'_, Arc<AppHost>>, app: tauri::AppHandle<R>) -> Result<(), CommandError> {
    // Le verrou de l'instance unique est libéré avant de quitter, puis l'application sort : le nouveau processus
    // lancé par l'installateur (`/R`) ne doit trouver aucune instance à laquelle se transmettre, sans quoi il
    // s'arrêterait sans fenêtre.
    host.inner().install_update(Arc::new(move || {
        tauri_plugin_single_instance::destroy(&app);
        app.exit(0)
    }))
}

#[tauri::command]
async fn list_music(host: State<'_, Arc<AppHost>>) -> Result<Vec<String>, CommandError> {
    host.inner().list_music()
}

#[tauri::command]
async fn add_music(host: State<'_, Arc<AppHost>>, paths: Vec<std::path::PathBuf>) -> Result<(), CommandError> {
    host.inner().add_music(paths).await
}

#[tauri::command]
async fn remove_music(host: State<'_, Arc<AppHost>>, file: String, scene: String) -> Result<(), CommandError> {
    host.inner().remove_music(file, scene, to_trash).await
}

/// Envoie un fichier à la Corbeille. Un fil neuf : l'API de Windows (COM) exige un fil au mode d'appartement libre.
fn to_trash(path: &std::path::Path) -> bool {
    let path = path.to_path_buf();
    std::thread::spawn(move || trash::delete(path).map_err(|e| studio_engine::diag::warn(&format!("musique : Corbeille refusée ({e})"))).is_ok())
        .join()
        .unwrap_or(false)
}

/// Chemin du fichier raccourci d'une scène (un `.url` vers `streamlight://scene/<id>`), créé ou mis à jour au
/// besoin : c'est le fichier que l'interface fait glisser avec le plugin de glisser-déposer natif.
#[tauri::command]
async fn scene_shortcut(host: State<'_, Arc<AppHost>>, id: String) -> Result<String, CommandError> {
    Ok(host.core()?.scene_shortcut(&id)?.to_string_lossy().into_owned())
}

/// Icône du raccourci d'une scène : sa vignette en PNG (base64), mise au format `.ico`.
#[tauri::command]
async fn set_scene_icon(host: State<'_, Arc<AppHost>>, id: String, png: String) -> Result<(), CommandError> {
    host.core()?.set_scene_icon(&id, &png)
}

/// Ouvre le dossier des raccourcis dans l'explorateur de Windows (repli et accès au clavier).
#[tauri::command]
async fn open_shortcuts_folder(host: State<'_, Arc<AppHost>>) -> Result<(), CommandError> {
    let dir = host.core()?.shortcuts_folder()?;
    open_folder(&dir, "dossier_raccourcis", "Le dossier des raccourcis")
}

/// Nom de la scène demandée par une adresse reçue (touche du Stream Deck), une seule fois.
#[tauri::command]
async fn take_scene_request(host: State<'_, Arc<AppHost>>) -> Result<Option<String>, CommandError> {
    Ok(host.inner().take_scene_request())
}

#[cfg(windows)]
fn open_folder(dir: &std::path::Path, code: &str, what: &str) -> Result<(), CommandError> {
    std::process::Command::new("explorer")
        .arg(dir)
        .spawn()
        .map(|_| ())
        .map_err(|_| CommandError::new(code, format!("{what} n'a pas pu être ouvert.")))
}

#[cfg(not(windows))]
fn open_folder(_dir: &std::path::Path, code: &str, _what: &str) -> Result<(), CommandError> {
    Err(CommandError::new(code, "L'ouverture du dossier n'est disponible que sous Windows."))
}

#[tauri::command]
async fn get_chat_layer(host: State<'_, Arc<AppHost>>) -> Result<ChatLayerFullDto, CommandError> {
    host.inner().get_chat_layer_full()
}

#[tauri::command]
async fn set_chat_layer(host: State<'_, Arc<AppHost>>, layer: ChatLayerFullDto) -> Result<(), CommandError> {
    host.inner().set_chat_layer_full(layer)
}

#[tauri::command]
async fn get_sub_alert(host: State<'_, Arc<AppHost>>) -> Result<SubAlertDto, CommandError> {
    host.inner().get_sub_alert()
}

#[tauri::command]
async fn set_sub_alert(host: State<'_, Arc<AppHost>>, enabled: bool) -> Result<(), CommandError> {
    host.inner().set_sub_alert(enabled)
}

#[tauri::command]
async fn test_sub_alert(host: State<'_, Arc<AppHost>>) -> Result<(), CommandError> {
    host.inner().test_sub_alert()
}

#[tauri::command]
async fn get_pause_mute(host: State<'_, Arc<AppHost>>) -> Result<PauseMuteDto, CommandError> {
    host.inner().get_pause_mute()
}

#[tauri::command]
async fn set_pause_mute(host: State<'_, Arc<AppHost>>, enabled: bool) -> Result<(), CommandError> {
    host.inner().set_pause_mute(enabled)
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
            core.native_preview_attach(hwnd.0 as isize, 0, 0, size.width, size.height)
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
    core.set_preview_detached(true);
    let _ = w.show();
    diag::info("fenêtre d'aperçu : affichée (aperçu détaché du cadre Résultat)");
    Ok(())
}

/// Referme la fenêtre d'aperçu, ce qui rattache l'aperçu au cadre « Résultat » (sans effet si elle est fermée).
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
        match event {
            // Fermeture acceptée (pas de direct) : l'affichage enfant est retiré AVANT la destruction de la fenêtre.
            // Pendant un direct la fermeture est refusée (confirmation d'abord) : l'affichage reste alors en place.
            WindowEvent::CloseRequested { .. } => {
                if !host.is_streaming() {
                    if let Ok(core) = host.core() {
                        if !core.preview_detached() {
                            core.native_preview_detach();
                        }
                    }
                }
            }
            WindowEvent::Destroyed => {
                if let Ok(core) = host.core() {
                    core.native_preview_detach();
                }
                if let Some(w) = window.app_handle().get_webview_window(PREVIEW_LABEL) {
                    let _ = w.close();
                }
            }
            _ => {}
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
            core.native_preview_place(0, 0, size.width, size.height, true);
            remember(false);
        }
        WindowEvent::ScaleFactorChanged { new_inner_size, .. } => {
            diag::info(&format!("fenêtre d'aperçu : changement d'échelle, {}x{} px", new_inner_size.width, new_inner_size.height));
            core.native_preview_place(0, 0, new_inner_size.width, new_inner_size.height, true);
        }
        WindowEvent::Moved(_) => remember(false),
        WindowEvent::CloseRequested { .. } => {
            diag::info("fenêtre d'aperçu : fermeture demandée");
            remember(true);
            core.native_preview_detach();
            // Rattaché : la page redonne le rectangle du cadre au sondage suivant (elle lit `previewDetached`).
            core.set_preview_detached(false);
        }
        WindowEvent::Destroyed => {
            // Filet de sécurité : sans effet si l'affichage est déjà retiré.
            core.native_preview_detach();
            core.set_preview_detached(false);
            diag::info("fenêtre d'aperçu : détruite");
        }
        _ => {}
    }
}

/// Branche l'état et les commandes sur un constructeur Tauri (réel ou simulé pour les tests).
/// Un seul appel à `invoke_handler` : les suivants remplaceraient celui-ci.
pub fn install<R: tauri::Runtime>(builder: tauri::Builder<R>, host: Arc<AppHost>) -> tauri::Builder<R> {
    handlers(builder.manage(host))
}

/// Branche les seules commandes, sans état : l'application réelle crée son `AppHost` (qui démarre libobs) plus
/// tard, dans `setup`, une fois l'instance unique garantie, puis le place elle-même en état (`app.manage`).
/// Un seul appel à `invoke_handler` : les suivants remplaceraient celui-ci.
pub fn handlers<R: tauri::Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    // Les deux commandes de l'enchainement du theme Faisceau vivent dans `commands_theme` : leur gestionnaire est
    // ajoute a celui-ci (un seul `invoke_handler`), sans changer la liste ci-dessous.
    let theme = crate::commands_theme::handler::<R>();
    // De même, `render_text` et `list_fonts` (textes dessinés par le moteur de StreamLight) vivent dans `commands_text`.
    let texte = crate::commands_text::handler::<R>();
    // Les deux commandes des raccourcis clavier globaux des scènes vivent dans `commands_raccourcis`.
    let raccourcis = crate::commands_raccourcis::handler::<R>();
    // `set_encoding`, `set_video_output`, `list_screens` et `set_screen` vivent dans `commands_sortie`.
    let sortie = crate::commands_sortie::handler::<R>();
    let principal = crate::commands_theme::typer::<R, _>(tauri::generate_handler![
        list_scenes,
        apply_scene,
        save_scene,
        delete_scene,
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
        set_result_frame,
        list_webcams,
        set_output_format,
        set_webcam_image,
        set_webcam,
        open_preview_window,
        close_preview_window,
        list_microphones,
        set_microphone,
        list_voice_outputs,
        list_profiles,
        create_profile,
        select_profile,
        rename_profile,
        duplicate_profile,
        delete_profile,
        set_profile_title,
        set_profile_category,
        set_profile_tags,
        send_profile,
        search_categories,
        get_box_art,
        set_voice_output,
        set_muted,
        get_levels,
        list_themes,
        import_background,
        get_update,
        check_update,
        install_update,
        list_music,
        add_music,
        remove_music,
        scene_shortcut,
        set_scene_icon,
        open_shortcuts_folder,
        take_scene_request,
        get_chat_layer,
        set_chat_layer,
        get_sub_alert,
        set_sub_alert,
        test_sub_alert,
        get_pause_mute,
        set_pause_mute,
    ]);
    builder.invoke_handler(move |invoke| {
        if crate::commands_theme::est_theme(invoke.message.command()) {
            theme(invoke)
        } else if crate::commands_text::est_texte(invoke.message.command()) {
            texte(invoke)
        } else if crate::commands_raccourcis::est_raccourcis(invoke.message.command()) {
            raccourcis(invoke)
        } else if crate::commands_sortie::est_sortie(invoke.message.command()) {
            sortie(invoke)
        } else {
            principal(invoke)
        }
    })
}
