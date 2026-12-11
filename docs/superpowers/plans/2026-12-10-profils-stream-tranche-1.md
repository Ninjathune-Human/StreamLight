# Plan : profils de stream Twitch, tranche 1

Spec : `docs/superpowers/specs/2026-12-10-profils-stream-design.md` (maquette : `...-maquette.mjs` et les deux images). Un commit, une version. La tranche 2 (nouveau profil prérempli, nouvel essai automatique) suit dans son propre plan.

1. Tests d'abord
   - `crates/core/tests/profiles.rs` : titre (140), tags (10, 25, lettres et chiffres, doublons sans casse), nom, chargement tolérant, enregistrement atomique.
   - `crates/twitch/tests/client.rs` : PATCH `helix/channels` (corps `title`, `game_id`, `tags`), 204, 400, 401 ; recherche de catégories (8, requête vide sans appel, gabarit de jaquette) ; portée `channel:manage:broadcast`.
   - `crates/app/tests/app.rs` (`profil_*`) et `boxart.rs` : création, titre, catégorie, tags, appel, renommage, doublon, suppression, rechargement, refus 400, hors ligne, 401 sans déconnexion, envoi au démarrage du direct sans l'attendre, échec non bloquant, aucun jeton ni clé dans les messages, jaquettes limitées au CDN Twitch.
   - `src-tauri/tests/commands.rs` : douze commandes, clés camelCase ; `ui/tests/unit-main.spec.ts` : contrat porté à 57 commandes, règles pures (tags, initiales).
   - `ui/tests/main.spec.ts` : les quatre gestes, compteur, tags, clavier, recherche, état d'erreur, reconnexion, rangs 36 / 44 px et pastilles 28 / 32 px, aucun débordement (nom long, dix tags de 25 caractères) à 1440, 820 et 390 px, flèche sous la pastille, point vert hors du titre sur iPhone, captures PC et iPhone.
2. Données : `studio_core::profiles` (`profils.json`).
3. Twitch : `update_channel`, `search_categories`, nouvelle portée.
4. Application : `AppCore` (livre de profils, état d'envoi, envoi en tâche de fond sérialisé, `authed_raw` sans déconnexion), jaquettes en adresses `data:` limitées au CDN Twitch (CSP inchangée), douze commandes.
5. Interface : `profils.ts` (panneau), pastille avec le nom du profil, pied du panneau (« Modifier l'identifiant »), défaut iPhone corrigé (titre réduit, bouton du direct resserré en dessous de 380 px).
6. Critère C56, point humain 39, décision, `run-checks.sh`.

Limite connue : sans compte Twitch réel, non vérifiés : le PATCH et la recherche réels, l'acceptation des tags accentués, le refus d'AutoMod, la montée de portée du jeton (reconnexion), l'adresse réelle des jaquettes et leur chargement. `obs.rs` et `src-tauri` ne se compilent pas sous Linux (CI Windows).
