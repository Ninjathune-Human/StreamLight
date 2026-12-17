# Volet Faisceau : plus de lisières au premier instant

Date : 2026-12-17. Correctif annoncé à l'utilisateur après la v0.1.106 (la v0.1.121 tourne chez lui, shader compilé et affiché).

## Défaut

Au tout premier instant de la transition Faisceau (et du passage des bandes au zéro du compte à rebours), une bande verte et une bande cyan apparaissent en lisière, dans des coins de l'image : leur position de départ n'est pas entièrement hors du cadre une fois inclinée de -14 degrés (le coin du cadre dépasse le bord des bandes). Le défaut vient de la référence `tools/shaders/faisceau/reference/reference.html` (départ à `-long - 900`), reprise telle quelle par le shader.

## Correctif

- Position de départ (et d'arrivée en sortie) de chaque bande géante assez éloignée pour être entièrement hors du cadre incliné, quel que soit le format du canevas (16/9, 4/3, 21/9 et plus large), dans le shader (`shaders/faisceau/corps.hlsli`) ET dans la référence, pour qu'elles restent comparables.
- Le moment de couverture totale (autour de 570 ms) et l'aspect de l'impact ne changent pas : seule la course d'entrée et de sortie s'allonge hors du cadre ; ajuster la loi de mouvement pour que les bandes entrent dans le cadre au même instant qu'aujourd'hui.

## Vérification

- Test Playwright (projet `shader`) : à 0 ms et à 1200 ms, volet entièrement transparent en 16/9, 4/3 et 21/9 ; même chose pour le passage des bandes au zéro (sweep 0 et 1).
- Tests existants du projet `shader` inchangés et verts (couverture à 570 ms, ressemblance à la référence).
- CI complète verte (dont la compilation de l'effet comme libobs, sous 3 s), release publiée.
