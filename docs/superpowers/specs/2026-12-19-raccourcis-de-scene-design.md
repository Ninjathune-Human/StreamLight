# Raccourci clavier de chaque scène

Date : 19 décembre 2026. Demande de l'utilisateur : « Rajoute pour chaque scène une nouvelle catégorie "Raccourci" pour pouvoir affecter des touches du clavier. »

## Intention

L'utilisateur joue pendant qu'il diffuse : le jeu a le focus. Il veut changer de scène au clavier sans revenir sur StreamLight. Le Stream Deck le fait déjà par les adresses `streamlight://scene/<id>`, et les touches 1 à 9 choisissent une scène seulement quand StreamLight a le focus.

## Choix tranchés avec l'utilisateur

- **Portée** : raccourcis globaux de Windows, qui marchent aussi quand le jeu a le focus. La combinaison choisie n'arrive plus au jeu.
- **Touches autorisées** : une combinaison qui contient au moins Ctrl, Alt ou Maj, plus une touche qui n'est pas un modificateur (ex. Ctrl + Alt + 1). Les touches F13 à F24 sont acceptées seules. Elles n'existent pas sur les claviers, mais un Stream Deck ou une souris peut les envoyer.
- **Touches 1 à 9** : gardées telles quelles (choix local quand StreamLight a le focus). Le raccourci de chaque scène s'y ajoute et il est vide au départ.
- **Place** : une nouvelle section « Raccourci » sous la section « Scène », avec son titre, fixe comme elle.

## Approches considérées

1. **Retenue** : enregistrement des raccourcis côté Rust avec `tauri-plugin-global-shortcut`. Un appui suit le même chemin qu'une adresse Stream Deck : demande de scène retenue, puis événement `scene-demandee` vers l'interface, qui la prend par `take_scene_request`. Aucune nouvelle logique de changement de scène.
2. Enregistrement côté interface avec l'API JavaScript du plugin. Écartée : elle demande des permissions de capacité, et l'enregistrement dépendrait de l'état de la page.
3. Raccourcis locaux seulement. Écartée par l'utilisateur, car inutilisables en jeu.

## 1. Données

- Chaque scène gagne un champ facultatif `shortcut`. Il est enregistré dans `scenes.json` et omis quand il est vide. Les anciens fichiers se lisent tels quels, sans migration. Même traitement que `transition` dans `Scene` (`crates/core/src/scene.rs`) et `SceneDto` (`crates/app/src/dto.rs`).
- Le raccourci est enregistré par **touches physiques**, indépendamment de la disposition du clavier. Il est affiché avec les noms de la disposition de l'utilisateur, qui est en AZERTY. Ordre d'affichage : Ctrl, Alt, Maj, puis la touche, séparés par « + » (ex. « Ctrl + Alt + 1 »).
- Une logique pure (crate `core`) valide une combinaison :
  - au moins un modificateur parmi Ctrl, Alt et Maj, ou bien F13 à F24 seule ;
  - jamais la touche Windows ;
  - refus des combinaisons réservées : Alt + Tab, Alt + F4, Alt + Échap, Ctrl + Échap, Alt + Espace, Ctrl + Maj + Échap ;
  - unicité entre les scènes.

  Cette même logique convertit la combinaison au format attendu par le plugin.

## 2. Enregistrement global (Rust)

- Dépendance `tauri-plugin-global-shortcut`, dans la version 2 compatible avec le `tauri` du `Cargo.lock`. Vérifier son API sur la documentation de cette version avant de l'utiliser.
- Au démarrage et après chaque enregistrement des scènes, l'application retire ses raccourcis puis enregistre ceux des scènes. C'est le moment où le dossier des raccourcis du Stream Deck est déjà mis à jour (`sync_shortcuts`).
- Un appui déclenche la même chose qu'une adresse `streamlight://scene/<id>` reçue. Les appuis répétés d'une touche maintenue sont ignorés.
- Un raccourci que Windows refuse, parce qu'une autre application le possède déjà, ne bloque rien : le refus est écrit au journal et l'interface le sait. Si une nouvelle commande est nécessaire, la mettre dans un module à part (comme `commands_theme.rs`) : `commands.rs` garde exactement 60 commandes.
- Pendant qu'on saisit un raccourci dans l'interface, les raccourcis globaux sont suspendus, pour qu'une combinaison déjà prise ne change pas de scène pendant la saisie. Ils sont rétablis à la fin de la saisie, même si elle est annulée.
- Pas de `unsafe` en dehors des deux fichiers autorisés. Sous Linux (tests en CI), le code doit compiler même si l'enregistrement n'y est pas exercé.

