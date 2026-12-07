// La boutique des balls spéciales, comme /pk boutique : le catalogue, ce qu'on en a,
// et l'achat. Une ball achetée ne sert qu'aux Pokémon qui apparaissent après son achat.
import { api, fmt, h, itemIcon, toast } from "../lib.js";

export async function render(ctx) {
  const balance = h("strong", {});
  const list = h("div");
  let shop = await api("/api/shop");

  function paint() {
    balance.textContent = `${fmt(shop.balance)} pts`;
    list.replaceChildren(
      shop.balls.length
        ? h("ul", { class: "shop-grid" }, shop.balls.map(row))
        : h("p", { class: "muted" }, "La boutique n'a rien en vente pour l'instant.")
    );
  }

  // Le solde suit : un achat débite des points, et l'en-tête les montre.
  async function buy(ball, quantity, button) {
    button.disabled = true;
    try {
      const result = await api("/api/shop/buy", {
        method: "POST",
        body: { ball: ball.key, quantity },
      });
      shop = {
        balance: result.balance,
        limit: result.limit,
        dailyLimit: result.dailyLimit,
        balls: result.balls,
      };
      if (result.ok) {
        toast(
          `${fmt(result.bought)}× ${ball.label} pour ${fmt(result.cost)} pts.` +
            (result.partial ? ` ${result.message}` : ""),
          result.partial ? "info" : "success"
        );
      } else {
        toast(result.message, "error");
      }
      await ctx.refreshMe().catch(() => {});
    } catch (error) {
      toast(error.message, "error");
    }
    paint();
  }

  // On achète ce que permettent à la fois la poche et le quota du jour : le plus
  // serré des deux décide, et le bouton dit lequel.
  function row(ball) {
    const pocketRoom = Math.max(0, shop.limit - ball.held);
    const dailyRoom = Math.max(0, shop.dailyLimit - ball.boughtToday);
    const room = Math.min(pocketRoom, dailyRoom);
    const quantity = h("input", {
      type: "number",
      min: 1,
      max: Math.max(1, room),
      value: 1,
      "aria-label": `Quantité de ${ball.label}`,
    });
    const button = h(
      "button",
      { type: "button", class: "button primary", disabled: room === 0 },
      pocketRoom === 0 ? "Poche pleine" : dailyRoom === 0 ? "Quota du jour atteint" : "Acheter"
    );
    button.addEventListener("click", () =>
      buy(ball, Math.floor(Number(quantity.value)) || 1, button)
    );
    // Le prix en tête, à côté du nom : c'est ce qu'on compare d'une ball à l'autre.
    // Les deux plafonds en pastilles, pour voir d'un coup d'œil lequel bloque.
    return h(
      "li",
      { class: "shop-card" },
      h(
        "div",
        { class: "shop-head" },
        h("span", { class: "item-icon" }, itemIcon(ball)),
        h("strong", { class: "shop-name" }, ball.label),
        h(
          "span",
          { class: "shop-price" },
          h("strong", {}, `${fmt(ball.price)} pts`),
          h("span", { class: "muted small" }, "l'unité")
        )
      ),
      h("p", { class: "shop-effect" }, ball.effect),
      h(
        "div",
        { class: "shop-stats" },
        h(
          "span",
          { class: pocketRoom === 0 ? "shop-stat full" : "shop-stat" },
          "En poche ",
          h("strong", {}, `${fmt(ball.held)}/${fmt(shop.limit)}`)
        ),
        h(
          "span",
          { class: dailyRoom === 0 ? "shop-stat full" : "shop-stat" },
          "Achetées aujourd'hui ",
          h("strong", {}, `${fmt(ball.boughtToday)}/${fmt(shop.dailyLimit)}`)
        )
      ),
      h("div", { class: "shop-buy" }, quantity, button)
    );
  }

  paint();

  return h(
    "section",
    { class: "view" },
    h("div", { class: "view-head" }, h("h1", {}, "Boutique")),
    h("div", { class: "balance" }, h("span", { class: "muted" }, "Solde"), balance),
    list,
    // Les règles après le catalogue : on vient pour acheter, elles restent sous la main.
    h(
      "ul",
      { class: "shop-rules muted small" },
      h(
        "li",
        {},
        "Une ball achetée ne sert qu'aux Pokémon qui apparaissent après son achat — pas à celui en cours."
      ),
      h(
        "li",
        {},
        "Les achats de chaque ball sont limités par jour ; le compteur repart à minuit UTC."
      ),
      h("li", {}, "Elles se lancent depuis la page Capture, avec les autres balls.")
    )
  );
}
