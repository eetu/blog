import { readFileSync } from "node:fs";

import { describe, expect, it } from "vitest";

import { contrast, toHex, toOklch } from "../color.ts";
import { darkTokens, lightTokens, themeCss, themesJson } from "../theme-css.ts";
import { PLATES, THEMES } from "../themes.ts";

const STATES = {
  light: ["#c21634", "#666904", "#197343", "#0a6d8a"],
  dark: ["#fd8586", "#b2b73e", "#68bb87", "#5db5d6"],
};

const modes = PLATES.flatMap((plate) => [
  { name: `${plate.id} light`, tokens: lightTokens(plate), states: STATES.light },
  { name: `${plate.id} dark`, tokens: darkTokens(plate), states: STATES.dark },
]);

describe.each(modes)("plate $name", ({ tokens, states }) => {
  const surfaces = ["--halo-body", "--halo-bg-main", "--halo-bg-light"].map((t) => tokens[t]);

  it("reads at 4.5:1 or more on every surface", () => {
    const text = ["--halo-text-main", "--halo-text-muted", "--halo-accent-ink"];
    for (const color of [...text.map((t) => tokens[t]), ...states]) {
      for (const surface of surfaces) {
        expect(contrast(color, surface), `${color} on ${surface}`).toBeGreaterThanOrEqual(4.5);
      }
    }
  });

  it("reads on its band and its accent", () => {
    const band = contrast(tokens["--blog-on-band"], tokens["--blog-band"]);
    const accent = contrast(tokens["--halo-on-accent"], tokens["--halo-accent"]);
    expect(band).toBeGreaterThanOrEqual(4.5);
    expect(accent).toBeGreaterThanOrEqual(4.5);
  });
});

describe("themes", () => {
  it("round-trips a colour through OKLCH", () => {
    for (const hex of THEMES.flatMap((theme) => theme.swatches)) {
      expect(toHex(toOklch(hex))).toBe(hex);
    }
  });

  it("matches the committed stylesheet and the backend's themes", () => {
    const css = readFileSync(new URL("../styles/themes.css", import.meta.url), "utf8");
    expect(css, "run `yarn themes`").toBe(themeCss(PLATES));
    const json = readFileSync(
      new URL("../../../../backend/src/themes.json", import.meta.url),
      "utf8",
    );
    expect(json, "run `yarn themes`").toBe(themesJson(THEMES));
  });
});
