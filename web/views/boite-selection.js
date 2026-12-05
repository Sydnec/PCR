// La barre des actions groupées de la Boîte : ce qu'on fait d'un coup aux Pokémon
// cochés, toutes boîtes confondues. Elle colle au bas de l'écran pendant qu'on coche,
// pour que le compte et les boutons restent sous le pouce.
//
// Chaque action passe par la route que Discord et la fiche utilisent déjà :
// `move-many` (ranger), `lock-many` (verrou), `sell-many` (revente, un individu à la
// fois par le chemin de la revente : un refus n'arrête pas les autres). Aucune règle
// ici : l'estimation de la revente se lit dans les prix de l'API, et le serveur reste
// seul juge de ce qui part.
import { api, fmt, h, toast } from "../lib.js";
import { icon } from "../icons.js";

// Au-delà, les raisons d'un lot gardé se résument : la première dit déjà l'essentiel.
const REASONS_SHOWN = 3;

const plural = (count, word) => `${fmt(count)} ${word}${count > 1 ? "s" : ""}`;

/**
 * @param {object} options
 * @param {any} options.ctx
 * @param {any} options.pc la boîte relue
 * @param {Set<number>} options.selected
 * @param {number} options.box la boîte ouverte
 * @param {number | null} options.target la boîte où ranger, `null` : celle qui est ouverte
 * @param {string | null} options.confirming l'action qui attend sa confirmation
 * @param {(changes: object) => void} options.set change l'état de la Boîte et redessine
 * @param {(pc?: any) => Promise<void> | void} options.done relit la Boîte après une action
 * @param {(pokemon: any) => void} [options.trade] propose le Pokémon coché en échange
 */
