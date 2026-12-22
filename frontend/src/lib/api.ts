/** The backend's JSON API. Types mirror backend/src/{session,posts,images,oauth}.rs. */

export type User = { id: string; name: string };

/** `any_name` is the local version's sign-in form; otherwise an identity provider has it. */
export type Me = { user: User | null; any_name: boolean };

export type PostSummary = {
  id: string;
  slug: string | null;
  title: string;
  excerpt: string;
  minutes: number;
  theme: string;
  public: boolean;
  published_at: string | null;
  updated_at: string;
  author: string;
  mine: boolean;
};

export type ReadPost = PostSummary & { html: string };

export type PostSource = {
  id: string;
  slug: string | null;
  title: string;
  body: string;
  theme: string;
  public: boolean;
  version: number;
  published_at: string | null;
};

export type PostUpdate = Pick<PostSource, "title" | "body" | "theme" | "public" | "version"> & {
  published: boolean;
};

/** An app that may edit this person's posts. */
export type Connection = {
  id: string;
  client_name: string;
  created_at: string;
  last_used_at: string | null;
  expires_at: string;
};

/** Which app asks to be connected; `host` is set when it isn't on this computer. */
export type Asking = { name: string; host: string | null };

type ErrorBody = { error?: string };

export class ApiError extends Error {
  readonly status: number;

  constructor(status: number, message: string) {
    super(message);
    this.name = "ApiError";
    this.status = status;
  }
}

export const messageOf = (error: unknown): string =>
  error instanceof Error ? error.message : String(error);

const request = async (path: string, init?: RequestInit): Promise<Response> => {
  const response = await fetch(path, init);
  if (!response.ok) {
    const body: ErrorBody = await response.json().catch(() => ({}));
    throw new ApiError(response.status, body.error ?? `the server answered ${response.status}`);
  }
  return response;
};

const get = async <T>(path: string): Promise<T> => (await request(path)).json();

const send = (method: string, path: string, body: object): Promise<Response> =>
  request(path, {
    method,
    headers: { "content-type": "application/json" },
    body: JSON.stringify(body),
  });

export const api = {
  me: () => get<Me>("/api/me"),
  signIn: async (name: string): Promise<User> =>
    (await (await send("POST", "/auth/dev", { name })).json()).user,
  signOut: () => send("POST", "/auth/logout", {}),
  posts: () => get<PostSummary[]>("/api/posts"),
  read: (slug: string) => get<ReadPost>(`/api/read/${encodeURIComponent(slug)}`),
  source: (id: string) => get<PostSource>(`/api/posts/${id}`),
  version: async (id: string): Promise<number> =>
    (await get<{ version: number }>(`/api/posts/${id}/version`)).version,
  create: async (): Promise<PostSource> => (await send("POST", "/api/posts", {})).json(),
  update: async (id: string, update: PostUpdate): Promise<PostSource> =>
    (await send("PUT", `/api/posts/${id}`, update)).json(),
  remove: (id: string) => send("DELETE", `/api/posts/${id}`, {}),
  preview: async (body: string): Promise<string> =>
    (await (await send("POST", "/api/preview", { body })).json()).html,
  upload: async (id: string, file: File): Promise<string> => {
    const response = await request(`/api/posts/${id}/images`, {
      method: "POST",
      headers: { "content-type": file.type || "application/octet-stream" },
      body: file,
    });
    return (await response.json()).url;
  },
  connections: () => get<Connection[]>("/api/connections"),
  disconnect: (id: string) => send("DELETE", `/api/connections/${id}`, {}),
  /** `ask` is the query an app opened /connect/allow with. */
  asking: (ask: URLSearchParams) => get<Asking>(`/api/oauth/asking?${ask}`),
  /** Where to send the browser with the answer. */
  answer: async (ask: URLSearchParams, answer: "allow" | "refuse"): Promise<string> =>
    (await (await send("POST", `/api/oauth/${answer}`, Object.fromEntries(ask))).json()).redirect,
};
