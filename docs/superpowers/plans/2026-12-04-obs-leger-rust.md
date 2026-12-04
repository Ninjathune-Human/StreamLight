# OBS léger en Rust : plan de réalisation

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal :** Livrer la version 1 de l'appli Windows de streaming Twitch (écran + webcam, 5 scènes, tchat iPad avec modération), construite par un orchestrateur de sous-agents qui itère jusqu'à ce que tous les critères vérifiables passent.

**Architecture :** Espace de travail Rust. La logique (scènes, tchat, Twitch, stats) vit dans des crates testables sous Linux. Le moteur de diffusion est une interface (`StreamEngine`) avec un faux moteur pour les tests et une implémentation libobs réservée à Windows. L'interface est web (Tauri) et partagée avec la page de tchat de l'iPad.

**Tech Stack :** Rust, Tauri, axum, reqwest, libobs-wrapper (Windows), TypeScript, Playwright, GitHub Actions (windows-latest).

**Spec :** `docs/superpowers/specs/2026-12-04-obs-leger-rust-design.md`

## Global Constraints

- PC Windows, GPU NVIDIA RTX 3080, encodage matériel NVENC. iPad Pro M4 comme second écran, sans Mac.
- Compatible souris, tactile et stylet (PC et iPad).
- Design : sobre, élégant, minimaliste, soin particulier de la typographie. Une fonction n'existe qu'à un seul endroit. Un minimum de boutons et de clics.
- Tout menu qui se déploie porte une encoche indiquant développé ou replié.
- Une commande qui apparaît dans plusieurs modes garde exactement la même place.
- Les cinq scènes : Démarrage, Jeu, Jeu + Webcam, Webcam, Fin.
- Badges et emotes Twitch uniquement (pas 7TV ni BTTV). Bots : liste communautaire + liste personnelle + interrupteur.
- Hors version 1 : avatar, monétisation.
- Dépôt GitHub : bannière jointe ou créée, `index.html` de présentation, et après chaque déploiement réussi une étape qui déplace le tag `deploye` sur le commit publié.

## Review Focus

1. Pseudos Twitch en majuscules ou Unicode : filtre de bots et recherche insensibles à la casse (tâche 4).
2. Jeton expiré (401) ou limite de débit (429) pendant un direct : état clair, le direct continue (tâche 5).
3. Reconnexion EventSub (`session_reconnect`, keepalive manqué) : le tchat reprend sans doublon (tâche 6).
4. Une autre personne du Wi-Fi ouvre la page de tchat : refusé sans jeton (tâche 7).
5. Webcam absente ou débranchée, compte à rebours déjà expiré : état vide ou zéro, pas de plantage (tâches 3 et 8).

---

### Task 1: L'orchestrateur

**Files:**
- Create: `.claude/agents/builder.md`, `tester.md`, `reviewer.md`, `design-critic.md`, `verifier.md`
- Create: `orchestrator/ORCHESTRATOR.md`, `criteria.md`, `STATE.md`, `DECISIONS.md`, `human-gates.md`, `run-checks.sh`, `check-orchestrator.sh`

**Interfaces:**
- Produces : `criteria.md` liste des critères `C01...` ; chaque ligne `Cnn | description | commande | attendu`. `run-checks.sh` exécute toutes les commandes et écrit `STATE.md`. Les tâches 2 à 12 ajoutent leurs critères.

