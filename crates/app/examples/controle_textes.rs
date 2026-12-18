//! Contrôle visuel Plan et Résultat : lit sur l'entrée standard une demande par ligne
//! (`{"request": <TextPreviewRequest>, "canvas": [largeur, hauteur]}`) et écrit une ligne par réponse :
//! - `plan` : ce que la commande `render_text` rend à la vue Plan ;
//! - `antenne` : le fichier que le moteur de diffusion écrit pour l'antenne (même chemin que `obs.rs` : `render_text`, puis
//!   `write_text_png`), relu en base64.
//! `cargo run -p studio-app --example controle_textes < demandes.jsonl`

use std::io::BufRead;

use base64::Engine as _;
use serde::Deserialize;
use studio_app::{text_preview::render_preview, TextPreviewRequest};
use studio_chat_render::shared_text_renderer;
use studio_core::scene::Transform;
use studio_core::text_style::resolve_color;
use studio_engine::text::{effective_style, render_text, text_frame, write_text_png, TextDraw};

#[derive(Deserialize)]
struct Ligne {
    request: TextPreviewRequest,
    canvas: (u32, u32),
}

fn main() {
    let dossier = std::env::temp_dir().join("controle-textes");
    for ligne in std::io::stdin().lock().lines() {
        let ligne = ligne.expect("lecture");
        if ligne.trim().is_empty() {
            continue;
        }
        let l: Ligne = serde_json::from_str(&ligne).expect("demande");
        let plan = render_preview(&l.request, l.canvas, &[]).expect("plan");
        // Chemin de l'antenne : style définitif, cadre, dessin, fichier PNG.
        let t = Transform { x: 0.0, y: 0.0, w: l.request.w as f32, h: l.request.h as f32 };
        let mut r = shared_text_renderer().lock().unwrap();
        let style = effective_style(&mut r, &l.request.text, &l.request.style.to_style(), t, l.canvas);
        let couleur = resolve_color(&style, None);
        let cadre = text_frame(t, l.canvas);
        let out = render_text(&mut r, &TextDraw { text: &l.request.text, style: &style, color: couleur, width: cadre.width, canvas_height: l.canvas.1 });
        let chemin = write_text_png(&dossier, "controle", false, &out.image).expect("fichier");
        let antenne = base64::engine::general_purpose::STANDARD.encode(std::fs::read(chemin).expect("relecture"));
        println!("{}", serde_json::json!({ "plan": plan.png, "antenne": antenne, "lines": plan.lines, "size": plan.size, "width": plan.width, "height": plan.height }));
    }
}
