//! Style des textes (Texte et Compte à rebours) échangé avec la fenêtre principale, et son enregistrement.
//!
//! Les formes de `dto.rs` ne changent pas : le style voyage à côté, dans un tableau facultatif `styles` de la scène,
//! parallèle à `items` (une entrée par calque, `null` pour un calque sans style). Un fichier ou une scène sans ce
//! tableau reste lisible tel quel, et l'ancienne version ignore le tableau. Tous les champs du style sont facultatifs.

use serde::{Deserialize, Serialize};
use studio_core::scene::{ItemKind, Scene};
use studio_core::text_style::{normalize_hex, TextAlign, TextStyle, MAX_SIZE, MIN_SIZE};

use crate::dto::{SceneDto, ValidationError};

/// Style d'un calque de texte tel qu'échangé : tout est facultatif, une valeur absente garde son défaut.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextStyleDto {
    /// Pixels d'un canevas de 1080 px de haut, de 8 à 400.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bold: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub italic: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub underline: Option<bool>,
    /// `#rrggbb` ; absent : couleur de texte du thème du fond.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// `left`, `center` ou `right`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub align: Option<String>,
}

impl TextStyleDto {
    /// Style du modèle : les valeurs absentes ou invalides gardent leur défaut, les autres sont bornées.
    pub fn to_style(&self) -> TextStyle {
        let mut s = TextStyle::default();
        s.size = self.size.filter(|v| v.is_finite()).map(|v| v.floor().clamp(f64::from(MIN_SIZE), f64::from(MAX_SIZE)) as u32);
        if let Some(f) = &self.font {
            s.font = f.clone();
        }
        s.bold = self.bold.unwrap_or(s.bold);
        s.italic = self.italic.unwrap_or(s.italic);
        s.underline = self.underline.unwrap_or(s.underline);
        s.color = self.color.as_deref().and_then(normalize_hex);
        s.align = self.align.as_deref().and_then(TextAlign::parse).unwrap_or(s.align);
        s.normalized()
    }

    /// Tous les champs renseignés (l'interface lit ainsi le style complet).
    pub fn from_style(s: &TextStyle) -> Self {
        TextStyleDto {
            size: s.size.map(f64::from),
            font: Some(s.font.clone()),
            bold: Some(s.bold),
            italic: Some(s.italic),
            underline: Some(s.underline),
            color: s.color.clone(),
            align: Some(s.align.as_str().to_string()),
        }
    }
}

/// Scène avec le style de ses textes : les champs de `SceneDto`, plus `styles` (facultatif).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StyledSceneDto {
    #[serde(flatten)]
    pub scene: SceneDto,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub styles: Vec<Option<TextStyleDto>>,
}

fn style_of(kind: &ItemKind) -> Option<&TextStyle> {
    match kind {
        ItemKind::Text(t) => Some(&t.style),
        ItemKind::Countdown(c) => Some(&c.style),
        _ => None,
    }
}

fn style_mut(kind: &mut ItemKind) -> Option<&mut TextStyle> {
    match kind {
        ItemKind::Text(t) => Some(&mut t.style),
        ItemKind::Countdown(c) => Some(&mut c.style),
        _ => None,
    }
}

impl From<&Scene> for StyledSceneDto {
    fn from(s: &Scene) -> Self {
        let any = s.items.iter().any(|i| style_of(&i.kind).is_some_and(|st| !st.is_default()));
        let styles = if any {
            s.items.iter().map(|i| style_of(&i.kind).filter(|st| !st.is_default()).map(TextStyleDto::from_style)).collect()
        } else {
            Vec::new()
        };
        StyledSceneDto { scene: SceneDto::from(s), styles }
    }
}

impl StyledSceneDto {
    /// Valide et convertit ; le style d'un calque qui n'est pas un texte est ignoré.
    pub fn into_scene(self) -> Result<Scene, ValidationError> {
        let mut scene = self.scene.into_scene()?;
        for (item, style) in scene.items.iter_mut().zip(self.styles) {
            if let (Some(target), Some(dto)) = (style_mut(&mut item.kind), style) {
                *target = dto.to_style();
            }
        }
        Ok(scene)
    }
}

/// Garde le style déjà enregistré des calques de `old` qui n'en reçoivent pas dans `scene` (enregistrement par la forme
/// ancienne, sans style) : même rang et même sorte de calque, style encore par défaut.
pub fn keep_existing_styles(scene: &mut Scene, old: &Scene) {
    for (item, before) in scene.items.iter_mut().zip(&old.items) {
        if std::mem::discriminant(&item.kind) != std::mem::discriminant(&before.kind) {
            continue;
        }
        if let (Some(target), Some(previous)) = (style_mut(&mut item.kind), style_of(&before.kind)) {
            if target.is_default() {
                *target = previous.clone();
            }
        }
    }
}
