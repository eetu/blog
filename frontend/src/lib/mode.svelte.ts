/** Light, dark, or the system's. Written to `<html data-theme>`, which halo.css reads. */

const KEY = "blog:mode";
const MODES = ["auto", "light", "dark"] as const;
type Mode = (typeof MODES)[number];

const stored = (): Mode => {
  try {
    return MODES.find((mode) => mode === localStorage.getItem(KEY)) ?? "auto";
  } catch {
    return "auto";
  }
};

class ColorMode {
  current = $state<Mode>(stored());

  set = (mode: Mode) => {
    this.current = mode;
    try {
      localStorage.setItem(KEY, mode);
    } catch {
      // Without storage the choice lasts until the reload.
    }
  };
}

export const mode = new ColorMode();
