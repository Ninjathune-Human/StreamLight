# Décisions

Toute décision prise sans solliciter l'utilisateur est consignée ici, une entrée par décision.
Format : `AAAA-MM-JJ | sujet | décision | raison`.

2026-12-04 | agents | Fichiers dans `.claude/agents/*.md`, frontmatter `name`, `description`, `tools` | Convention Claude Code
2026-12-04 | outils | Reviewer, tester et design-critic sans écriture sur le code produit | Indépendance du jugement
2026-12-04 | critères | Réussite d'un critère = code de sortie 0 ; la colonne attendu est documentaire | Simplicité du lanceur
2026-12-04 | vérification | Code Windows (ObsEngine) non compilable sous Linux, marqué non vérifié jusqu'à une CI Windows ou la porte humaine | Limite du bac à sable
2026-12-04 | Twitch Add Channel Moderator | VÉRIFIÉ sur https://dev.twitch.tv/docs/api/reference/moderation#add-channel-moderator : `POST https://api.twitch.tv/helix/moderation/moderators?broadcaster_id=<B>&user_id=<cible>`, sans corps, scope `channel:manage:moderators`, succès 204, 400/401/422/429 possibles ; `broadcaster_id` doit égaler l'ID du jeton | Chemin et paramètres confirmés dans la référence officielle
2026-12-04 | Twitch 429 | VÉRIFIÉ sur https://dev.twitch.tv/docs/api/guide/ : en-têtes `Ratelimit-Limit`, `Ratelimit-Remaining`, `Ratelimit-Reset` ; `Ratelimit-Reset` est un horodatage Unix (époque) et non une durée ; aucun `Retry-After` documenté. Le client lit `Retry-After` (secondes) s'il existe, sinon `Ratelimit-Reset` moins l'heure courante (minimum 1), sinon 1 | Unité réelle de l'en-tête
2026-12-04 | Twitch Send Chat Message | VÉRIFIÉ sur https://dev.twitch.tv/docs/api/reference/chat#send-chat-message : `POST /helix/chat/messages`, corps `broadcaster_id`, `sender_id`, `message` (500 caractères max) ; la réponse 200 contient `data[0].is_sent` et `data[0].drop_reason` (`code`, `message`, null si envoyé) ; `is_sent` false est traité comme `TwitchError::Other` | Un 200 peut être un échec
