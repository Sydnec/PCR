// Les pictogrammes du site, dessinés en SVG plutôt qu'empruntés aux emojis :
// un emoji change d'allure d'un système à l'autre et crie plus fort que le
// texte qu'il accompagne. Les emoji du serveur Discord, eux, restent des images
// (voir emoji() dans lib.js).
//
// Tracés sur une grille de 24, en `currentColor` : la couleur vient du CSS
// (.icon-<nom>), jamais d'un attribut de style, que la politique de sécurité
// refuse.
const PATHS = {
  check: [["path", { d: "M20 6 9 17l-5-5" }]],
  cross: [["path", { d: "M18 6 6 18M6 6l12 12" }]],
  question: [
    ["circle", { cx: 12, cy: 12, r: 9 }],
    ["path", { d: "M9.5 9.5a2.5 2.5 0 1 1 3.5 2.3c-.6.3-1 .9-1 1.6v.6M12 17h.01" }],
  ],
  sparkle: [
    [
      "path",
      { d: "M12 3l1.9 5.1L19 10l-5.1 1.9L12 17l-1.9-5.1L5 10l5.1-1.9z", fill: "currentColor" },
    ],
    ["path", { d: "M19 15l.8 2.2L22 18l-2.2.8L19 21l-.8-2.2L16 18l2.2-.8z", fill: "currentColor" }],
  ],
  lock: [
    ["rect", { x: 5, y: 11, width: 14, height: 10, rx: 2 }],
    ["path", { d: "M8 11V7a4 4 0 0 1 8 0v4" }],
  ],
  egg: [["path", { d: "M12 3C8.5 3 5.5 9 5.5 13.5a6.5 6.5 0 0 0 13 0C18.5 9 15.5 3 12 3z" }]],
  shield: [["path", { d: "M12 3l7 3v5c0 4.6-3 8.2-7 10-4-1.8-7-5.4-7-10V6z" }]],
  warning: [
    [
      "path",
      { d: "M10.3 4.2 2.4 18a2 2 0 0 0 1.7 3h15.8a2 2 0 0 0 1.7-3L13.7 4.2a2 2 0 0 0-3.4 0z" },
    ],
    ["path", { d: "M12 10v4M12 17.5h.01" }],
  ],
  pin: [["path", { d: "M12 17v5M8 3h8l-1.5 6 3.5 3.5v1.5H6v-1.5L9.5 9z" }]],
  hourglass: [["path", { d: "M6 2h12M6 22h12M7 2v4l5 6-5 6v4M17 2v4l-5 6 5 6v4" }]],
  wind: [["path", { d: "M3 8h10a3 3 0 1 0-3-3M3 12h15a3 3 0 1 1-3 3M3 16h6" }]],
  star: [
    [
      "path",
      {
        d: "M12 3l2.6 5.6 6 .7-4.5 4.1 1.2 6L12 16.4 6.7 19.4l1.2-6L3.4 9.3l6-.7z",
        fill: "currentColor",
      },
    ],
  ],
  tent: [["path", { d: "M3 20 12 4l9 16M12 4v16M8.5 20 12 13l3.5 7M2 20h20" }]],
  berry: [
    ["circle", { cx: 12, cy: 14, r: 7 }],
    ["path", { d: "M12 7c0-2.2 1.6-4 4-4" }],
  ],
  chevronLeft: [["path", { d: "M15 18 9 12l6-6" }]],
  chevronRight: [["path", { d: "M9 18l6-6-6-6" }]],
  move: [["path", { d: "M12 3v18M3 12h18M8 7l4-4 4 4M8 17l4 4 4-4M7 8l-4 4 4 4M17 8l4 4-4 4" }]],
  pencil: [["path", { d: "M4 20h4L19 9l-4-4L4 16zM13.5 6.5l4 4" }]],
  // Une étiquette de prix : la revente.
  tag: [
    ["path", { d: "M3 12V4a1 1 0 0 1 1-1h8l9 9-9 9z" }],
    ["circle", { cx: 7.5, cy: 7.5, r: 1.5 }],
  ],
  // Deux chevrons qui montent : l'évolution.
  evolve: [["path", { d: "M6 13l6-6 6 6M6 19l6-6 6 6" }]],
  // Un carton à couvercle : une boîte PC archivée.
  archive: [["path", { d: "M3 4h18v4H3zM5 8v12h14V8M10 12h4" }]],
  // Une flèche vers le bas et des barres croissantes : ranger dans l'ordre.
  sort: [["path", { d: "M6 4v16M3 17l3 3 3-3M12 6h3M12 12h6M12 18h9" }]],
  // Les onglets de la navigation.
  ball: [
    ["circle", { cx: 12, cy: 12, r: 9 }],
    ["path", { d: "M3 12h6M15 12h6" }],
    ["circle", { cx: 12, cy: 12, r: 3 }],
  ],
  grid: [
    ["rect", { x: 3, y: 3, width: 7, height: 7, rx: 1.5 }],
    ["rect", { x: 14, y: 3, width: 7, height: 7, rx: 1.5 }],
    ["rect", { x: 3, y: 14, width: 7, height: 7, rx: 1.5 }],
    ["rect", { x: 14, y: 14, width: 7, height: 7, rx: 1.5 }],
  ],
  book: [["path", { d: "M4 4.5A1.5 1.5 0 0 1 5.5 3H20v15H5.5A1.5 1.5 0 0 0 4 19.5zM4 19.5A1.5 1.5 0 0 0 5.5 21H20v-3M8 7h8" }]],
  quest: [["path", { d: "M6 3h12v18l-3-2-3 2-3-2-3 2zM9 8h6M9 12h6" }]],
  bag: [["path", { d: "M5 8h14l-1 13H6zM9 8V6a3 3 0 0 1 6 0v2" }]],
  shop: [["path", { d: "M4 9l1.5-5h13L20 9M4 9h16v11H4zM4 9a2.7 2.7 0 0 0 5.3 0 2.7 2.7 0 0 0 5.4 0 2.7 2.7 0 0 0 5.3 0M10 20v-5h4v5" }]],
  swap: [["path", { d: "M4 8h13l-3-3M20 16H7l3 3" }]],
  users: [
    ["circle", { cx: 9, cy: 8, r: 3.5 }],
    ["path", { d: "M2.5 20a6.5 6.5 0 0 1 13 0M16 4.5a3.5 3.5 0 0 1 0 7M18 14.5a6.5 6.5 0 0 1 3.5 5.5" }],
  ],
  info: [
    ["circle", { cx: 12, cy: 12, r: 9 }],
    ["path", { d: "M12 11v6M12 7.5h.01" }],
  ],
  gear: [
    ["circle", { cx: 12, cy: 12, r: 3 }],
    ["path", { d: "M12 2v3M12 19v3M2 12h3M19 12h3M4.9 4.9l2.1 2.1M17 17l2.1 2.1M4.9 19.1 7 17M17 7l2.1-2.1" }],
  ],
  more: [
    ["circle", { cx: 5, cy: 12, r: 1.2, fill: "currentColor" }],
    ["circle", { cx: 12, cy: 12, r: 1.2, fill: "currentColor" }],
    ["circle", { cx: 19, cy: 12, r: 1.2, fill: "currentColor" }],
  ],
  logout: [["path", { d: "M15 4h4v16h-4M10 8l-4 4 4 4M6 12h10" }]],
  coins: [
    ["ellipse", { cx: 12, cy: 6, rx: 7, ry: 3 }],
    ["path", { d: "M5 6v6c0 1.7 3.1 3 7 3s7-1.3 7-3V6M5 12v6c0 1.7 3.1 3 7 3s7-1.3 7-3v-6" }],
  ],
};

