/** Who can read a post. The backend's MCP tools use the same three names. */
export type Audience = "author" | "members" | "everyone";

export const audienceOf = (post: { published_at: string | null; public: boolean }): Audience => {
  if (post.published_at === null) {
    return "author";
  }
  return post.public ? "everyone" : "members";
};

export const AUDIENCES: Record<Audience, { name: string; hint: string }> = {
  everyone: { name: "public", hint: "anyone, without signing in" },
  members: { name: "members only", hint: "anyone who can sign in here" },
  author: { name: "only you", hint: "back to a draft" },
};
