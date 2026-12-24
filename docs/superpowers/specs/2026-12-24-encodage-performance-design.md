# Encodage : Qualité ou Performance

Approuvé par l'utilisateur le 2026-12-24 (choix « Performance / Qualité » parmi les pistes d'optimisation).

## Intention

Laisser alléger l'encodeur NVENC sans exposer trois réglages techniques. Un seul choix, dans Paramètres > Diffusion.

## Comportement

- Nouvelle ligne « Encodage » sous « Format », même composant que Format (bouton menu avec encoche, liste `role="listbox"`), trois entrées :
  - « Qualité » (défaut) : réglages actuels d'OBS (P5, deux passes au quart de résolution, anticipation).
  - « Performance P4 » : préréglage P4, une seule passe, sans anticipation.
  - « Performance P3 » : préréglage P3, une seule passe, sans anticipation.
- Infobulle (`title`) sur chaque entrée, pas de sous-libellé :
  - Qualité : « Image la plus fine, encodeur plus chargé. »
  - Performance P4 : « Encodeur moins chargé et moins de latence, image très légèrement moins fine. »
  - Performance P3 : « Encodeur le moins chargé, image un peu moins fine. »
- Refusé pendant le direct, comme Format : bouton `aria-disabled="true"`, même légende « Impossible pendant un direct : arrêtez-le d'abord. » (réutiliser le mécanisme du format).
- Enregistré dans `sortie.json` (clé `encodage`, valeur `"p4"` ou `"p3"` ; absente = qualité). Le fichier garde la clé `format` ; il n'est supprimé que si les deux réglages sont au défaut. Un fichier illisible ou une valeur inconnue vaut Qualité.
- Appliqué au prochain démarrage du direct.

## Moteur

- Le moteur reçoit un `Encoding` (`Quality` | `P4` | `P3`, défaut `Quality`) par `set_encoding`, appelé juste avant `start_stream` (et non par `StreamConfig` : des tests existants construisent cette structure champ par champ).
- Dans `start_stream`, la mise à jour unique des réglages de l'encodeur (qui pose déjà `keyint_sec = 2`) ajoute pour P4 et P3, avec NVENC seulement : `preset = "p4"` ou `"p3"`, `multipass = "disabled"`, `lookahead = false` (clés lues dans `plugins/obs-nvenc/nvenc-properties.c` d'OBS 32.1.0). Avec x264 (ou un autre encodeur) en repli, ces clés ne sont pas envoyées.
- Une ligne de journal au démarrage indique l'encodage choisi.

## Contraintes

- `commands.rs` garde exactement 60 commandes : la commande `set_encoding { encoding }` (`"qualite"`, `"p4"` ou `"p3"`) va dans un nouveau module `src-tauri/src/commands_sortie.rs`, branché comme les autres `commands_*.rs`.
- Le cliché d'état (DTO) expose `encoding` (`"qualite"`, `"p4"` ou `"p3"`) à côté de `output_format`.
- Mock `ui/src/main/api.ts` aligné. Aucun test existant modifié ; nouveaux tests Rust (cœur) et Playwright (nouveau fichier ajouté à `testMatch` des projets main-desktop et main-ipad).
