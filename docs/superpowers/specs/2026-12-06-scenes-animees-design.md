# Scènes animées : plan de conception

Statut : proposé le 2026-12-06, à approuver par l'utilisateur avant toute réalisation.
Base : StreamLight, branche `main`.

## 1. Intention

L'utilisateur veut des écrans d'attente soignés, générés avec Claude : Démarrage, Fin et une nouvelle scène Pause. Ils doivent être animés, dans l'esprit des packs du marché (Streamlabs, Elgato, StreamSpell), sans alourdir StreamLight. Le cap, déjà énoncé par l'utilisateur : plus tard, un module de création de scènes par IA (formes, images, GIF, animations). Cette conception n'y va pas encore, mais ne s'y oppose pas.

Ce que font les packs du marché, vérifié sur leurs fiches : cinq écrans (Démarrage, Pause, Intermission, Fin, Hors ligne) livrés en boucles vidéo 1080p de 10 secondes environ, en `.webm` ou `.mp4`, parfois avec une transition animée et des cadres de webcam.

## 2. Objectifs, hors objectifs, contre-objectifs

Objectifs
- Trois scènes animées prêtes à l'emploi : Démarrage, Pause, Fin.
- Un choix de thème en un clic par scène.
- Des thèmes générés par Claude dans cette session, ajoutables sans toucher au code (dépôt d'un dossier).
- Aucune charge perceptible : zéro image perdue en plus, GPU quasi inchangé.

Hors objectifs (cette étape)
- Création de scènes dans l'application, éditeur de formes ou de chronologie.
- Source navigateur (HTML animé en direct).
- Sons ou musique dans les boucles.
- Alertes animées (abonnements, dons) et monétisation (étape 2 du projet).

Contre-objectifs : un thème qui fait chuter les images, un installateur qui double de poids, des textes illisibles, un style « gamer » chargé qui contredit le reste de l'interface.

## 3. Contraintes

- Le moteur actuel charge `image-source`, `obs-ffmpeg` (source média `ffmpeg_source`), `obs-text`, `text-freetype2`, `obs-transitions`. Il n'y a pas de module navigateur (constaté dans le journal de l'utilisateur).
- Canevas 1920 x 1080 à 60 images par seconde, encodage NVENC.
- Typographie de l'interface : Fraunces et Inter (SIL OFL 1.1). Les textes vivants de la scène utilisent des polices présentes sous Windows (Georgia, Segoe UI), car `text_gdiplus` lit les polices installées.
- unsafe uniquement dans `preview_gpu.rs` (critère C21).
- Pas de tiret cadratin, pas d'emoji dans les fichiers du dépôt.

## 4. Approches envisagées

| | Principe | Pour | Contre |
|---|---|---|---|
| A. Boucles vidéo générées | Claude dessine l'animation en code, la transforme en vidéo, le moteur la joue en boucle, les textes vivants se superposent | Marche avec l'installateur actuel, décodage matériel, norme du marché | Fichiers de quelques Mo, génération faite avec Claude, pas dans l'application |
| B. Source navigateur | Animations HTML jouées en direct | Très souple | Plusieurs centaines de Mo, lourd : contraire à « léger » |
| C. Animations dessinées par StreamLight | Format de scène en données, rendu par le moteur | Le vrai module IA, aucun fichier lourd | Gros chantier : un mini logiciel d'animation |

Choix de l'utilisateur : A (validé le 2026-12-06), avec C comme cap. Le format de thème ci-dessous est conçu pour qu'un futur moteur C produise les mêmes dossiers ou les remplace sans toucher aux scènes.

## 5. Conception

### 5.1 Les trois scènes

Chaque scène est un empilement : le fond animé en bas, les éléments texte au-dessus. Aucun nouveau type d'élément texte.

| Scène | Fond | Éléments vivants par défaut |
|---|---|---|
| Démarrage | boucle thème « starting » | titre « Le direct commence bientôt », compte à rebours (existant), sous-titre avec le nom de la chaîne |
| Pause (nouvelle) | boucle thème « pause », plus calme | titre « Pause », sous-titre « Je reviens dans quelques minutes », compte à rebours « Retour dans » (5 minutes par défaut, réglable) |
| Fin | boucle thème « ending » | titre « Merci d'avoir regardé », sous-titre libre (prochain direct) |

