# Plan : tranche Vocal

Spec : `docs/superpowers/specs/2026-12-09-tranche-vocal-design.md`. Un commit, une version.

1. Tests d'abord
   - `crates/engine/tests/audio.rs` : les sorties proposées excluent la sortie par défaut.
   - `crates/app/tests/app.rs` : validation et enregistrement de la sortie, aucune source sans choix, volume et coupure du Vocal sans effet sur Micro et Bureau, choix, volume et coupure rétablis au démarrage, `audio.json` mal typé ou hors bornes.
   - `src-tauri/tests/commands.rs` : commandes `list_voice_outputs` et `set_voice_output`, clés camelCase.
   - `ui/tests/main.spec.ts` : tranche masquée sans choix, ligne Paramètres, ordre, mêmes contrôles, sortie absente, quatre tranches sans débordement (PC, iPad, iPhone), captures.
2. Moteur : `AudioChannel::Voice`, méthodes `voice_output_devices`, `set_voice_device`, `voice_level` (défauts vides) ; `FakeEngine` ; `ObsEngine` (quatre canaux, `voice_item` après le bureau, source `{scène}::vocal` sur `device_id` choisi, jamais de repli).
3. Application : `ChannelDto::Voice`, `VoiceOutputsDto`, champs de `LevelsDto`, préférences `voiceOutput`, `voiceVolume`, `voiceMuted`, commandes.
4. Interface : api.ts (types, appels, simulation), ligne Vocal de Paramètres, tranche `data-canal="Voice"` entre Jeu et Musique, quatre colonnes, console étroite du PC.
5. Critère C55, point humain 38, décision, `run-checks.sh`.

Limite connue : non vérifiable sous Linux (énumération réelle des sorties, clé `device_id` d'une sortie non par défaut, `obs.rs` non compilé hors Windows).
