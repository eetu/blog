import { ApiError, api, messageOf, type PostSource } from "./api.ts";
import { AUDIENCES, type Audience, audienceOf } from "./audience.ts";
import { missingImages, placeImage, splitTitle } from "./markdown-import.ts";

type Fields = Pick<PostSource, "title" | "body" | "theme">;

/** What went wrong, and what the author can do about it. */
export type Trouble = {
  text: string;
  /** `other` is about something else than the text, and stays through its saves. */
  kind: "unsaved" | "conflict" | "signed-out" | "untitled" | "other";
  retry?: () => void;
};

const NOW: Record<Audience, string> = {
  everyone: "now public",
  members: "now members only",
  author: "now a draft, only you can read it",
};

const FIELDS = ["title", "body", "theme"] as const;

const fieldsOf = ({ title, body, theme }: Fields): Fields => ({ title, body, theme });

const isMarkdown = (file: File): boolean => /\.(md|markdown)$/i.test(file.name);

const isStatus = (error: unknown, status: number): boolean =>
  error instanceof ApiError && error.status === status;

/**
 * One post being edited: its text, what is saved of it, and who can read it. The
 * audience is always the server's, never a choice that isn't in force yet.
 */
export class Editor {
  readonly id: string;
  title = $state("");
  body = $state("");
  theme = $state("halo");
  slug = $state<string | null>(null);
  audience = $state<Audience>("author");
  saving = $state(false);
  uploading = $state(0);
  trouble = $state.raw<Trouble | null>(null);
  /** The text on screen came from elsewhere, and nothing was saved here since. */
  updated = $state(false);
  /** For screen readers: what the author's own action led to. */
  told = $state("");
  #version = 0;
  #saved = $state.raw<Fields>({ title: "", body: "", theme: "halo" });
  #last: Promise<unknown> = Promise.resolve();

  published = $derived(this.audience !== "author");
  dirty = $derived(
    this.title !== this.#saved.title ||
      this.body !== this.#saved.body ||
      this.theme !== this.#saved.theme,
  );
  empty = $derived(this.title === "" && this.body === "");
  missing = $derived(missingImages(this.body));

  constructor(source: PostSource) {
    this.id = source.id;
    this.#load(source);
  }

