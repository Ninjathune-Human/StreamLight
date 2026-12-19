# Ligne « Forme », poignées en fente, cadre du calque choisi, arrondi doux des commandes

Date : 19 décembre 2026. Demandes de l'utilisateur sur la v0.1.135 :

- « Mettre toutes les icônes de mise en forme sur la même ligne. Appelle la ligne "Forme". »
- « Les poignées des volets ne sont pas centrées : propose une poignée mieux dessinée et axée sur la ligne. » Il a choisi la poignée « Fente » parmi trois propositions.
- « Le cadre violet doit être en 1 px, passe-le en 1,5 px » (cadre du calque choisi).
- « Diminue les arrondis, que les boutons soient un peu plus rectangulaires. » Il a choisi l'arrondi « doux » : 8 px à 28 px de haut, 10 px à 36.

Il n'a pas précisé quelles commandes. Décision prise et annoncée : toutes les commandes, pour garder une seule forme. Les bascules, curseurs, vumètres et poignées restent en pilule.

Complète les specs du 19 décembre (charte des formes, trois sections, finitions).

## Non-objectifs

- Aucun changement du moteur, des commandes Tauri (`commands.rs` garde 60 commandes) ni du format des scènes.
- Pas de nouvelle police ni image. La page de tchat de l'iPad n'est pas concernée.

## 1. Ligne « Forme »

Dans le panneau Texte et dans celui du Compte à rebours, qui a les mêmes réglages de texte, les deux lignes « Taille » et « Alignement » n'en font plus qu'une, intitulée « Forme ». Elle contient, dans cet ordre :

1. le champ de taille, avec « px » dedans ;
2. le groupe G I S ;
3. le groupe d'alignement ;
4. le champ couleur.

Les commandes sont espacées de 8 px. Si la place manque, elles passent à la ligne à l'intérieur de la colonne des commandes, sans libellé, au pas de 36 px.

Le libellé « Taille » disparaît. Le champ de taille garde un nom accessible (« Taille du texte ») et une infobulle. G I S, l'alignement et la couleur gardent les leurs.

## 2. Poignées des séparateurs : la « Fente »

Constat : le filet est posé à 5,5 px dans un séparateur de 12 px. À l'échelle 1, il s'étale sur deux rangées de pixels, alors que la pilule de 4 px est nette : la poignée paraît décalée par rapport au filet. C'est le cas pour les deux séparateurs, horizontal et vertical.

Nouvelle poignée, celle de l'image « p4x » choisie par l'utilisateur, colonne du milieu :
- **Forme** : une pilule pleine de 33 × 5 px pour le séparateur horizontal, 5 × 33 pour le vertical, en `--line-2`.
- **Centrage** : le filet fait 1 px et tombe sur un pixel entier, jamais à une demi-valeur. La pilule a une épaisseur impaire (5 px), ce qui place sa rangée centrale exactement sur celle du filet.
- **Filet interrompu** : le filet s'arrête 3 px avant la pilule de chaque côté. Par exemple, la pilule porte un liseré de 3 px de la couleur du fond, qu'il faut prendre sous le séparateur.
- **Survol et glisser** : la pilule passe en `--accent`, le filet en accent à 50 %.
- **Inchangé** : la zone de toucher de 44 px invisible, le curseur de la souris et le comportement.

## 3. Cadre du calque choisi

Le filet du rang choisi passe de 1 px à 1,5 px (`inset 0 0 0 1.5px`), même couleur, comme les autres filets de la charte.

## 4. Arrondi doux des commandes

Nouvelle règle de la charte. Toute commande d'une ligne a un rayon de **0,28 × sa hauteur**, arrondi au pixel :

| Hauteur | Rayon |
| --- | --- |
| 28 | 8 |
| 36 | 10 |
| 44 (tactile) | 12 |

Pour le composant `.btn`, cela revient à `--btn-k: 0.56` (rayon = k × h / 2) au lieu de 1. La compensation de marge du texte (règle B du bouton, k² × h/2 × (1 − π/4)) suit d'elle-même.

- **Concernés** : boutons de toutes les variantes, boutons icône seule (carrés à coins arrondis), boutons On du mixeur, menus déroulants, champs, zones de texte, groupes, champ couleur, états (« Hors antenne », « Twitch connecté »), champ de recherche et étiquettes des profils.
- **Concentricité** : groupe de 28 (rayon 8), écart 2, segments de 24 en rayon 6 ; la pastille de couleur reste un cercle.
- **Restent en pilule** : bascules, pistes et poignées des curseurs, vumètres, poignées des séparateurs.
- **Inchangés** : rangs et options de menu (10), surfaces (16), objets (6), images de travail (0).

## 5. Tests

Autorisation de l'utilisateur : adapter les tests existants qui visent l'arrondi des commandes, la ligne « Forme » (paires Taille / Style et Alignement / Couleur), les poignées des séparateurs et le cadre du calque choisi. Aucun autre test existant ne change. Le test d'inventaire des rayons (`charte.spec.ts`, test 1) adopte la nouvelle règle : 0,28 × hauteur pour les commandes, moitié de la hauteur pour bascules, curseurs, vumètres et poignées.

Nouveaux tests, écrits avant le code :

1. Panneau Texte : un seul libellé « Forme » ; taille, G I S, alignement et couleur dans cet ordre, sur une même ligne quand la colonne est assez large (panneau de 760 px), à la ligne sans libellé sinon ; plus de libellé « Taille » ni « Alignement ».
2. Séparateurs horizontal et vertical, à l'échelle 1 et 2 : le centre de la pilule et celui du filet coïncident à 0,25 px près ; le filet commence sur un pixel entier ; la pilule fait 33 × 5 (ou 5 × 33).
3. Rang choisi : filet intérieur de 1,5 px.
4. Rayons : un bouton de 28 px, un menu déroulant, un champ, un groupe, un bouton On ont un rayon de 8 ; « Démarrer le direct » 10 ; les segments 6 ; une bascule reste en pilule. En tactile, un bouton de 44 px a un rayon de 12.

## 6. Laissé au constructeur

La façon de couper le filet autour de la pilule et la structure exacte de la ligne « Forme ».
