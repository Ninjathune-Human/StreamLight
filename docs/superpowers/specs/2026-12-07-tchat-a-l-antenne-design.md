# Tchat à l'antenne : conception

Statut : demandé par l'utilisateur le 2026-12-07. Décidé par lui : position commune à toutes les scènes, un bouton pour l'activer, apparition par une animation latérale, couleurs et icônes conservées (« le tchat avec les couleurs et les icônes fait partie de l'identité des streams »), sans trop de ressources. Le reste est le choix de Claude, modifiable.

## Intention

D'un seul bouton, faire glisser dans l'image du direct un tchat Twitch fidèle : pseudos en couleur, badges, emotes. Sans navigateur embarqué.

## Approches

| | Principe | Pour | Contre |
|---|---|---|---|
| A. Texte du moteur | Source texte de libobs | Trivial | Texte blanc seul : refusé par l'utilisateur |
| B. Module navigateur | Source navigateur d'OBS (CEF) | Rendu web complet | Plusieurs centaines de Mo, un processus Chromium en plus : contraire à « léger » |
| C. Capture d'une fenêtre web cachée | Une page de tchat dans une fenêtre, capturée puis détourée par incrustation | Réutilise la page iPad | Pas de transparence propre, franges de couleur, capture permanente à 60 images par seconde |
| D. Tchat dessiné par StreamLight | Un petit moteur de rendu en Rust compose une image transparente du tchat à chaque nouveau message ; libobs l'affiche par sa source image | Couleurs, badges, emotes ; coût nul entre deux messages ; aucun module ni processus en plus ; testable sous Linux | Emotes fixes (pas d'animation), un moteur de rendu à écrire |

Choix : D.

## Conception

### Rendu (nouvelle crate pure, sans Windows)