const SVG = "http://www.w3.org/2000/svg";

// Une icône nommée, ou null si le nom est inconnu. `label` la rend lisible par
// un lecteur d'écran ; sans lui, elle est décorative et masquée.
export function icon(name, { label = "", className = "" } = {}) {
  const shapes = PATHS[name];
  if (!shapes) return null;
  const svg = document.createElementNS(SVG, "svg");
  svg.setAttribute("viewBox", "0 0 24 24");
  svg.setAttribute("class", `icon icon-${name} ${className}`.trim());
  svg.setAttribute("fill", "none");
  svg.setAttribute("stroke", "currentColor");
  svg.setAttribute("stroke-width", "2");
  svg.setAttribute("stroke-linecap", "round");
  svg.setAttribute("stroke-linejoin", "round");
  if (label) {
    svg.setAttribute("role", "img");
    svg.setAttribute("aria-label", label);
    const title = document.createElementNS(SVG, "title");
    title.textContent = label;
    svg.append(title);
  } else {
    svg.setAttribute("aria-hidden", "true");
  }
  for (const [tag, attributes] of shapes) {
    const shape = document.createElementNS(SVG, tag);
    for (const [key, value] of Object.entries(attributes)) shape.setAttribute(key, String(value));
    svg.append(shape);
  }
  return svg;
}

// Les emojis qu'écrivent les messages du jeu (rédigés pour Discord), et
// l'icône qui les remplace sur le site.
export const EMOJI_ICONS = {
  "✅": "check",
  "❌": "cross",
  "❔": "question",
  "✨": "sparkle",
  "🔒": "lock",
  "🛡️": "shield",
  "🛡": "shield",
  "🥚": "egg",
  "⚠️": "warning",
  "⚠": "warning",
  "📌": "pin",
  "⏳": "hourglass",
  "💨": "wind",
  "🎉": "star",
  "🏕️": "tent",
  "🍎": "berry",
  "🏃": "wind",
};
