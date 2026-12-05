//! Moteur libobs (Windows uniquement), via `libobs-wrapper` 10.0.2 et `libobs-simple` 9.0.1.
//!
//! STATUT : écrit d'après le code source des crates (signatures lues dans les archives
//! publiées), mais NON COMPILÉ dans le bac à sable Linux. La compilation et l'exécution restent
//! à vérifier sur Windows (CI, tâche 12, porte humaine). Voir orchestrator/DECISIONS.md.
//! Les binaires OBS (libobs.dll, plugins, données) doivent être présents à côté de
//! l'exécutable au lancement ; ce module ne les télécharge pas.

use std::cell::RefCell;
use std::collections::HashMap;
use std::time::SystemTime;

use libobs_simple::output::streaming::ObsContextStreamingExt;
use libobs_wrapper::context::ObsContext;
use libobs_wrapper::data::audio::LinearVolume;
use libobs_wrapper::data::object::ObsObjectTrait;
use libobs_wrapper::data::output::{
    ObsOutputRef, ObsOutputStatisticsExt, ObsOutputTrait, OutputBitrateSampler,
};
use libobs_wrapper::data::video::ObsVideoInfoBuilder;
use libobs_wrapper::enums::{ObsAlignment, ObsBoundsType};
use libobs_wrapper::graphics::Vec2;
use libobs_wrapper::scenes::{ObsSceneItemRef, ObsSceneRef, ObsTransformInfoBuilder, SceneItemTrait};
use libobs_wrapper::sources::{ObsSourceAudioExt, ObsSourceRef};
use libobs_wrapper::utils::{ObsError, SourceInfo};
use studio_core::countdown::Countdown;
use studio_core::scene::{ItemKind, Scene, SceneItem};

use crate::{clamp_volume, to_canvas_rect, AudioChannel, EngineError, EngineStats, StreamConfig, StreamEngine};

/// Taille du canevas de sortie.
const CANVAS_W: u32 = 1920;
const CANVAS_H: u32 = 1080;
const CANVAS_FPS: u32 = 60;
/// Canal de sortie libobs qui porte la scène active.
const SCENE_CHANNEL: u32 = 0;

// La CI de la tâche 12 doit vérifier la création des sources à l'exécution (ids dshow_input,
// text_gdiplus, wasapi_* ; clés text et device_id), pas seulement `cargo check`.
// TODO(gate-windows) : identifiants de sources OBS et clés de réglages non confirmés par les
// crates (seul "monitor_capture" apparaît dans libobs-simple). Valeurs issues du fonctionnement
// habituel d'OBS Studio sous Windows ; à vérifier à l'exécution.
const SRC_SCREEN: &str = "monitor_capture";
const SRC_WEBCAM: &str = "dshow_input";
const SRC_TEXT: &str = "text_gdiplus";
const SRC_MIC: &str = "wasapi_input_capture";
const SRC_DESKTOP: &str = "wasapi_output_capture";

type SourceItem = ObsSceneItemRef<ObsSourceRef>;

fn backend(e: ObsError) -> EngineError {
    EngineError::Backend(e.to_string())
}

/// Une scène libobs construite pour une définition `Scene`.
struct Slot {
    scene: ObsSceneRef,
    /// Définition actuellement représentée ; `None` si la construction a échoué.
    def: Option<Scene>,
    mic: Option<SourceItem>,
    desktop: Option<SourceItem>,
    /// Textes de compte à rebours, mis à jour par `update_countdowns`.
    countdowns: Vec<(Countdown, SourceItem)>,
}

pub struct ObsEngine {
    context: ObsContext,
    slots: HashMap<String, Slot>,
    /// Clé du slot actuellement envoyé en sortie.
    current: Option<String>,
    output: Option<ObsOutputRef>,
    sampler: RefCell<OutputBitrateSampler>,
    stream_counter: u32,
    mic: f32,
    desktop: f32,
    last_error: Option<String>,
}

impl ObsEngine {
    /// Démarre libobs (une seule instance par processus).
    pub fn new() -> Result<Self, EngineError> {
        let video = ObsVideoInfoBuilder::new()
            .base_width(CANVAS_W)
            .base_height(CANVAS_H)
            .output_width(CANVAS_W)
            .output_height(CANVAS_H)
            .fps_num(CANVAS_FPS)
            .fps_den(1)
            .build();
        let context = ObsContext::builder().set_video_info(video).start().map_err(backend)?;
        Ok(Self {
            context,
            slots: HashMap::new(),
            current: None,
            output: None,
            sampler: RefCell::new(OutputBitrateSampler::new()),
            stream_counter: 0,
            mic: 1.0,
            desktop: 1.0,
            last_error: None,
        })
    }

