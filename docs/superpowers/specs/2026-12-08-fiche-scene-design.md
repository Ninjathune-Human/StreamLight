# Fiche de scène : les options d'une scène au même endroit

Date : 2026-12-08. L'utilisateur a demandé une proposition pour « les options des scènes ». Une maquette lui a été montrée dans la conversation ; il l'a acceptée en ajoutant : « il faut rajouter une option transition, et on pourra appeler une transition différente pour chaque scène ».

Ce lot reprend et étend le lot « gestion des scènes et des calques » prévu dans la reprise de la Régie.

## Intention

Tout ce qu'on règle sur une scène se trouve dans une seule fiche, dans le volet Plan : aujourd'hui il faut une liste de calques, une rangée d'outils en bas et un menu « Ajouter » en haut.

## La fiche

De haut en bas :

1. **En-tête de la scène** : touche (numéro), nom, un crayon pour renommer sur place, un menu « … » avec Dupliquer et Supprimer la scène.
2. **Lignes fixes**, toujours présentes et toujours au même endroit dans toutes les scènes :
   - Tchat (rappel « toutes les scènes », interrupteur) ;
   - Musique (pastille : fichier ou « Aucune », interrupteur) ;
   - Transition (pastille : Aucune, Tuiles, Briques : celle qui joue en arrivant sur cette scène).
3. **Calques de la scène**, un par ligne, dans l'ordre d'empilement : icône du type, nom, réglage principal en pastille quand il y en a un (durée du compte à rebours, thème du fond), encoche, interrupteur.
4. **Ajouter**, en bas de la liste : Écran, Webcam, Texte, Compte à rebours, en pastilles. Le calque ajouté apparaît juste au-dessus.

### Règles

- **Interrupteur** : affiche ou masque le calque sans le supprimer (c'est le sens de « calque » pour l'utilisateur : ce qu'on active et désactive). État enregistré avec la scène. Un calque masqué reste dans la liste, nom atténué.
- **Pastille** : le réglage le plus courant du calque, modifiable sans déplier la ligne (menu avec encoche).
- **Ligne dépliée** : une seule à la fois ; choisir une ligne la déplie sur place et sélectionne l'élément dans le Plan, et inversement. On y trouve les autres options du calque (position et taille, centrer, miroir et réglages d'image pour la webcam, texte et taille pour un texte, supprimer). La rangée d'outils du bas du Plan disparaît : ses commandes sont dans la ligne dépliée.
- **Supprimer** (calque ou scène) : toujours visible dans son menu ou sa ligne dépliée, jamais au survol seul ; confirmation pour une scène.
- **Écran et Webcam ajoutables dans toute scène.** Fond : une ligne par scène au plus ; s'il n'y en a pas, « Fond » figure parmi les ajouts.
- **Ordre des calques** : glisser une ligne pour changer l'empilement (la ligne se soulève et suit le doigt, les autres s'écartent, elle se cale à la dépose) ; au clavier, deux commandes monter et descendre dans la ligne dépliée.
- **Renommer une scène** : son identifiant ne change pas, les raccourcis du Stream Deck déjà posés continuent de marcher (l'ancien raccourci est conservé, règle existante).
- **Supprimer une scène** : impossible s'il n'en reste qu'une ; si elle est à l'antenne, la scène voisine est affichée d'abord.
- Les commandes gardent leur place d'une scène à l'autre et d'un type de calque à l'autre.

## Hors périmètre

Création d'une scène vide et réordonnancement des scènes dans la bande (lot suivant si demandé), groupes de calques, verrouillage, opacité.

## Contraintes

- Format de `scenes.json` : champs ajoutés facultatifs (visible, transition), lecture d'un fichier existant sans perte.
- Bureau, iPad et iPhone ; souris, clavier, doigt et stylet ; cibles de 44 px ; aucun débordement à la largeur minimale du volet Plan.
- Boutons, pastilles et interrupteurs selon le cahier des charges design ; encoche sur tout ce qui se déplie.
- `unsafe` uniquement dans `crates/engine/src/preview_gpu.rs`.

## Tests d'abord

Rust : visibilité d'un calque (enregistrée, appliquée au moteur simulé, relue), renommage sans changement d'identifiant, duplication (nouvel identifiant, contenu identique), suppression (dernière scène refusée, scène à l'antenne), ordre des calques, ajout d'Écran et de Webcam dans une scène qui n'en a pas.

Interface, Playwright (bureau, iPad, iPhone) : structure de la fiche et place fixe des trois lignes fixes sur les six scènes ; interrupteur ; pastilles ; une seule ligne dépliée, synchronisée avec la sélection du Plan ; plus de rangée d'outils ; ajouts ; renommer, dupliquer, supprimer ; glisser d'une ligne et équivalent clavier ; aucun débordement.

## Vérification humaine

Sous Windows : masquer puis réafficher un calque en direct ; changer le thème du fond et la musique depuis les pastilles ; une transition différente sur deux scènes ; renommer une scène puis appuyer sur sa touche du Stream Deck ; dupliquer et supprimer une scène.

## Laissé à l'implémentation

Dessin exact des lignes et pastilles à partir de la maquette de la conversation (reprise ci-dessous en texte), découpage en commits, critères et porte humaine à la suite.

Maquette, scène Pause :

```
[5] Pause                                   (crayon) (…)
(tchat)   Tchat            toutes les scènes      [on ]
(note)    Musique          ( Aucune v )           [off]
(volet)   Transition       ( Briques v )
(horloge) Compte à rebours ( 5 min )         ^    [on ]    <- ligne dépliée, liseré d'accent
            Durée                      (-) 5 min (+)
            Position                   ( Centrer )
            Calque                     Supprimer
(T)       Je reviens dans quelques minutes   v    [on ]
(T)       Pause                              v    [on ]
(image)   Fond             ( Arcade v )           [on ]
(+ Écran) (+ Webcam) (+ Texte) (+ Compte à rebours)
```
