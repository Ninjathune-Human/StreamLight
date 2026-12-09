# Tranche « Vocal » : le son des coéquipiers à part dans le mixeur

Date : 2026-12-09. Validé par l'utilisateur (« Niveau 2 », puis « Ok » sur la conception).

## Intention

L'utilisateur discute avec ses coéquipiers sur Yapfast (client Discord natif, `yapfast.exe`). Il veut
régler et couper leur voix à l'antenne indépendamment du son du jeu.

## Buts

- Une tranche « Vocal » dans le mixeur, identique aux autres : vumètre, volume, Actif/Coupé.
- Le choix de la sortie audio captée se fait dans Paramètres, ligne « Vocal », liste des sorties
  audio de Windows, « Aucun » par défaut.
- La tranche n'apparaît que si une sortie est choisie.
- Le vocal suit toutes les scènes, comme le Bureau.
- Choix de la sortie, volume et coupure sont mémorisés dans `audio.json`.

## Hors périmètre

- Capture par application (`wasapi_process_output_capture`).
- Une tranche par coéquipier.
- Raccourci Stream Deck pour couper le vocal.
- Réglage par scène.

## À ne pas faire

- Aucun doublon : la source Bureau reste sur la sortie par défaut, elle n'est pas modifiée.
- Aucun `unsafe` hors de `crates/engine/src/preview_gpu.rs`.
- Les tranches Micro et Bureau ne changent ni de place ni de comportement.
- Sans sortie choisie, rien ne change pour l'utilisateur : pas de tranche, pas de source créée.

## Pistes étudiées

- **A. Sortie dédiée (retenue).** Le casque JBL Quantum 600 se déclare à Windows sous deux sorties,
  « JBL QUANTUM600 GAME » et « JBL QUANTUM600 CHAT » (manuel JBL). Yapfast joue sur CHAT, le jeu sur
  GAME (sortie par défaut). StreamLight capte CHAT avec une seconde source `wasapi_output_capture`.
  Aucun doublon, rien de nouveau à embarquer.
- **B. Capture par application.** Écartée : la source OBS n'utilise que
  `PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE` (lu dans `plugins/win-wasapi/win-wasapi.cpp`),
  donc la voix resterait aussi dans Bureau ; et la recherche de fenêtre exige `IsWindowVisible`, donc
  Yapfast rangé dans la zone de notification ne serait pas trouvé.
- **C. Bureau « sauf Yapfast ».** Écartée : mode d'exclusion non exposé par OBS, code natif requis.

## Décisions

- Moteur : `AudioChannel::Voice`, seconde source `wasapi_output_capture` (constante `SRC_DESKTOP`
  existante) dont `device_id` est la sortie choisie. Ajoutée à chaque scène comme le Bureau.
- Place dans le mixeur : Micro, Bureau, **Vocal**, Musique. La Musique apparaît et disparaît selon la
  scène ; placée en dernier, elle ne déplace aucune autre tranche. (Écart assumé avec l'annonce faite
  à l'utilisateur, « après Musique », pour respecter sa règle : une commande garde sa place.)
- Libellé : « Vocal ». Même typographie et mêmes boutons que les autres tranches.
- Sortie choisie mais absente (casque éteint) : la tranche reste, avec le même traitement que le
  micro introuvable. Pas d'erreur bloquante.
- La liste proposée exclut « Par défaut » : choisir la sortie par défaut doublerait le Bureau. Si la
  sortie choisie devient la sortie par défaut de Windows, le signaler dans la ligne « Vocal ».

## Laissé à l'implémentation

- Nom et forme des commandes (suivre `list_microphones` / `set_microphone`), mise à jour du contrat.
- Structure dans `audio.json`, rétrocompatible avec les fichiers existants.
- Tests : app (persistance, absence de source sans choix, canal coupé au démarrage), UI (tranche
  masquée sans choix, ordre des tranches, largeur des libellés sur PC, iPad, iPhone), captures.

## Vérification humaine (Windows)

1. Yapfast sur CHAT, jeu coupé, un coéquipier parle : seul le vumètre Vocal bouge.
2. Jeu seul : seul le vumètre Bureau bouge.
3. En direct, les deux : la voix n'est pas doublée ; Coupé sur Vocal la retire de l'antenne sans
   toucher au jeu ni à l'écoute dans le casque.
4. Casque éteint puis rallumé : la tranche reprend sans relancer StreamLight.