- [ ] **Step 1: Écrire `check-orchestrator.sh`** : échoue si un agent manque, si un frontmatter n'a pas `name`, `description` et `tools`, si deux critères ont le même id, ou si un critère n'a pas de commande.
- [ ] **Step 2: Lancer `bash orchestrator/check-orchestrator.sh`** ; attendu : échec (fichiers absents).
- [ ] **Step 3: Écrire les cinq agents.** `builder` : implémente une tâche en TDD et rend un diff. `tester` : lance les commandes, rapporte des faits seulement. `reviewer` : contexte neuf, compare le diff au spec, répond PASS ou liste numérotée d'échecs. `design-critic` : note chaque contrainte de design de 0 à 10 sur captures Playwright. `verifier` : confirme toute affirmation sur Twitch ou libobs dans la documentation et refuse de deviner.
- [ ] **Step 4: Écrire `ORCHESTRATOR.md`.** Boucle par tâche : builder, tester, reviewer ; en cas d'échec, retour au builder avec la liste, trois tours maximum, puis tâche marquée `bloquée` dans `STATE.md` et passage à la suivante. Passe finale récursive : design-critic puis corrections, jusqu'à toutes les notes supérieures ou égales à 8 ou trois passes. Arrêt : tous les critères passent, ou la liste des bloqués ne change plus entre deux passes.
- [ ] **Step 5: Écrire les règles de sollicitation** dans `ORCHESTRATOR.md` : ne jamais interrompre l'utilisateur sauf pour une action irréversible ou les trois portes humaines de `human-gates.md` (application Twitch et accès au dépôt demandés une seule fois au départ ; test réel sur le PC et l'iPad à la fin). Toute autre décision est prise et consignée dans `DECISIONS.md`.
- [ ] **Step 6: Lancer `check-orchestrator.sh`** ; attendu : `OK`.
- [ ] **Step 7: Commit** `feat: orchestrateur et sous-agents`.

### Task 2: Espace de travail et scènes par défaut

**Files:** Create `Cargo.toml` (workspace), `crates/core/src/scene.rs`, `crates/core/tests/scene.rs`

**Interfaces:**
- Produces : `struct Transform { x: f32, y: f32, w: f32, h: f32 }` (valeurs 0.0 à 1.0) ; `enum ItemKind { Screen, Webcam, Text(String), Countdown(CountdownId) }` ; `struct Scene { name: String, items: Vec<SceneItem> }` ; `fn default_scenes() -> Vec<Scene>`.

- [ ] **Step 1: Test `default_scenes_are_the_five_expected`** : `names == ["Démarrage","Jeu","Jeu + Webcam","Webcam","Fin"]` ; la scène « Jeu » contient un seul `Screen` plein cadre ; « Webcam » contient un seul `Webcam`.
- [ ] **Step 2: Lancer `cargo test -p core scene`** ; attendu : échec.
- [ ] **Step 3: Implémenter** `default_scenes` dans `scene.rs`. Webcam de « Jeu + Webcam » en incrustation dans un coin.
- [ ] **Step 4: Test `transform_is_clamped_inside_frame`** : un `Transform` qui dépasse le cadre est ramené dans 0..1 par `Transform::clamped(self) -> Transform`.
- [ ] **Step 5: Lancer `cargo test -p core`** ; attendu : PASS. Ajouter `C02` à `criteria.md`.
- [ ] **Step 6: Commit** `feat: scènes par défaut`.

### Task 3: Texte et compte à rebours

**Files:** Create `crates/core/src/countdown.rs`, test `crates/core/tests/countdown.rs`

