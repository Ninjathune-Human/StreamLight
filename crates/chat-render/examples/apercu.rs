//! Aperçu du tchat à l'antenne : panneau rendu sur l'affiche du thème Nocturne agrandie à 1920 x 1080.
//! Les emotes et les badges sont dessinés ici (aucune image de Twitch) ; les pseudos sont inventés.
//!
//! `cargo run --release -p studio-chat-render --example apercu -- <starting.jpg> <sortie.png>`

use std::sync::Arc;

use studio_chat_render::{ChatRenderer, Image, ImageStore, RenderRequest};
use studio_core::chat::{Badge, ChatMessage, Fragment};

/// Disque plein de cette couleur, sur fond transparent, avec deux points et un sourire (emote factice).
fn visage(couleur: [u8; 3]) -> Arc<Image> {
    let n = 56u32;
    let mut rgba = vec![0u8; (n * n * 4) as usize];
    for y in 0..n {
        for x in 0..n {
            let (dx, dy) = (x as f32 + 0.5 - n as f32 / 2.0, y as f32 + 0.5 - n as f32 / 2.0);
            let d = (dx * dx + dy * dy).sqrt();
            let i = ((y * n + x) * 4) as usize;
            let a = (n as f32 / 2.0 - d).clamp(0.0, 1.0);
            let oeil = ((dx + 11.0).abs() < 4.0 || (dx - 11.0).abs() < 4.0) && (dy + 8.0).abs() < 5.0;
            let bouche = dy > 6.0 && dy < 12.0 && dx.abs() < 14.0 && (dx * dx / 196.0 + (dy - 6.0).powi(2) / 36.0) < 1.0;
            let c = if oeil || bouche { [30, 30, 30] } else { couleur };
            rgba[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], (a * 255.0) as u8]);
        }
    }
    Arc::new(Image { width: n, height: n, rgba })
}

/// Carré arrondi de cette couleur (badge factice).
fn carre(couleur: [u8; 3]) -> Arc<Image> {
    let n = 36u32;
    let mut rgba = vec![0u8; (n * n * 4) as usize];
    for y in 0..n {
        for x in 0..n {
            let (dx, dy) = ((x as f32 + 0.5 - 18.0).abs(), (y as f32 + 0.5 - 18.0).abs());
            let d = (dx.max(dy) - 14.0).max(0.0) + (dx.min(dy) - 14.0).max(0.0) * 0.0;
            let a = (1.0 - d).clamp(0.0, 1.0);
            let i = ((y * n + x) * 4) as usize;
            rgba[i..i + 4].copy_from_slice(&[couleur[0], couleur[1], couleur[2], (a * 255.0) as u8]);
        }
    }
    Arc::new(Image { width: n, height: n, rgba })
}

fn badge(set: &str) -> Badge {
    Badge { set_id: set.into(), id: "1".into(), info: String::new() }
}

fn message(n: u32, nom: &str, couleur: Option<&str>, badges: Vec<Badge>, frags: Vec<Fragment>) -> ChatMessage {
    ChatMessage {
        id: n.to_string(),
        user_id: (1000 + n).to_string(),
        login: nom.to_lowercase(),
        display_name: nom.into(),
        text: String::new(),
        badges,
        fragments: frags,
        color: couleur.map(str::to_string),
    }
}

fn t(s: &str) -> Fragment {
    Fragment::Text(s.into())
}

fn emote(id: &str, nom: &str) -> Fragment {
    Fragment::Emote { id: id.into(), name: nom.into(), animated: false }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (entree, sortie) = (args.get(1).expect("affiche en entrée"), args.get(2).expect("PNG en sortie"));
    let fond = image::open(entree).expect("affiche illisible").resize_exact(1920, 1080, image::imageops::FilterType::Lanczos3).to_rgba8();

    let mut images = ImageStore::new();
    images.insert_emote("sourire", visage([255, 205, 60]));
    images.insert_emote("rouge", visage([240, 90, 90]));
    images.insert_emote("bleu", visage([90, 160, 240]));
    images.insert_badge("moderator/1", carre([60, 190, 90]));
    images.insert_badge("subscriber/1", carre([150, 110, 240]));
    images.insert_badge("vip/1", carre([240, 120, 190]));

    let messages = vec![
        message(1, "LunaFlux", Some("#FF6F91"), vec![badge("subscriber")], vec![t("salut tout le monde "), emote("sourire", "Smile")]),
        message(2, "ouistiti_42", Some("#1E90FF"), vec![], vec![t("la partie d'hier était incroyable")]),
        message(3, "BrumeDuSoir", None, vec![badge("moderator")], vec![t("rappel : pas de spoil svp "), emote("rouge", "Grr")]),
        message(4, "pixel_pirate", Some("#2E8B57"), vec![badge("vip"), badge("subscriber")], vec![Fragment::Mention { login: "lunaflux".into(), text: "@LunaFlux".into() }, t(" oui exactement, c'est le niveau où on perd toujours du temps")]),
        message(5, "Kaplan", Some("#101040"), vec![], vec![t("pseudo sombre éclairci "), emote("bleu", "Cool"), emote("bleu", "Cool")]),
        message(6, "民谣小熊", Some("#DAA520"), vec![], vec![t("你好，大家！今天也加油 "), emote("sourire", "Smile")]),
        message(7, "nuage_tranquille", None, vec![], vec![t("supercalifragilisticexpialidocious_hyperlongmotsansespacepourvoircommentilestcoupe")]),
        message(8, "Zelda_fan", Some("#9ACD32"), vec![badge("subscriber")], vec![t("on y va ! "), emote("sourire", "Smile"), t(" "), emote("rouge", "Grr"), t(" "), emote("bleu", "Cool")]),
        message(9, "Mirabelle", Some("#FF7F50"), vec![badge("moderator")], vec![t("bienvenue aux nouveaux, installez-vous bien")]),
    ];
    let (x, y, w, h) = (38u32, 562u32, 499u32, 475u32);
    let mut rendu = ChatRenderer::new();
    let panneau = rendu.render(&RenderRequest { width: w, height: h, canvas_height: 1080, messages: &messages, images: &images });

    let mut sortie_img = fond;
    for py in 0..h {
        for px in 0..w {
            let i = ((py * w + px) * 4) as usize;
            let a = panneau.rgba[i + 3] as u32;
            let dst = sortie_img.get_pixel_mut(x + px, y + py);
            for k in 0..3 {
                dst[k] = ((panneau.rgba[i + k] as u32 * a + dst[k] as u32 * (255 - a) + 127) / 255) as u8;
            }
        }
    }
    sortie_img.save(sortie).expect("écriture du PNG");
}
