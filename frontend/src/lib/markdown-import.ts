/** Text work behind importing a Markdown file together with its images. */

const IMAGE = /!\[[^\]]*\]\(\s*<?([^)\s>]+)>?[^)]*\)|<img\b[^>]*?\bsrc=["']([^"']+)["'][^>]*>/gi;
const FENCED_CODE = /^(`{3,}|~{3,})[^\n]*\n[\s\S]*?^\1[^\n]*$/gm;
const UPLOADED = "/api/images/";

const fileName = (path: string): string => {
  const name = path.split(/[?#]/)[0].split("/").pop() ?? path;
  try {
    return decodeURIComponent(name);
  } catch {
    return name;
  }
};

/** A leading `# Heading` is the post's title, which the page shows on its own. */
export const splitTitle = (markdown: string): { title: string; body: string } => {
  const match = /^\s*#[ \t]+(.+?)[ \t]*#*[ \t]*(?:\r?\n|$)/.exec(markdown);
  return match
    ? { title: match[1], body: markdown.slice(match[0].length).trimStart() }
    : { title: "", body: markdown };
};

/** File names of the images the text refers to that aren't uploaded yet. */
export const missingImages = (markdown: string): string[] => {
  const paths = [...markdown.replace(FENCED_CODE, "").matchAll(IMAGE)].map((m) => m[1] ?? m[2]);
  return [...new Set(paths.filter((path) => !path.startsWith(UPLOADED)).map(fileName))];
};

/** Points every reference to `name` at `url`; the text is unchanged if there is none. */
export const placeImage = (markdown: string, name: string, url: string): string =>
  markdown.replace(IMAGE, (reference: string, link?: string, src?: string) => {
    const path = link ?? src ?? "";
    const matches = !path.startsWith(UPLOADED) && fileName(path) === name;
    return matches ? reference.replace(path, url) : reference;
  });