export function selectionTray({ ctx, pc, selected, box, target, confirming, set, done, trade }) {
  const chosen = pc.pokemon.filter((mon) => selected.has(mon.id));
  const count = chosen.length;
  const inBox = pc.pokemon.filter((mon) => Math.floor(mon.pos / pc.slotsPerBox) === box);
  const locked = chosen.filter((mon) => mon.locked).length;

  // Ce que rapporterait la revente : le prix affiché sur la fiche, pour ceux qui
  // peuvent partir. Un verrouillé ou le dernier de son espèce reste, comme sur Discord ;
  // cocher tous les exemplaires d'une espèce en laisse donc un, le moins précieux d'abord
  // vendu, le dernier gardé.
  const owned = new Map();
  for (const mon of pc.pokemon) owned.set(mon.speciesId, (owned.get(mon.speciesId) ?? 0) + 1);
  const leaving = new Map();
  const sellable = chosen.filter((mon) => {
    if (mon.locked || mon.last) return false;
    const gone = leaving.get(mon.speciesId) ?? 0;
    if (gone + 1 >= owned.get(mon.speciesId)) return false;
    leaving.set(mon.speciesId, gone + 1);
    return true;
  });
  const estimate = sellable.reduce((sum, mon) => {
    const species = ctx.species.get(mon.speciesId);
    return sum + ((mon.shiny ? species?.sellValueShiny : species?.sellValue) ?? 0);
  }, 0);

  const head = h(
    "div",
    { class: "tray-head" },
    h(
      "p",
      { class: "tray-count" },
      count
        ? h("span", {}, h("strong", {}, fmt(count)), ` sélectionné${count > 1 ? "s" : ""}`)
        : "Touche les Pokémon à cocher, dans une ou plusieurs boîtes."
    ),
    h(
      "div",
      { class: "tray-quick" },
      h(
        "button",
        {
          class: "button small ghost",
          disabled: !inBox.length || inBox.every((mon) => selected.has(mon.id)),
          onclick: () => {
            for (const mon of inBox) selected.add(mon.id);
            set({ confirming: null });
          },
        },
        "Toute la boîte"
      ),
      h(
        "button",
        {
          class: "button small ghost",
          disabled: !count,
          onclick: () => {
            selected.clear();
            set({ confirming: null });
          },
        },
        "Vider"
      ),
      h(
        "button",
        {
          class: "button small ghost icon-only",
          title: "Terminer la sélection",
          "aria-label": "Terminer la sélection",
          onclick: () => set({ selecting: false, confirming: null }),
        },
        icon("cross")
      )
    )
  );

  if (confirming === "sell") return tray(head, sellConfirm());

  const destination = target ?? box;
  const actions = h(
    "div",
    { class: "tray-actions" },
    h(
      "div",
      { class: "tray-group" },
      h(
        "select",
        {
          "aria-label": "Boîte où ranger",
          onchange: (event) => set({ target: Number(event.target.value) }),
        },
        pc.boxes.map((entry) =>
          h("option", { value: entry.box, selected: entry.box === destination }, entry.name)
        )
      ),
      h(
        "button",
        { class: "button primary", disabled: !count, onclick: () => arrange(destination) },
        icon("move"),
        "Ranger"
      )
    ),
    h(
      "div",
      { class: "tray-group" },
      h(
        "button",
        { class: "button", disabled: count === locked, onclick: () => lock(true) },
        icon("shield"),
        "Verrouiller"
      ),
      h(
        "button",
        { class: "button", disabled: !locked, onclick: () => lock(false) },
        "Déverrouiller"
      )
    ),
    h(
      "div",
      { class: "tray-group" },
      trade
        ? h(
            "button",
            {
              class: "button",
              disabled: count !== 1 || chosen[0].locked,
              title:
                count === 1 ? "Proposer ce Pokémon en échange" : "Un échange porte sur un seul Pokémon",
              onclick: () => trade(chosen[0]),
            },
            icon("swap"),
            "Échanger"
          )
        : null,
      h(
        "button",
        {
          class: "button danger-outline",
          disabled: !sellable.length,
          onclick: () => set({ confirming: "sell" }),
        },
        icon("tag"),
        sellable.length ? `Revendre · ${fmt(estimate)} pts` : "Revendre"
      )
    )
  );
  return tray(head, actions);

  function tray(...content) {
    return h("div", { class: "tray", role: "region", "aria-label": "Actions groupées" }, content);
  }

  function sellConfirm() {
    const kept = count - sellable.length;
    return h(
      "div",
      { class: "tray-confirm" },
      h(
        "p",
        {},
        "Revendre ",
        h("strong", {}, plural(sellable.length, "Pokémon")),
        " pour ",
        h("strong", {}, `${fmt(estimate)} pts`),
        " ? Ils ne reviendront pas.",
        kept
          ? h(
              "span",
              { class: "muted" },
              ` ${plural(kept, "autre")} reste${kept > 1 ? "nt" : ""} : verrouillé${kept > 1 ? "s" : ""} ou dernier de son espèce.`
            )
          : null
      ),
      h(
        "div",
        { class: "tray-group" },
        h("button", { class: "button", onclick: () => set({ confirming: null }) }, "Annuler"),
        h("button", { class: "button danger", onclick: () => sell() }, "Revendre")
      )
    );
  }

  // Les cochés partent dans la boîte choisie, puis dans les suivantes s'il le faut
  // (archivées exceptées) : c'est l'API qui place et qui refuse faute de place.
  async function arrange(to) {
    const name = pc.boxes[to]?.name ?? "";
    try {
      const result = await api("/api/me/pc/move-many", {
        method: "POST",
        body: { pokemonIds: [...selected], box: to },
      });
      toast(
        result.moved
          ? `${plural(result.moved, "Pokémon")} rangé${result.moved > 1 ? "s" : ""} à partir de ${name}.` +
              (result.skipped
                ? ` ${fmt(result.skipped)} avai${result.skipped > 1 ? "en" : ""}t bougé entre-temps : ` +
                  "recharge ta boîte."
                : "")
          : `Rien n'a bougé : ils sont déjà rangés à partir de ${name}.`,
        "success"
      );
      selected.clear();
      set({ selecting: false, target: null, box: to, pc: result, confirming: null });
    } catch (error) {
      toast(error.message, "error");
      await done();
    }
  }

  async function lock(locked) {
    const ids = chosen.filter((mon) => mon.locked !== locked).map((mon) => mon.id);
    try {
      const result = await api("/api/me/pokemon/lock-many", {
        method: "POST",
        body: { pokemonIds: ids, locked },
      });
      toast(
        `${plural(result.changed, "Pokémon")} ${locked ? "verrouillé" : "déverrouillé"}${
          result.changed > 1 ? "s" : ""
        }.` + (result.skipped ? ` ${fmt(result.skipped)} n'étai${result.skipped > 1 ? "en" : ""}t plus à toi.` : ""),
        "success"
      );
    } catch (error) {
      toast(error.message, "error");
    }
    await done();
  }

  async function sell() {
    try {
      const result = await api("/api/me/sell-many", {
        method: "POST",
        body: { pokemonIds: sellable.map((mon) => mon.id) },
      });
      const refused = result.refused ?? [];
      const sold = result.sold?.length ?? 0;
      if (sold) {
        toast(`${plural(sold, "Pokémon")} revendu${sold > 1 ? "s" : ""} pour ${fmt(result.points)} pts.`, "success");
      }
      // Chaque Pokémon se revend à part (c'est la revente de Discord, une à une) : ceux qui
      // restent se disent un par un, avec leur raison, pour qu'aucun ne disparaisse sans bruit.
      if (refused.length) {
        const reasons = refused
          .slice(0, REASONS_SHOWN)
          .map((entry) => `#${entry.id} : ${entry.reason}`)
          .join("\n");
        const more = refused.length > REASONS_SHOWN ? `\n… et ${fmt(refused.length - REASONS_SHOWN)} de plus.` : "";
        toast(`${plural(refused.length, "Pokémon")} gardé${refused.length > 1 ? "s" : ""} :\n${reasons}${more}`, "error");
      }
      if (result.failed) toast("La revente s'est arrêtée en route : les suivants sont restés, réessaie.", "error");
      for (const mon of sellable) selected.delete(mon.id);
      // La revente change le solde : l'en-tête le relit.
      ctx.refreshMe().catch(() => {});
    } catch (error) {
      toast(error.message, "error");
    }
    set({ confirming: null });
    await done();
  }
}