## 3. Interface : section « Raccourci »

Sous la section « Scène », même construction et même écart de 24 px avant le titre. Une ligne dans la grille de la section Scène :
- une icône de clavier ;
- le libellé « Touche » ;
- dans la colonne des menus, un **champ de saisie de raccourci** : saisie en creux de la charte, hauteur 28, rayon 8, filet de 1,5 px.

Comportement du champ :
- **Au repos** : il affiche la combinaison (« Ctrl + Alt + 1 »), ou « Aucun » en `--text-3`. Un bouton icône seule « Effacer » (✕, nom accessible, infobulle) apparaît dans le champ quand une combinaison existe. Il est toujours visible quand il existe, jamais révélé au survol.
- **Saisie** : un clic, un toucher ou Entrée ouvre la saisie. Le champ passe au filet d'accent et affiche « Appuie sur une combinaison… ».
  - Les touches appuyées s'affichent en direct.
  - La combinaison est validée au premier relâchement d'une touche qui n'est pas un modificateur.
  - Échap annule et rend la valeur précédente. Retour arrière ou Suppr, seuls, effacent.
  - Quitter le champ annule.
- **Refus** : sous le champ, un état (point et texte en `--warn`, jamais masqué), et rien n'est enregistré :
  - « Ajoute Ctrl, Alt ou Maj » ;
  - « Combinaison réservée par Windows » ;
  - « Ctrl + Alt + 2 sert déjà à « Jeu » ».
- **Refus de Windows à l'enregistrement** : état « Pris par une autre application » sous le champ. La combinaison reste enregistrée, pour pouvoir être reprise si l'autre application la libère.
- **Enregistrement** : la combinaison est enregistrée avec la scène, comme les autres réglages de scène.
- Les touches 1 à 9 ne changent pas de scène pendant la saisie.
- Ce qui ne change pas :
  - la touche affichée avant le nom de la scène (le numéro) ;
  - les cartes de scène ;
  - le dossier des raccourcis du Stream Deck.

## Non-objectifs

- Pas de raccourci pour le direct, la Pause, le tchat ou autre chose que le choix de scène.
- Pas de nouvelle police ni image.
- La page de tchat de l'iPad n'est pas concernée.

## Tests

Autorisation de l'utilisateur : adapter les tests existants que l'ajout de la section touche (nombre et ordre des titres, écarts, place de la liste des calques, calculs « tout tient »). Aucun autre test existant ne change.

Nouveaux tests, écrits avant le code :

1. Rust, crate `core` :
   - validation (modificateur requis, F13 à F24 seules acceptées, touche Windows refusée, combinaisons réservées refusées, doublon entre scènes refusé) ;
   - conversion vers le format du plugin ;
   - lecture d'un ancien `scenes.json` sans champ ;
   - aller-retour avec le champ.
2. Rust, crate `app` : enregistrer des scènes avec raccourcis met à jour l'ensemble des raccourcis à enregistrer (moteur ou enregistreur simulé). Un appui simulé produit la même demande de scène qu'une adresse `streamlight://scene/<id>`.
3. Playwright :
   - la section « Raccourci » vient après « Scène », avec le même titre et le même écart de 24 px ;
   - le champ affiche « Aucun » au départ ;
   - Ctrl + Alt + 1 saisi est affiché puis enregistré avec la scène ;
   - Échap annule ;
   - Effacer vide le champ ;
   - une touche seule (« A ») est refusée avec « Ajoute Ctrl, Alt ou Maj » ;
   - une combinaison déjà prise par une autre scène est refusée avec le nom de cette scène ;
   - F13 seule est acceptée ;
   - pendant la saisie, la touche 2 ne change pas de scène ;
   - le champ et l'état respectent la charte (test d'inventaire des rayons et des hauteurs).
