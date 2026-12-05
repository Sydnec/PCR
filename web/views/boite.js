// La boîte PC : des boîtes de cases où chacun range ses Pokémon comme il
// l'entend, comme dans les jeux. Une case ne montre que le sprite ; un clic
// ouvre la fiche, d'où le Pokémon se renomme, se déplace, se revend ou évolue —
// ces deux derniers comme /pk revendre et /pk evolution avec un `#id`.
//
// Le rangement (places, noms des boîtes) n'existe que sur le site et ne change
// rien au jeu ; le surnom se donne aussi sur Discord, avec /pk renommer. On déplace en glissant un Pokémon sur une case, ou, au
// doigt, avec « Déplacer » dans sa fiche puis un clic sur la case voulue. C'est
// l'API qui range : la page redessine la boîte qu'elle lui renvoie.
//
// La recherche et les filtres portent sur toutes les boîtes : ce qui ne répond pas
// s'estompe, et chaque boîte dit combien elle en a. En mode sélection, on coche des
// Pokémon (ou tous les résultats) pour les ranger d'un coup dans une boîte, qui
// déborde dans les suivantes ; une boîte entière change aussi de rang, nom compris.
import { filterBar, speciesFilters } from "../filters.js";
import { icon } from "../icons.js";
import { lineageView, loadLineage } from "../lineage.js";
import {
  api,
  dateFr,
  dexNumber,
  fmt,
  h,
  itemIcon,
  normalize,
  openDialog,
  pokemonName,
  richText,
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

// Survoler une flèche en glissant un Pokémon change de boîte, au rythme d'une
// boîte par intervalle : le temps de voir où l'on arrive.
const FLIP_DELAY_MS = 600;

export async function render(ctx) {
  // La boîte ouverte vit dans l'adresse (?box=2), pour qu'un rechargement y
  // revienne ; le Pokédex y ajoute une espèce à mettre en évidence (?species=25).
  const params = new URLSearchParams(location.search);
  let highlight = Number(params.get("species")) || null;
  let pc = await api("/api/me/pc");
  const filters = filterBar({
    filters: [
      ...speciesFilters(ctx),
      {
        key: "shiny",
        all: "Shiny ou non",
        options: [
          ["oui", "Shiny"],
          ["non", "Normaux"],
        ],
        test: ({ mon }, value) => (value === "oui") === mon.shiny,
      },
      {
        key: "sexe",
        all: "Tous les sexes",
        options: [
          ["M", "Mâles"],
          ["F", "Femelles"],
          ["none", "Asexués"],
        ],
        test: ({ mon }, value) => (value === "none" ? !mon.sex : mon.sex === value),
      },
      {
        key: "etat",
        all: "Tous les états",
        options: [
          ["verrouille", "Verrouillés"],
          ["libre", "Non verrouillés"],
          ["fertile", "Fertiles"],
          ["sterile", "Stériles"],
          ["vitrine", "En vitrine"],
        ],
        test: ({ mon }, value) =>
          ({
            verrouille: mon.locked,
            libre: !mon.locked,
            fertile: mon.fertile,
            sterile: !mon.fertile,
            vitrine: mon.showcased,
          })[value],
      },
    ],
    // Le nom de l'espèce, la forme (« zarbi b »), le surnom, le numéro du Pokédex ou
    // celui de l'individu (« #42 ») tels quels.
    search: ({ species, mon }, needle) =>
      normalize(`${species.name}${mon.form ? ` ${mon.form.name}` : ""}`).includes(needle) ||
      (Boolean(mon.nickname) && normalize(mon.nickname).includes(needle)) ||
      needle === String(species.id) ||
      needle === `#${mon.id}`,
    // La colonne est étroite : le texte d'aide se contente d'un mot.
    placeholder: "Chercher…",
    label: "Chercher dans toutes les boîtes",
    params,
    // L'espèce venue du Pokédex filtre aussi : « Effacer » se montre pour elle, et
    // l'efface avec le reste.
    pending: () => Boolean(highlight),
    onreset: () => {
      highlight = null;
    },
    onchange: () => draw(),
  });
  // Sans boîte dans l'adresse, la première qui n'est pas archivée : une boîte
  // rangée à part n'est pas celle qu'on vient voir.
  const defaultBox = () => pc.boxes.find((entry) => !entry.archived)?.box ?? 0;
  // Les résultats, calculés une fois par affichage (matches) : le menu des boîtes les
  // compte pour chacune de ses soixante boîtes. Déclarés avant le premier calcul, celui
  // de la boîte où ouvrir une recherche venue de l'adresse (?species=, ?q=).
  let found = null;
  let box = params.has("box") ? Math.max(0, Number(params.get("box")) - 1) || 0 : defaultBox();
  if (searching() && !params.has("box")) {
    const first = matches()[0];
    if (first) box = boxOf(first.pos);
  }
  box = Math.min(box, pc.boxes.length - 1);

  // Le Pokémon à ranger d'un clic (« Déplacer » dans sa fiche), celui qu'on
  // glisse, et le nom de boîte en cours d'édition.
  let moving = null;
  let dragging = null;
  let dragSource = null;
  let renaming = false;
  let flip = { direction: 0, since: 0, last: 0 };
  // Le mode sélection et ce qui y est coché, toutes boîtes confondues ; la boîte où
  // ranger (null : celle qui est ouverte) ; le changement de rang de la boîte ouverte.
  let selecting = false;
  const selected = new Set();
  let target = null;
  let reordering = false;

  // Deux colonnes : la boîte ouverte et sa grille, puis à côté (au-dessus sur un
  // écran étroit) la recherche, les outils et les bandeaux. La barre de filtres reste
  // en place : seuls `main` et `side` se redessinent.
  const main = h("div", { class: "pc-main" });
  const side = h("div", { class: "pc-side-body" });
  const body = h(
    "div",
    { class: "pc" },
    h("aside", { class: "pc-side" }, filters.element, side),
    main
  );
  // Le Pokémon qu'on glisse doit rester dans la page jusqu'au bout : retiré
  // avec la grille quand la boîte change, il ne recevrait plus la fin du
  // glissement.
  const stash = h("div", { class: "pc-stash", "aria-hidden": "true" });

  function boxOf(pos) {
    return Math.floor(pos / pc.slotsPerBox);
  }

  // Une recherche en cours : l'espèce venue du Pokédex, ou un filtre de la barre.
  function searching() {
    return Boolean(highlight) || filters.active();
  }

  function matchesMon(mon) {
    const species = ctx.species.get(mon.speciesId);
    if (!species || (highlight && mon.speciesId !== highlight)) return false;
    return filters.matches({ species, mon });
  }

  function matches() {
    found ??= searching() ? pc.pokemon.filter(matchesMon).sort((a, b) => a.pos - b.pos) : [];
    return found;
  }

  // Une page quittée entre-temps n'a plus la main sur l'adresse, et une adresse
  // inchangée ne se réécrit pas : chaque frappe redessine, et Safari limite les
  // réécritures.
  function writeUrl() {
    const query = new URLSearchParams();
    if (box !== defaultBox()) query.set("box", String(box + 1));
    if (highlight) query.set("species", String(highlight));
    filters.write(query);
    const text = query.toString();
    const next = `/boite${text ? `?${text}` : ""}`;
    if (location.pathname !== "/boite" || location.pathname + location.search === next) return;
    history.replaceState(null, "", next);
  }

  function draw() {
    found = null;
    // Une relecture a pu faire partir un Pokémon coché (échangé, revendu ailleurs) ou
    // la boîte où ranger.
    const present = new Set(pc.pokemon.map((mon) => mon.id));
    for (const id of selected) if (!present.has(id)) selected.delete(id);
    if (target !== null && target >= pc.boxes.length) target = null;
    writeUrl();
    if (dragSource?.isConnected && !stash.contains(dragSource)) stash.append(dragSource);
    main.replaceChildren(head(), grid(), summary(), stash);
    side.replaceChildren(...[tools(), banner(), selectionBar()].flat().filter(Boolean));
  }

  // La boîte voisine dans le même rang : les flèches passent d'une boîte
  // ordinaire à l'autre, et ne vont dans les archivées que depuis l'une d'elles.
  // null au bout du rang.
  function step(direction) {
    const archived = Boolean(pc.boxes[box]?.archived);
    const row = pc.boxes.filter((entry) => entry.archived === archived).map((entry) => entry.box);
    return row[row.indexOf(box) + direction] ?? null;
  }

  function goTo(next) {
    if (next === null) return;
    const target = Math.max(0, Math.min(pc.boxes.length - 1, next));
    if (target === box) return;
    box = target;
    renaming = false;
    draw();
  }

  // Deux relectures peuvent se croiser (un surnom puis un verrou, fiche
  // ouverte) : seule la dernière demandée redessine.
  let reloads = 0;
  async function reload() {
    const ticket = ++reloads;
    try {
      const fresh = await api("/api/me/pc");
      if (ticket !== reloads) return;
      pc = fresh;
    } catch (error) {
      if (ticket !== reloads) return;
      toast(error.message, "error");
    }
    box = Math.min(box, pc.boxes.length - 1);
    draw();
  }

  async function move(pokemonId, pos) {
    moving = null;
    const mon = pc.pokemon.find((candidate) => candidate.id === pokemonId);
    if (!mon || mon.pos === pos) return draw();
    try {
      pc = await api("/api/me/pc/move", { method: "POST", body: { pokemonId, pos } });
      draw();
    } catch (error) {
      toast(error.message, "error");
      await reload();
    }
  }

  // ---------------------- En-tête : la boîte ouverte ----------------------

  function head() {
    const current = pc.boxes[box];
    const arrow = (direction, name, label) =>
      h(
        "button",
        {
          class: "button ghost pc-arrow",
          "aria-label": label,
          title: label,
          disabled: step(direction) === null,
          onclick: () => goTo(step(direction)),
          // Glisser un Pokémon sur la flèche : on change de boîte sans le lâcher.
          ondragover: (event) => {
            if (!dragging) return;
            event.preventDefault();
            const now = Date.now();
            if (flip.direction !== direction) flip = { direction, since: now, last: 0 };
            if (now - flip.since >= FLIP_DELAY_MS && now - flip.last >= FLIP_DELAY_MS) {
              flip.last = now;
              goTo(step(direction));
            }
          },
          ondragleave: () => {
            flip = { direction: 0, since: 0, last: 0 };
          },
        },
        icon(name)
      );
    return h(
      "div",
      { class: "pc-head" },
      arrow(-1, "chevronLeft", "Boîte précédente"),
      renaming ? nameForm(current) : nameButton(current),
      arrow(1, "chevronRight", "Boîte suivante"),
      archiveButton(current),
      h(
        "select",
        {
          class: "pc-jump",
          "aria-label": "Aller à la boîte",
          onchange: (event) => goTo(Number(event.target.value)),
        },
        // Les archivées en fin de liste, à part : c'est le seul chemin vers elles.
        pc.boxes.filter((entry) => !entry.archived).map(jumpOption),
        archivedBoxes().length
          ? h("optgroup", { label: "Archivées" }, archivedBoxes().map(jumpOption))
          : null
      )
    );
  }

  const archivedBoxes = () => pc.boxes.filter((entry) => entry.archived);

  // Pendant une recherche, chaque boîte dit aussi combien elle a de résultats.
  function jumpOption(entry) {
    const inBox = (mon) => boxOf(mon.pos) === entry.box;
    const count = pc.pokemon.filter(inBox).length;
    const found = searching() ? matches().filter(inBox).length : null;
    return h(
      "option",
      { value: entry.box, selected: entry.box === box },
      `${entry.name} (${fmt(count)}${found ? ` · ${fmt(found)} trouvé${found > 1 ? "s" : ""}` : ""})`
    );
  }

  // ---------------------- Outils : sélection, rang de la boîte ----------------------

  function tools() {
    return h(
      "div",
      { class: "pc-tools" },
      h(
        "button",
        {
          class: `button small${selecting ? " primary" : " ghost"}`,
          "aria-pressed": String(selecting),
          onclick: () => (selecting ? stopSelecting() : startSelecting()),
        },
        icon("check"),
        selecting ? "Terminer la sélection" : "Sélectionner plusieurs"
      ),
      h(
        "button",
        {
          class: "button small ghost",
          "aria-pressed": String(reordering),
          onclick: () => {
            reordering = !reordering;
            draw();
          },
        },
        icon("move"),
        "Déplacer la boîte"
      )
    );
  }

  function startSelecting(ids = []) {
    moving = null;
    selecting = true;
    for (const id of ids) selected.add(id);
    draw();
  }

  function stopSelecting() {
    selecting = false;
    selected.clear();
    target = null;
    draw();
  }

  function toggle(mon) {
    if (selected.has(mon.id)) selected.delete(mon.id);
    else selected.add(mon.id);
    draw();
  }

  // Les cochés partent dans la boîte choisie, puis dans les suivantes s'il le faut
  // (archivées exceptées) : c'est l'API qui place et qui refuse faute de place.
  async function rangeSelected() {
    const destination = target ?? box;
    const name = pc.boxes[destination]?.name ?? "";
    try {
      const result = await api("/api/me/pc/move-many", {
        method: "POST",
        body: { pokemonIds: [...selected], box: destination },
      });
      pc = result;
      toast(
        result.moved
          ? `${fmt(result.moved)} Pokémon rangé${result.moved > 1 ? "s" : ""} à partir de ${name}.` +
              (result.skipped
                ? ` ${fmt(result.skipped)} avai${result.skipped > 1 ? "en" : ""}t bougé entre-temps : ` +
                  "recharge ta boîte."
                : "")
          : `Rien n'a bougé : ils sont déjà rangés à partir de ${name}.`,
        "success"
      );
    } catch (error) {
      toast(error.message, "error");
      return reload();
    }
    selecting = false;
    selected.clear();
    target = null;
    box = Math.min(destination, pc.boxes.length - 1);
    draw();
  }

  function selectionBar() {
    if (!selecting) return null;
    const inBox = pc.pokemon.filter((mon) => boxOf(mon.pos) === box);
    const count = selected.size;
    // Le compte, puis où ranger, puis de quoi cocher ou décocher d'un coup.
    return h(
      "div",
      { class: "notice pc-selection" },
      h(
        "span",
        {},
        count
          ? `${fmt(count)} Pokémon sélectionné${count > 1 ? "s" : ""}, toutes boîtes confondues.`
          : "Touche les Pokémon à ranger, dans une ou plusieurs boîtes."
      ),
      h(
        "div",
        { class: "pc-selection-row" },
        h(
          "select",
          {
            "aria-label": "Boîte où ranger",
            onchange: (event) => {
              target = Number(event.target.value);
            },
          },
          pc.boxes.map((entry) =>
            h("option", { value: entry.box, selected: entry.box === (target ?? box) }, entry.name)
          )
        ),
        h(
          "button",
          { class: "button small primary", disabled: !count, onclick: () => rangeSelected() },
          "Ranger"
        )
      ),
      h(
        "div",
        { class: "pc-selection-row" },
        h(
          "button",
          {
            class: "button small ghost",
            disabled: !inBox.length || inBox.every((mon) => selected.has(mon.id)),
            onclick: () => startSelecting(inBox.map((mon) => mon.id)),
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
              draw();
            },
          },
          "Vider"
        )
      )
    );
  }

  // La boîte ouverte prend un autre rang, avec son nom, son archivage et ses Pokémon ;
  // celles d'entre les deux se décalent d'un cran.
  async function reorder(to) {
    const name = pc.boxes[box]?.name ?? "";
    reordering = false;
    try {
      pc = await api(`/api/me/pc/boxes/${box}/move`, { method: "POST", body: { to } });
      toast(`${name} passe au rang ${fmt(to + 1)}.`, "success");
      box = Math.min(to, pc.boxes.length - 1);
    } catch (error) {
      toast(error.message, "error");
      return reload();
    }
    draw();
  }

  function reorderBanner() {
    if (!reordering) return null;
    const current = pc.boxes[box];
    return h(
      "p",
      { class: "notice pc-banner" },
      icon("move"),
      h("span", {}, `Mettre ${current.name} au rang :`),
      h(
        "select",
        {
          class: "pc-jump",
          "aria-label": "Nouveau rang de la boîte",
          onchange: (event) => reorder(Number(event.target.value)),
        },
        pc.boxes.map((entry) =>
          h(
            "option",
            { value: entry.box, selected: entry.box === box },
            `${fmt(entry.box + 1)}. ${entry.name}`
          )
        )
      ),
      h(
        "button",
        {
          class: "button small ghost",
          onclick: () => {
            reordering = false;
            draw();
          },
        },
        "Annuler"
      )
    );
  }

  // Une boîte vide ne s'archive pas : c'est elle qui reçoit les nouveaux venus.
  function archiveButton(current) {
    const empty = !pc.pokemon.some((mon) => boxOf(mon.pos) === current.box);
    const label = current.archived
      ? "Désarchiver la boîte"
      : empty
        ? "Une boîte vide ne s'archive pas"
        : "Archiver la boîte";
    return h(
      "button",
      {
        class: `button ghost pc-arrow${current.archived ? " pc-archived" : ""}`,
        "aria-label": label,
        "aria-pressed": String(current.archived),
        title: label,
        disabled: !current.archived && empty,
        onclick: () => archive(current, !current.archived),
      },
      icon("archive")
    );
  }

  async function archive(current, archived) {
    try {
      pc = await api(`/api/me/pc/boxes/${current.box}/archive`, {
        method: "POST",
        body: { archived },
      });
      toast(
        archived
          ? `${current.name} est archivée : elle passe en fin de liste.`
          : `${current.name} revient parmi tes boîtes.`,
        "success"
      );
    } catch (error) {
      toast(error.message, "error");
      return reload();
    }
    box = Math.min(box, pc.boxes.length - 1);
    draw();
  }

  function nameButton(current) {
    return h(
      "button",
      {
        class: "pc-name",
        title: "Renommer la boîte",
        onclick: () => {
          renaming = true;
          draw();
          body.querySelector(".pc-name-input")?.select();
        },
      },
      h("span", {}, current.name),
      icon("pencil", { label: "Renommer" })
    );
  }

  // Un champ sans bouton : il s'enregistre en sortant du champ, ou sur Entrée ;
  // Échap abandonne. Un nom vide rend le nom par défaut.
  function nameForm(current) {
    const initial = current.custom ? current.name : "";
    let settled = false;
    const finish = async (save) => {
      // Retirer le champ le fait sortir une seconde fois.
      if (settled) return;
      settled = true;
      renaming = false;
      // Rien de changé : le nom reprend sa place, sans redessiner la boîte —
      // le clic qui a fait sortir du champ vise peut-être une case ou une flèche.
      if (!save || input.value.trim() === initial) {
        wrapper.replaceWith(nameButton(current));
        return;
      }
      try {
        const result = await api(`/api/me/pc/boxes/${current.box}/name`, {
          method: "POST",
          body: { name: input.value },
        });
        current.name = result.name;
        current.custom = result.custom;
      } catch (error) {
        toast(error.message, "error");
      }
      draw();
    };
    const input = h("input", {
      class: "pc-name-input",
      type: "text",
      value: initial,
      placeholder: current.defaultName,
      maxlength: pc.boxNameLength,
      "aria-label": "Nom de la boîte",
      onkeydown: (event) => {
        if (event.key === "Enter" && !event.isComposing) finish(true);
        if (event.key === "Escape") finish(false);
      },
      // Changer de fenêtre n'est pas sortir du champ.
      onblur: () => document.hasFocus() && finish(true),
    });
    const wrapper = h("div", { class: "pc-name-form" }, input);
    return wrapper;
  }

  // ---------------------- Bandeaux ----------------------

  function banner() {
    return [reorderBanner(), mainBanner()];
  }

  function mainBanner() {
    if (moving) {
      const species = ctx.species.get(moving.speciesId);
      return h(
        "p",
        { class: "notice pc-banner" },
        icon("move"),
        h(
          "span",
          {},
          "Choisis la case de ",
          pokemonName(species, moving.shiny, moving.sex, moving.nickname, moving.form),
          ` #${moving.id}. Une case occupée : les deux échangent leur place.`
        ),
        h(
          "button",
          {
            class: "button small ghost",
            onclick: () => {
              moving = null;
              draw();
            },
          },
          "Annuler"
        )
      );
    }
    return searchBanner();
  }

  // Le résultat d'une recherche : combien, dans quelles boîtes, et de quoi passer de
  // l'une à l'autre ou tout cocher d'un coup.
  function searchBanner() {
    if (!searching()) return null;
    const found = matches();
    // Une boîte archivée se dit : la page peut y ouvrir, hors des boîtes de
    // tous les jours.
    const boxes = [...new Set(found.map((mon) => boxOf(mon.pos)))];
    const where = boxes
      .map((index) => {
        const entry = pc.boxes[index];
        return entry.archived ? `${entry.name} (archivée)` : entry.name;
      })
      .join(", ");
    // Depuis le Pokédex, sans autre filtre, l'espèce se nomme.
    const species = highlight && !filters.active() ? ctx.species.get(highlight) : null;
    const text = !found.length
      ? species
        ? `Aucun ${species.name} dans ta boîte.`
        : "Aucun Pokémon ne correspond."
      : species
        ? `${species.name} : ${fmt(found.length)} dans ta boîte, rangé${found.length > 1 ? "s" : ""} dans ${where}.`
        : `${fmt(found.length)} Pokémon trouvé${found.length > 1 ? "s" : ""}, dans ${where}.`;
    // La boîte de résultats suivante (ou précédente), en faisant le tour.
    const other = (direction) => {
      if (!boxes.length || (boxes.length === 1 && boxes[0] === box)) return null;
      const ordered = direction > 0 ? boxes : [...boxes].reverse();
      return ordered.find((index) => (direction > 0 ? index > box : index < box)) ?? ordered[0];
    };
    const jump = (direction, name, label) =>
      h(
        "button",
        {
          class: "button small ghost pc-arrow",
          "aria-label": label,
          title: label,
          disabled: other(direction) === null,
          onclick: () => goTo(other(direction)),
        },
        icon(name)
      );
    return h(
      "p",
      { class: "notice pc-banner" },
      h("span", {}, text),
      jump(-1, "chevronLeft", "Boîte de résultats précédente"),
      jump(1, "chevronRight", "Boîte de résultats suivante"),
      found.length
        ? h(
            "button",
            {
              class: "button small ghost",
              onclick: () => startSelecting(found.map((mon) => mon.id)),
            },
            "Tout sélectionner"
          )
        : null
    );
  }

  // ---------------------- La grille ----------------------

  function grid() {
    const first = box * pc.slotsPerBox;
    const byPos = new Map(pc.pokemon.map((mon) => [mon.pos, mon]));
    const view = h(
      "div",
      { class: `pc-grid${moving ? " pc-choosing" : ""}` },
      Array.from({ length: pc.slotsPerBox }, (_, index) =>
        slot(first + index, byPos.get(first + index))
      )
    );
    view.style.setProperty("--columns", String(pc.columns));
    return view;
  }

  function slot(pos, mon) {
    // Pendant une recherche, ce qui répond ressort et le reste s'estompe.
    const hit = mon && searching() ? matchesMon(mon) : null;
    const element = h(
      "div",
      {
        class: `pc-slot${hit ? " pc-match" : ""}${hit === false ? " pc-dim" : ""}${
          mon && mon.id === moving?.id ? " pc-moving" : ""
        }${mon && selected.has(mon.id) ? " pc-selected" : ""}`,
        ondragover: (event) => {
          if (!dragging) return;
          event.preventDefault();
          event.dataTransfer.dropEffect = "move";
          element.classList.add("pc-over");
        },
        ondragleave: () => element.classList.remove("pc-over"),
        ondrop: (event) => {
          event.preventDefault();
          const id = dragging;
          endDrag();
          if (id) move(id, pos);
        },
      },
      mon ? monButton(mon, pos) : null
    );
    // Une case vide se choisit aussi, en mode « Déplacer ».
    if (!mon && moving) {
      element.append(
        h("button", {
          class: "pc-empty",
          "aria-label": `Case ${(pos % pc.slotsPerBox) + 1}`,
          onclick: () => move(moving.id, pos),
        })
      );
    }
    return element;
  }

  function monButton(mon, pos) {
    const species = ctx.species.get(mon.speciesId);
    // Le nom au survol et pour les lecteurs d'écran : la case n'en montre rien.
    const name =
      [mon.nickname, `${species?.name ?? "?"}${mon.form ? ` ${mon.form.name}` : ""}`]
        .filter(Boolean)
        .join(" · ") +
      `${mon.shiny ? " shiny" : ""} #${mon.id}${mon.locked ? " · verrouillé" : ""}`;
    return h(
      "button",
      {
        class: "pc-mon",
        // En mode sélection, toucher coche : on ne glisse pas.
        draggable: selecting ? "false" : "true",
        title: name,
        "aria-label": name,
        "aria-pressed": selecting ? String(selected.has(mon.id)) : null,
        onclick: () => {
          if (selecting) return toggle(mon);
          if (!moving) return openPokemon(ctx, mon, pc, { reload, startMove });
          // En mode « Déplacer », toucher un autre Pokémon échange leurs places ;
          // toucher celui qu'on déplace abandonne.
          if (moving.id !== mon.id) return move(moving.id, pos);
          moving = null;
          draw();
        },
        ondragstart: (event) => {
          moving = null;
          dragging = mon.id;
          dragSource = event.currentTarget;
          event.dataTransfer.effectAllowed = "move";
          event.dataTransfer.setData("text/plain", `#${mon.id}`);
          body.classList.add("pc-dragging");
        },
        ondragend: endDrag,
      },
      h("img", {
        src: mon.form?.icon ?? (mon.shiny ? species?.iconShiny : species?.icon),
        alt: "",
        loading: "lazy",
        draggable: "false",
      }),
      mon.locked ? icon("shield", { className: "pc-lock" }) : null,
      mon.showcased ? icon("star", { className: "pc-star" }) : null,
      selected.has(mon.id) ? icon("check", { className: "pc-check" }) : null
    );
  }

  function endDrag() {
    dragging = null;
    dragSource = null;
    flip = { direction: 0, since: 0, last: 0 };
    stash.replaceChildren();
    body.classList.remove("pc-dragging");
    for (const over of body.querySelectorAll(".pc-over")) over.classList.remove("pc-over");
  }

  function startMove(mon) {
    selecting = false;
    selected.clear();
    moving = mon;
    draw();
  }

  function summary() {
    const inBox = pc.pokemon.filter((mon) => boxOf(mon.pos) === box).length;
    return h(
      "p",
      { class: "muted small pc-summary" },
      `${fmt(inBox)} / ${fmt(pc.slotsPerBox)} · ${fmt(pc.pokemon.length)} Pokémon en tout. `,
      pc.boxes[box]?.archived
        ? "Boîte archivée : les nouveaux venus n'y arrivent pas d'eux-mêmes."
        : selecting
          ? null
          : "Glisse un Pokémon pour le ranger."
    );
  }

  // Échap abandonne un déplacement en cours, un changement de rang ou la sélection ;
  // dans un champ (la recherche, un nom de boîte), il ne regarde que le champ.
  const onKey = (event) => {
    if (event.key !== "Escape" || event.target.closest?.("input, select, textarea")) return;
    if (moving) {
      moving = null;
      return draw();
    }
    if (reordering) {
      reordering = false;
      return draw();
    }
    if (selecting) stopSelecting();
  };
  document.addEventListener("keydown", onKey);
  ctx.onLeave(() => document.removeEventListener("keydown", onKey));

  draw();
  return h("section", { class: "view" }, body);
}

