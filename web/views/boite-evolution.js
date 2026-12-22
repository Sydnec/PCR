// La bande d'évolution de la fiche d'un Pokémon : l'objet ou Métamorph en
// renfort, la forme, le coût que l'API calcule comme Discord, puis la
// validation. Séparée de la fiche pour que chacune reste lisible.

import { icon } from "../icons.js";
import { api, fmt, h, richText, toast } from "../lib.js";

export function evolutionBar({ ctx, item, species, bar, confirmRow, done, relocked }) {
  // L'évolution : un objet s'il en faut ou s'il en aide un (Roche Royale,
  // Évolyte…, en cliquant sur son image), la forme (sur une lignée à
  // embranchement, en cliquant sur son sprite ; le hasard coûte le tarif
  // normal), puis son coût, que l'API calcule comme la commande. Un verrouillé
  // évolue aussi : la bande le rappelle, et la validation vaut confirmation.
  // Les coûts déjà lus sont gardés, par objet et par forme.
  let targetId = null;
  let helperKey = null;
  let helpers = [];
  const plans = new Map();
  let cost = null;
  let evolveOk = null;
  let itemRow = null;
  let choiceRow = null;
  let shownHelpers = "";
  let shownChoices = "";

  function open() {
    cost = h("p");
    itemRow = h("div", { class: "evolve-choice", hidden: true });
    choiceRow = h("div", { class: "evolve-choice", hidden: true });
    shownHelpers = "";
    shownChoices = "";
    const confirm = confirmRow("Faire évoluer", evolveNow);
    evolveOk = confirm.ok;
    bar.replaceChildren(itemRow, choiceRow, cost, confirm.row);
    showCost();
  }

  // Métamorph ne change pas le plan : il paie les sacrifices manquants du plan
  // sans objet, que l'API accompagne de sa proposition pour cet individu.
  // Sa clé reste connue même quand il ne sert plus (un exemplaire est arrivé).
  const planHelper = () => (helperKey && helperKey === dittoKey ? null : helperKey);
  const planKey = () => `${planHelper() ?? ""}|${targetId ?? ""}`;
  const helperOf = (key) => helpers.find((entry) => entry.key === key) ?? null;
  let ditto = null;
  let dittoKey = null;

  // Un bouton à image, pressé ou non : les objets comme les formes.
  function pictureButton(label, content, pressed, onclick) {
    return h(
      "button",
      {
        type: "button",
        class: "button",
        title: label,
        "aria-label": label,
        "aria-pressed": String(pressed),
        onclick,
      },
      content
    );
  }

  // Met la bande à jour. Les rangées ne se reconstruisent que si leur contenu
  // change : le bouton choisi garde le focus.
  function showCost() {
    const key = planKey();
    const plan = plans.get(key);
    if (!plan || plan.pending) {
      cost.textContent = "Calcul du coût…";
      evolveOk.disabled = true;
      // Déjà demandé : la réponse redessinera la bande.
      if (plan) return;
      plans.set(key, { pending: true });
      const query = new URLSearchParams();
      if (targetId) query.set("targetId", targetId);
      if (planHelper()) query.set("helper", planHelper());
      else query.set("pokemonId", String(item.id));
      const search = query.toString();
      api(`/api/species/${species.id}/evolution${search ? `?${search}` : ""}`)
        .then((data) => plans.set(key, { data }))
        .catch((error) =>
          plans.set(key, {
            error: error.message,
            helpers: error.details?.helpers ?? null,
          })
        )
        .then(() => cost.isConnected && planKey() === key && showCost());
      return;
    }
    helpers = plan.data?.helpers ?? plan.helpers ?? helpers;
    // La proposition de Métamorph ne vient qu'avec le plan sans objet.
    if (!planHelper()) {
      ditto = plan.data?.ditto ?? null;
      dittoKey = ditto?.key ?? dittoKey;
      if (!ditto && helperKey && helperKey === dittoKey) helperKey = null;
    }

    // Les objets que le dresseur a de quoi utiliser, tels que l'API les trie,
    // puis Métamorph quand il comble ce qui manque.
    const usable = helpers.filter((entry) => entry.usable);
    const helperIds = [...usable.map((entry) => entry.key), ditto?.key ?? ""].join(",");
    if (helperIds !== shownHelpers) {
      shownHelpers = helperIds;
      itemRow.replaceChildren(
        ...usable.map((entry) => {
          const into = entry.target ? ctx.species.get(entry.target)?.name : null;
          const label =
            `${entry.quantity > 1 ? `${entry.quantity}× ` : ""}${entry.label}` +
            (into ? ` : devient ${into}` : entry.choose ? " : choisis sa forme" : "") +
            ` (tu en as ${fmt(entry.held)})`;
          const button = pictureButton(
            label,
            entry.image
              ? h("img", { class: "evolve-sprite", src: entry.image, alt: "" })
              : entry.label,
            entry.key === helperKey,
            () => {
              helperKey = helperKey === entry.key ? null : entry.key;
              // Un objet à forme la donne ; l'Évolyte demande une forme.
              if (helperOf(helperKey)?.target) targetId = null;
              showCost();
            }
          );
          button.dataset.helper = entry.key;
          return button;
        }),
        ...(ditto ? [dittoButton(ditto)] : [])
      );
    }
    itemRow.hidden = !usable.length && !ditto;
    for (const button of itemRow.children) {
      button.setAttribute("aria-pressed", String(button.dataset.helper === (helperKey ?? "")));
    }

    // Les formes, quand il y a à choisir : le hasard en premier.
    const options = plan.data?.branching ? [null, ...plan.data.targets] : [];
    const choiceIds = options.map((id) => id ?? "hasard").join(",");
    if (choiceIds !== shownChoices) {
      shownChoices = choiceIds;
      choiceRow.replaceChildren(
        ...options.map((id) => {
          const target = id ? ctx.species.get(id) : null;
          const button = pictureButton(
            target ? `Choisir ${target.name}` : "Forme au hasard",
            target
              ? h("img", {
                  class: "evolve-sprite",
                  src: item.shiny ? target.iconShiny : target.icon,
                  alt: "",
                })
              : icon("question", { className: "evolve-sprite" }),
            (id ?? null) === targetId,
            () => {
              targetId = id ?? null;
              showCost();
            }
          );
          button.dataset.target = id ?? "";
          return button;
        })
      );
    }
    choiceRow.hidden = !options.length;
    for (const button of choiceRow.children) {
      button.setAttribute("aria-pressed", String(button.dataset.target === String(targetId ?? "")));
    }

    if (plan.error) {
      cost.replaceChildren(...richText(plan.error));
      evolveOk.disabled = true;
      return;
    }
    const data = plan.data;
    const into = data.target ? ctx.species.get(data.target)?.name : "une forme tirée au hasard";
    const others = data.sacrifices;
    const aide = helperOf(helperKey);
    if (ditto && helperKey === ditto.key) {
      cost.replaceChildren(
        `Devient ${into}. `,
        ...richText(ditto.text),
        `${item.locked ? " Il est verrouillé : il évoluera quand même." : ""} ` +
          (data.points > 0 ? `Coût : ${fmt(data.points)} pts.` : "Gratuit.")
      );
      evolveOk.disabled = false;
      return;
    }
    // Reçu en échange : l'API le dit, et la bande explique pourquoi c'est gratuit.
    cost.textContent =
      (item.locked ? "Il est verrouillé : il évoluera quand même. " : "") +
      `Devient ${into}. Il faut ${data.required} ${species.name}, shiny ou non : ` +
      `celui-ci évolue, ${others > 0 ? `${others} autre${others > 1 ? "s sont sacrifiés" : " est sacrifié"} (les normaux d'abord), ` : ""}` +
      `et un reste` +
      (aide
        ? `, et ${aide.quantity}× ${aide.label} ${aide.quantity > 1 ? "partent" : "part"}`
        : "") +
      (data.points > 0
        ? `. Coût : ${fmt(data.points)} pts.`
        : `. Gratuit${data.traded ? " : reçu en échange" : ""}.`);
    evolveOk.disabled = false;
  }

  function dittoButton(entry) {
    const species = ctx.species.get(entry.speciesId);
    const name = species?.name ?? "Métamorph";
    const button = pictureButton(
      `${entry.dittos}× ${name} en renfort (tu en as ${fmt(entry.held)})`,
      species ? h("img", { class: "evolve-sprite", src: species.icon, alt: "" }) : name,
      helperKey === entry.key,
      () => {
        helperKey = helperKey === entry.key ? null : entry.key;
        showCost();
      }
    );
    button.dataset.helper = entry.key;
    return button;
  }

  async function evolveNow() {
    try {
      // L'espèce attendue accompagne l'individu : un second envoi sur un
      // Pokémon qui vient d'évoluer est refusé au lieu de le refaire évoluer.
      const body = {
        pokemonId: item.id,
        speciesId: species.id,
        ...(targetId ? { targetId } : {}),
        ...(helperKey ? { helper: helperKey } : {}),
        ...(item.locked ? { confirmLocked: true } : {}),
      };
      const result = await api("/api/me/evolve", { method: "POST", body });
      toast(
        `#${item.id} a évolué en ${ctx.species.get(result.pokemon.speciesId)?.name ?? "?"} !`,
        "success"
      );
      // La mue (Munja) attend en tête de la page Capture : elle s'enfuit vite.
      if (result.shed) {
        toast(
          `Un ${ctx.species.get(result.shed.speciesId)?.name ?? "Pokémon"} sort de la mue ! Il t'attend sur la page Capture.`,
          "success"
        );
      }
      await done();
    } catch (error) {
      // Verrouillé depuis Discord après l'ouverture de la fiche : la bande le
      // dit, la boîte montre le bouclier, et une nouvelle validation fait
      // évoluer quand même.
      if (error.details?.locked && !item.locked) {
        relocked();
        toast(`#${item.id} est verrouillé : valide encore pour le faire évoluer quand même.`);
        return;
      }
      toast(error.message, "error");
    }
  }

  return { open, refresh: showCost };
}
