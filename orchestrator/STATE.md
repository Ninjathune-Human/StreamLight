# État

Généré par orchestrator/run-checks.sh le 2026-12-07T01:18:16Z.

## Critères

Résultat : 41 réussis sur 41.

| Id | Description | État |
|---|---|---|
| C01 | Fichiers de l'orchestrateur valides | réussi |
| C02 | Scènes par défaut et transform | réussi |
| C03 | Compte à rebours : une durée enregistrée (jamais une échéance), durée entière figée sans départ, décroissance depuis l'instant de départ, 00:00 à zéro, horloge qui recule sans panique | réussi |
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
| C17 | Fenêtre principale : logique pure (aimantation, bornes de Transform::clamped, compte à rebours en durée figée, réducteur de scènes dont le Fond fixe et son thème, contrat de 30 commandes) | réussi |
| C18 | Fenêtre principale : suite Playwright (bureau et iPad : positions des boutons, encoches, cibles de 44 px, glisser et redimensionner souris, tactile et stylet, ajout, édition, suppression, mixeur, direct, stats, webcam absente, connexion, XSS, CSP) | réussi |
| C19 | Fenêtre principale : la construction de production réussit, sans mock (aucune chaîne __mock) et avec une CSP stricte (aucune origine distante hors ipc) | réussi |
| C20 | Coeur de l'application (commandes, scènes JSON et persistance, connexion, clé de diffusion jamais exposée, jumelage du tchat, concurrence) | réussi |
| C21 | Fichiers du dépôt : vitrine (index.html, banner.png 1280x320, README), enveloppe Tauri (licence, workspace vide, cwd du hook de construction, CSP identique à la fenêtre, capacité minimale), workflow (permissions minimales, actions officielles, tag après déploiement), sans tiret cadratin ni emoji | réussi |
| C22 | Hôte de l'application (premier lancement, validation de la configuration, une seule configuration par lancement, jumelage du tchat, connexion) | réussi |
| C23 | Connexion Twitch : un identifiant client refusé (HTTP 400 ou 401) est distingué d'une erreur serveur et du réseau, sans secret dans le message | réussi |
| C24 | Modification de l'identifiant et de la chaîne depuis le menu Twitch (jeton effacé si l'identifiant change, refus pendant un direct, entrée du menu, annulation) | réussi |
| C25 | Diagnostic du moteur : choix de la webcam physique et du moniteur principal, journal tournant sans secret, sources muettes signalées dans l'état (la partie libobs ne se vérifie que sous Windows) | réussi |
| C26 | Aperçu image supprimé : plus de commande get_preview, de rendu JPEG, de bascule Aperçu ni de dépendance jpeg-encoder (l'affichage natif libobs le remplace, voir C35) ; unsafe isolé dans un seul module, vérifié par C21 | réussi |
| C27 | Choix de la caméra (liste vue par libobs, choix global enregistré à côté des scènes, menu Paramètres avec encoche) | réussi |
| C28 | Aperçu natif détachable : attache, déplacement, masquage et retrait de l'affichage, géométrie mémorisée de la fenêtre détachée, retrait avant destruction de la fenêtre, bouton Détacher et Rattacher au même endroit (le rendu GPU et la fenêtre Tauri ne se vérifient que sous Windows) | réussi |
| C29 | Webcam partagée : une seule source webcam pour toutes les scènes, la caméra n'est ouverte qu'une fois (modèle d'une caméra DirectShow exclusive, moteur factice qui refuse une seconde ouverture ; la réouverture réelle ne se vérifie que sous Windows) | réussi |
| C30 | Choix du micro et mixeur visible : choix explicite (Broadcast et périphériques virtuels choisissables, repli sur le défaut si absent), enregistrement dans audio.json, muet, niveaux en direct, menu avec encoche, curseurs (la mesure réelle par libobs et le changement de périphérique à chaud ne se vérifient que sous Windows) | réussi |
| C31 | Le journal des redimensionnements de la fenêtre native est limité (une ligne par 500 ms au plus, dernière taille conservée) | réussi |
| C32 | Vumètres du micro et du jeu à deux barres de 24 segments de -60 à 0 dB (mêmes valeurs sur les deux barres en attendant les niveaux par canal), repère de crête, témoin d'écrêtage, graduation, « pas de signal » quand le moteur ne renvoie rien, tranches de mixeur avec fader vertical et bouton Actif/Coupé, et menu Paramètres qui regroupe caméra et micro, avec diagnostic des niveaux (la mesure réelle par libobs et son unité ne se vérifient que sous Windows) | réussi |
| C33 | ON AIR et état du flux sur la vidéo Résultat : bandeau plat collé au-dessus du cadre et de sa largeur, grisé hors direct, rouge en direct d'après l'état réel, role status avec libellé En direct ou Hors antenne, sans décalage ni recouvrement du rectangle natif ; durée du direct dans la barre du haut ; état du flux (stable, images perdues, débit nul, débit, spectateurs, mesures du moteur seulement si elles existent) visible sans clic, logique pure testée à part | réussi |
| C34 | Miroir de la webcam : option par élément Webcam (désactivée par défaut, enregistrée dans scenes.json, anciens fichiers lisibles, ignorée hors webcam), échelle horizontale négative dans la scène (flux Twitch, fenêtre native et cadre Résultat suivent) ; badge En direct supprimé et ON AIR en bandeau plat sur le Résultat depuis R1 (le rendu réel du miroir sous Windows ne se vérifie pas ici) | réussi |
| C35 | Aperçu natif intégré : cadre Résultat dans la fenêtre principale (rectangle signalé en pixels physiques, suivi du redimensionnement et du défilement, masqué sous un menu ou une boîte de dialogue), affichage libobs enfant de la fenêtre principale, Détacher et Rattacher, plan et résultat côte à côte en large et empilés en étroit en 16:9 (le rendu, l'échelle d'écran, le second écran et l'ordre des fenêtres ne se vérifient que sous Windows) | réussi |
| C36 | Scènes animées : élément Fond (plein cadre, au plus bas, fixe), chargeur de thèmes (livrés et utilisateur, l'utilisateur prévaut, thème invalide ignoré avec journal), scène Pause avant Fin, migration de scenes.json en version 2 (ajoute Pause et Fond, une seule fois, ancien fichier gardé), menu Thème avec encoche, option Couper le micro en Pause (désactivée par défaut), compte à rebours en durée (départ à pleine durée au lancement du direct et à chaque arrivée de sa scène, relancé si la durée change, retour à la durée entière à l'arrêt), thème Nocturne conforme (rien du rendu libobs, de la boucle sans raccord, du décodage matériel ni de l'installateur ne se vérifie sous Linux) | réussi |
| C37 | Régie R1 (interface seule) : pleine fenêtre et séparateur déplaçable et mémorisé, ON AIR collé à la vidéo Résultat, durée et état du flux visibles, scènes en vignettes (touches 1 à 9), calques avec réglage de l'élément, tranches de mixeur et vumètres à deux barres, menu Paramètres unique (caméra, micro, pause, iPad), Archivo et jetons sombres, rectangle de la vidéo native suivant le séparateur en pixels physiques (le rendu réel de la vidéo, la fluidité et la lisibilité d'Archivo ne se vérifient que sous Windows) | réussi |
| C38 | Texte net dans la vidéo : taille de police calculée pour que la source rendue soit au moins aussi haute que la boîte (jamais agrandie), bornée et sûre pour les valeurs non finies, réglages JSON de text_gdiplus (police Segoe UI Semibold, taille, anticrénelage, texte échappé), police et taille gardées à chaque mise à jour du compte à rebours dans le moteur factice (l'application des réglages par libobs, la netteté réelle et la hauteur de ligne GDI+ ne se vérifient que sous Windows) | réussi |
| C39 | Musique des scènes d'attente : élément Musique (un par scène, sans boîte, nom de fichier simple validé, anciens scenes.json lisibles), dossier des musiques et commandes list_music et open_music_folder (extensions, taille, noms ignorés avec journal), canal Music du mixeur (volume et coupure enregistrés dans audio.json, niveaux, pas de signal sans musique à l'antenne), avertissement si le fichier a disparu, interface (Ajouter, Calques, menu du fichier, note sur la vignette, tranche Musique visible seulement si une scène en a, trois tranches dans la console, Micro et Jeu immobiles) ; la lecture réelle, la boucle sans raccord et l'ouverture de l'explorateur ne se vérifient que sous Windows (obs.rs et src-tauri ne sont pas compilés sous Linux) | réussi |
| C40 | Tchat à l'antenne (phase 1) : couleur du pseudo (normalisée, absente tolérée), retraits Twitch (message, auteur, tchat vidé), crate de rendu (couleurs lisibles, badges, emotes, mentions, mots longs, fondu du haut, rectangles des emotes, temps de rendu), images et cache borné à 256 avec repli, glissement latéral de 300 ms (bord le plus proche, décélération, entrée et sortie), calque côté application (4 rendus par seconde au plus, jamais masqué, deux fichiers alternés, re-rendu à la bonne taille, mémoire bornée), état tchat.json et commandes get_chat_layer et set_chat_layer, interface (bouton à largeur fixe, boîte commune dans le Plan, rang Tchat sans Supprimer, enregistrement à la fin du geste) ; le rendu réel par libobs, la transparence sur le jeu, la fluidité du glissement et l'absence d'images perdues ne se vérifient que sous Windows (obs.rs et src-tauri ne sont pas compilés sous Linux) | réussi |
| C41 | Tchat à l'antenne (phase 2, mode hybride) : emote animée connue par le champ format de Twitch (absent : fixe) et URL du GIF, rendu hybride (emotes animées entièrement visibles non peintes, 16 au plus et les plus récentes, emote à cheval sur le fondu ou sans image fixe peinte, rectangles rendus), cache de GIF (une seule requête, signature GIF, échecs retenus, identifiants hostiles refusés, dossier borné à 64 fichiers), modes animé et économe du calque (tout peint en économe, GIF indisponible : emote fixe, nouveau rendu à chaque bascule, ordre d'application sans emote manquante ni doublée), emotes qui suivent le glissement du panneau (même décalage, 16 au plus, rien si masqué), détection du jeu par la charge du direct sans unsafe (immédiat vers l'économe, 10 s de calme pour revenir, mesure toutes les 2 s) ; la lecture réelle des GIF par libobs, le suivi pendant le glissement, l'absence de clignotement à la bascule et les images perdues ne se vérifient que sous Windows (obs.rs n'est pas compilé sous Linux) | réussi |

## Tâches

Aucune tâche suivie pour le moment.
États possibles : à faire, en cours, terminée, bloquée.