- Entrée : taille du panneau en pixels du canevas, derniers messages (badges, pseudo, couleur, fragments texte, emote, mention), images déjà décodées. Sortie : image RGBA à la taille exacte du panneau (aucune mise à l'échelle, donc net).
- Mise en page : une entrée par message : badges, pseudo en gras dans sa couleur, deux-points, puis texte et emotes en ligne, avec retour à la ligne dans la largeur. Les plus récents en bas, les plus anciens coupés en haut par un fondu.
- Valeurs à 1080p (proportionnelles à la hauteur du canevas) : texte 26 px, interligne 36 px, emotes 32 px, badges 22 px, marge intérieure 16 px, fondu haut 48 px.
- Panneau : fond `rgba(18, 19, 21, .74)`, rayon 16 px. Texte `#eceef0`. Mention en gras.
- Couleur du pseudo : celle de Twitch ; trop sombre, elle est éclaircie pour rester lisible sur le fond ; absente, une couleur stable tirée d'une palette selon l'identifiant.
- Police : Archivo embarquée (fichiers TTF complets, Regular et SemiBold, licence OFL jointe). Autres écritures et emoji : polices du système.
- Emotes et badges : images fixes de Twitch, téléchargées une fois, gardées en mémoire (cache borné). Image indisponible : le nom de l'emote en texte, le badge omis.

### Données

- `ChatMessage` gagne la couleur du pseudo (champ `color` de l'événement Twitch).
- Les bots masqués par le filtre existant ne sont pas dessinés.
- Un message supprimé, un auteur banni ou un tchat vidé disparaissent du panneau, si les événements Twitch correspondants sont disponibles avec les droits actuels (à vérifier dans la documentation Twitch, pas à supposer).

### Moteur

- Une seule source image de libobs, partagée, posée au-dessus de tout dans chaque scène. À chaque nouveau rendu, l'image est écrite dans le dossier de cache de l'application, en alternant deux fichiers, puis la source est pointée sur le nouveau (pas de lecture d'un fichier à moitié écrit).
- Au plus 4 rendus par seconde, aucun rendu quand le tchat est masqué.
- Animation latérale : à l'affichage, le panneau entre en 300 ms depuis le bord latéral le plus proche (décélération) ; au masquage il ressort, puis devient invisible. Seule la position de l'élément bouge : l'image n'est pas redessinée pendant l'animation.

### Interface

- Bouton « Afficher le tchat » / « Masquer le tchat » dans l'en-tête du cadre Résultat, à gauche de « Détacher », largeur fixe, même place dans les deux états. En direct comme hors antenne. État enregistré.
- Position commune : quand il est affiché, le Tchat apparaît dans le Plan de chaque scène (boîte schématique, déplaçable et redimensionnable, toujours au-dessus) et dans Calques (rang « Tchat », détail « toutes les scènes », sans Supprimer). Une seule géométrie, enregistrée à la fin du geste. Défaut : bas à gauche (x 2 %, y 52 %, largeur 26 %, hauteur 44 %).

## Mode hybride (phase 2, proposée par l'utilisateur le 2026-12-07)

Idée de l'utilisateur : emotes animées quand on discute, mode économe quand on joue.

- **Règle** (précisée par l'utilisateur : « c'est surtout quand le jeu démarre, sur le bureau il n'y a aucun souci ») : mode animé par défaut, sur toutes les scènes ; mode économe (emotes fixes, comme en phase 1) tant qu'un jeu tourne. Ce n'est donc pas la scène qui décide, mais la présence du jeu.
- **Détecter le jeu**, deux pistes à départager à la réalisation : (a) Windows signale qu'une application en plein écran est au premier plan (une seule interrogation du système, toutes les deux secondes) ; (b) le moteur de diffusion signale qu'il commence à prendre du retard sur ses images, et le tchat repasse en économe jusqu'au retour au calme. (a) est prévisible, (b) suit la charge réelle. Les deux peuvent se cumuler.
- **Principe du mode animé** : le panneau reste l'image dessinée par StreamLight, redessinée seulement à chaque message. Les emotes animées n'y sont pas peintes : chacune est une petite image GIF posée par-dessus, à l'emplacement que la mise en page lui a réservé, et c'est le moteur de diffusion qui l'anime (sa source image sait lire les GIF). Aucun redessin continu du panneau.
- **Garde-fous** : 16 emotes animées à la fois au plus, les suivantes restent fixes ; une emote à cheval sur le fondu du haut reste fixe ; les fichiers GIF sont téléchargés une fois dans le dossier de cache.
- **Bascule** : au lancement ou à la fermeture du jeu, le panneau passe d'un mode à l'autre sans clignoter (les emotes fixes sont déjà dessinées dessous ou redessinées au même instant).
- **À vérifier avant de réaliser** : format animé des emotes dans la documentation Twitch, lecture des GIF par la source image du moteur embarqué, regroupement du panneau et de ses emotes dans une scène imbriquée pour que le glissement latéral déplace le tout.
- **Ordre** : la phase 1 est testée sous Windows par l'utilisateur avant de lancer la phase 2. La mise en page de la phase 1 doit pouvoir donner le rectangle de chaque emote.

## Budget de ressources

- Entre deux messages : rien (une petite texture fixe).
- Par message : un rendu de quelques millisecondes sur un coeur, une écriture d'image de moins de 1 Mo.
- Mémoire : cache d'images borné (256 images au plus).

## Limites connues

- Phase 1 : emotes animées affichées fixes (animées en phase 2 hors scènes de jeu). Emotes de services tiers (BTTV, 7TV, FFZ) en texte.
- Tout message passe à l'image tant que le panneau est affiché ; les suppressions suivent seulement si Twitch fournit l'événement.

## Hors périmètre

Animation de chaque message, taille de police réglable, tchat dans la fenêtre PC (lot R5), raccourci Stream Deck (à ajouter à la liste des raccourcis), suppressions répercutées sur la page iPad.

## À vérifier sous Windows

Image nette et à la bonne place, transparence correcte sur le jeu, glissement latéral fluide à l'affichage et au masquage, mise à jour sans clignotement à chaque message, aucune image perdue en plus avec un tchat actif.
