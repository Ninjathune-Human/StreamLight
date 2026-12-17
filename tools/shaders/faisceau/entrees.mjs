// Entrees du shader pour un compte a rebours simule (tighten n est plus dessine : seul sweep agit) : meme regle que crates/core/src/shader.rs (fonctions pures du
// temps ecoule depuis le depart). Sert a l'apercu video ; un test verifie les memes valeurs de reference que les tests Rust.
export const FINAL_SECONDS = 10;
export const SWEEP_MS = 1200;

export function entreesCompte(dureeS, ecouleS) {
  if (ecouleS === null || ecouleS < 0) return { phaseOffset: 0, tighten: 0, sweep: -1 };
  const remaining = dureeS - ecouleS;
  if (remaining > FINAL_SECONDS) return { phaseOffset: 0, tighten: 0, sweep: -1 };
  const e = Math.min(Math.max(FINAL_SECONDS - remaining, 0), FINAL_SECONDS);
  const phaseOffset = (2 / FINAL_SECONDS) * e * e / 2;
  if (remaining > 0) return { phaseOffset, tighten: e / FINAL_SECONDS, sweep: -1 };
  const depuisZero = -remaining, balayage = SWEEP_MS / 1000;
  if (depuisZero < balayage) {
    const p = depuisZero / balayage;
    return { phaseOffset, tighten: 1 - p, sweep: p };
  }
  return { phaseOffset, tighten: 0, sweep: -1 };
}

// Avancement du volet a `ecouleMs` apres son depart ; -1 hors volet.
export function avancementVolet(ecouleMs, dureeMs = 1200) {
  return ecouleMs >= 0 && ecouleMs < dureeMs ? ecouleMs / dureeMs : -1;
}
