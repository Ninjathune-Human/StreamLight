# État

Généré par orchestrator/run-checks.sh le 2026-12-06T16:42:45Z.

## Critères

Résultat : 34 réussis sur 34.

| Id | Description | État |
|---|---|---|
| C01 | Fichiers de l'orchestrateur valides | réussi |
| C02 | Scènes par défaut et transform | réussi |
| C03 | Compte à rebours | réussi |
| C04 | Filtre de bots | réussi |
| C05 | Modèle de tchat | réussi |
| C06 | Client Twitch | réussi |
| C07 | Réception du tchat EventSub | réussi |
| C08 | Catalogue de badges et emotes | réussi |
| C09 | Serveur de tchat | réussi |
| C10 | Moteur de diffusion (FakeEngine, validation, volumes, stats) | réussi |
| C11 | Statistiques (durée, spectateurs, mesures du moteur) | réussi |
| C12 | Authentification Twitch (flux par code d'appareil, coffre, jeton jamais exposé) | réussi |
| C13 | Configuration (fichier JSON atomique, sans jeton) | réussi |
| C14 | Page de tchat iPad : suite Playwright (badges, emotes, appui long, interrupteur de bots, cibles de 44 px, XSS, reconnexion) | réussi |
| C15 | Page de tchat versionnée identique à une reconstruction | réussi |
| C16 | Page de tchat servie par le vrai serveur : marqueur, politique CSP, badges, hide_bots | réussi |
| C17 | Fenêtre principale : logique pure (aimantation, bornes de Transform::clamped, compte à rebours, réducteur de scènes) | réussi |
| C18 | Fenêtre principale : suite Playwright (bureau et iPad : positions des boutons, encoches, cibles de 44 px, glisser et redimensionner souris, tactile et stylet, ajout, édition, suppression, mixeur, direct, stats, webcam absente, connexion, XSS, CSP) | réussi |
| C19 | Fenêtre principale : la construction de production réussit, sans mock (aucune chaîne __mock) et avec une CSP stricte (aucune origine distante hors ipc) | réussi |
| C20 | Coeur de l'application (commandes, scènes JSON et persistance, connexion, clé de diffusion jamais exposée, jumelage du tchat, concurrence) | réussi |
| C21 | Fichiers du dépôt : vitrine (index.html, banner.png 1280x320, README), enveloppe Tauri (licence, workspace vide, cwd du hook de construction, CSP identique à la fenêtre, capacité minimale), workflow (permissions minimales, actions officielles, tag après déploiement), sans tiret cadratin ni emoji | réussi |
| C22 | Hôte de l'application (premier lancement, validation de la configuration, une seule configuration par lancement, jumelage du tchat, connexion) | réussi |
| C23 | Connexion Twitch : un identifiant client refusé (HTTP 400 ou 401) est distingué d'une erreur serveur et du réseau, sans secret dans le message | réussi |
| C24 | Modification de l'identifiant et de la chaîne depuis le menu Twitch (jeton effacé si l'identifiant change, refus pendant un direct, entrée du menu, annulation) | réussi |
| C25 | Diagnostic du moteur : choix de la webcam physique et du moniteur principal, journal tournant sans secret, sources muettes signalées dans l'état (la partie libobs ne se vérifie que sous Windows) | réussi |
| C26 | Aperçu réel de l'écran et de la webcam : budget de coût, encodage JPEG, commande get_preview de bout en bout, bascule dans le menu Statistiques, coupure par le backend et fenêtre masquée (la lecture de l'image par libobs ne se vérifie que sous Windows ; unsafe isolé dans un seul module, vérifié par C21) | réussi |
| C27 | Choix de la caméra (liste vue par libobs, choix global enregistré à côté des scènes, panneau de l'élément Webcam avec encoche), aperçu de la webcam impossible signalé dans l'interface, cadence de l'aperçu hors direct et en direct | réussi |
| C28 | Fenêtre d'aperçu native : entrée dans le menu Statistiques, attache, redimensionnement et retrait de l'affichage, géométrie mémorisée, retrait avant destruction de la fenêtre (le rendu GPU et la fenêtre Tauri ne se vérifient que sous Windows) | réussi |
| C29 | Webcam partagée : une seule source webcam pour toutes les scènes, la caméra n'est ouverte qu'une fois (modèle d'une caméra DirectShow exclusive, moteur factice qui refuse une seconde ouverture ; la réouverture réelle ne se vérifie que sous Windows) | réussi |
| C30 | Choix du micro et mixeur visible : choix explicite (Broadcast et périphériques virtuels choisissables, repli sur le défaut si absent), enregistrement dans audio.json, muet, niveaux en direct, menu avec encoche, curseurs (la mesure réelle par libobs et le changement de périphérique à chaud ne se vérifient que sous Windows) | réussi |
| C31 | Aperçu de la webcam : un aperçu impossible passager (caméra en cours d'ouverture) est réessayé au plus toutes les 3 s et se rétablit, et le journal des redimensionnements de la fenêtre native est limité (une ligne par 500 ms au plus, dernière taille conservée) | réussi |
| C32 | Vumètres du micro et du jeu (24 segments de -60 à 0 dB, repère de crête, témoin d'écrêtage, graduation, « pas de signal » quand le moteur ne renvoie rien) et menu Paramètres qui regroupe aperçu, caméra et micro, avec diagnostic des niveaux (la mesure réelle par libobs et son unité ne se vérifient que sous Windows) | réussi |
| C33 | ON AIR en haut du Stream : grisé hors direct, rouge lumineux en direct d'après l'état réel, role status avec libellé En direct ou Hors antenne, sans décalage de mise en page | réussi |
| C34 | Miroir de la webcam : option par élément Webcam (désactivée par défaut, enregistrée dans scenes.json, anciens fichiers lisibles, ignorée hors webcam), échelle horizontale négative dans la scène et image d'aperçu retournée ; ON AIR agrandi et badge En direct supprimé (le rendu réel du miroir sous Windows ne se vérifie pas ici) | réussi |

## Tâches

Aucune tâche suivie pour le moment.
États possibles : à faire, en cours, terminée, bloquée.
