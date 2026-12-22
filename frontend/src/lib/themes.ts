/**
 * The colour themes an author can give a post. All but halo are plates of Sanzo
 * Wada's "A Dictionary of Color Combinations" (1933), named by plate number.
 * Colour data: colorcombinations.org, CC BY 4.0.
 *
 * `yarn themes` turns these into styles/themes.css and backend/src/themes.json.
 */

export type Theme = {
  id: string;
  name: string;
  swatches: string[];
};

/** Which swatch plays which part. Everything else is derived from these. */
export type Roles = {
  /** Tints the page and the cards. */
  paper: string;
  /** Tints the text in light, and the page in dark. */
  ink: string;
  accent: string;
  link: string;
  /** The title band and the text on it. */
  band: string;
  onBand: string;
};

export type Plate = Theme & { roles: Roles };

export const PLATES: Plate[] = [
  {
    id: "126",
    name: "ochre & blue",
    swatches: ["#ebd3a2", "#e2b540", "#1c4286"],
    roles: {
      paper: "#ebd3a2",
      ink: "#1c4286",
      accent: "#e2b540",
      link: "#1c4286",
      band: "#1c4286",
      onBand: "#ebd3a2",
    },
  },
  {
    id: "155",
    name: "vermilion & teal",
    swatches: ["#eb5324", "#00978d", "#051230"],
    roles: {
      paper: "#00978d",
      ink: "#051230",
      accent: "#eb5324",
      link: "#00978d",
      band: "#051230",
      onBand: "#eb5324",
    },
  },
  {
    id: "273",
    name: "pink & plum",
    swatches: ["#f9c1ce", "#7d133a", "#a36752", "#b6bfc1"],
    roles: {
      paper: "#f9c1ce",
      ink: "#7d133a",
      accent: "#7d133a",
      link: "#7d133a",
      band: "#7d133a",
      onBand: "#f9c1ce",
    },
  },
  {
    id: "307",
    name: "carmine & lavender",
    swatches: ["#cc1236", "#b5b1d8", "#a36aa5", "#501345"],
    roles: {
      paper: "#b5b1d8",
      ink: "#501345",
      accent: "#cc1236",
      link: "#a36aa5",
      band: "#501345",
      onBand: "#b5b1d8",
    },
  },
  {
    id: "348",
    name: "olive & forest",
    swatches: ["#c1c494", "#437742", "#253122", "#501345"],
    roles: {
      paper: "#c1c494",
      ink: "#253122",
      accent: "#437742",
      link: "#437742",
      band: "#253122",
      onBand: "#c1c494",
    },
  },
];

const HALO: Theme = {
  id: "halo",
  name: "halo",
  swatches: ["#f78f08", "#d9d9d9", "#767676", "#252525"],
};

export const THEMES: Theme[] = [HALO, ...PLATES];

export const themeOf = (id: string): Theme => THEMES.find((theme) => theme.id === id) ?? HALO;
