// Profils de stream Twitch : panneau de la pastille de l'en-tête (liste, titre, catégorie, tags, état de l'envoi).
// Chaque modification part aussitôt au backend, qui l'enregistre dans le profil actif puis l'envoie à Twitch.
// Les commandes partent une à une, dans l'ordre : un titre en attente ne peut pas atterrir dans le profil appelé juste après.
// Changer de profil actif change aussi scènes, webcam, tchat, alerte et enchaînement : l'événement `profil-applique` le dit au reste de la fenêtre.
import { errorCode, errorMessage, type Api, type Category, type Profile, type Profiles } from './api';
import { ArmedConfirm } from './confirm';

export const MAX_TITRE = 140;
export const MAX_TAGS = 10;
export const MAX_TAG = 25;
export const MAX_NOM = 60;
const RECHERCHE_MS = 250;
const SONDAGE_MS = 2000;
const MAX_RESULTATS = 8;

/** Un tag : lettres et chiffres seulement (accents compris), comme le contrôle du backend. */
export function nettoyerTag(texte: string): string {
  return texte.replace(/[^\p{L}\p{N}]/gu, '');
}

/** Tag à ajouter à la liste, ou `null` s'il est vide ou déjà présent (sans tenir compte de la casse). */
export function tagAjoutable(texte: string, tags: readonly string[]): string | null {
  const tag = [...nettoyerTag(texte)].slice(0, MAX_TAG).join('');
  if (tag === '') return null;
  const bas = tag.toLowerCase();
  return tags.some((t) => t.toLowerCase() === bas) ? null : tag;
}

const PETITS_MOTS = new Set(['of', 'the', 'and', 'de', 'du', 'des', 'la', 'le', 'les', 'et', 'a', 'an', 'in']);

/** Lettres de la pastille neutre d'une catégorie sans jaquette : initiales des deux premiers mots. */
export function initiales(nom: string): string {
  const tous = nom.split(/\s+/).map((m) => nettoyerTag(m)).filter((m) => m !== '');
  // Les petits mots (« of », « de »...) ne comptent pas : « World of Tanks » donne WT.
  const utiles = tous.filter((m) => !PETITS_MOTS.has(m.toLowerCase()));
  const mots = utiles.length > 0 ? utiles : tous;
  if (mots.length === 0) return '?';
  const lettres = mots.length === 1 ? [...mots[0]!].slice(0, 2) : [[...mots[0]!][0]!, [...mots[1]!][0]!];
  return lettres.join('').toUpperCase();
}

function teinte(nom: string): string {
  let h = 0;
  for (const c of nom) h = (h * 31 + c.codePointAt(0)!) >>> 0;
  return String(h % 4);
}

function heure(secondes: number): string {
  return new Date(secondes * 1000).toLocaleTimeString('fr-FR', { hour: '2-digit', minute: '2-digit' });
}

function el<K extends keyof HTMLElementTagNameMap>(tag: K, cls?: string, text?: string): HTMLElementTagNameMap[K] {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text !== undefined) e.textContent = text;
  return e;
}

const SVG = {
  crayon: '<svg viewBox="0 0 20 20" aria-hidden="true"><path d="M3.33 16.67l.83 -3.33L13.75 3.75a1.67 1.67 0 0 1 2.5 2.5L6.67 15.83zM12.08 5.42l2.5 2.5"/></svg>',
  points: '<svg viewBox="0 0 20 20" aria-hidden="true"><circle cx="4.58" cy="10" r="1"/><circle cx="10" cy="10" r="1"/><circle cx="15.42" cy="10" r="1"/></svg>',
  croix: '<svg viewBox="0 0 20 20" aria-hidden="true"><path d="M6 6l8 8M14 6l-8 8"/></svg>',
};

export interface ProfilsContext {
  api: Api;
  showError(e: unknown): void;
  /** Le panneau est-il ouvert ? */
  ouvert(): boolean;
  /** Lance la connexion à Twitch existante (le panneau se ferme) ; `ok` est appelé quand elle aboutit. */
  reconnecter(ok: () => void): void;
  /** Un direct est-il en cours ? Le profil actif ne change alors pas. */
  enDirect(): boolean;
  /** Avant un changement de profil : écrit les retouches en attente dans le profil quitté et bloque les nouvelles. */
  avantChangement(): Promise<void>;
  /** Après la tentative (réussie ou non) : attend la relecture des réglages, puis rend la main. */
  finChangement(): Promise<void>;
}

