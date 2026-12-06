// La loterie du jour en tête du Sac : le même tirage que le bouton Loterie du
// Centre sur Discord. Le serveur rédige l'issue ; l'heure du prochain tirage
// s'affiche ici à l'heure locale, la mention relative de Discord n'ayant pas
// cours sur le site.
import { api, h, richText, toast } from "../lib.js";

const TITLE = "🎰 Loterie du jour";

function nextLine(nextAt) {
  const at = new Date(nextAt);
  const time = at.toLocaleTimeString("fr-FR", {
    hour: "2-digit",
    minute: "2-digit",
  });
  const sameDay = at.toDateString() === new Date().toDateString();
  return `Prochain tirage ${sameDay ? "aujourd'hui" : "demain"} à ${time}.`;
}

export async function lotteryCard(ctx, { onWon }) {
  let state;
  try {
    state = await api("/api/me/lottery");
  } catch {
    // Une lecture ratée omet la carte plutôt que d'afficher un état faux.
    return null;
  }
  if (!state.open) return null;
  const card = h("section", { class: "lottery" });
  let result = null;
  let playing = false;

  async function play() {
    playing = true;
    paint();
    try {
      const drawn = await api("/api/me/lottery", { method: "POST", body: {} });
      result = drawn;
      state = { ...state, pending: false, nextAt: drawn.nextAt };
      toast(drawn.message, drawn.status === "won" ? "success" : "info");
      if (drawn.status === "won") await onWon();
    } catch (error) {
      toast(error.message, "error");
    }
    playing = false;
    paint();
    ctx.refreshLotteryBadge();
  }

  function paint() {
    card.replaceChildren(
      h("h2", {}, ...richText(TITLE)),
      // replaceChildren écrirait « null » en toutes lettres : une chaîne vide n'affiche rien.
      result
        ? h("p", { class: `lottery-result lottery-${result.status}` }, ...richText(result.message))
        : "",
      state.pending
        ? h(
            "button",
            {
              class: "button primary",
              type: "button",
              disabled: playing,
              onclick: play,
            },
            playing ? "Tirage…" : "Tenter ma chance"
          )
        : h(
            "p",
            { class: "muted" },
            result ? "" : "Tu as déjà tenté ta chance aujourd'hui. ",
            nextLine(state.nextAt)
          )
    );
  }

  paint();
  return card;
}
