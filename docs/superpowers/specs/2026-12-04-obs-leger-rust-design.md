# OBS léger en Rust : conception

Date : 2026-12-04. Statut : en attente d'approbation.

## 1. Intention

Remplacer OBS, dont l'interface est trop complexe, par une appli Windows simple pour streamer sur Twitch. Le streamer n'a que deux sources, l'écran du PC et la webcam, et veut les choisir, les placer et basculer entre quelques scènes sans effort. Il veut aussi converser avec son tchat Twitch depuis un iPad posé comme second écran pendant qu'il joue.

Pourquoi : la difficulté d'OBS est son interface, pas ses performances. Le projet cherche la simplicité d'usage, pas la minimisation du moteur.

## 2. Objectifs de la version 1

### Diffusion
- Deux sources : écran du PC et webcam.
- Cinq scènes prêtes à l'emploi, changées en un clic :
  1. Démarrage (avec compte à rebours de lancement de session)
  2. Jeu seul
  3. Jeu + webcam
  4. Webcam seule
  5. Fin de stream
  La scène « Démarrage » est un ajout du concepteur à la liste demandée (jeu, jeu+webcam, webcam, fin).
- Éléments ajoutables à une scène : texte, compte à rebours.
- Positionner et redimensionner directement sur l'aperçu, à la souris ou au doigt. Pas d'arborescence de sources ni de fenêtre de propriétés.
- Mixeur : micro et son du PC, un curseur chacun (hypothèse du concepteur, le son n'a pas été discuté).
- Envoi vers Twitch en un bouton « Démarrer le direct », encodage matériel NVENC sur RTX 3080.

### Stats
Section dédiée : nombre de spectateurs (API Twitch), durée du direct, débit, images perdues, charge CPU et GPU. Liste par défaut, à corriger si besoin.

### Tchat, sur le PC et sur l'iPad
- Lire et écrire dans le tchat de la chaîne.
- Actions de base : bannir, nommer modérateur, masquer un utilisateur.
- Identifier les bots et pouvoir les filtrer : liste communautaire tierce (Twitch Insights) plus liste personnelle, avec un interrupteur « masquer les bots ». Twitch ne fournit pas d'indicateur officiel : le repérage sera imparfait.
- Affichage des badges et emotes Twitch (globaux et de la chaîne). Les emotes tierces (7TV, BTTV) ne sont pas demandées.
- Côté iPad : page web servie par le PC sur le réseau local, tactile et stylet, ouverte comme une appli.

## 3. Hors version 1 (étape 2 et plus)

- Avatar virtuel animé par le visage en temps réel : MediaPipe Face Landmarker (blendshapes et orientation de la tête) pour le suivi, avatar au format VRM affiché avec three.js et three-vrm, utilisé comme une source de plus. Le point délicat est de l'injecter dans le moteur de diffusion (voir section 7).
- Gestion de la monétisation Twitch : à prévoir comme demandes d'autorisations supplémentaires. Rien n'a été vérifié.

## 4. Non-objectifs et anti-objectifs

- Non-objectifs : plus de deux sources, plugins, filtres vidéo avancés, multi-plateformes (YouTube...), macOS et Linux.
- Anti-objectifs : retomber dans la complexité d'OBS (menus profonds, fenêtres de propriétés, une même fonction accessible de plusieurs façons). Ce serait un échec même si tout fonctionne.

## 5. Contraintes

- PC Windows, GPU NVIDIA RTX 3080. iPad Pro M4 comme second écran. Pas de Mac.
- Design : sobre, élégant, minimaliste, inspiré des sites et présentations d'architectes contemporains, avec un soin particulier pour la typographie. Une fonction n'existe qu'à un seul endroit. Un minimum de boutons et de clics. Chaque menu qui se déploie porte une encoche indiquant son état (développé ou replié). Une commande qui apparaît dans plusieurs modes garde exactement la même place.
- Compatible souris, tactile et stylet (PC et iPad).
- Dépôt GitHub : une bannière jointe ou créée, et un `index.html` de présentation pour le déploiement web. Après chaque déploiement réussi dans le workflow, une étape déplace le tag `deploye` sur le commit publié.

## 6. Approches considérées

- **A. Interface neuve sur le moteur d'OBS.** Liaisons Rust vers libobs (libobs-wrapper), qui offrent scènes, sources, enregistrement et streaming. Moteur éprouvé (capture, NVENC, RTMP). Inconvénient : le moteur n'est pas minuscule sur le disque, dépend d'un projet tiers, et ce qu'il faut embarquer n'est pas vérifié.
- **B. Moteur entièrement maison.** Capture avec windows-capture ou scap, puis webcam, composition, son, encodage et RTMP à assembler. Le plus léger mais de loin le plus gros chantier.
- **C. Rust qui pilote FFmpeg.** Rapide à démarrer, mais changer de scène en direct et animer texte et compte à rebours est difficile (non vérifié ici).

**Retenue : A**, proposée par le concepteur et non contredite par le streamer. À confirmer à la relecture. Possibilité de remplacer le moteur plus tard sans toucher à l'interface.

Interface : Tauri (technologie web), un seul code pour la fenêtre PC et la page iPad. C'est un choix du concepteur, pas une décision du streamer.

## 7. Points techniques à valider par le développeur

Vérifiés dans la documentation Twitch :
- Bannir et débannir : API Ban User, autorisation `moderator:manage:banned_users`.
- Nommer un modérateur : API Add Channel Moderator, autorisation `channel:manage:moderators`.
- Lire le tchat : EventSub `channel.chat.message`. Écrire : API Send Chat Message. Autorisations `user:read:chat`, `user:write:chat`.
- Badges et emotes : chaque message contient ses badges, l'API fournit les images des badges et emotes globaux et de la chaîne.

À valider, non vérifié :
1. Ce que libobs-wrapper oblige à embarquer ou à installer, et sa maintenance.
2. Le flux d'authentification Twitch adapté à une appli de bureau (inscription d'une application Twitch, stockage sûr du jeton).
3. Accès de l'iPad à la page de tchat sur le réseau local : le mode « appli installée » peut exiger une connexion sécurisée, ce qu'une adresse locale en http n'offre pas. Prévoir une solution (par exemple un certificat local) ou accepter l'ouverture dans Safari.
4. Injection de l'avatar dans le moteur (étape 2).

## 8. Laissé au développeur

Découpage des modules, choix des bibliothèques d'interface web, format de sauvegarde des scènes, port du serveur local, gestion des erreurs réseau et des reconnexions.

## 9. Décisions prises par le concepteur (à vérifier)

- Moteur retenu : A (section 6).
- Technologie d'interface : Tauri.
- Cinquième scène « Démarrage ».
- Mixeur micro et son PC.
- Liste des stats affichées.
- Repérage des bots par liste communautaire et liste personnelle.
- Avatar et monétisation en étape 2.
