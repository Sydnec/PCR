// Le formulaire d'une offre d'échange : avec qui, ce que tu donnes, ce que tu demandes.
// Il s'ouvre depuis la page Échanges, depuis la Boîte (un Pokémon coché, ou sa fiche) et
// en contre-offre. Le site ne juge rien : l'API passe l'offre par le brouillon de Discord,
// qui contrôle chaque côté et répond par le refus déjà rédigé. Proposer ne débite rien ;
// seule l'acceptation déplace, d'un bloc.
import { api, fmt, h, normalize, openDialog, pokemonName, toast } from "./lib.js";
import { icon } from "./icons.js";

// Le nombre de Pokémon montrés d'un coup dans le choix de ce que tu donnes : une limite
// d'affichage, pas une règle de jeu.
const PICKER_SHOWN = 120;

const KINDS = {
  give: [
    ["pokemon", "Un Pokémon"],
    ["points", "Des points"],
    ["item", "Un objet"],
  ],
  get: [
    ["pokemon", "Un Pokémon"],
    ["points", "Des points"],
    ["item", "Un objet"],
    ["open", "À son choix"],
  ],
};

/**
 * @param {any} ctx
 * @param {object} [preset]
 * @param {number} [preset.givePokemonId] un individu de ta boîte à donner
 * @param {{ id: string, name: string | null }} [preset.to] le destinataire, fixé
 * @param {any} [preset.counter] l'offre contrée : ses côtés arrivent inversés
 * @param {() => void} [preset.sent] après l'envoi
 */
