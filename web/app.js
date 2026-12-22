// Le site PokéPCR : une page, une vue par onglet, et l'API du bot derrière.
//
// Aucune règle de jeu ici : le site affiche ce que l'API renvoie et lui confie
// chaque action. Ce qu'elle refuse revient avec un message déjà rédigé pour le
// joueur, qu'on affiche tel quel. Tout ce qui se fait ici reste faisable sur
// Discord avec /pk.
import { api, avatarUrl, errorBox, fmt, h, itemIcon, registerItemImages } from "./lib.js";
import { icon } from "./icons.js";
import * as capture from "./views/capture.js";
import * as safari from "./views/safari.js";
import * as boite from "./views/boite.js";
import * as pokedex from "./views/pokedex.js";
import * as quetes from "./views/quetes.js";
import * as sac from "./views/sac.js";
import * as boutique from "./views/boutique.js";
import * as oeuf from "./views/oeuf.js";
import * as vitrine from "./views/vitrine.js";
import * as dresseurs from "./views/dresseurs.js";
import * as echanges from "./views/echanges.js";
import * as infos from "./views/infos.js";
import * as admin from "./views/admin.js";

// L'accueil est la capture : c'est là que le jeu se passe en direct. Le parc
// safari s'ouvre depuis elle, sans onglet à lui.
const ROUTES = {
  "/": capture,
  "/capture": capture,
  "/safari": safari,
  "/boite": boite,
  "/pokedex": pokedex,
  "/quetes": quetes,
  "/sac": sac,
  "/boutique": boutique,
  "/oeuf": oeuf,
  "/vitrine": vitrine,
  "/echanges": echanges,
  "/dresseurs": dresseurs,
  "/infos": infos,
  "/admin": admin,
};

// Les raisons qu'un échec de connexion laisse dans l'adresse (?connexion=…).
const LOGIN_ERRORS = {
  expiree: "La connexion a expiré, recommence.",
  refusee: "Connexion annulée sur Discord.",
  discord: "Discord n'a pas confirmé la connexion, réessaie.",
  membre: "Le site est réservé aux membres du serveur Discord.",
  role: "Ton compte Discord n'a pas le rôle du serveur qui donne accès au site.",
};

const app = document.getElementById("app");

// Ce que toutes les vues partagent : le dresseur connecté, et les données
// fixes du jeu (espèces, balls), chargées une fois.
const ctx = {
  /** @type {import("./types/api").Me | null} */
  me: null,
  species: new Map(),
  balls: new Map(),
  // Couleur de chaque type, celle des embeds Discord.
  types: {},
  // Les raretés, du commun au légendaire ({ key, label }).
  rarities: [],
  refreshMe,
  refreshTradeBadge,
  refreshLotteryBadge,
  setQuestBadge,
  onLive,
  setWallet,
  navigate,
};

async function refreshMe() {
  try {
    ctx.me = await api("/api/me");
  } catch (error) {
    if (error.status !== 401) throw error;
    ctx.me = null;
  }
  renderAccount();
  if (ctx.me) startLive();
  else stopLive();
}

// Le solde et les balls relus par une page (la Capture les reçoit avec chaque
// apparition) : l'en-tête suit sans relire /api/me.
function setWallet({ balance, balls }) {
  if (!ctx.me) return;
  if (ctx.me.balance === balance && JSON.stringify(ctx.me.balls) === JSON.stringify(balls)) return;
  ctx.me = { ...ctx.me, balance, balls };
  renderAccount();
}

// Changer de page relit aussi le solde, sans attendre : des points gagnés sur
// Discord entre-temps apparaissent dans l'en-tête.
function navigate(path) {
  history.pushState(null, "", path);
  refreshMe().catch(() => {});
  render();
  if (path.startsWith("/echanges")) refreshTradeBadge();
}

async function logout() {
  await api("/api/auth/logout", { method: "POST" }).catch(() => {});
  ctx.me = null;
  renderAccount();
  navigate("/");
}