Ordre des scènes : Démarrage, Jeu, Jeu + Webcam, Webcam, Pause, Fin. L'ordre existant n'est pas modifié, Pause s'insère avant Fin.

### 5.2 Nouvel élément « Fond »

- Un élément de scène plein cadre, toujours au plus bas, non déplaçable ni redimensionnable. Il porte l'identifiant du thème choisi.
- Moteur : source `ffmpeg_source` (lecture en boucle, décodage matériel, redémarrage à l'activation de la scène pour que Démarrage commence au début, libération quand la scène est inactive). Les paramètres exacts sont à lire dans le code de libobs et de la bibliothèque `libobs-wrapper`, pas à deviner.
- Si le fichier est absent ou illisible : repli sur une couleur unie du thème, avertissement dans le bandeau et ligne dans le journal.

### 5.3 Format de thème (version 1)

Un thème est un dossier :

```
nocturne/
  theme.json
  starting.mp4   starting.jpg
  pause.mp4      pause.jpg
  ending.mp4     ending.jpg
```

`theme.json` : `schema` (1), `id`, `name` (fr, en), `author`, `licence`, `fps`, `duration_s`, `text_color`, `accent`, et pour chaque scène le nom du fichier vidéo et de l'affiche, avec au besoin sa propre durée (`duration_s`) et sa propre qualité (`crf`) quand elles diffèrent de celles du thème. Les affiches sont des images fixes de l'animation : elles servent d'aperçu dans le sélecteur et de fond au plan de placement.

Règle de conception commune à tous les thèmes : des « zones sûres » identiques (titre dans le tiers supérieur centré, compte à rebours au centre, sous-titre dessous). Ainsi n'importe quel thème convient à n'importe quelle disposition de textes, sans fichier de mise en page à gérer.

Emplacements :
- thèmes livrés : ressources de l'installateur, dossier `themes/` ;
- thèmes de l'utilisateur : `%APPDATA%\obs-leger\themes\<id>\`. À identifiant égal, celui de l'utilisateur prévaut.
- Un thème invalide (manifeste mal formé, fichier manquant, vidéo trop lourde) est ignoré avec une ligne de journal, sans empêcher le démarrage.

### 5.4 Interface

- Cliquer l'élément Fond d'une scène ouvre son panneau : un menu « Thème » avec encoche, une ligne par thème (nom et affiche), un clic pour choisir. Même place dans tous les modes.
- Le plan de placement affiche l'affiche du thème en fond discret, pour placer les textes sans la vidéo.
- Pause : l'option « Couper le micro en Pause » est dans le menu Paramètres, désactivée par défaut.

### 5.5 Migration

`scenes.json` reçoit une version de schéma. À la première ouverture après la mise à jour : ajout de la scène Pause avant Fin, et ajout d'un élément Fond (thème Nocturne) en bas de Démarrage et de Fin s'ils n'en ont pas. Aucune autre modification des scènes de l'utilisateur. L'élément Fond peut être supprimé.

### 5.6 Génération des thèmes (outil de développement, pas dans l'application)

Dossier `tools/themes/`. Chaque thème est une page HTML avec une fonction `rendu(t)` qui dessine l'image à l'instant `t` (en secondes). Le générateur :
1. ouvre la page dans le Chromium de Playwright, déjà utilisé pour le bandeau ;
2. appelle `rendu(i / fps)` pour chaque image et en fait une capture ;
3. encode avec ffmpeg en H.264 (image d'ancrage toutes les 2 secondes, `faststart`) ;
4. écrit l'affiche, le manifeste, puis lance le contrôle de §7.

Boucle sans raccord : l'animation n'utilise que des fonctions périodiques dont la période divise la durée (10 s, 5 s, 2 s), donc l'image 0 suit l'image finale naturellement. Les polices (Fraunces, Inter) sont incorporées à la page, comme pour le bandeau.

Outils disponibles ici : ffmpeg avec `libx264` et `libvpx-vp9`, Chromium de Playwright. À 60 images par seconde, une boucle de 10 s représente 600 captures : quelques minutes par boucle.

### 5.7 Transparence (phase 4, non nécessaire pour les fonds)

Pour des cadres de webcam ou des transitions « stinger », il faut de la transparence. Le support de WebM avec alpha existe dans la source média d'OBS depuis la version 17.0.1, mais des retours d'utilisateurs signalent des bords semi-transparents mal rendus et une dépendance à la version. À valider sur le PC de l'utilisateur avant d'engager cette phase.

## 6. Raccourcis (Stream Deck Neo)

Intention : lancer les gestes essentiels du direct depuis une touche du Stream Deck Neo, via DriverSD-Neo Custom, sans toucher à StreamLight. Chaque geste est un carré à bords arrondis que l'on glisse dans le driver.

### 6.1 Les raccourcis

| Raccourci | Action | Comportement |
|---|---|---|
| Démarrer | lance le direct | sans effet si déjà en direct |
| Arrêter | coupe le direct | même armement que le bouton d'arrêt actuel : un premier appui arme, un second dans le même délai confirme |
| Démarrage | scène Démarrage | |
| Jeu | scène Jeu | |
| Jeu + Webcam | scène Jeu + Webcam | |
| Webcam | scène Webcam | |
| Pause | scène Pause | |
| Fin | scène Fin | |
| Couper le micro | bascule | micro coupé / actif |

Proposé en plus, à confirmer : « Couper le son du jeu » (bascule, comme le micro). Les autres gestes restent dans l'application, pour ne pas multiplier les boutons.

### 6.2 Interface

- Section « Raccourcis » repliable, avec encoche (développé / replié), dans la fenêtre principale du PC. Le même emplacement dans tous les modes.
- Un carré à bords arrondis par raccourci (rayon d'environ 22 % du côté), fond sombre du thème Nocturne, filet fin, pictogramme au trait, nom dessous en Inter. Le survol et le toucher soulèvent légèrement le carré.
- Un clic sur un carré exécute l'action (utile pour tester). Le glisser le détache de la fenêtre.

### 6.3 Mécanisme

- Aucun port réseau supplémentaire. Chaque raccourci est une ligne de commande de l'exécutable installé : `<exécutable> --action <identifiant>` (identifiants : `demarrer`, `arreter`, `scene-demarrage`, `scene-jeu`, `scene-jeu-webcam`, `scene-webcam`, `scene-pause`, `scene-fin`, `micro`).
- StreamLight n'ouvre qu'une seule instance : la seconde ligne de commande transmet l'action à l'instance en cours, puis se ferme aussitôt. Si StreamLight n'est pas lancé, elle ne fait rien et le signale par son code de retour. Objectif : moins de 200 ms entre la touche et l'effet.
- Le plugin d'instance unique de Tauri 2.13 et son retour de la ligne de commande sont à vérifier dans le code réel, pas à supposer.
- Les actions passent par les mêmes commandes que les boutons de l'application, donc la même logique (armement de l'arrêt, scène inexistante ignorée avec une ligne de journal).

### 6.4 Glisser dans le driver

Le contrat, ce sont deux fichiers par raccourci, dans `%APPDATA%\obs-leger\raccourcis\` : `<identifiant>.lnk` (raccourci Windows vers l'exécutable avec `--action`) et `<identifiant>.png` (144 x 144, carré arrondi, fond opaque).
- Glisser un carré hors de la fenêtre dépose ces deux fichiers sur la cible, donc dans la fenêtre de DriverSD-Neo Custom. Le glisser natif depuis la page web n'existe pas dans WebView2 : il demande un glisser-déposer natif Windows, à vérifier (une extension Tauri ou une petite fonction `unsafe` isolée dans un module dédié, comme `preview_gpu.rs`).
- Repli sans condition : un bouton « Ouvrir le dossier » dans la section, qui ouvre ce dossier dans l'explorateur ; on glisse alors les fichiers depuis l'explorateur. Les deux chemins donnent exactement les mêmes fichiers.
- Écrire un `.lnk` sans COM (crate dédiée) est à vérifier ; à défaut, appel COM isolé dans un module `unsafe` dédié (critère C21 à étendre).
- Côté DriverSD (hors de ce dépôt) : accepter le dépôt d'un `.lnk` et d'une image, créer une touche « Ouvrir une application » avec la cible et l'argument, et l'image de la touche. À réaliser dans le projet du driver.

### 6.5 Icônes

Générées par l'outil de thèmes (`tools/themes/icones.mjs`), même palette que Nocturne : un pictogramme géométrique au trait par geste (lecture, arrêt, scènes, pause, fin, micro), l'accent violet pour les actions de direct. Version 1 : icônes fixes. Un état visuel (micro coupé, en direct) demanderait que le driver interroge StreamLight : hors de cette étape.

### 6.6 Hors périmètre

Raccourcis clavier globaux, pilotage depuis l'iPad, retour d'état sur les touches, plus de gestes que ceux du tableau.

## 7. Contrôles automatiques

Un script `tools/themes/verifier.mjs`, lancé par la chaîne d'intégration, refuse un thème dont :
- une vidéo n'est pas en 1920 x 1080, H.264, à la fréquence annoncée, de la durée annoncée ;
- le raccord de boucle est visible : l'écart entre la dernière et la première image dépasse de plus de 10 % le plus fort écart entre deux images voisines de la même boucle (écart moyen et part de pixels changés), le codec faisant déjà varier ces écarts ;
- un fichier dépasse 8 Mo, ou l'ensemble des thèmes livrés dépasse 45 Mo ;
- le manifeste est invalide.

## 8. Styles proposés

Inspirés de ce que vendent les packs, mais sobres et cohérents avec le bandeau :
1. **Nocturne** (défaut) : anthracite, lueurs violette et cyan qui dérivent lentement, quadrillage très fin, coins de viseur. Même identité que le bandeau.
2. **Trame** : lignes fines blanches sur noir, tracés d'architecte qui se dessinent et s'effacent, rythme très lent. Le plus sobre.
3. **Cosmos** : champ d'étoiles en dérive et planète douce, entièrement original. Le plus « gaming » des trois, sans excès.

Nocturne est livré seul en premier, pour évaluation. Chaque style décline ses trois écrans : Démarrage (énergie montante), Pause (très lent, respiration), Fin (retombée apaisée).

## 9. Phases et critères de réussite

| Phase | Contenu | Réussi quand |
|---|---|---|
| 1. Socle | Élément Fond, chargeur de thèmes, migration, scène Pause, menu Thème, boucle d'essai fournie par Claude | Sous Windows : la boucle d'essai tourne sans raccord, 10 minutes de direct avec Fond sans image perdue en plus, retour de scène à l'image 0, thème absent sans plantage |
| 2. Nocturne | Générateur, contrôle automatique, Nocturne en trois écrans, intégration à l'installateur | Les trois scènes sont belles à 100 % sur Twitch, contrôles verts, installateur au plus 45 Mo plus lourd |
| 3. Raccourcis | Ligne de commande `--action`, instance unique, section Raccourcis, icônes, fichiers `.lnk` et `.png`, glisser ou dossier, adaptation de DriverSD | Sous Windows : une touche du Neo déclenche l'action en direct en moins de 200 ms, l'arrêt demande la confirmation, le dépôt dans DriverSD crée la touche avec son image |
| 4. Trame et Cosmos | Deux thèmes de plus, après évaluation de Nocturne | Choix de thème fluide, aucun nouveau défaut |
| 5. Extras (si voulu) | Transparence, cadres de webcam, transition stinger, coupure automatique du micro en Pause | Selon la validation de §5.7 |

Chaque phase s'achève par un `bundle` testé sous Windows par l'utilisateur (porte humaine dédiée).

## 10. Choix que j'ai faits (modifiables)

- Fréquence 60 images par seconde, durée 10 s, H.264 (à ajuster si le poids dépasse les limites).
- Textes vivants en Georgia et Segoe UI, Fraunces réservée aux décors.
- Pas de fichier de disposition dans les thèmes (zones sûres communes).
- Licence des thèmes générés : celle du projet, GPL-3.0-only.
- Option « Couper le micro en Pause » désactivée par défaut.
- Migration automatique qui ajoute Pause et Fond, sans toucher au reste.

## 11. Risques

- Poids des vidéos : maîtrisé par le script de contrôle et ajustable (débit, 30 images par seconde).
- Support réel du décodage dans le moteur compressé de l'utilisateur : prouvé par la phase 1 avant de générer les vrais thèmes.
- Génération longue sur la machine de Claude (2 coeurs) : acceptable, les thèmes se fabriquent une fois.
- Le raccord de boucle dépend d'une animation vraiment périodique : le contrôle automatique le vérifie.