    /// Dernière erreur non remontée par l'interface du trait (volume, arrêt).
    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    /// Met à jour le texte des comptes à rebours de la scène active.
    pub fn update_countdowns(&mut self, now: SystemTime) -> Result<(), EngineError> {
        let Some(key) = self.current.clone() else { return Ok(()) };
        let Some(slot) = self.slots.get(&key) else { return Ok(()) };
        for (countdown, item) in &slot.countdowns {
            let settings = self.text_settings(&countdown.display(now))?;
            item.inner_source().update_settings(settings).map_err(backend)?;
        }
        Ok(())
    }

    fn text_settings(&self, text: &str) -> Result<libobs_wrapper::data::ObsData, EngineError> {
        let mut data = self.context.data().map_err(backend)?;
        data.bulk_update().set_string("text", text).apply().map_err(backend)?;
        Ok(data)
    }

    fn device_settings(&self) -> Result<libobs_wrapper::data::ObsData, EngineError> {
        let mut data = self.context.data().map_err(backend)?;
        data.bulk_update().set_string("device_id", "default").apply().map_err(backend)?;
        Ok(data)
    }

    /// Choisit la clé du slot à (re)construire pour `s` sans toucher à la scène en sortie.
    fn pick_key(&self, s: &Scene) -> String {
        let alt = format!("{}#2", s.name);
        for key in [&s.name, &alt] {
            if let Some(slot) = self.slots.get(key) {
                if slot.def.as_ref() == Some(s) {
                    return key.clone();
                }
            }
        }
        if self.current.as_deref() == Some(s.name.as_str()) {
            alt
        } else {
            s.name.clone()
        }
    }

    fn add_source(
        &self,
        scene: &mut ObsSceneRef,
        id: &str,
        name: String,
        settings: Option<libobs_wrapper::data::ObsData>,
    ) -> Result<SourceItem, ObsError> {
        scene.add_new_source(SourceInfo::new(id, name, settings, None))
    }

    fn place(&self, item: &SourceItem, t: &studio_core::scene::Transform) -> Result<(), EngineError> {
        let (x, y, w, h) = to_canvas_rect(*t, CANVAS_W, CANVAS_H);
        let info = ObsTransformInfoBuilder::new()
            .set_pos(Vec2::new(x, y))
            .set_bounds(Vec2::new(w, h))
            .set_bounds_type(ObsBoundsType::ScaleInner)
            .set_alignment(ObsAlignment::LEFT | ObsAlignment::TOP)
            .build(CANVAS_W, CANVAS_H);
        item.set_transform_info(&info).map_err(backend)
    }

    fn populate(&self, slot: &mut Slot, key: &str, s: &Scene) -> Result<(), EngineError> {
        slot.scene.clear().map_err(backend)?;
        slot.mic = None;
        slot.desktop = None;
        slot.countdowns.clear();
        for (i, it) in s.items.iter().enumerate() {
            self.add_item(slot, key, i, it)?;
        }
        let mic_settings = self.device_settings()?;
        slot.mic = Some(
            self.add_source(&mut slot.scene, SRC_MIC, format!("{key}::micro"), Some(mic_settings))
                .map_err(backend)?,
        );
        let desktop_settings = self.device_settings()?;
        slot.desktop = Some(
            self.add_source(
                &mut slot.scene,
                SRC_DESKTOP,
                format!("{key}::bureau"),
                Some(desktop_settings),
            )
            .map_err(backend)?,
        );
        Ok(())
    }

    fn add_item(
        &self,
        slot: &mut Slot,
        key: &str,
        index: usize,
        it: &SceneItem,
    ) -> Result<(), EngineError> {
        let name = format!("{key}::{index}");
        match &it.kind {
            ItemKind::Screen => {
                let item = self
                    .add_source(&mut slot.scene, SRC_SCREEN, name, None)
                    .map_err(backend)?;
                self.place(&item, &it.transform)
            }
            ItemKind::Webcam => {
                // TODO(gate-windows) : la bibliothèque n'expose aucune erreur « périphérique
                // introuvable » (seulement `SourceNotFound`, autre sens). La création de
                // "dshow_input" réussit peut-être même sans caméra : la vraie détection de
                // `WebcamMissing` est à confirmer sur une machine sans caméra.
                let item = self
                    .add_source(&mut slot.scene, SRC_WEBCAM, name, None)
                    .map_err(backend)?;
                self.place(&item, &it.transform)
            }
            ItemKind::Text(text) => {
                let settings = self.text_settings(text)?;
                let item = self
                    .add_source(&mut slot.scene, SRC_TEXT, name, Some(settings))
                    .map_err(backend)?;
                self.place(&item, &it.transform)
            }
            ItemKind::Countdown(c) => {
                let settings = self.text_settings(&c.display(SystemTime::now()))?;
                let item = self
                    .add_source(&mut slot.scene, SRC_TEXT, name, Some(settings))
                    .map_err(backend)?;
                self.place(&item, &it.transform)?;
                slot.countdowns.push((c.clone(), item));
                Ok(())
            }
        }
    }

