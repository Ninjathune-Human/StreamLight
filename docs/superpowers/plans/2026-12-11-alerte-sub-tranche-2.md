# Plan : alerte de sub, tranche 2 (Twitch)

Spec : `docs/superpowers/specs/2026-12-11-alerte-sub-design.md`. Un commit, une version. Le droit `channel:read:subscriptions` est déjà demandé (profils, tranche 2).

1. Tests d'abord
   - `crates/core/tests/alert.rs` : `SubNotice::request` (NOUVEAU SUB, RESUB n MOIS, n SUBS OFFERTS, 1 SUB OFFERT, ANONYME, repli sur l'identifiant, 28 caractères).
   - `crates/twitch/tests/eventsub.rs` : analyse des trois événements sur les exemples de la documentation, `is_gift` ignoré, don anonyme, événements incomplets, corps exact des abonnements (condition du diffuseur seul, 409 toléré), flux (annonce une fois, rejeu dédupliqué, tchat intact), refus 401 / 403 = reconnexion requise, autre panne = échec, nouvel essai après reconnexion.
   - `crates/chat-server/tests/server.rs` : diffusion et mémorisation de l'état des subs.
   - `crates/app/tests/app.rs` : un sub reçu déclenche l'alerte, rafale bornée à 20, interrupteur coupé, alerte absente, `reconnectRequired` lu puis effacé.
   - `ui/tests/main.spec.ts` et `unit-main.spec.ts` : état « Reconnexion » (bouton, débordement PC / iPad / iPhone / iPhone étroit, retour du nom), captures.
2. Coeur : `SubKind`, `SubNotice`, `SubNotice::request`.
3. Twitch : `WsEvent::Sub`, `ChatSubscriber::subscribe_subs`, `SubFeed`, `SubSignal`, `ChatStream::next_sub`, nouvel essai toutes les 30 s (`StreamConfig::sub_retry`).
4. Serveur de tchat : diffusion des subs et mémoire du dernier état (`publish_sub`, `subscribe_subs`, `sub_feed`).
5. Application : écouteur `spawn_sub_alerts` (démarré avec la minuterie), `get_sub_alert.reconnectRequired` (aucune commande ajoutée : contrat inchangé à 60).
6. Interface : nom de la ligne « Alerte de sub » devenu bouton « Reconnexion » quand Twitch refuse faute de droit, sondé avec le statut.
7. Livraison : critère C59, point humain 42, décision.

Limite connue : la réception réelle des trois événements ne se vérifie qu'avec un compte Twitch réel (premier vrai sub).