export interface Profils {
  /** Charge les profils (au démarrage) et met la pastille à jour. */
  charger(): Promise<void>;
  surOuverture(): void;
  surFermeture(): void;
  /** Replace le panneau dans la fenêtre (fenêtre étroite). */
  placer(): void;
  /** Le direct a démarré ou s'est arrêté : la liste désactive ou réactive les autres profils. */
  majDirect(): void;
}

export function initProfils(ctx: ProfilsContext): Profils {
  const { api } = ctx;
  const $ = <T extends HTMLElement>(id: string): T => document.getElementById(id) as T;
  const pastille = $('twitch-etat');
  const pastilleNom = $('twitch-nom');
  const panneau = $('twitch-menu');
  const liste = $('pf-liste');
  const nouveau = $('pf-nouveau');
  const menu = $('pf-menu');
  const dupliquer = $('pf-dupliquer');
  const supprimer = $('pf-supprimer');
  const edition = $('pf-edition');
  const titre = $<HTMLTextAreaElement>('pf-titre');
  const titreCompte = $('pf-titre-compte');
  const catBouton = $<HTMLButtonElement>('pf-cat');
  const catJaq = $('pf-cat-jaq');
  const catNom = $('pf-cat-nom');
  const catMenu = $('pf-cat-menu');
  const catChamp = $<HTMLInputElement>('pf-cat-champ');
  const catListe = $('pf-cat-liste');
  const catEtat = $('pf-cat-etat');
  const tagsListe = $('pf-tags-liste');
  const tagChamp = $<HTMLInputElement>('pf-tag-champ');
  const tagsCompte = $('pf-tags-compte');
  const etat = $('pf-etat');
  const etatTexte = $('pf-etat-texte');
  const reconnecterBouton = $('pf-reconnecter');

  let data: Profiles = { active: null, profiles: [], status: { state: 'idle' } };
  let enVol = 0;
  let file: Promise<unknown> = Promise.resolve();
  let renommage: string | null = null;
  let menuPour: string | null = null;
  let signature = '';
  let profilAffiche: string | null = null;
  /** Dernier profil actif connu : un autre ensuite veut dire que les réglages de la fenêtre sont à relire. */
  let profilConnu: string | null = null;
  /** Changement de profil en cours : la liste ne prend pas de second choix. */
  let changement = false;
  /** Commandes lancées : une lecture demandée avant l'une d'elles est périmée. */
  let lancees = 0;
  /** Titre déjà parti, pas encore relu du backend : évite d'envoyer deux fois le même (fermeture puis perte du focus). */
  let titreEnvoye: string | null = null;
  const supprimerArme = new ArmedConfirm(() => peindreMenu());
  const jaquettes = new Map<string, Promise<string | null>>();

  const actif = (): Profile | undefined => data.profiles.find((p) => p.id === data.active);

  // ---------------------------------------------------------------- commandes en file

  /** Lance une commande de profil après les précédentes ; son résultat remplace l'état affiché. */
  function lancer(commande: () => Promise<Profiles>, change = false): Promise<void> {
    enVol += 1;
    lancees += 1;
    if (change) attendre(true);
    peindreEtat();
    const suite = file.then(async () => {
      try {
        if (change) await ctx.avantChangement();
        apply(await commande());
      } catch (e) {
        ctx.showError(e);
        try {
          apply(await api.listProfiles());
        } catch {
          // Le backend ne répond pas : l'état affiché reste celui d'avant.
        }
      } finally {
        if (change) {
          await ctx.finChangement();
          attendre(false);
        }
        enVol -= 1;
        peindreEtat();
      }
    });
    file = suite;
    return suite;
  }

  /** Attente d'un changement de profil : le panneau la signale, le titre, la catégorie et les tags ne se modifient pas. */
  function attendre(oui: boolean): void {
    changement = oui;
    if (oui) panneau.setAttribute('aria-busy', 'true');
    else panneau.removeAttribute('aria-busy');
    edition.inert = oui;
  }

  /** Ce qui est tapé mais pas encore validé part dans le profil actif avant qu'il change (un appui ne retire pas toujours le focus). */
  function validerSaisies(): void {
    envoyerTitre(false);
    validerTags(true);
  }

  async function charger(): Promise<void> {
    const n = lancees;
    try {
      const p = await api.listProfiles();
      if (n === lancees) apply(p);
    } catch {
      // Sans réponse, la pastille garde « Twitch connecté ».
    }
  }

  function apply(p: Profiles): void {
    data = p;
    titreEnvoye = null;
    if (data.active !== null && !data.profiles.some((x) => x.id === data.active)) data = { ...data, active: null };
    if (renommage !== null && !data.profiles.some((x) => x.id === renommage)) renommage = null;
    if (menuPour !== null && !data.profiles.some((x) => x.id === menuPour)) fermerMenu();
    peindre();
    // Le profil actif a pu changer menu ouvert : Supprimer suit.
    if (menuPour !== null) peindreMenu();
    if (p.active === null) return;
    const change = profilConnu !== null && profilConnu !== p.active;
    profilConnu = p.active;
    if (change) document.dispatchEvent(new CustomEvent('profil-applique'));
  }

  // ---------------------------------------------------------------- pastille de l'en-tête

  function peindrePastille(): void {
    const p = actif();
    // « Session Stream · » puis la catégorie du profil actif ; sans catégorie, « Session Stream » seul.
    const categorie = p?.category?.name.trim() ?? '';
    const libelle = categorie === '' ? 'Session Stream' : `Session Stream · ${categorie}`;
    pastilleNom.textContent = libelle;
    if (p) {
      pastille.dataset.profil = 'oui';
      pastille.setAttribute('aria-label', `${libelle}. Twitch connecté, profil ${p.name}`);
    } else {
      delete pastille.dataset.profil;
      pastille.removeAttribute('aria-label');
    }
  }

  // ---------------------------------------------------------------- liste des profils

  function jaquette(parent: HTMLElement, c: Category | null): void {
    parent.replaceChildren();
    parent.dataset.t = c ? teinte(c.name) : '0';
    if (!c) return;
    parent.dataset.nom = c.name;
    parent.textContent = initiales(c.name);
    if (c.boxArtUrl === '') return;
    let p = jaquettes.get(c.boxArtUrl);
    if (!p) {
      p = api.getBoxArt(c.boxArtUrl).catch(() => null);
      jaquettes.set(c.boxArtUrl, p);
    }
    void p.then((src) => {
      if (src === null || !src.startsWith('data:image/') || !parent.isConnected || parent.dataset.nom !== c.name) return;
      const img = el('img');
      img.alt = '';
      img.src = src;
      parent.replaceChildren(img);
    });
  }

  function peindreListe(): void {
    const enDirect = ctx.enDirect();
    const sig = JSON.stringify([data.active, data.profiles.map((p) => [p.id, p.name]), renommage, menuPour, enDirect]);
    if (sig === signature) return;
    signature = sig;
    const focus = (document.activeElement as HTMLElement | null)?.dataset.k;
    liste.replaceChildren();
    for (const p of data.profiles) {
      const estActif = p.id === data.active;
      const rang = el('div', 'pf-profil');
      rang.dataset.id = p.id;
      rang.dataset.actif = String(estActif);
      if (renommage === p.id) {
        const champ = el('input', 'champ pf-nom-champ');
        champ.type = 'text';
        champ.maxLength = MAX_NOM;
        champ.value = p.name;
        champ.setAttribute('aria-label', 'Nom du profil');
        champ.autocomplete = 'off';
        champ.spellcheck = false;
        champ.addEventListener('keydown', (ev) => {
          if (ev.key === 'Enter') {
            ev.preventDefault();
            finirRenommage(champ, true);
          } else if (ev.key === 'Escape') {
            ev.preventDefault();
            ev.stopPropagation();
            finirRenommage(champ, false);
          }
        });
        champ.addEventListener('blur', () => finirRenommage(champ, true));
        rang.append(champ);
        liste.append(rang);
        queueMicrotask(() => {
          champ.focus();
          champ.select();
        });
        continue;
      }
      const radio = el('button', 'pf-radio');
      radio.type = 'button';
      radio.setAttribute('role', 'radio');
      radio.setAttribute('aria-checked', String(estActif));
      radio.dataset.k = `radio:${p.id}`;
      radio.append(el('span', 'pf-radio-point'), el('span', 'pf-nom', p.name));
      radio.title = p.name;
      if (enDirect && !estActif) {
        radio.setAttribute('aria-disabled', 'true');
        radio.title = 'Changement de profil hors direct';
      }
      radio.addEventListener('click', () => appeler(p.id));
      radio.addEventListener('keydown', (ev) => {
        if (ev.key !== 'ArrowDown' && ev.key !== 'ArrowUp') return;
        ev.preventDefault();
        const tous = [...liste.querySelectorAll<HTMLElement>('.pf-radio')];
        const i = tous.indexOf(radio) + (ev.key === 'ArrowDown' ? 1 : -1);
        tous[(i + tous.length) % tous.length]?.focus();
      });
      rang.append(radio);
      if (estActif) {
        const crayon = el('button', 'btn pf-ico');
        crayon.type = 'button';
        crayon.dataset.variant = 'discret';
        crayon.dataset.k = 'renommer';
        crayon.setAttribute('aria-label', 'Renommer le profil');
        crayon.innerHTML = SVG.crayon;
        crayon.addEventListener('click', () => {
          fermerMenu();
          renommage = p.id;
          peindre();
        });
        rang.append(crayon);
      }
      // « … » sur chaque ligne, dans la même colonne : il n'appelle pas le profil.
      const points = el('button', 'btn pf-ico pf-points');
      points.type = 'button';
      points.dataset.variant = 'discret';
      points.dataset.k = `options:${p.id}`;
      points.setAttribute('aria-label', `Options du profil ${p.name}`);
      points.title = `Options du profil ${p.name}`;
      points.setAttribute('aria-haspopup', 'true');
      points.setAttribute('aria-controls', 'pf-menu');
      points.setAttribute('aria-expanded', String(menuPour === p.id));
      points.innerHTML = SVG.points;
      points.addEventListener('click', () => (menuPour === p.id ? fermerMenu(true) : ouvrirMenu(p.id)));
      rang.append(points);
      liste.append(rang);
    }
    if (focus) liste.querySelector<HTMLElement>(`[data-k="${CSS.escape(focus)}"]`)?.focus();
    positionnerMenu();
  }

  function appeler(id: string): void {
    if (id === data.active || changement || ctx.enDirect()) return;
    fermerMenu();
    validerSaisies();
    void lancer(() => api.selectProfile(id), true);
  }

  function finirRenommage(champ: HTMLInputElement, valider: boolean): void {
    if (renommage === null) return;
    const id = renommage;
    renommage = null;
    const p = data.profiles.find((x) => x.id === id);
    const nom = champ.value.trim();
    if (valider && p && nom !== '' && nom !== p.name) void lancer(() => api.renameProfile(id, nom));
    else if (valider && p && nom === '') ctx.showError(new Error('Le nom du profil ne peut pas être vide.'));
    peindre();
    if (document.activeElement === document.body || document.activeElement === champ) liste.querySelector<HTMLElement>('[data-k="renommer"]')?.focus();
  }

  nouveau.addEventListener('click', () => {
    if (changement) return;
    fermerMenu();
    fermerCategorie();
    validerSaisies();
    // Toujours comme un changement : seul le backend sait, à l'instant de la création, s'il active le nouveau profil.
    void lancer(async () => {
      const avant = new Set(data.profiles.map((p) => p.id));
      const r = await api.createProfile();
      // Le nom du nouveau profil s'édite tout de suite, sur place (en direct, il n'est pas devenu actif).
      renommage = r.profiles.find((p) => !avant.has(p.id))?.id ?? null;
      return r;
    }, true);
  });

  // ---------------------------------------------------------------- menu « … » : Dupliquer, Supprimer en deux temps

  function positionnerMenu(): void {
    if (menuPour === null) return;
    const rang = liste.querySelector<HTMLElement>(`.pf-profil[data-id="${CSS.escape(menuPour)}"]`);
    if (!rang) return;
    menu.style.insetBlockStart = `${rang.offsetTop + rang.offsetHeight + 2}px`;
  }
  function peindreMenu(): void {
    supprimer.querySelector('span')!.textContent = supprimerArme.armed ? 'Confirmer la suppression' : 'Supprimer';
    supprimer.dataset.etat = supprimerArme.armed ? 'arme' : 'repos';
    // Le profil actif ne se supprime pas.
    const interdit = menuPour !== null && menuPour === data.active;
    if (interdit) {
      supprimer.setAttribute('aria-disabled', 'true');
      supprimer.title = 'Choisis un autre profil avant de supprimer celui-ci';
    } else {
      supprimer.removeAttribute('aria-disabled');
      supprimer.removeAttribute('title');
    }
  }
  function ouvrirMenu(id: string): void {
    fermerCategorie();
    // Une suppression armée ne passe pas d'une ligne à l'autre.
    supprimerArme.disarm();
    menuPour = id;
    menu.hidden = false;
    peindreMenu();
    peindre();
    positionnerMenu();
    dupliquer.focus();
  }
  function fermerMenu(refocus = false): void {
    if (menuPour === null) return;
    const id = menuPour;
    menuPour = null;
    menu.hidden = true;
    supprimerArme.disarm();
    peindre();
    if (refocus) liste.querySelector<HTMLElement>(`[data-k="${CSS.escape(`options:${id}`)}"]`)?.focus();
  }
  dupliquer.addEventListener('click', () => {
    const id = menuPour;
    fermerMenu();
    if (id !== null) void lancer(() => api.duplicateProfile(id));
  });
  supprimer.addEventListener('click', () => {
    if (supprimer.getAttribute('aria-disabled') === 'true') return;
    if (!supprimerArme.armed) supprimerArme.arm();
    else if (supprimerArme.ready) {
      const id = menuPour;
      fermerMenu();
      if (id !== null) void lancer(() => api.deleteProfile(id));
    }
  });

  // ---------------------------------------------------------------- titre

  function ajusterTitre(): void {
    titre.style.blockSize = 'auto';
    titre.style.blockSize = `${titre.scrollHeight}px`;
  }
  function peindreTitreCompte(): void {
    titreCompte.textContent = `${[...titre.value].length} / ${MAX_TITRE}`;
  }
  function envoyerTitre(force: boolean): void {
    const p = actif();
    if (!p) return;
    const valeur = titre.value.replace(/\s+/g, ' ').trim();
    if (!force && valeur === (titreEnvoye ?? p.title)) return;
    titreEnvoye = valeur;
    void lancer(() => api.setProfileTitle(valeur));
  }
  titre.addEventListener('input', () => {
    if (/[\r\n]/.test(titre.value)) titre.value = titre.value.replace(/[\r\n]+/g, ' ');
    peindreTitreCompte();
    ajusterTitre();
  });
  titre.addEventListener('keydown', (ev) => {
    if (ev.key === 'Enter' && !ev.isComposing) {
      ev.preventDefault();
      envoyerTitre(true);
    }
  });
  titre.addEventListener('blur', () => envoyerTitre(false));

  // ---------------------------------------------------------------- catégorie

  let recherche = 0;
  let minuterie: number | undefined;
  let resultats: Category[] = [];
  let courant = -1;

  function peindreCategorie(): void {
    const c = actif()?.category ?? null;
    catNom.textContent = c ? c.name : 'Choisir une catégorie';
    catBouton.dataset.vide = String(c === null);
    jaquette(catJaq, c);
    if (!c) {
      catJaq.textContent = '';
      catJaq.dataset.t = '0';
    }
  }
  function categorieOuverte(): boolean {
    return !catMenu.hidden;
  }
  function ouvrirCategorie(): void {
    fermerMenu();
    catMenu.hidden = false;
    catBouton.setAttribute('aria-expanded', 'true');
    catChamp.setAttribute('aria-expanded', 'true');
    catChamp.value = '';
    resultats = [];
    courant = -1;
    peindreResultats('Tapez le nom d\'un jeu ou d\'une activité.');
    catChamp.focus();
    limiterCategorie();
  }
  function fermerCategorie(refocus = false): void {
    if (!categorieOuverte()) return;
    window.clearTimeout(minuterie);
    recherche += 1;
    catMenu.hidden = true;
    catBouton.setAttribute('aria-expanded', 'false');
    catChamp.setAttribute('aria-expanded', 'false');
    if (refocus) catBouton.focus();
  }
  /** Le menu ne dépasse jamais le bas de la fenêtre : au-delà, il défile. */
  function limiterCategorie(): void {
    const b = catBouton.getBoundingClientRect();
    catMenu.style.left = `${b.left}px`;
    catMenu.style.top = `${b.bottom + 6}px`;
    catMenu.style.width = `${b.width}px`;
    catMenu.style.maxBlockSize = `${Math.max(120, window.innerHeight - b.bottom - 6 - 12)}px`;
  }
  function peindreResultats(message: string | null, reconnexion = false): void {
    catListe.replaceChildren();
    catListe.removeAttribute('aria-activedescendant');
    resultats.forEach((c, i) => {
      const o = el('button', 'pf-cat-opt');
      o.type = 'button';
      o.id = `pf-cat-opt-${i}`;
      o.tabIndex = -1;
      o.setAttribute('role', 'option');
      o.setAttribute('aria-selected', String(i === courant));
      const j = el('span', 'pf-jaq');
      j.setAttribute('aria-hidden', 'true');
      jaquette(j, c);
      o.append(j, el('span', 'pf-nom', c.name));
      o.addEventListener('click', () => choisirCategorie(c));
      catListe.append(o);
    });
    catChamp.toggleAttribute('aria-busy', false);
    if (message === null) {
      catEtat.hidden = true;
      catEtat.replaceChildren();
    } else {
      catEtat.hidden = false;
      catEtat.replaceChildren(document.createTextNode(message));
      if (reconnexion) {
        const b = el('button', 'btn pf-reconnecter');
        b.type = 'button';
        b.dataset.variant = 'secondaire';
        b.append(el('span', undefined, 'Se reconnecter'));
        b.addEventListener('click', demanderReconnexion);
        catEtat.append(' ', b);
      }
    }
    if (courant >= 0) catChamp.setAttribute('aria-activedescendant', `pf-cat-opt-${courant}`);
    else catChamp.removeAttribute('aria-activedescendant');
    limiterCategorie();
  }
  function lancerRecherche(): void {
    window.clearTimeout(minuterie);
    const q = catChamp.value.trim();
    const n = ++recherche;
    if (q === '') {
      resultats = [];
      courant = -1;
      peindreResultats('Tapez le nom d\'un jeu ou d\'une activité.');
      return;
    }
    minuterie = window.setTimeout(() => {
      peindreChargement();
      api.searchCategories(q).then(
        (r) => {
          if (n !== recherche) return;
          resultats = r.slice(0, MAX_RESULTATS);
          courant = resultats.length > 0 ? 0 : -1;
          peindreResultats(resultats.length === 0 ? 'Aucune catégorie' : null);
        },
        (e: unknown) => {
          if (n !== recherche) return;
          resultats = [];
          courant = -1;
          if (errorCode(e) === 'reconnexion_requise') peindreResultats('Reconnexion à Twitch requise.', true);
          else peindreResultats(`Recherche impossible : ${errorMessage(e)}`);
        },
      );
    }, RECHERCHE_MS);
  }
  function peindreChargement(): void {
    catChamp.setAttribute('aria-busy', 'true');
    catEtat.hidden = false;
    catEtat.replaceChildren(document.createTextNode('Recherche…'));
  }
  function choisirCategorie(c: Category): void {
    fermerCategorie(true);
    void lancer(() => api.setProfileCategory(c));
  }
  catBouton.addEventListener('click', () => (categorieOuverte() ? fermerCategorie() : ouvrirCategorie()));
  catChamp.addEventListener('input', lancerRecherche);
  catChamp.addEventListener('keydown', (ev) => {
    if (ev.key === 'ArrowDown' || ev.key === 'ArrowUp') {
      ev.preventDefault();
      if (resultats.length === 0) return;
      courant = (courant + (ev.key === 'ArrowDown' ? 1 : -1) + resultats.length) % resultats.length;
      catListe.querySelectorAll('[role="option"]').forEach((o, i) => o.setAttribute('aria-selected', String(i === courant)));
      catChamp.setAttribute('aria-activedescendant', `pf-cat-opt-${courant}`);
      catListe.children[courant]?.scrollIntoView({ block: 'nearest' });
    } else if (ev.key === 'Enter') {
      ev.preventDefault();
      const c = resultats[courant];
      if (c) choisirCategorie(c);
    }
  });

  // ---------------------------------------------------------------- tags

  function peindreTags(): void {
    const tags = actif()?.tags ?? [];
    tagsCompte.textContent = `${tags.length} / ${MAX_TAGS}`;
    tagsListe.replaceChildren();
    for (const t of tags) {
      const li = el('li', 'pf-tag');
      const croix = el('button', 'pf-croix');
      croix.type = 'button';
      croix.setAttribute('aria-label', `Retirer le tag ${t}`);
      croix.innerHTML = SVG.croix;
      croix.addEventListener('click', () => {
        const suite = (actif()?.tags ?? []).filter((x) => x !== t);
        void lancer(() => api.setProfileTags(suite));
        tagChamp.focus();
      });
      li.append(el('span', 'pf-tag-texte', t), croix);
      li.title = t;
      tagsListe.append(li);
    }
    tagChamp.hidden = tags.length >= MAX_TAGS;
  }
  /** Ajoute les mots saisis (séparés par espace, virgule ou point-virgule) ; le reste du dernier mot reste dans le champ. */
  function validerTags(final: boolean): void {
    const morceaux = tagChamp.value.split(/[\s,;]+/u);
    const reste = final ? '' : morceaux.pop() ?? '';
    let tags = [...(actif()?.tags ?? [])];
    let change = false;
    for (const m of morceaux) {
      if (tags.length >= MAX_TAGS) break;
      const t = tagAjoutable(m, tags);
      if (t !== null) {
        tags = [...tags, t];
        change = true;
      }
    }
    tagChamp.value = [...nettoyerTag(reste)].slice(0, MAX_TAG).join('');
    if (change) void lancer(() => api.setProfileTags(tags));
  }
  tagChamp.addEventListener('input', () => {
    // Les caractères que Twitch refuse ne s'insèrent pas ; un séparateur valide le mot.
    if (/[\s,;]/u.test(tagChamp.value)) validerTags(false);
    else {
      const net = nettoyerTag(tagChamp.value);
      if (net !== tagChamp.value) tagChamp.value = net;
    }
  });
  tagChamp.addEventListener('keydown', (ev) => {
    if (ev.key === 'Enter' || ev.key === ',') {
      ev.preventDefault();
      validerTags(true);
    } else if (ev.key === 'Backspace' && tagChamp.value === '') {
      const tags = actif()?.tags ?? [];
      if (tags.length > 0) void lancer(() => api.setProfileTags(tags.slice(0, -1)));
    }
  });
  tagChamp.addEventListener('blur', () => validerTags(true));

  // ---------------------------------------------------------------- ligne d'état

  function demanderReconnexion(): void {
    ctx.reconnecter(() => void lancer(() => api.sendProfile()));
  }
  reconnecterBouton.addEventListener('click', demanderReconnexion);

  function peindreEtat(): void {
    const s = data.status;
    let texte = '';
    let kind = 'idle';
    let relogin = false;
    if (enVol > 0 || s.state === 'sending') {
      texte = 'Envoi…';
      kind = 'sending';
    } else if (s.state === 'sent' && s.at !== undefined) {
      texte = `Envoyé à Twitch à ${heure(s.at)}`;
      kind = 'sent';
    } else if (s.state === 'failed') {
      kind = 'failed';
      if (s.kind === 'title') texte = 'Titre requis';
      else if (s.kind === 'relogin') {
        texte = 'Reconnexion requise';
        relogin = true;
      } else texte = `Non envoyé : ${s.message ?? 'Twitch a renvoyé une erreur.'}`;
    }
    etat.dataset.etat = kind;
    if (etatTexte.textContent !== texte) etatTexte.textContent = texte;
    reconnecterBouton.hidden = !relogin;
  }

  // ---------------------------------------------------------------- ensemble

  function peindre(): void {
    peindrePastille();
    peindreListe();
    const p = actif();
    edition.hidden = p === undefined;
    if (p) {
      const autre = profilAffiche !== p.id;
      profilAffiche = p.id;
      if (autre || document.activeElement !== titre) {
        if (titre.value !== p.title) titre.value = p.title;
      }
      peindreTitreCompte();
      ajusterTitre();
      peindreCategorie();
      if (autre) fermerCategorie();
      peindreTags();
      if (autre && document.activeElement !== tagChamp) tagChamp.value = '';
    } else {
      profilAffiche = null;
      fermerCategorie();
    }
    peindreEtat();
  }

  // Échap ferme d'abord le menu intérieur (actions, recherche), puis seulement le panneau.
  panneau.addEventListener('keydown', (ev) => {
    if (ev.key !== 'Escape') return;
    if (categorieOuverte()) {
      ev.preventDefault();
      ev.stopPropagation();
      fermerCategorie(true);
    } else if (menuPour !== null) {
      ev.preventDefault();
      ev.stopPropagation();
      fermerMenu(true);
    }
  });
  panneau.addEventListener('pointerdown', (ev) => {
    const t = ev.target as Node;
    // Un « … » de ligne se gère lui-même : redessiner la liste dès l'appui ferait perdre son clic.
    if (menuPour !== null && !menu.contains(t) && !(t instanceof Element && t.closest('.pf-points'))) fermerMenu();
    if (categorieOuverte() && !catMenu.contains(t) && !catBouton.contains(t)) fermerCategorie();
  });

  // Fondus de bord du panneau (pas d'ascenseur) : seulement du côté où du contenu est caché.
  const defile = $('pf-defile');
  function majFonduDefile(): void {
    if (!defile) return;
    defile.dataset.fonduHaut = String(defile.scrollTop > 1);
    defile.dataset.fonduBas = String(defile.scrollTop + defile.clientHeight < defile.scrollHeight - 1);
  }
  defile?.addEventListener('scroll', () => {
    majFonduDefile();
    if (categorieOuverte()) limiterCategorie();
  }, { passive: true });
  if (defile) {
    new ResizeObserver(majFonduDefile).observe(defile);
    new MutationObserver(majFonduDefile).observe(defile, { childList: true, subtree: true, attributes: true, attributeFilter: ['hidden'] });
  }
  window.addEventListener('resize', majFonduDefile);
  let sondage: number | undefined;
  window.addEventListener('resize', () => {
    if (ctx.ouvert()) {
      placer();
      if (categorieOuverte()) limiterCategorie();
    }
  });

  /** Fenêtre étroite : le panneau occupe la largeur de la fenêtre moins les gouttières, la flèche reste sous la pastille. */
  function placer(): void {
    if (!ctx.ouvert()) return;
    if (window.innerWidth > 640) {
      panneau.removeAttribute('data-etroit');
      panneau.style.insetInlineStart = '';
      panneau.style.insetInlineEnd = '';
      panneau.style.inlineSize = '';
      panneau.style.removeProperty('--pf-fleche');
      return;
    }
    const ancre = panneau.parentElement!.getBoundingClientRect();
    const b = pastille.getBoundingClientRect();
    panneau.dataset.etroit = 'oui';
    panneau.style.insetInlineEnd = 'auto';
    panneau.style.insetInlineStart = `${12 - ancre.left}px`;
    panneau.style.inlineSize = `${window.innerWidth - 24}px`;
    panneau.style.setProperty('--pf-fleche', `${Math.max(12, b.left + b.width / 2 - 12 - 6)}px`);
  }

  return {
    charger,
    surOuverture() {
      placer();
      void charger().then(() => {
        peindre();
        ajusterTitre();
      });
      window.clearInterval(sondage);
      // Un envoi parti en arrière-plan (démarrage du direct) change l'état : on le relit tant que le panneau est ouvert.
      sondage = window.setInterval(() => {
        if (enVol === 0 && renommage === null && menuPour === null) void charger();
      }, SONDAGE_MS);
      peindre();
      ajusterTitre();
    },
    surFermeture() {
      window.clearInterval(sondage);
      fermerMenu();
      fermerCategorie();
      // Un titre tapé mais pas encore validé part avec la fermeture.
      envoyerTitre(false);
    },
    placer,
    majDirect: peindreListe,
  };
}
