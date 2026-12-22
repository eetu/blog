import { writeFileSync } from "node:fs";

import { themeCss, themesJson } from "../src/lib/theme-css.ts";
import { PLATES, THEMES } from "../src/lib/themes.ts";

writeFileSync(new URL("../src/lib/styles/themes.css", import.meta.url), themeCss(PLATES));
writeFileSync(new URL("../../backend/src/themes.json", import.meta.url), themesJson(THEMES));
