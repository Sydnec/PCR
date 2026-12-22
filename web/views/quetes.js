// Les quêtes du jour et de la semaine, comme le bouton Quêtes du Centre sur
// Discord. Le serveur rédige chaque quête et sa récompense, et compte l'avancée.
import { api, fmt, h, richText, toast } from "../lib.js";

function deadline(endsAt) {
  const at = new Date(endsAt).toLocaleString("fr-FR", {
    weekday: "long",
    hour: "2-digit",
    minute: "2-digit",
  });
  return `Nouvelles quêtes ${at}`;
}

function questRow(quest) {
  const state = quest.claimed ? "claimed" : quest.done ? "done" : "open";
  return h(
    "li",
    { class: `quest quest-${state}` },
    h("strong", { class: "quest-text" }, quest.text),
    h(
      "span",
      { class: "quest-count" },
      quest.claimed ? "Réclamée" : `${fmt(quest.progress)}/${fmt(quest.target)}`
    ),
    h("progress", { max: quest.target, value: quest.progress, "aria-label": quest.text }),
    h("span", { class: "quest-reward muted small" }, ...richText(quest.reward))
  );
}

function boardSection(board, note) {
  return h(
    "section",
    { class: "quest-board" },
    h("h2", {}, board.title),
    h("p", { class: "muted small" }, note),
    board.quests.length
      ? h("ul", { class: "quests" }, board.quests.map(questRow))
      : h("p", { class: "muted" }, "Aucune quête.")
  );
}

export async function render(ctx) {
  let state = await api("/api/me/quests");
  let claiming = false;
  const content = h("div");

  async function claim() {
    claiming = true;
    paint();
    try {
      state = await api("/api/me/quests", { method: "POST", body: {} });
      toast(state.message, "success");
      // Des balls ont pu entrer en poche, et l'en-tête les montre.
      ctx.refreshMe().catch(() => {});
    } catch (error) {
      toast(error.message, "error");
    }
    claiming = false;
    paint();
  }

  function paint() {
    ctx.setQuestBadge(state.claimable);
    if (!state.open) {
      content.replaceChildren(h("p", { class: "muted" }, "Les quêtes sont fermées."));
      return;
    }
    content.replaceChildren(
      h(
        "button",
        {
          class: "button primary",
          type: "button",
          disabled: claiming || !state.claimable,
          onclick: claim,
        },
        state.claimable ? `Réclamer (${fmt(state.claimable)})` : "Rien à réclamer"
      ),
      ...state.late.map((board) => boardSection(board, "À réclamer de la période précédente")),
      ...state.boards.map((board) => boardSection(board, deadline(board.endsAt)))
    );
  }

  // Un lancer ou une capture fait avancer une quête : la page suit le direct.
  ctx.onLeave(
    ctx.onLive(async () => {
      if (claiming) return;
      try {
        const fresh = await api("/api/me/quests");
        if (claiming) return;
        state = fresh;
        paint();
      } catch {
        // La prochaine relecture rattrapera.
      }
    })
  );

  paint();
  return h(
    "section",
    { class: "view" },
    h("div", { class: "view-head" }, h("h1", {}, "Quêtes")),
    content
  );
}