    fn apply_volume_to(&mut self, key: &str) {
        let Some(slot) = self.slots.get(key) else { return };
        let mut errors = Vec::new();
        for (item, v) in [(&slot.mic, self.mic), (&slot.desktop, self.desktop)] {
            let Some(item) = item else { continue };
            let result = LinearVolume::new(v).and_then(|lv| item.inner_source().set_volume(lv));
            if let Err(e) = result {
                errors.push(e.to_string());
            }
        }
        if let Some(e) = errors.into_iter().next() {
            self.last_error = Some(e);
        }
    }
}

impl StreamEngine for ObsEngine {
    fn webcam_present(&self) -> bool {
        // TODO(gate-windows) : aucune énumération de caméras n'est confirmée dans libobs-wrapper.
        // Valeur prudente : `true`, pour ne pas masquer les scènes à webcam ; `apply_scene` signale
        // l'absence réelle. `ObsEngine: Send` est exigé à la compilation par l'assertion de `lib.rs` (non
        // compilable sous Linux : la CI Windows tranche).
        true
    }

    fn apply_scene(&mut self, s: &Scene) -> Result<(), EngineError> {
        let key = self.pick_key(s);
        if self.slots.get(&key).and_then(|sl| sl.def.as_ref()) != Some(s) {
            let mut slot = match self.slots.remove(&key) {
                Some(slot) => slot,
                None => Slot {
                    scene: self.context.scene(key.as_str(), None).map_err(backend)?,
                    def: None,
                    mic: None,
                    desktop: None,
                    countdowns: Vec::new(),
                },
            };
            slot.def = None;
            let built = self.populate(&mut slot, &key, s);
            if built.is_ok() {
                slot.def = Some(s.clone());
            }
            self.slots.insert(key.clone(), slot);
            built?;
        }
        let slot = self.slots.get(&key).ok_or_else(|| EngineError::Backend("scène introuvable".into()))?;
        slot.scene.set_to_channel(SCENE_CHANNEL).map_err(backend)?;
        self.current = Some(key.clone());
        self.apply_volume_to(&key);
        Ok(())
    }

    fn start_stream(&mut self, cfg: StreamConfig) -> Result<(), EngineError> {
        if self.output.is_some() {
            return Err(EngineError::AlreadyStreaming);
        }
        cfg.validate()?;
        self.stream_counter += 1;
        let name = format!("studio_stream_{}", self.stream_counter);
        // Encodeur H.264 matériel (NVENC) en priorité, x264 en repli : choisi par libobs-simple
        // selon les capacités détectées (prefer_hardware_video, par défaut vrai).
        let output = self
            .context
            .simple_rtmp_stream(name.as_str(), cfg.rtmp_url.clone(), cfg.stream_key.clone())
            .video_bitrate(cfg.bitrate_kbps)
            .build()
            .map_err(backend)?;
        output.start().map_err(backend)?;
        self.sampler.borrow_mut().reset();
        self.output = Some(output);
        Ok(())
    }

    fn stop_stream(&mut self) {
        if let Some(output) = self.output.take() {
            if let Err(e) = output.stop() {
                self.last_error = Some(e.to_string());
            }
        }
    }

    fn set_volume(&mut self, ch: AudioChannel, v: f32) {
        let v = clamp_volume(v);
        match ch {
            AudioChannel::Mic => self.mic = v,
            AudioChannel::Desktop => self.desktop = v,
        }
        let keys: Vec<String> = self.slots.keys().cloned().collect();
        for key in keys {
            self.apply_volume_to(&key);
        }
    }

    fn volume(&self, ch: AudioChannel) -> f32 {
        match ch {
            AudioChannel::Mic => self.mic,
            AudioChannel::Desktop => self.desktop,
        }
    }

    fn tick_countdowns(&mut self, now: SystemTime) {
        // Un échec ponctuel (source en cours de reconstruction) se reproduira ou se réparera à la seconde suivante.
        let _ = self.update_countdowns(now);
    }

    fn stats(&self) -> EngineStats {
        let Some(output) = &self.output else { return EngineStats::default() };
        let dropped_frames = output
            .status_snapshot()
            .ok()
            .and_then(|snap| snap.dropped_network_frames.value().copied())
            .map(|n| u32::try_from(n).unwrap_or(u32::MAX))
            .unwrap_or(0);
        let bitrate_kbps = self
            .sampler
            .borrow_mut()
            .sample(output)
            .ok()
            .and_then(|sample| sample.bits_per_second)
            .map(|bps| (bps / 1000.0) as u32)
            .unwrap_or(0);
        // TODO(gate-windows) : fps réel, CPU et GPU non branchés (aucune API sûre confirmée).
        EngineStats { bitrate_kbps, dropped_frames, fps: None, cpu_pct: None, gpu_pct: None }
    }
}