export async function openComposer(ctx, preset = {}) {
  const [pc, inventory, catalogue, trainers] = await Promise.all([
    api("/api/me/pc"),
    api("/api/users/me/inventory"),
    api("/api/catalogue"),
    preset.counter || preset.to ? null : api("/api/trainers"),
  ]);
  const counter = preset.counter ?? null;
  const me = ctx.me.user.id;
  const state = {
    to: counter ? counter.from.id : (preset.to?.id ?? ""),
    give: preset.givePokemonId
      ? { kind: "pokemon", pokemonId: preset.givePokemonId }
      : counter
        ? fromSide(counter.request)
        : { kind: "pokemon" },
    get: counter ? fromSide(counter.offer, true) : { kind: "points", amount: 0 },
  };

  const target = counter
    ? h(
        "p",
        { class: "muted" },
        `Contre-offre à ${counter.from.name ?? "ce dresseur"} : les côtés sont inversés, change ce que tu veux.`
      )
    : preset.to
      ? h("p", { class: "muted" }, `Avec ${preset.to.name ?? "ce dresseur"}`)
      : h(
          "label",
          { class: "field" },
          h("span", {}, "Avec qui"),
          h(
            "select",
            {
              id: "trade-to",
              onchange: (event) => {
                state.to = event.target.value;
                // « À son choix » ne vaut que pour une offre ouverte à tous.
                if (state.to && state.get.kind === "open") state.get = { kind: "points", amount: 0 };
                draw();
              },
            },
            h("option", { value: "", selected: !state.to }, "Ouvert à tous"),
            trainers.trainers
              .filter((trainer) => trainer.id !== me)
              .map((trainer) =>
                h("option", { value: trainer.id, selected: trainer.id === state.to }, trainer.name ?? trainer.id)
              )
          )
        );

  const give = h("div", { class: "trade-form-side" });
  const get = h("div", { class: "trade-form-side" });
  const send = h("button", { class: "button primary big", onclick: () => submit() }, icon("swap"), "Proposer");
  const dialog = openDialog(
    h(
      "div",
      { class: "trade-form" },
      h("h2", {}, counter ? "Contre-offre" : "Proposer un échange"),
      target,
      give,
      get,
      h("p", { class: "muted small" }, "Rien ne bouge avant que l'offre soit acceptée. Elle se publie aussi dans le salon Pokémon."),
      send
    )
  );
  dialog.classList.add("dialog-wide");
  draw();

  function draw() {
    give.replaceChildren(...sideEditor("give", "Tu donnes"));
    get.replaceChildren(...sideEditor("get", "Tu demandes"));
  }

  function sideEditor(which, title) {
    const side = state[which];
    const kinds = KINDS[which].filter(([kind]) => kind !== "open" || !state.to);
    return [
      h("h3", {}, title),
      h(
        "div",
        { class: "segmented", role: "tablist" },
        kinds.map(([kind, label]) =>
          h(
            "button",
            {
              type: "button",
              class: side.kind === kind ? "active" : "",
              "aria-pressed": String(side.kind === kind),
              onclick: () => {
                state[which] = kind === "points" ? { kind, amount: 0 } : { kind };
                draw();
              },
            },
            label
          )
        )
      ),
      editor(which, side),
    ];
  }

  function editor(which, side) {
    if (side.kind === "points") {
      return h(
        "label",
        { class: "field" },
        h("span", {}, "Points"),
        h("input", {
          id: `trade-${which}-points`,
          type: "number",
          min: 0,
          step: 1,
          value: side.amount ?? 0,
          oninput: (event) => (side.amount = Number(event.target.value)),
        })
      );
    }
    if (side.kind === "item") {
      // Ce que tu donnes vient de ton sac ; ce que tu demandes, du catalogue.
      const list =
        which === "give"
          ? inventory.items.map((item) => ({ ...item, note: `×${fmt(item.count)}` }))
          : catalogue.items;
      if (!side.key && list[0]) side.key = list[0].key;
      return h(
        "div",
        { class: "field-row" },
        h(
          "select",
          { id: `trade-${which}-item`, onchange: (event) => (side.key = event.target.value) },
          list.map((item) =>
            h("option", { value: item.key, selected: item.key === side.key }, `${item.label}${item.note ? ` (${item.note})` : ""}`)
          )
        ),
        h("input", {
          id: `trade-${which}-quantity`,
          type: "number",
          min: 1,
          value: side.quantity ?? 1,
          "aria-label": "Quantité",
          oninput: (event) => (side.quantity = Number(event.target.value)),
        })
      );
    }
    if (side.kind === "open") {
      return h("p", { class: "muted" }, "Chacun te fera sa proposition en contre-offre.");
    }
    return which === "give" ? ownPicker(side) : speciesPicker(side);
  }

  // Un de tes Pokémon : les verrouillés ne partent pas, ils n'apparaissent pas.
  function ownPicker(side) {
    const search = h("input", { type: "search", placeholder: "Chercher dans ta boîte…", id: "trade-give-search" });
    const grid = h("div", { class: "trade-picker" });
    const fill = () => {
      const needle = normalize(search.value);
      const mons = pc.pokemon.filter((mon) => {
        if (mon.locked) return false;
        const species = ctx.species.get(mon.speciesId);
        return !needle || normalize(`${species?.name ?? ""} ${mon.nickname ?? ""} #${mon.id}`).includes(needle);
      });
      // Une boîte pleine ferait des milliers de boutons : la recherche affine au-delà.
      grid.replaceChildren(
        ...mons.slice(0, PICKER_SHOWN).map((mon) => {
          const species = ctx.species.get(mon.speciesId);
          return h(
            "button",
            {
              type: "button",
              class: `trade-pick${side.pokemonId === mon.id ? " picked" : ""}`,
              title: `${species?.name ?? "?"} #${mon.id}${mon.last ? " · dernier de son espèce" : ""}`,
              "aria-pressed": String(side.pokemonId === mon.id),
              onclick: () => {
                side.pokemonId = mon.id;
                fill();
              },
            },
            h("img", { src: mon.shiny ? species?.iconShiny : species?.icon, alt: "", loading: "lazy" }),
            h("span", {}, `#${mon.id}`)
          );
        })
      );
    };
    search.addEventListener("input", fill);
    fill();
    return h("div", { class: "trade-picker-wrap" }, search, grid);
  }

  // Une espèce à recevoir : le destinataire choisira lequel il donne.
  function speciesPicker(side) {
    const list = h("datalist", { id: "trade-species-list" });
    for (const species of ctx.species.values()) list.append(h("option", { value: species.name }));
    const current = side.speciesId ? ctx.species.get(side.speciesId) : null;
    const preview = h("span", { class: "trade-species-preview" });
    const show = (species) =>
      preview.replaceChildren(...(species ? [h("img", { src: species.icon, alt: "" }), pokemonName(species)] : []));
    show(current);
    return h(
      "div",
      { class: "field-row" },
      h("input", {
        id: "trade-get-species",
        type: "search",
        list: "trade-species-list",
        placeholder: "Nom de l'espèce",
        value: current?.name ?? "",
        oninput: (event) => {
          const needle = normalize(event.target.value);
          const species = [...ctx.species.values()].find((entry) => normalize(entry.name) === needle);
          side.speciesId = species?.id;
          show(species);
        },
      }),
      list,
      preview
    );
  }

  async function submit() {
    // Un côté Pokémon sans individu (à donner) ou sans espèce (à recevoir) : on le dit avant
    // l'envoi, l'API le refuserait de toute façon.
    if (state.give.kind === "pokemon" && !state.give.pokemonId) {
      return toast("Choisis le Pokémon que tu donnes.", "error");
    }
    if (state.get.kind === "pokemon" && !state.get.speciesId) {
      return toast("Choisis l'espèce que tu demandes, dans la liste.", "error");
    }
    send.disabled = true;
    try {
      await api("/api/me/trades", {
        method: "POST",
        body: { to: state.to || null, give: state.give, get: state.get, counterOf: counter?.id ?? null },
      });
      toast(state.to ? "Offre envoyée : elle attend sa réponse." : "Offre publiée, ouverte à tous.", "success");
      dialog.close();
      preset.sent?.();
    } catch (error) {
      toast(error.message, "error");
      send.disabled = false;
    }
  }
}

// Un côté d'une offre relue, repris dans le formulaire. `theirs` : c'est ce qu'il donnait,
// que tu demandes maintenant, individu compris ; ce que tu donnais à son choix reste à choisir.
function fromSide(side, theirs = false) {
  if (side.kind === "pokemon") {
    return theirs
      ? { kind: "pokemon", speciesId: side.speciesId, pokemonId: side.pokemonId }
      : { kind: "pokemon" };
  }
  if (side.kind === "points") return { kind: "points", amount: side.amount };
  if (side.kind === "item") return { kind: "item", key: side.key, quantity: side.quantity };
  return { kind: "pokemon" };
}

