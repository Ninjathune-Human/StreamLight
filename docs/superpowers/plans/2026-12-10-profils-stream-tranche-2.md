# Plan : profils de stream Twitch, tranche 2

Spec : `docs/superpowers/specs/2026-12-10-profils-stream-design.md` (section Tranches). Un commit, une version.

1. Tests d'abord
   - `crates/twitch/tests/client.rs` : `get_channel` (titre, catégorie, tags ; sans catégorie ni tags ; réponse vide ; 401) ; `crates/twitch/tests/auth.rs` : portées, dont `channel:read:subscriptions` (demandée ici pour que l'utilisateur ne se reconnecte qu'une fois pour le lot suivant).
   - `crates/app/tests/app.rs` : nouveau profil prérempli (titre, tags filtrés, catégorie et jaquette retrouvée par le nom, rien renvoyé), vide sans lecture possible, envoi hors ligne retenté seul au retour du réseau puis plus rien, refus non retenté, reprise après la reconnexion.
   - `ui/tests/main.spec.ts` : le nouveau profil reprend les réglages de la chaîne sans rien envoyer.
2. Twitch : `get_channel`, `TwitchChannel`.
3. Application : `create_profile` lit la chaîne ; la tâche d'envoi retente toutes les 30 s (`profile_retry_interval`) tant que le dernier échec est « Twitch injoignable », et est réveillée à la fin d'une connexion si un envoi attendait (hors ligne ou reconnexion).
4. Critère C57, point humain 40, décision, `run-checks.sh`.

Limite connue : sans compte Twitch réel, la forme exacte de la réponse `GET /helix/channels` (tags, game_id vide sans catégorie) n'est vérifiée que contre la documentation.
