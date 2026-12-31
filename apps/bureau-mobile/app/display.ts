/** Réglages d'affichage, gardés sur l'appareil et portés par des attributs de <html>. */
export const DISPLAY = { text: ["100", "115", "130", "150", "200"] };

export type Display = { text: string; contrast: boolean; motion: boolean; underline: boolean };

export function readDisplay(): Display {
  const saved = JSON.parse(window.localStorage.getItem("display") ?? "{}") as Partial<Display>;
  return {
    text: DISPLAY.text.includes(saved.text ?? "") ? saved.text! : "100",
    contrast: saved.contrast === true,
    motion: saved.motion === true,
    underline: saved.underline === true,
  };
}

export function applyDisplay(display: Display) {
  window.localStorage.setItem("display", JSON.stringify(display));
  const root = document.documentElement;
  root.style.fontSize = display.text === "100" ? "" : `${display.text}%`;
  root.toggleAttribute("data-contrast", display.contrast);
  root.toggleAttribute("data-still", display.motion);
  root.toggleAttribute("data-underline", display.underline);
}
