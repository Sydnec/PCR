// La fiche d'un Pokémon de la Boîte : sa provenance, sa place, sa lignée et sa valeur, et
// ce qu'on en fait (surnom, verrou, vitrine, déplacement, revente, évolution, échange).
// Chaque action passe par la route que Discord utilise aussi ; la Boîte relit ensuite.
import { icon } from "../icons.js";
import { lineageView, loadLineage } from "../lineage.js";
import { openComposer } from "../trade-composer.js";
import { evolutionBar } from "./boite-evolution.js";
import {
  api,
  dateFr,
  dexNumber,
  fmt,
  h,
  itemIcon,
  openDialog,
  pokemonName,
  speciesChips,
  toast,
} from "../lib.js";

const ORIGINS = {
  capture: "Capturé",
  safari: "Capturé au parc safari",
  echange: "Reçu en échange",
  oeuf: "Éclos d'un œuf",
  evolution: "Obtenu par évolution",
  migration: "Arrivé avant le suivi des balls",
};

// ---------------------- La fiche ----------------------

// `pos` : sa case, quand la fiche s'ouvre depuis le PC.
/** @param {import("../types/api").Individual & { pos?: number }} item */
export function openPokemon(ctx, item, pc, { reload, startMove }) {
  const species = ctx.species.get(item.speciesId);
  if (!species) return;
  const ball = item.ball ? ctx.balls.get(item.ball) : null;
  const done = async () => {
    dialog.close();
    await Promise.all([ctx.refreshMe().catch(() => {}), reload()]);
  };

  const title = h("h2", {}, pokemonName(species, item.shiny, item.sex, item.nickname, item.form));
  const subtitle = () =>
    [
      `#${item.id}`,
      dexNumber(species),
      item.nickname ? `${species.name}${item.form ? ` ${item.form.name}` : ""}` : null,
    ]
      .filter(Boolean)
      .join(" · ");
  const subtitleLine = h("p", { class: "muted" }, subtitle());

  const box = Math.floor(item.pos / pc.slotsPerBox);
  const value = item.shiny ? species.sellValueShiny : species.sellValue;
  const facts = h(
    "dl",
    { class: "facts" },
    h("dt", {}, "Rangé"),
    h(
      "dd",
      {},
      `${pc.boxes[box].name}${pc.boxes[box].archived ? " (archivée)" : ""}, case ${(item.pos % pc.slotsPerBox) + 1}`
    ),
    h("dt", {}, "Provenance"),
    h(
      "dd",
      {},
      ball ? [itemIcon(ball), " ", ball.label, " · "] : null,
      ORIGINS[item.origin] ?? item.origin
    ),
    h("dt", {}, "Arrivé le"),
    h("dd", {}, dateFr(item.obtainedAt)),
    h("dt", {}, "Fertilité"),
    h("dd", {}, item.fertile ? "Fertile" : "Stérile (a déjà pondu)"),
    h("dt", {}, "Capture"),
    h("dd", {}, `Taux ${species.catchRate} / 255`),
    h("dt", {}, "Revente"),
    h("dd", {}, value ? `${fmt(value)} pts` : "Ne se revend pas")
  );

  // La lignée arrive après la fiche : elle demande une lecture de plus, et la
  // fiche est lisible sans elle.
  const lineage = h("div", { class: "lineage-slot" });
  loadLineage(species.id)
    .then(({ lineage: links, forms }) =>
      lineage.replaceWith(
        lineageView(ctx, links, {
          currentId: species.id,
          shiny: item.shiny,
          forms,
        })
      )
    )
    .catch(() => lineage.remove());

  // Tout ce qu'on fait d'un Pokémon tient dans le haut de sa fiche : son surnom,
  // un champ sans bouton, puis le verrou et des boutons à icône. La revente et
  // l'évolution, qui ne se rattrapent pas, se confirment dans une bande qui
  // s'ouvre dessous et dit ce qu'elles coûtent.
  const targets = species.evolvesInto.map((id) => ctx.species.get(id)).filter(Boolean);
  const actions = pokemonActions(ctx, item, species, targets, {
    renamed: () => {
      title.replaceChildren(pokemonName(species, item.shiny, item.sex, item.nickname, item.form));
      subtitleLine.textContent = subtitle();
      reload();
    },
    relocked: reload,
    move: () => {
      dialog.close();
      startMove(item);
    },
    done,
    pc,
    value,
  });

  const dialog = openDialog(
    h(
      "div",
      { class: "dialog-head" },
      h("img", {
        class: "artwork",
        src: item.form?.sprite ?? (item.shiny ? species.spriteShiny : species.sprite),
        alt: "",
      }),
      title,
      subtitleLine,
      speciesChips(ctx, species),
      actions
    ),
    facts,
    lineage
  );
}