function renderAccount() {
  const account = document.getElementById("account");
  document.getElementById("nav").hidden = !ctx.me;
  // Le lien n'est qu'un confort : l'API refuse l'administration à tout autre.
  document.getElementById("nav-admin").hidden = !ctx.me?.user.admin;
  // L'onglet de la boutique attend qu'une ball soit en vente (sa génération ouverte).
  document.getElementById("nav-boutique").hidden = !ctx.me?.shop;
  if (!ctx.me) return account.replaceChildren();
  const { user, balance, balls } = ctx.me;
  // Le porte-monnaie reste sous les yeux sur toutes les pages : c'est lui qui
  // dit ce qu'un lancer, un achat ou une revente va coûter ou rapporter.
  account.replaceChildren(
    h(
      "div",
      { class: "purse", title: "Ton solde et tes balls en poche" },
      h("span", { class: "purse-points" }, icon("coins"), h("strong", {}, fmt(balance)), " pts"),
      balls.length
        ? h(
            "span",
            { class: "purse-balls" },
            balls.map((ball) =>
              h("span", { class: "purse-ball", title: ball.label }, itemIcon(ball), fmt(ball.count))
            )
          )
        : null
    ),
    h(
      "div",
      { class: "who" },
      h("img", { class: "avatar", src: avatarUrl(user), alt: "", width: 32, height: 32 }),
      h("span", { class: "username" }, user.username),
      h(
        "button",
        { class: "button ghost icon-only", onclick: logout, title: "Déconnexion", "aria-label": "Déconnexion" },
        icon("logout")
      )
    )
  );
}

// Chaque onglet porte son pictogramme, posé une fois au chargement : le HTML
// garde des liens lisibles même sans script.
function decorateNav() {
  for (const link of document.querySelectorAll("#nav a[data-icon]")) {
    const label = link.textContent;
    link.replaceChildren(icon(link.getAttribute("data-icon")), h("span", {}, label));
  }
}

function loginView() {
  const params = new URLSearchParams(location.search);
  const reason = LOGIN_ERRORS[params.get("connexion")];
  // L'erreur a été lue : on la retire de l'adresse, pour qu'un rechargement ne
  // la répète pas.
  if (params.has("connexion")) history.replaceState(null, "", location.pathname);
  const back = location.pathname === "/" ? "/capture" : location.pathname;
  return h(
    "section",
    { class: "hero" },
    h("img", { class: "hero-ball", src: "/favicon.svg", alt: "" }),
    h("h1", {}, "Le PC des dresseurs de PCR"),
    h(
      "p",
      { class: "muted" },
      "Ta boîte, ton Pokédex, ton sac et ton œuf, depuis le navigateur. Tout reste faisable sur Discord avec /pk."
    ),
    reason ? h("p", { class: "notice error" }, reason) : null,
    h(
      "a",
      { class: "button primary big", href: `/api/auth/login?back=${encodeURIComponent(back)}` },
      "Se connecter avec Discord"
    )
  );
}

// L'onglet allumé : celui de la page, ou celui d'où elle s'ouvre.
const NAV_PARENTS = { "/": "/capture", "/safari": "/capture" };

function highlightNav() {
  const current = NAV_PARENTS[location.pathname] ?? location.pathname;
  for (const link of document.querySelectorAll("#nav a")) {
    link.classList.toggle("active", link.getAttribute("href") === current);
  }
}

// Un rendu lent ne doit pas écraser celui d'une page ouverte entre-temps.
let renderId = 0;

// Ce qu'une page doit arrêter en la quittant (la capture relit l'apparition à
// intervalle régulier). Chaque rendu reçoit son propre `onLeave` ; ctx reste son
// prototype, donc `ctx.me` y est toujours à jour.
let leaving = [];
const leave = (callbacks) => callbacks.splice(0).forEach((callback) => callback());

async function render() {
  const id = ++renderId;
  leave(leaving);
  const callbacks = [];
  leaving = callbacks;
  const viewCtx = Object.create(ctx);
  viewCtx.onLeave = (callback) => callbacks.push(callback);
  highlightNav();
  if (!ctx.me) return app.replaceChildren(loginView());
  const view = ROUTES[location.pathname];
  if (!view) {
    return app.replaceChildren(
      h(
        "section",
        { class: "empty" },
        h("h1", {}, "Page introuvable"),
        h("a", { href: "/capture", "data-link": true }, "Retour à l'accueil")
      )
    );
  }
  app.replaceChildren(h("p", { class: "loading" }, "Chargement…"));
  try {
    const content = await view.render(viewCtx);
    if (id === renderId) app.replaceChildren(content);
    // Une autre page s'est ouverte pendant ce rendu : il n'est pas affiché, et
    // ce qu'il a lancé s'arrête aussitôt.
    else leave(callbacks);
  } catch (error) {
    leave(callbacks);
    if (id !== renderId) return;
    if (error.status === 401) {
      ctx.me = null;
      renderAccount();
      return render();
    }
    app.replaceChildren(errorBox(error));
  }
}

