# Musique des scènes : conception courte

Statut : demandé par l'utilisateur le 2026-12-07 (« rajoute une musique chiptune/electrowave en intro et en fin de stream », avec une boucle WAV de 16 s jointe). Choix ci-dessous faits par Claude, modifiables.

## Intention

Une musique accompagne les scènes d'attente (Démarrage, Fin) sur le direct. Le fichier est celui de l'utilisateur.

## Décisions

1. **Le fichier reste chez l'utilisateur.** Aucune musique n'est livrée dans le dépôt ni dans l'installateur : la licence de la boucle fournie n'est pas connue, et le dépôt est public. Les musiques se déposent dans `%APPDATA%\obs-leger\musiques\` (wav, mp3, ogg, flac, m4a). Un fichier au nom non simple, trop gros (plus de 200 Mio) ou d'une autre extension est ignoré, avec une ligne de journal.
2. **Un élément « Musique » par scène au plus**, ajouté par Ajouter > Musique. Le menu liste les fichiers du dossier et propose « Ouvrir le dossier des musiques ». Dossier vide : le menu le dit et ne propose que l'ouverture du dossier. L'élément n'a pas de boîte dans le Plan ; il apparaît dans Calques (détail : nom du fichier), où l'on change de fichier ou on le supprime.
3. **Lecture** : en boucle, depuis le début à chaque arrivée de la scène à l'antenne, arrêtée quand la scène quitte l'antenne. Coupe franche au changement de scène tant que le fondu entre scènes n'existe pas (lot R6).
4. **Tranche « Musique » dans le mixeur** : curseur, coupure, vumètre, comme Micro et Jeu. Elle n'apparaît que si une scène au moins contient une Musique. Volume et coupure enregistrés avec ceux des autres tranches. Les trois tranches tiennent dans la console de 320 px (graduation une seule fois, à gauche).
5. **Pas d'écoute locale** : la musique part sur le direct, elle ne sort pas dans le casque. La renvoyer dans le casque la ferait recapter par la tranche Jeu (son du bureau) et doubler sur le direct. Le vumètre de la tranche montre qu'elle joue.
6. Aucune migration : les scènes existantes ne changent pas. L'utilisateur ajoute la Musique à Démarrage et à Fin.

## Hors périmètre

Fondu d'entrée et de sortie, liste de lecture, musique livrée par défaut, écoute au casque, musique liée au thème.

## À vérifier sous Windows

- La boucle de 16 s s'enchaîne sans trou audible. Si un trou s'entend, repli : fournir un fichier long (la boucle répétée) plutôt que de boucler un fichier court.
- La musique ne s'entend que sur Démarrage et Fin, repart du début à chaque arrivée, suit le curseur et la coupure.
- Aucune image perdue en plus.
