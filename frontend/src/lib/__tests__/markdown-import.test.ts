import { describe, expect, it } from "vitest";

import { missingImages, placeImage, splitTitle } from "../markdown-import.ts";

describe("splitTitle", () => {
  it("lifts a leading heading out of the text", () => {
    expect(splitTitle("# Run Qwen4\n\nText")).toEqual({ title: "Run Qwen4", body: "Text" });
  });

  it("leaves a text without one alone", () => {
    expect(splitTitle("Text\n\n# Later")).toEqual({ title: "", body: "Text\n\n# Later" });
    expect(splitTitle("## Smaller")).toEqual({ title: "", body: "## Smaller" });
  });
});

const TEXT = `![panda](./pics/a%20panda.png "hi") and <img width="400" src="pics/b.png">
![done](/api/images/1)

\`\`\`md
![example](example.png)
\`\`\`
`;

describe("images", () => {
  it("lists what is still to upload, by file name, outside code", () => {
    expect(missingImages(TEXT)).toEqual(["a panda.png", "b.png"]);
  });

  it("replaces the path and keeps the rest of the reference", () => {
    const placed = placeImage(
      placeImage(TEXT, "a panda.png", "/api/images/2"),
      "b.png",
      "/api/images/3",
    );
    expect(placed).toContain('![panda](/api/images/2 "hi")');
    expect(placed).toContain('<img width="400" src="/api/images/3">');
    expect(missingImages(placed)).toEqual([]);
  });

  it("changes nothing for an unknown name", () => {
    expect(placeImage(TEXT, "c.png", "/api/images/4")).toBe(TEXT);
  });
});