// Les liens internes changent de vue sans recharger la page. Un clic du milieu
// ou avec Ctrl garde son sens : ouvrir un onglet.
document.addEventListener("click", (event) => {
  const link = /** @type {Element} */ (event.target).closest("a[data-link]");
  if (!link || event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey) return;
  event.preventDefault();
  navigate(link.getAttribute("href"));
});
window.addEventListener("popstate", render);

// Une requête a répondu 401 alors qu'on se croyait connecté : la session a
// expiré, ou le rôle qui donne accès au site a été retiré.
window.addEventListener("session-perdue", () => {
  if (!ctx.me) return;
  ctx.me = null;
  renderAccount();
  render();
});

// Le flux en direct du serveur, un seul pour tout le site : chaque page s'y abonne
// au lieu d'ouvrir le sien. Il ne porte que « relis » ; la page relit ses routes.
const liveListeners = new Set();
let live = null;

function startLive() {
  if (live || typeof EventSource !== "function") return;
  live = new EventSource("/api/events");
  live.addEventListener("refresh", () => {
    if (document.hidden) return;
    for (const listener of liveListeners) listener();
    badgeSoon();
  });
}

function stopLive() {
  live?.close();
  live = null;
}

/** @param {() => void} listener @returns {() => void} de quoi se désabonner */
function onLive(listener) {
  liveListeners.add(listener);
  return () => liveListeners.delete(listener);
}

// Les signaux arrivent par rafales (lancers, captures) : la pastille ne se relit qu'une
// fois par rafale, au plus une fois toutes les quelques secondes.
const BADGE_PAUSE_MS = 3000;
let badgeTimer = null;
function badgeSoon() {
  if (badgeTimer) return;
  badgeTimer = setTimeout(() => {
    badgeTimer = null;
    refreshTradeBadge();
    refreshQuestBadge();
  }, BADGE_PAUSE_MS);
}

// La pastille de l'onglet Échanges : les offres qui t'attendent. Une lecture ratée
// l'efface plutôt que d'afficher un compte faux.
async function refreshTradeBadge() {
  const link = document.querySelector('#nav a[href="/echanges"]');
  if (!link) return;
  link.querySelector(".nav-badge")?.remove();
  if (!ctx.me) return;
  try {
    const { trades } = await api("/api/me/trades");
    const waiting = trades.filter((trade) => trade.forMe).length;
    if (waiting) link.append(h("span", { class: "nav-badge", title: "Offres qui t'attendent" }, fmt(waiting)));
  } catch {
    // Rien : pas de pastille.
  }
}

// La pastille de l'onglet Sac : la loterie du jour reste à jouer, comme le rappel
// de /solde sur Discord.
async function refreshLotteryBadge() {
  const link = document.querySelector('#nav a[href="/sac"]');
  if (!link) return;
  link.querySelector(".nav-badge")?.remove();
  if (!ctx.me) return;
  try {
    const { pending } = await api("/api/me/lottery");
    if (pending) link.append(h("span", { class: "nav-badge", title: "Ta loterie du jour t'attend" }, "1"));
  } catch {
    // Rien : pas de pastille.
  }
}

// La pastille de l'onglet Quêtes : les récompenses à réclamer.
function setQuestBadge(claimable) {
  const link = document.querySelector('#nav a[href="/quetes"]');
  if (!link) return;
  link.querySelector(".nav-badge")?.remove();
  if (claimable) {
    link.append(h("span", { class: "nav-badge", title: "Récompenses à réclamer" }, fmt(claimable)));
  }
}

async function refreshQuestBadge() {
  if (!ctx.me) return setQuestBadge(0);
  try {
    setQuestBadge((await api("/api/me/quests")).claimable);
  } catch {
    setQuestBadge(0);
  }
}

async function boot() {
  decorateNav();
  const [, species, catalogue] = await Promise.all([
    refreshMe(),
    api("/api/species"),
    api("/api/catalogue"),
  ]);
  for (const entry of species.species) ctx.species.set(entry.id, entry);
  ctx.rarities = species.rarities ?? [];
  for (const ball of catalogue.balls) ctx.balls.set(ball.key, ball);
  ctx.types = catalogue.types ?? {};
  // Les messages du jeu citent les objets par leur emoji : le site montre leur
  // image à la place.
  registerItemImages([...catalogue.balls, ...catalogue.items]);
  await render();
  refreshTradeBadge();
  refreshLotteryBadge();
  refreshQuestBadge();
}

boot().catch((error) => {
  app.replaceChildren(errorBox(new Error(`Le site ne répond pas : ${error.message}`)));
});
