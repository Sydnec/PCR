// Les échanges : les offres qui t'attendent, celles ouvertes à tous et les tiennes, comme
// les messages du salon Pokémon. Accepter, refuser, annuler et contre-proposer passent par
// les mêmes cas d'usage que les boutons de Discord : une offre traitée d'un côté l'est de
// l'autre, et l'acceptation déplace tout d'un bloc, ou rien.
import { api, avatarUrl, dateTimeFr, fmt, h, itemIcon, openDialog, pokemonName, sexMark, toast } from "../lib.js";
import { icon } from "../icons.js";
import { openComposer } from "../trade-composer.js";

const SECTIONS = [
  ["pour-toi", "Pour toi", (trade) => trade.forMe],
  ["ouvertes", "Ouvertes à tous", (trade) => !trade.mine && !trade.forMe && trade.openOffer],
  ["les-tiennes", "Les tiennes", (trade) => trade.mine],
];

/** @param {any} ctx */
export async function render(ctx) {
  const [board, catalogue] = await Promise.all([api("/api/me/trades"), api("/api/catalogue")]);
  const items = new Map(catalogue.items.map((item) => [item.key, item]));
  const view = h("section", { class: "view trades" });
  let data = board;

  async function reload() {
    try {
      data = await api("/api/me/trades");
    } catch (error) {
      toast(error.message, "error");
    }
    draw();
    // Un échange conclu change le solde et les balls : l'en-tête suit.
    ctx.refreshMe().catch(() => {});
    ctx.refreshTradeBadge();
  }

  function draw() {
    const counts = SECTIONS.map(([, , test]) => data.trades.filter(test).length);
    view.replaceChildren(
      h(
        "div",
        { class: "view-head trades-head" },
        h("div", {}, h("h1", {}, "Échanges"), h(
          "p",
          { class: "muted" },
          `Rien ne bouge avant qu'une offre soit acceptée. Elles expirent au bout de ${fmt(data.expiryHours)} h.`
        )),
        data.canPropose
          ? h(
              "button",
              { class: "button primary big", onclick: () => openComposer(ctx, { sent: reload }).catch(fail) },
              icon("swap"),
              "Proposer un échange"
            )
          : h("p", { class: "notice" }, "Les offres se publient dans le salon Pokémon, qui n'est pas configuré.")
      ),
      ...SECTIONS.map(([id, title, test], index) =>
        h(
          "section",
          { class: "trades-section", id },
          h("h2", {}, title, h("span", { class: "count" }, fmt(counts[index]))),
          counts[index]
            ? h("div", { class: "trade-list" }, data.trades.filter(test).map(card))
            : h("p", { class: "muted" }, emptyText(id))
        )
      )
    );
  }

  function emptyText(id) {
    return {
      "pour-toi": "Aucune offre ne t'attend.",
      ouvertes: "Aucune offre ouverte à tous en ce moment.",
      "les-tiennes": "Tu n'as aucune offre en cours. Propose-en une, ou coche un Pokémon dans ta boîte.",
    }[id];
  }

  // Une offre : celui qui donne à gauche, ce qu'il demande à droite, les flèches entre
  // les deux, et ce que tu peux en faire dessous.
  function card(trade) {
    const actions = [];
    // Une offre à soi-même est à la fois la tienne et pour toi : elle s'accepte ou s'annule.
    // Une offre « à son choix » ne s'accepte pas telle quelle : on y répond par une proposition.
    if ((!trade.mine || trade.forMe) && trade.request.kind !== "open") {
      actions.push(h("button", { class: "button primary", onclick: () => accept(trade) }, icon("check"), "Accepter"));
    }
    if (trade.mine) {
      actions.push(h("button", { class: "button", onclick: () => close(trade, "cancel") }, "Annuler"));
    } else {
      actions.push(
        h(
          "button",
          { class: "button", onclick: () => openComposer(ctx, { counter: trade, sent: reload }).catch(fail) },
          trade.request.kind === "open" ? "Faire une proposition" : "Contre-offre"
        )
      );
      if (trade.forMe) {
        actions.push(h("button", { class: "button ghost", onclick: () => close(trade, "decline") }, "Refuser"));
      }
    }
    const to = trade.to ? trainer(trade.to) : h("span", { class: "trade-who muted" }, "Ouvert à tous");
    return h(
      "article",
      { class: "trade-card" },
      h(
        "div",
        { class: "trade-sides" },
        h("div", { class: "trade-side" }, trainer(trade.from), h("span", { class: "trade-verb" }, "donne"), side(trade.offer)),
        h("span", { class: "trade-arrows", "aria-hidden": "true" }, icon("swap")),
        h("div", { class: "trade-side" }, to, h("span", { class: "trade-verb" }, "contre"), side(trade.request))
      ),
      trade.evolutions.length
        ? h(
            "p",
            { class: "trade-note" },
            icon("evolve"),
            trade.evolutions
              .map((evolution) => {
                const from = ctx.species.get(evolution.fromId)?.name ?? "?";
                const into = ctx.species.get(evolution.toId)?.name ?? "?";
                return `${from} évoluera en ${into} chez son receveur.`;
              })
              .join(" ")
          )
        : null,
      h(
        "footer",
        { class: "trade-foot" },
        h("span", { class: "muted small" }, icon("hourglass"), ` Jusqu'au ${dateTimeFr(trade.expiresAt)} · #${trade.id}`),
        h("div", { class: "trade-actions" }, actions)
      )
    );
  }

  function trainer(who) {
    return h(
      "span",
      { class: "trade-who" },
      h("img", { class: "avatar", src: who.avatar ?? avatarUrl({ id: who.id, avatar: null }), alt: "", width: 24, height: 24 }),
      who.name ?? "Dresseur parti"
    );
  }

  // Un côté, dessiné : le Pokémon en grand, les points en chiffre, l'objet avec son image.
  function side(entry) {
    if (entry.kind === "pokemon") {
      const species = ctx.species.get(entry.speciesId);
      return h(
        "div",
        { class: "trade-thing" },
        h("img", {
          class: "trade-art",
          src: (entry.shiny ? species?.spriteShiny : species?.sprite) ?? "",
          alt: "",
          loading: "lazy",
        }),
        h(
          "span",
          { class: "trade-thing-name" },
          entry.pokemonId ? `#${entry.pokemonId} ` : "un ",
          pokemonName(species, entry.shiny, null, null, entry.form ? { name: entry.form } : null),
          entry.sex ? [" ", sexMark(entry.sex)] : null
        ),
        entry.pokemonId ? null : h("span", { class: "muted small" }, "au choix de son dresseur")
      );
    }
    if (entry.kind === "points") {
      return h(
        "div",
        { class: "trade-thing" },
        h("span", { class: "trade-points" }, fmt(entry.amount)),
        h("span", { class: "trade-thing-name" }, entry.amount ? "points" : "rien : un cadeau")
      );
    }
    if (entry.kind === "item") {
      const item = items.get(entry.key);
      return h(
        "div",
        { class: "trade-thing" },
        h("span", { class: "trade-item" }, item ? itemIcon(item) : null),
        h("span", { class: "trade-thing-name" }, `${entry.label ?? entry.key} ×${fmt(entry.quantity)}`)
      );
    }
    return h(
      "div",
      { class: "trade-thing" },
      h("span", { class: "trade-open", "aria-hidden": "true" }, "?"),
      h("span", { class: "trade-thing-name" }, "ce qu'on lui proposera")
    );
  }

  async function accept(trade, pokemonId = null) {
    try {
      const result = await api(`/api/me/trades/${trade.id}/accept`, {
        method: "POST",
        body: pokemonId ? { pokemonId } : {},
      });
      if (result.choose) return pick(trade, result.choose);
      toast(result.message, "success");
    } catch (error) {
      toast(error.message, "error");
    }
    await reload();
  }

  // L'offre demande une espèce sans désigner l'individu : tu choisis lequel part.
  function pick(trade, { speciesId, choices }) {
    const species = ctx.species.get(speciesId);
    let picked = false;
    const dialog = openDialog(
      h("h2", {}, `Quel ${species?.name ?? "Pokémon"} donnes-tu ?`),
      h("p", { class: "muted" }, "Les verrouillés et le dernier de l'espèce n'en font pas partie."),
      h(
        "div",
        { class: "trade-picker" },
        choices.map((choice) =>
          h(
            "button",
            {
              type: "button",
              class: "trade-pick",
              onclick: () => {
                picked = true;
                dialog.close();
                accept(trade, choice.pokemonId);
              },
            },
            h("img", { src: choice.shiny ? species?.iconShiny : species?.icon, alt: "" }),
            h("span", {}, `#${choice.pokemonId}`, choice.sex ? [" ", sexMark(choice.sex)] : null)
          )
        )
      )
    );
    // Fermée sans choisir : l'offre a pu changer entre-temps, la liste se relit.
    dialog.addEventListener("close", () => {
      if (!picked) reload();
    });
  }

  async function close(trade, kind) {
    try {
      const result = await api(`/api/me/trades/${trade.id}/${kind}`, { method: "POST", body: {} });
      toast(result.message, "success");
    } catch (error) {
      toast(error.message, "error");
    }
    await reload();
  }

  function fail(error) {
    toast(error.message, "error");
  }

  // Une offre reçue, acceptée ou retirée ailleurs (sur Discord, ou par l'autre dresseur)
  // apparaît sans recharger : le flux en direct prévient, la liste se relit.
  ctx.onLeave(ctx.onLive(() => reload()));

  draw();
  return view;
}
