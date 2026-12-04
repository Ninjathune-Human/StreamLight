// Confirmation armée d'une action destructive : appuis ignorés pendant `delayMs` après l'armement
// (le temps de lire), annulation automatique après `expiryMs`.
// Même règle que le bouton de bannissement de la page de tchat (ui/src/chat/main.ts) ; copie minimale :
// partager le code aurait demandé de restructurer la page de tchat, déjà livrée et testée.

export const CONFIRM_DELAY_MS = 600;
export const CONFIRM_EXPIRY_MS = 8000;

export class ArmedConfirm {
  armed = false;
  /** Vrai une fois le délai d'armement écoulé : l'appui suivant confirme. */
  ready = false;
  private readyTimer: number | undefined;
  private expiryTimer: number | undefined;

  constructor(
    private readonly onChange: () => void,
    private readonly delayMs = CONFIRM_DELAY_MS,
    private readonly expiryMs = CONFIRM_EXPIRY_MS,
  ) {}

  arm(): void {
    this.clear();
    this.armed = true;
    this.ready = false;
    this.readyTimer = window.setTimeout(() => {
      this.ready = true;
      this.onChange();
    }, this.delayMs);
    this.expiryTimer = window.setTimeout(() => this.disarm(), this.expiryMs);
    this.onChange();
  }

  disarm(): void {
    const was = this.armed;
    this.clear();
    this.armed = false;
    this.ready = false;
    if (was) this.onChange();
  }

  private clear(): void {
    window.clearTimeout(this.readyTimer);
    window.clearTimeout(this.expiryTimer);
  }
}
