# Image de la webcam (lot 4)

Spec : docs/superpowers/specs/2026-12-07-image-webcam-design.md

1. Coeur : `studio_core::webcam_image` (trois entiers -100..100, bornage, neutre, conversion en réglages du filtre libobs « color_filter »). Tests d'abord.
2. Moteur : méthode `set_webcam_image` du trait, moteur simulé (filtre posé à la première valeur non neutre, puis mis à jour), moteur OBS (filtre sur la source webcam partagée, donc valable dans toutes les scènes).
3. Application : stockage par caméra dans `image-webcam.json` (clé vide = automatique), relu à chaque changement de caméra, commande `set_webcam_image`, réglages rendus par `list_webcams`.
4. Interface : bouton « Image » à côté de Miroir (calque Webcam seulement), panneau à encoche, trois curseurs de 44 px, double clic, « Réinitialiser ».
5. CI : obs-filters.dll et color_correction_filter.effect vérifiés dans l'installation.
6. Critère C49, point de contrôle humain 32, DECISIONS, run-checks complet, push, CI complète.
