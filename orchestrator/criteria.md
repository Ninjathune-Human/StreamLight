# Critères d'acceptation
#
# Un critère par ligne, exactement quatre champs : `Cnn | description | commande | attendu`.
# Le séparateur est le caractère `|`. Il est interdit à l'intérieur d'un champ.
# Une commande qui a besoin d'un tube, de `||` ou de tout autre `|` doit être placée dans un script
# sous orchestrator/checks/ ; le critère appelle alors ce script (voir orchestrator/checks/README.md).
# La commande est exécutée avec `bash -c` depuis la racine du dépôt ; le code de sortie 0 signifie réussi.
# La colonne `attendu` documente le résultat pour les humains.
# Les lignes vides et les lignes commençant par `#` sont ignorées ; toute autre ligne invalide est une erreur.
# Règle : une commande de critère cible un binaire de test (--test nom), jamais un simple filtre de nom, car un filtre qui ne correspond à rien réussit sans rien tester.
# Seuls les critères dont la commande fonctionne déjà sont ajoutés. Chaque tâche ajoute ses lignes en fin de fichier.

C01 | Fichiers de l'orchestrateur valides | bash orchestrator/check-orchestrator.sh | affiche OK
C02 | Scènes par défaut et transform | bash orchestrator/checks/need-tests.sh cargo test -p studio-core | tous les tests passent
C03 | Compte à rebours | bash orchestrator/checks/need-tests.sh cargo test -p studio-core --test countdown | 11 tests passent
C04 | Filtre de bots | bash orchestrator/checks/need-tests.sh cargo test -p studio-core --test bots | tous les tests passent
C05 | Modèle de tchat | bash orchestrator/checks/need-tests.sh cargo test -p studio-core --test chat | tous les tests passent
C06 | Client Twitch | bash orchestrator/checks/need-tests.sh cargo test -p studio-twitch --test client | tous les tests passent
C07 | Réception du tchat EventSub | bash orchestrator/checks/need-tests.sh cargo test -p studio-twitch --test eventsub | tous les tests passent
C08 | Catalogue de badges et emotes | bash orchestrator/checks/need-tests.sh cargo test -p studio-twitch --test catalog | tous les tests passent
C09 | Serveur de tchat | bash orchestrator/checks/need-tests.sh cargo test -p studio-chat-server --test server | tous les tests passent
C10 | Moteur de diffusion (FakeEngine, validation, volumes, stats) | bash orchestrator/checks/need-tests.sh cargo test -p studio-engine --test engine | tous les tests passent
C11 | Statistiques (durée, spectateurs, mesures du moteur) | bash orchestrator/checks/need-tests.sh cargo test -p studio-engine --test stats | tous les tests passent
C12 | Authentification Twitch (flux par code d'appareil, coffre, jeton jamais exposé) | bash orchestrator/checks/need-tests.sh cargo test -p studio-twitch --test auth | tous les tests passent
C13 | Configuration (fichier JSON atomique, sans jeton) | bash orchestrator/checks/need-tests.sh cargo test -p studio-core --test config | tous les tests passent
C14 | Page de tchat iPad : suite Playwright (badges, emotes, appui long, interrupteur de bots, cibles de 44 px, XSS, reconnexion) | cd ui && npx playwright test chat.spec.ts | tous les tests passent (Playwright sort en erreur si aucun test n'est trouvé)
C15 | Page de tchat versionnée identique à une reconstruction | cd ui && npm run check:chat | affiche « page.html et page.csp à jour »
C16 | Page de tchat servie par le vrai serveur : marqueur, politique CSP, badges, hide_bots | bash orchestrator/checks/need-tests.sh cargo test -p studio-chat-server --test server | tous les tests passent
C17 | Fenêtre principale : logique pure (aimantation, bornes de Transform::clamped, compte à rebours, réducteur de scènes) | cd ui && npx playwright test --project=unit | 40 tests passent (Playwright sort en erreur si aucun test n'est trouvé)
C18 | Fenêtre principale : suite Playwright (bureau et iPad : positions des boutons, encoches, cibles de 44 px, glisser et redimensionner souris, tactile et stylet, ajout, édition, suppression, mixeur, direct, stats, webcam absente, connexion, XSS, CSP) | cd ui && npx playwright test --project=main-desktop --project=main-ipad | tous les tests passent (Playwright sort en erreur si aucun test n'est trouvé)
C19 | Fenêtre principale : la construction de production réussit, sans mock (aucune chaîne __mock) et avec une CSP stricte (aucune origine distante hors ipc) | cd ui && npm run build:main && npm run typecheck && ! grep -rq __mock dist/main | affiche « fenêtre principale construite » et tsc sans erreur
C20 | Coeur de l'application (commandes, scènes JSON et persistance, connexion, clé de diffusion jamais exposée, jumelage du tchat, concurrence) | bash orchestrator/checks/need-tests.sh cargo test -p studio-app --test app | 63 tests passent
C21 | Fichiers du dépôt : vitrine (index.html, banner.png 1280x320, README), enveloppe Tauri (licence, workspace vide, cwd du hook de construction, CSP identique à la fenêtre, capacité minimale), workflow (permissions minimales, actions officielles, tag après déploiement), sans tiret cadratin ni emoji | bash orchestrator/checks/check-repo-files.sh | affiche « fichiers du dépôt conformes » (vérification statique : rien n'est compilé)
C22 | Hôte de l'application (premier lancement, validation de la configuration, une seule configuration par lancement, jumelage du tchat, connexion) | bash orchestrator/checks/need-tests.sh cargo test -p studio-app --test host | 24 tests passent
C23 | Connexion Twitch : un identifiant client refusé (HTTP 400 ou 401) est distingué d'une erreur serveur et du réseau, sans secret dans le message | bash orchestrator/checks/need-tests.sh cargo test -p studio-twitch --test auth demarrage_ && bash orchestrator/checks/need-tests.sh cargo test -p studio-app --test app connexion_ | tous les tests passent
C24 | Modification de l'identifiant et de la chaîne depuis le menu Twitch (jeton effacé si l'identifiant change, refus pendant un direct, entrée du menu, annulation) | bash orchestrator/checks/need-tests.sh cargo test -p studio-app --test host -- changer_ la_modification && cd ui && npx playwright test --project=main-desktop -g "modifier l.identifiant" | tous les tests passent
C25 | Diagnostic du moteur : choix de la webcam physique et du moniteur principal, journal tournant sans secret, sources muettes signalées dans l'état (la partie libobs ne se vérifie que sous Windows) | bash orchestrator/checks/need-tests.sh cargo test -p studio-engine --test diag && bash orchestrator/checks/need-tests.sh cargo test -p studio-app --test app sources_qui_ne_produisent_rien | tous les tests passent
C26 | Aperçu réel de l'écran et de la webcam : budget de coût, encodage JPEG, commande get_preview de bout en bout, bascule dans le menu Statistiques, coupure par le backend et fenêtre masquée (la lecture de l'image par libobs ne se vérifie que sous Windows ; unsafe isolé dans un seul module, vérifié par C21) | bash orchestrator/checks/need-tests.sh cargo test -p studio-engine --test diag -- budget appel_lent encodage_jpeg && bash orchestrator/checks/need-tests.sh cargo test -p studio-app --test app apercu && cd ui && npx playwright test --project=main-desktop -g "aperçu réel" | tous les tests passent
C27 | Choix de la caméra (liste vue par libobs, choix global enregistré à côté des scènes, panneau de l'élément Webcam avec encoche), aperçu de la webcam impossible signalé dans l'interface, cadence de l'aperçu hors direct et en direct | bash orchestrator/checks/need-tests.sh cargo test -p studio-app --test app choix_de_camera && bash orchestrator/checks/need-tests.sh cargo test -p studio-engine --test diag && cd ui && npx playwright test --project=main-desktop --project=main-ipad -g "choix de la caméra" && npx playwright test --project=main-desktop -g "webcam impossible" && npx playwright test --project=main-desktop -g "cadence de 100" | tous les tests passent