  #load = (source: PostSource) => {
    Object.assign(this, fieldsOf(source));
    this.#saved = fieldsOf(source);
    this.#version = source.version;
    this.#standing(source);
  };

  #standing = (source: PostSource) => {
    this.slug = source.slug;
    this.audience = audienceOf(source);
  };

  /** One request at a time; the next waits for the one before it. */
  #inTurn = <T>(task: () => Promise<T>): Promise<T> => {
    const run = this.#last.then(async () => {
      this.saving = true;
      try {
        return await task();
      } finally {
        this.saving = false;
      }
    });
    this.#last = run.catch(() => {});
    return run;
  };

  /** Saves the text on screen for whoever can read it now; typing meanwhile stays dirty. */
  save = (): Promise<boolean> =>
    this.#inTurn(async () => {
      if (!this.dirty) {
        if (this.trouble?.kind === "unsaved") {
          this.trouble = null;
        }
        return true;
      }
      const sent = fieldsOf(this);
      try {
        const source = await api.update(this.id, {
          ...sent,
          public: this.audience === "everyone",
          published: this.published,
          version: this.#version,
        });
        this.#saved = sent;
        this.updated = false;
        this.#version = source.version;
        this.#standing(source);
        if (this.trouble?.kind === "unsaved") {
          this.told = "saved";
        }
        if (this.trouble?.kind !== "other") {
          this.trouble = null;
        }
        return true;
      } catch (error) {
        this.trouble = await this.#unsaved(error);
        return false;
      }
    });

  #unsaved = async (error: unknown): Promise<Trouble> => {
    const retry = () => this.save();
    if (isStatus(error, 401)) {
      return { kind: "signed-out", text: "not saved: you are signed out", retry };
    }
    // The address being taken is a 409 as well, and that one can be tried again.
    if (isStatus(error, 409)) {
      const now = await api.source(this.id).catch(() => null);
      if (now && now.version !== this.#version) {
        return { kind: "conflict", text: "changed elsewhere, not saved" };
      }
    }
    return { kind: "unsaved", text: `not saved: ${messageOf(error)}`, retry };
  };

  /**
   * Changes who can read the post, at once. The text goes along as the server has
   * it, so edits on screen stay unsaved, and this works during a conflict too.
   */
  setAudience = (audience: Audience): Promise<boolean> =>
    this.#inTurn(async () => {
      try {
        const now = await api.source(this.id);
        const source = await api.update(this.id, {
          ...fieldsOf(now),
          public: audience === "everyone",
          published: audience !== "author",
          version: now.version,
        });
        if (now.version === this.#version) {
          this.#version = source.version;
        }
        this.#standing(source);
        if (this.trouble?.kind !== "conflict") {
          this.trouble = null;
        }
        this.told = NOW[audience];
        return true;
      } catch (error) {
        const still = this.audience === "author" ? "a draft" : AUDIENCES[this.audience].name;
        const text = `still ${still}: ${messageOf(error)}`;
        this.trouble = { kind: "other", text, retry: () => this.setAudience(audience) };
        return false;
      }
    });

  /**
   * Takes over a version saved elsewhere, and says whether the text changed. Unsaved
   * text here is kept, and becomes a conflict only if the other text changed too.
   */
  follow = async (): Promise<boolean> => {
    await this.#last;
    const seen = this.#version;
    const waits = () => this.saving || this.#version !== seen || this.trouble?.kind === "conflict";
    try {
      if (waits() || (await api.version(this.id)) === seen) {
        return false;
      }
      const now = await api.source(this.id);
      if (waits() || now.version <= seen) {
        return false;
      }
      const theirs = fieldsOf(now);
      if (FIELDS.every((field) => theirs[field] === this.#saved[field])) {
        this.#version = now.version;
        this.#standing(now);
        return false;
      }
      if (this.dirty) {
        this.trouble = { kind: "conflict", text: "changed elsewhere, not saved" };
        return false;
      }
      this.#load(now);
      this.updated = true;
      return true;
    } catch {
      // The next look, or the next save, finds out.
      return false;
    }
  };

  /** Ends a conflict: the other version replaces the text here, or the other way round. */
  resolve = async (keep: "theirs" | "mine"): Promise<boolean> => {
    try {
      const now = await api.source(this.id);
      if (keep === "theirs") {
        this.#load(now);
      } else {
        this.#saved = fieldsOf(now);
        this.#version = now.version;
        this.#standing(now);
      }
      this.trouble = null;
    } catch (error) {
      this.trouble = { kind: "conflict", text: `not saved: ${messageOf(error)}` };
      return false;
    }
    return this.save();
  };

  /**
   * Takes Markdown files and images together. An image the text already refers to
   * lands there; the rest go through `insert`, at the caret.
   */
  addFiles = async (files: File[], insert: (text: string) => void) => {
    if (this.trouble?.kind === "other") {
      this.trouble = null;
    }
    for (const file of files.filter(isMarkdown)) {
      const { title, body } = splitTitle(await file.text());
      this.title ||= title;
      if (this.body.trim() === "") {
        this.body = body;
      } else {
        insert(body);
      }
    }
    for (const file of files.filter((f) => !isMarkdown(f))) {
      this.uploading += 1;
      try {
        const url = await api.upload(this.id, file);
        const placed = placeImage(this.body, file.name, url);
        if (placed === this.body) {
          insert(`![${file.name.replace(/\.\w+$/, "")}](${url})`);
        } else {
          this.body = placed;
        }
      } catch (error) {
        this.trouble = { kind: "other", text: `${file.name}: ${messageOf(error)}` };
      } finally {
        this.uploading -= 1;
      }
    }
  };
}