// ---------------------- La fiche ----------------------

// `pos` : sa case, quand la fiche s'ouvre depuis le PC.
/** @param {import("../types/api").Individual & { pos?: number }} item */
function openPokemon(ctx, item, pc, { reload, startMove }) {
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
        lineageView(ctx, links, { currentId: species.id, shiny: item.shiny, forms })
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
    else if (open === "evolve") showCost();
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
    else evolveBar();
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

  function evolveBar() {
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

  const planKey = () => `${helperKey ?? ""}|${targetId ?? ""}`;
  const helperOf = (key) => helpers.find((entry) => entry.key === key) ?? null;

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
      if (helperKey) query.set("helper", helperKey);
      const search = query.toString();
      api(`/api/species/${species.id}/evolution${search ? `?${search}` : ""}`)
        .then((data) => plans.set(key, { data }))
        .catch((error) =>
          plans.set(key, { error: error.message, helpers: error.details?.helpers ?? null })
        )
        .then(() => cost.isConnected && planKey() === key && showCost());
      return;
    }
    helpers = plan.data?.helpers ?? plan.helpers ?? helpers;

    // Les objets que le dresseur a de quoi utiliser, tels que l'API les trie.
    const usable = helpers.filter((entry) => entry.usable);
    const helperIds = usable.map((entry) => entry.key).join(",");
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
        })
      );
    }
    itemRow.hidden = !usable.length;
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
    cost.textContent =
      (item.locked ? "Il est verrouillé : il évoluera quand même. " : "") +
      `Devient ${into}. Il faut ${data.required} ${species.name}, shiny ou non : ` +
      `celui-ci évolue, ${others > 0 ? `${others} autre${others > 1 ? "s sont sacrifiés" : " est sacrifié"} (les normaux d'abord), ` : ""}` +
      `et un reste` +
      (aide
        ? `, et ${aide.quantity}× ${aide.label} ${aide.quantity > 1 ? "partent" : "part"}`
        : "") +
      (data.points > 0 ? `. Coût : ${fmt(data.points)} pts.` : ". Gratuit.");
    evolveOk.disabled = false;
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
      await done();
    } catch (error) {
      // Verrouillé depuis Discord après l'ouverture de la fiche : la bande le
      // dit, la boîte montre le bouclier, et une nouvelle validation fait
      // évoluer quand même.
      if (error.details?.locked && !item.locked) {
        item.locked = true;
        lock.checked = true;
        update();
        relocked();
        toast(`#${item.id} est verrouillé : valide encore pour le faire évoluer quand même.`);
        return;
      }
      toast(error.message, "error");
    }
  }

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
      evolve
    ),
    notes,
    bar
  );
}
