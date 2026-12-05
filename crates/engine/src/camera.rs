//! Modèle de l'exclusivité d'une caméra DirectShow et de la politique « une seule source partagée ».
//!
//! Une caméra DirectShow ne s'ouvre qu'une fois. Si chaque scène créait sa propre source webcam,
//! passer de « Jeu + Webcam » à « Webcam » ouvrirait la caméra une seconde fois, ce qui échoue (image
//! noire). Le moteur libobs garde donc UNE source webcam, ajoutée à chaque scène qui en a besoin
//! (`ObsSceneRef::add` du wrapper, `obs_scene_add` de libobs) : la caméra reste ouverte d'une scène à
//! l'autre. Ce module sert de modèle testable sous Linux et au moteur factice.

/// La caméra est déjà tenue par un autre propriétaire.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CameraBusy {
    pub held_by: String,
}

/// Périphérique caméra simulé : un seul propriétaire à la fois.
#[derive(Debug, Default)]
pub struct CameraDevice {
    held_by: Option<String>,
    opens: u32,
}

impl CameraDevice {
    /// Ouvre la caméra pour `owner` ; refusé si quelqu'un la tient déjà.
    pub fn open(&mut self, owner: &str) -> Result<(), CameraBusy> {
        if let Some(h) = &self.held_by {
            return Err(CameraBusy { held_by: h.clone() });
        }
        self.held_by = Some(owner.to_string());
        self.opens += 1;
        Ok(())
    }

    pub fn close(&mut self) {
        self.held_by = None;
    }

    /// Nombre d'ouvertures réussies depuis le début.
    pub fn opens(&self) -> u32 {
        self.opens
    }

    pub fn held_by(&self) -> Option<&str> {
        self.held_by.as_deref()
    }
}

/// Ce que le moteur doit faire quand une scène demande la webcam.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CameraStep {
    /// Première demande : créer la source et ouvrir la caméra.
    Open,
    /// La source existe déjà : l'ajouter à la scène, sans rouvrir la caméra.
    Reuse,
}

/// Politique de partage : une seule source pour toutes les scènes.
#[derive(Debug, Default)]
pub struct SharedCamera {
    opened: bool,
}

impl SharedCamera {
    pub fn request(&mut self) -> CameraStep {
        if self.opened {
            CameraStep::Reuse
        } else {
            self.opened = true;
            CameraStep::Open
        }
    }

    /// L'ouverture a échoué : la prochaine demande réessaie.
    pub fn failed(&mut self) {
        self.opened = false;
    }

    /// La source partagée est abandonnée (fermeture du moteur).
    pub fn release(&mut self) {
        self.opened = false;
    }
}