// Un bouton réduit à son icône : son nom passe par `title` et `aria-label`.
function iconButton(name, label, onclick, { kind = "" } = {}) {
  return h(
    "button",
    {
      type: "button",
      class: `button icon-button${kind ? ` ${kind}` : ""}`,
      title: label,
      "aria-label": label,
      onclick,
    },
    icon(name)
  );
}

// Nomme un bouton à icône après coup : son état a changé.
function relabel(button, label) {
  button.title = label;
  button.setAttribute("aria-label", label);
}

// La barre d'actions d'une fiche, et ce qu'elle ouvre. Verrou, revente et
// évolution passent par les mêmes routes que /pk verrou, /pk revendre et
// /pk evolution avec un `#id`, et le surnom comme /pk renommer.
/** @param {import("../types/api").Individual} item */
function pokemonActions(ctx, item, species, targets, { renamed, relocked, move, done, pc, value }) {
  // Le surnom s'enregistre en sortant du champ, ou sur Entrée ; Échap rend la
  // valeur d'avant, et une seconde fois ferme la fiche. Vide, le Pokémon
  // reprend le nom de son espèce. Changer de fenêtre n'est pas sortir du champ.
  const nickname = h("input", {
    class: "pokemon-nickname",
    type: "text",
    value: item.nickname ?? "",
    placeholder: `Surnom (${species.name})`,
    maxlength: pc.nicknameLength,
    "aria-label": "Surnom",
    onkeydown: (event) => {
      if (event.key === "Enter" && !event.isComposing) nickname.blur();
      if (event.key === "Escape" && nickname.value !== (item.nickname ?? "")) {
        event.preventDefault();
        nickname.value = item.nickname ?? "";
      }
    },
    onblur: async () => {
      if (!document.hasFocus()) return;
      const sent = nickname.value;
      if (sent.trim() === (item.nickname ?? "")) return;
      try {
        const result = await api(`/api/me/pokemon/${item.id}/nickname`, {
          method: "POST",
          body: { nickname: sent },
        });
        item.nickname = result.nickname;
        // Le serveur a pu rogner le surnom ; une saisie reprise entre-temps
        // reste à son auteur.
        if (nickname.value === sent) nickname.value = result.nickname ?? "";
        toast(
          result.nickname ? `Il s'appelle désormais **${result.nickname}**.` : "Surnom retiré.",
          "success"
        );
        renamed();
      } catch (error) {
        // La saisie reste dans le champ : on la corrige plutôt que la retaper.
        toast(error.message, "error");
      }
    },
  });

  // Le verrou, un interrupteur, comme /pk verrou : verrouillé, il ne part
  // jamais, mais peut encore évoluer, après confirmation, et pondre.
  const lock = h("input", {
    type: "checkbox",
    class: "switch",
    role: "switch",
    checked: item.locked,
    "aria-label": "Verrouillé",
    onchange: async () => {
      lock.disabled = true;
      try {
        const result = await api(`/api/me/pokemon/${item.id}/lock`, {
          method: "POST",
          body: { locked: lock.checked },
        });
        item.locked = result.locked;
        toast(
          result.locked ? `#${item.id} est verrouillé.` : `#${item.id} est déverrouillé.`,
          "success"
        );
        relocked();
      } catch (error) {
        toast(error.message, "error");
      }
      lock.checked = item.locked;
      lock.disabled = false;
      update();
    },
  });
  const lockToggle = h("label", { class: "lock-toggle" }, icon("shield"), lock);

  // La vitrine : l'étoile l'y expose ou l'en retire, comme /pk vitrine. C'est
  // l'API qui dit s'il reste une place.
  const star = iconButton("star", "", async () => {
    star.disabled = true;
    try {
      await api("/api/me/showcase", {
        method: "POST",
        body: { pokemonId: item.id, shown: !item.showcased },
      });
      item.showcased = !item.showcased;
      toast(
        item.showcased
          ? `#${item.id} est exposé dans ta vitrine.`
          : `#${item.id} quitte ta vitrine.`,
        "success"
      );
      relocked();
    } catch (error) {
      toast(error.message, "error");
    }
    star.disabled = false;
    update();
  });

  const sell = value ? iconButton("tag", "", () => toggle("sell")) : null;
  const evolve = targets.length ? iconButton("evolve", "", () => toggle("evolve")) : null;
  // Proposer cet individu, comme le bouton Échanger de la fiche Discord.
  const trade = iconButton("swap", "", () => openComposer(ctx, { givePokemonId: item.id }));
  const notes = h("div", { class: "pokemon-notes" });
  const bar = h("div", { class: "confirm pokemon-confirm", hidden: true });
  let open = null;

  // Ce que l'état du Pokémon permet : le dernier de son espèce ne part ni
  // n'évolue, un verrouillé ne se revend pas. La bulle d'un bouton grisé dit
  // pourquoi, et la note sous la barre aussi, pour qui n'a pas de souris.
  function update() {
    star.setAttribute("aria-pressed", String(Boolean(item.showcased)));
    relabel(star, item.showcased ? "Retirer de la vitrine" : "Exposer dans la vitrine");
    lockToggle.title = item.locked
      ? "Verrouillé : il ne part jamais, ni revente, ni échange, ni sacrifice"
      : "Verrouiller : le protéger de la revente, des échanges et des sacrifices";
    const last = `c'est ton dernier ${species.name}`;
    if (sell) {
      sell.disabled = item.last || item.locked;
      relabel(
        sell,
        item.last
          ? `Revendre : impossible, ${last}`
          : item.locked
            ? "Revendre : impossible, il est verrouillé"
            : `Revendre · ${fmt(value)} pts`
      );
    }
    trade.disabled = item.locked;
    relabel(trade, item.locked ? "Échanger : impossible, il est verrouillé" : "Échanger");
    if (evolve) {
      evolve.disabled = item.last;
      relabel(evolve, item.last ? `Faire évoluer : impossible, ${last}` : "Faire évoluer");
    }
    notes.replaceChildren(
      item.last
        ? h(
            "p",
            { class: "notice" },
            icon("pin"),
            ` C'est ton dernier ${species.name}, shiny ou non : il garde ton entrée du Pokédex, donc il ne peut ni partir ni évoluer.`
          )
        : item.locked
          ? h(
              "p",
              { class: "notice" },
              icon("shield"),
              " Verrouillé : il ne sera ni revendu, ni échangé, ni sacrifié."
            )
          : ""
    );
    if ((open === "sell" && sell.disabled) || (open === "evolve" && evolve.disabled)) close();
    else if (open === "evolve") evolution.refresh();
  }

  function close() {
    open = null;
    bar.hidden = true;
    bar.replaceChildren();
    for (const button of [sell, evolve]) button?.setAttribute("aria-expanded", "false");
  }

  function toggle(kind) {
    if (open === kind) return close();
    open = kind;
    sell?.setAttribute("aria-expanded", String(kind === "sell"));
    evolve?.setAttribute("aria-expanded", String(kind === "evolve"));
    if (kind === "sell") sellBar();
    else evolution.open();
    bar.hidden = false;
  }

  // Valider et annuler, en icônes eux aussi. La validation est grisée le temps
  // de l'appel, et le redevient quoi qu'il arrive.
  function confirmRow(label, run, { kind = "primary" } = {}) {
    const ok = iconButton(
      "check",
      label,
      async () => {
        ok.disabled = true;
        try {
          await run();
        } finally {
          ok.disabled = false;
        }
      },
      { kind }
    );
    return {
      ok,
      row: h("div", { class: "confirm-actions" }, ok, iconButton("cross", "Annuler", close)),
    };
  }

  function sellBar() {
    const { row } = confirmRow(
      `Revendre pour ${fmt(value)} pts`,
      async () => {
        try {
          const result = await api("/api/me/sell", {
            method: "POST",
            body: { pokemonId: item.id },
          });
          toast(`#${item.id} revendu pour ${fmt(result.points)} pts.`, "success");
          await done();
        } catch (error) {
          toast(error.message, "error");
        }
      },
      { kind: "danger" }
    );
    bar.replaceChildren(
      h(
        "p",
        {},
        "Revendre ",
        h("strong", {}, `#${item.id}`),
        " pour ",
        h("strong", {}, `${fmt(value)} pts`),
        " ? Il ne reviendra pas."
      ),
      row
    );
  }

  const evolution = evolutionBar({
    ctx,
    item,
    species,
    bar,
    confirmRow,
    done,
    // Verrouillé depuis Discord après l'ouverture de la fiche : la boîte montre
    // le bouclier, et une nouvelle validation fait évoluer quand même.
    relocked() {
      item.locked = true;
      lock.checked = true;
      update();
      relocked();
    },
  });

  update();
  return h(
    "div",
    { class: "pokemon-actions" },
    h(
      "div",
      { class: "pokemon-toolbar" },
      nickname,
      lockToggle,
      star,
      iconButton("move", "Déplacer", move),
      sell,
      evolve,
      trade
    ),
    notes,
    bar
  );
}
