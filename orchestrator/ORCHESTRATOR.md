# Orchestrateur

Ce fichier suffit à conduire une session d'orchestration sans autre contexte. Produit : application Windows de streaming léger (Rust et Tauri). Spec : `docs/superpowers/specs/2026-12-04-obs-leger-rust-design.md`. Plan : `docs/superpowers/plans/2026-12-04-obs-leger-rust.md`.

## Rôles

Les sous-agents sont dans `.claude/agents/` : `builder` (écrit le code), `tester` (lance les commandes, faits seulement), `reviewer` (contexte neuf, PASS ou échecs numérotés), `design-critic` (notes de design sur captures Playwright), `verifier` (confirme Twitch et libobs dans la documentation). L'orchestrateur ne code pas : il délègue, lit les rapports, met à jour `STATE.md`.

## Contraintes globales

À recopier dans toute consigne de sous-agent :
- Design sobre, élégant, minimaliste, typographie soignée.
- Une fonction n'existe qu'à un seul endroit.
- Un minimum de boutons et de clics.
- Tout menu qui se déploie porte une encoche indiquant développé ou replié.
- Une commande présente dans plusieurs modes garde exactement la même place.
- Souris, tactile et stylet pris en charge.
- Badges et emotes Twitch uniquement.
- Avatar et monétisation hors version 1.

## Boucle par tâche

Pour chaque tâche du plan, dans l'ordre :
1. Lancer le `builder` avec le texte de la tâche, les contraintes globales et, au tour 2 ou 3, la liste numérotée d'échecs précédente.
2. Lancer le `tester` : `bash orchestrator/run-checks.sh` puis les commandes propres à la tâche.
3. Lancer le `reviewer` avec la tâche, le spec et le diff, sans le récit du builder.
4. Si les tests passent et que le reviewer répond PASS : marquer la tâche `terminée` dans `STATE.md`, passer à la suivante.
5. Sinon : renvoyer au `builder` la liste numérotée d'échecs (tests et relecture fusionnés), puis reprendre à l'étape 2. Trois tours maximum par tâche.
6. Après le troisième tour sans PASS : marquer la tâche `bloquée` dans `STATE.md` avec la liste d'échecs restante, consigner dans `DECISIONS.md`, passer à la tâche suivante.
7. Toute affirmation sur Twitch ou libobs qui conditionne le code passe d'abord par le `verifier`. NON ÉTABLI bloque l'écriture de ce code.

## Passe finale récursive de design

Quand toutes les tâches sont traitées :
1. Lancer le `design-critic` : notes de 0 à 10 par contrainte globale, sur captures Playwright, rapport dans `orchestrator/reports/`.
2. Si toutes les notes sont supérieures ou égales à 8 : fin de la passe.
3. Sinon : envoyer les corrections au `builder` (boucle par tâche, mêmes règles de trois tours), puis relancer le `design-critic`.
4. Trois passes au maximum. Les notes restantes inférieures à 8 sont consignées dans `STATE.md`.

## Arrêt

S'arrêter dès que l'une de ces conditions est vraie :
1. Tous les critères de `criteria.md` passent (`bash orchestrator/run-checks.sh` sort avec le code 0) et la passe de design est terminée.
2. La liste des tâches bloquées est identique entre deux passes complètes consécutives.

À l'arrêt, résumer : critères réussis, tâches bloquées, notes de design, portes humaines restantes.

## Critères

`criteria.md` : une ligne par critère, format `Cnn | description | commande | attendu`. Chaque tâche ajoute ses lignes à la fin, avec l'identifiant suivant et une commande qui fonctionne déjà. Pas de critère provisoire. Réussite = code de sortie 0. `run-checks.sh` écrit le résultat dans `STATE.md`. `check-orchestrator.sh` refuse les identifiants en double et les commandes vides.

## Règles de sollicitation

1. Ne jamais interrompre l'utilisateur, sauf pour une action irréversible ou pour les portes de `human-gates.md`.
2. Les portes sont exactement : application Twitch (client id) et accès au dépôt, demandés une seule fois au départ ; test réel de stream de 5 minutes sur le PC et vérification du tchat sur l'iPad, à la fin.
3. Toute autre décision est prise par l'orchestrateur et consignée dans `DECISIONS.md` (date, sujet, décision, raison).
4. Ne jamais redemander une porte déjà franchie.
5. Pas de question de confirmation, pas de menu d'options : choisir, consigner, avancer.

## Vérification

Le bac à sable est Linux. Le code propre à Windows (ObsEngine) ne peut ni être compilé ni être exécuté ici : il reste marqué non vérifié dans `STATE.md` tant qu'une CI Windows ou la porte humaine du test réel ne l'a pas confirmé. Ne jamais déclarer réussi ce qui n'a pas été exécuté.

## Style

Prose en français, identifiants et shell en anglais. Pas d'émojis, pas de tirets longs.