**Interfaces:**
- Produces : `struct Countdown { target: SystemTime }` ; `fn remaining(&self, now: SystemTime) -> Duration` (zéro si la cible est passée) ; `fn display(&self, now: SystemTime) -> String` au format `MM:SS` (`HH:MM:SS` au-delà d'une heure).

- [ ] **Step 1: Tests** : cible dans 90 s donne `01:30` ; cible dans le passé donne `00:00` ; cible dans 3 661 s donne `01:01:01` ; une horloge qui recule ne fait pas paniquer.
- [ ] **Step 2: Lancer `cargo test -p core countdown`** ; attendu : échec.
- [ ] **Step 3: Implémenter** avec `duration_since(..).unwrap_or(Duration::ZERO)`.
- [ ] **Step 4: Lancer les tests** ; attendu : PASS.
- [ ] **Step 5: Commit** `feat: compte à rebours`.

### Task 4: Modèle de tchat et filtre de bots

**Files:** Create `crates/core/src/chat.rs`, `crates/core/src/bots.rs`, tests associés

**Interfaces:**
- Produces : `struct ChatMessage { id: String, login: String, display_name: String, text: String, badges: Vec<Badge>, fragments: Vec<Fragment> }` ; `struct BotFilter` avec `fn new(community: Vec<String>, personal: Vec<String>) -> Self`, `fn is_bot(&self, login: &str) -> bool`, `fn set_hide(&mut self, hide: bool)`, `fn visible(&self, m: &ChatMessage) -> bool`.

- [ ] **Step 1: Tests** : `is_bot("NIGHTBOT")` vrai si la liste contient `nightbot` ; `visible` faux pour un bot quand `hide` est actif et vrai sinon ; listes vides ne plantent pas ; pseudo Unicode (`Éléonore`) comparé sans erreur.
- [ ] **Step 2: Lancer `cargo test -p core bots`** ; attendu : échec.
- [ ] **Step 3: Implémenter** avec un `HashSet<String>` en minuscules.
- [ ] **Step 4: Lancer les tests** ; attendu : PASS.
- [ ] **Step 5: Commit** `feat: filtre de bots`.

### Task 5: Client Twitch (modération et envoi)

**Files:** Create `crates/twitch/src/client.rs`, `crates/twitch/tests/client.rs` (wiremock)

**Interfaces:**
- Consumes : `ChatMessage` (tâche 4).
- Produces : `trait TwitchApi { async fn ban_user(&self, user_id: &str, reason: &str) -> Result<(), TwitchError>; async fn add_moderator(&self, user_id: &str) -> Result<(), TwitchError>; async fn send_message(&self, text: &str) -> Result<(), TwitchError>; }` ; `enum TwitchError { Unauthorized, RateLimited { retry_after_secs: u64 }, Other(String) }`.

- [ ] **Step 1: Tests wiremock** : `ban_user` fait un POST sur `/helix/moderation/bans` avec `broadcaster_id` et `moderator_id` en paramètres et `{"data":{"user_id":..,"reason":..}}` ; `send_message` POST `/helix/chat/messages` avec `broadcaster_id`, `sender_id`, `message` ; réponse 401 donne `Unauthorized` ; réponse 429 donne `RateLimited`.
- [ ] **Step 2: Vérification par l'agent `verifier`** du chemin et du corps exacts de Add Channel Moderator dans la documentation Twitch (non vérifiés à ce jour) ; consigner dans `DECISIONS.md`.
- [ ] **Step 3: Lancer `cargo test -p twitch client`** ; attendu : échec.
- [ ] **Step 4: Implémenter** `HttpTwitch` avec reqwest ; autorisations requises : `moderator:manage:banned_users`, `channel:manage:moderators`, `user:read:chat`, `user:write:chat`.
- [ ] **Step 5: Lancer les tests** ; attendu : PASS.
- [ ] **Step 6: Commit** `feat: client Twitch`.

### Task 6: Réception du tchat, badges et emotes

**Files:** Create `crates/twitch/src/eventsub.rs`, `catalog.rs`, tests avec payloads fixes

**Interfaces:**
- Consumes : `ChatMessage`.
- Produces : `fn parse_chat_event(json: &str) -> Result<ChatMessage, ParseError>` ; `struct ImageCatalog` avec `fn badge_url(&self, set_id: &str, id: &str) -> Option<String>` et `fn emote_url(&self, emote_id: &str) -> Option<String>` ; `struct ChatStream` : `fn next(&mut self) -> Option<ChatMessage>`, reconnexion automatique à `wss://eventsub.wss.twitch.tv/ws`.

- [ ] **Step 1: Tests** : le payload de la documentation Twitch (badges `moderator`, `subscriber`, fragments texte et emote) donne le bon `ChatMessage` ; deux messages avec le même `message_id` n'en produisent qu'un ; un `session_reconnect` ne perd ni ne duplique de message.
- [ ] **Step 2: Lancer `cargo test -p twitch eventsub`** ; attendu : échec.
- [ ] **Step 3: Implémenter** avec tokio-tungstenite ; déduplication par `message_id` dans une fenêtre récente.
- [ ] **Step 4: Lancer les tests** ; attendu : PASS.
- [ ] **Step 5: Commit** `feat: réception du tchat`.

### Task 7: Serveur de tchat pour l'iPad

**Files:** Create `crates/chat-server/src/lib.rs`, tests axum

**Interfaces:**
- Consumes : `TwitchApi`, `BotFilter`, `ChatStream`.
- Produces : `fn router(state: AppState, token: String) -> axum::Router` ; routes `GET /?t=<jeton>` (page), `GET /ws?t=<jeton>` (messages), actions JSON `send`, `ban`, `mod`, `hide_user`.

- [ ] **Step 1: Tests** : sans jeton, `GET /` renvoie 401 ; avec un mauvais jeton, 401 ; une action `ban` appelle `TwitchApi::ban_user` une fois (faux client) ; un message de bot n'est pas diffusé quand le masquage est actif.
- [ ] **Step 2: Lancer `cargo test -p chat-server`** ; attendu : échec.
- [ ] **Step 3: Implémenter** ; jeton aléatoire généré au démarrage et affiché sous forme d'adresse et de code QR dans l'appli. Ajout du concepteur, car n'importe qui sur le Wi-Fi pourrait sinon modérer.
- [ ] **Step 4: Lancer les tests** ; attendu : PASS.
- [ ] **Step 5: Commit** `feat: serveur de tchat`.

### Task 8: Moteur de diffusion

**Files:** Create `crates/engine/src/lib.rs`, `fake.rs`, `obs.rs` (`#[cfg(windows)]`), tests

**Interfaces:**
- Consumes : `Scene`.
- Produces : `trait StreamEngine { fn apply_scene(&mut self, s: &Scene) -> Result<(), EngineError>; fn start_stream(&mut self, cfg: StreamConfig) -> Result<(), EngineError>; fn stop_stream(&mut self); fn set_volume(&mut self, ch: AudioChannel, v: f32); fn stats(&self) -> EngineStats; }` ; `struct EngineStats { bitrate_kbps: u32, dropped_frames: u32, fps: f32, cpu_pct: f32, gpu_pct: f32 }` ; `enum EngineError { WebcamMissing, ... }`.

- [ ] **Step 1: Tests sur `FakeEngine`** : `apply_scene` avec une webcam absente renvoie `WebcamMissing` sans panique et la scène « Jeu » reste applicable ; `set_volume(Mic, 1.5)` est borné à 1.0 ; `stats` renvoie des zéros avant le démarrage.
- [ ] **Step 2: Lancer `cargo test -p engine`** ; attendu : échec.
- [ ] **Step 3: Implémenter** le trait et `FakeEngine`.
- [ ] **Step 4: Implémenter `ObsEngine`** sous `cfg(windows)` avec libobs-wrapper (encodeur NVENC, sortie RTMP). L'agent `verifier` confirme d'abord ce que la bibliothèque oblige à embarquer ; consigner dans `DECISIONS.md`.
- [ ] **Step 5: Vérifier la compilation Windows** dans GitHub Actions (tâche 12) : `cargo check -p engine --target x86_64-pc-windows-msvc` ; attendu : succès.
- [ ] **Step 6: Commit** `feat: moteur de diffusion`.

### Task 9: Statistiques

**Files:** Create `crates/core/src/stats.rs`, test

**Interfaces:**
- Consumes : `EngineStats`.
- Produces : `struct StatsSnapshot { viewers: Option<u32>, uptime_secs: u64, engine: EngineStats }` ; `fn snapshot(engine: EngineStats, viewers: Option<u32>, started_at: Option<SystemTime>, now: SystemTime) -> StatsSnapshot`.

- [ ] **Step 1: Tests** : direct non démarré donne `uptime_secs == 0` ; démarré 3 600 s plus tôt donne 3 600 ; spectateurs inconnus donnent `None`.
- [ ] **Step 2: Lancer `cargo test -p core stats`** ; attendu : échec, puis implémenter et relancer ; attendu : PASS.
- [ ] **Step 3: L'agent `verifier` confirme** le champ de spectateurs de l'API Twitch Get Streams (non vérifié).
- [ ] **Step 4: Commit** `feat: statistiques`.

### Task 10: Authentification et configuration

**Files:** Create `crates/twitch/src/auth.rs`, `crates/core/src/config.rs`, tests

**Interfaces:**
- Produces : `fn store_token(t: &Token) -> Result<()>` et `fn load_token() -> Result<Option<Token>>` via le coffre de Windows (crate keyring) ; `struct Config { client_id: String, channel_login: String }` en fichier.

- [ ] **Step 1: Test** : le jeton n'apparaît jamais dans le fichier de configuration ni dans les journaux (recherche de la valeur dans les deux).
- [ ] **Step 2: Vérification par `verifier`** du flux d'authentification adapté à une appli de bureau ; consigner le choix dans `DECISIONS.md`.
- [ ] **Step 3: Implémenter, lancer `cargo test`** ; attendu : PASS.
- [ ] **Step 4: Commit** `feat: authentification`.

### Task 11: Interfaces web (fenêtre PC et page iPad)

**Files:** Create `ui/src/main/*`, `ui/src/chat/*`, `ui/tests/*.spec.ts`

**Interfaces:**
- Consumes : commandes Tauri et routes de la tâche 7.

- [ ] **Step 1: Tests Playwright** : la barre de scènes garde exactement les mêmes positions de boutons dans tous les modes ; tout menu déployable a une encoche qui change d'état ; chaque cible tactile fait au moins 44 px ; glisser et redimensionner un élément fonctionne avec `pointerType` souris, tactile et stylet ; la page de tchat à la taille d'un iPad affiche badges et emotes, un appui long ouvre « Bannir / Modérateur / Masquer », l'interrupteur de bots filtre.
- [ ] **Step 2: Lancer `npx playwright test`** ; attendu : échec.
- [ ] **Step 3: Implémenter** : aperçu avec glisser-déposer, ajout de texte et de compte à rebours dans une scène, mixeur à deux curseurs, bouton « Démarrer le direct », panneau de stats, page de tchat. Typographie choisie et documentée dans `DECISIONS.md`.
- [ ] **Step 4: Lancer les tests** ; attendu : PASS. Captures enregistrées pour le `design-critic`.
- [ ] **Step 5: Commit** `feat: interfaces`.

### Task 12: Assemblage Tauri, CI et dépôt

**Files:** Create `src-tauri/*`, `.github/workflows/build.yml`, `index.html`, `banner.png`, `README.md`

- [ ] **Step 1: Test CI** : le workflow sur `windows-latest` compile tout, lance `cargo test --workspace` et `cargo check -p engine` ; attendu : vert.
- [ ] **Step 2: Étape de déploiement** : après chaque déploiement réussi, déplacer le tag `deploye` sur le commit publié.
- [ ] **Step 3: Vérifier `index.html` et la bannière** présents ; ajouter `C12` à `criteria.md`.
- [ ] **Step 4: Commit** `feat: assemblage et CI`.

### Task 13: Passe finale récursive et remise

- [ ] **Step 1: Lancer `run-checks.sh`** ; tous les critères doivent passer.
- [ ] **Step 2: Lancer le `design-critic`** et boucler selon `ORCHESTRATOR.md` (maximum trois passes).
- [ ] **Step 3: Écrire `human-gates.md`** : application Twitch (identifiant), accès au dépôt, test réel sur le PC (direct de cinq minutes) et sur l'iPad ; rien d'autre ne doit rester.
- [ ] **Step 4: Remise** : résumé de `STATE.md` et liste des tâches bloquées.
