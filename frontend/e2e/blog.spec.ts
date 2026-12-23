import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";

import { type Browser, expect, type Page, test } from "@playwright/test";

const ICON = readFileSync(new URL("../static/icon-192.png", import.meta.url));

const signIn = async (page: Page, name: string) => {
  await page.goto("/sign-in");
  await page.getByLabel("name").fill(name);
  await page.getByRole("button", { name: "sign in" }).click();
  await expect(page.getByRole("button", { name: "write" })).toBeVisible();
};

const publish = async (page: Page) => {
  await page.getByRole("button", { name: "publish" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "publish" }).click();
};

const stranger = async (browser: Browser): Promise<Page> => (await browser.newContext()).newPage();

test("a post goes from imported file to public page", async ({ page, browser }) => {
  const problems: string[] = [];
  page.on("console", (message) => {
    if (message.type() === "error") {
      problems.push(message.text());
    }
  });

  await signIn(page, "Aino Author");
  await page.getByRole("button", { name: "write" }).click();

  // A Markdown file and the image it points at, picked together.
  await page.locator("input[type=file]").setInputFiles([
    {
      name: "wheel.md",
      mimeType: "text/markdown",
      buffer: Buffer.from(
        "# At the wheel\n\nHello.\n\n![a wheel](pics/wheel.png)\n\n![x](gone.png)",
      ),
    },
    { name: "wheel.png", mimeType: "image/png", buffer: ICON },
  ]);
  await expect(page.getByLabel("title")).toHaveValue("At the wheel");
  await expect(page.getByText("not uploaded yet: gone.png")).toBeVisible();
  const preview = page.getByRole("region", { name: "preview" });
  await expect(preview.getByAltText("a wheel")).toHaveJSProperty("naturalWidth", 192);

  await page.getByLabel("vermilion & teal").check({ force: true });
  await expect(page.getByText("saved", { exact: true })).toBeVisible();
  await page.reload();
  await expect(page.getByLabel("vermilion & teal")).toBeChecked();

  await publish(page);
  await expect(page).toHaveURL(/\/posts\/at-the-wheel$/);
  await expect(page.locator("html")).toHaveAttribute("data-post-theme", "155");
  await expect(page.getByText("members only")).toBeVisible();

  const outside = await stranger(browser);
  await outside.goto("/posts/at-the-wheel");
  await expect(outside.getByText("there is no public post here")).toBeVisible();

  await page.getByRole("link", { name: "edit" }).click();
  await page.getByRole("button", { name: "who can read this: members only" }).click();
  await page.getByRole("button", { name: /^public/ }).click();
  await page.getByRole("button", { name: "make public" }).click();
  await expect(page.getByRole("button", { name: "who can read this: public" })).toBeFocused();

  await outside.goto("/");
  await outside.getByRole("link", { name: /At the wheel/ }).click();
  await expect(outside.getByRole("heading", { name: "At the wheel" })).toBeVisible();
  await expect(outside.getByAltText("a wheel")).toHaveJSProperty("naturalWidth", 192);
  await expect(outside.getByRole("link", { name: "edit" })).toHaveCount(0);

  expect(problems).toEqual([]);
});

test("a heading's link stays beside its text", async ({ page }) => {
  await signIn(page, "Hilla Heading");
  await page.getByRole("button", { name: "write" }).click();
  await page.locator("input[type=file]").setInputFiles({
    name: "links.md",
    mimeType: "text/markdown",
    buffer: Buffer.from(
      "# Links\n\n## Further reading\n\nText.\n\n## A heading long enough to take two lines on a phone\n\nText.",
    ),
  });
  await expect(page.getByText("saved", { exact: true })).toBeVisible();
  await publish(page);
  await expect(page).toHaveURL(/\/posts\/links$/);

  for (const width of [390, 1440]) {
    await page.setViewportSize({ width, height: 800 });
    for (const name of [/Further reading/, /A heading long enough/]) {
      const heading = page.getByRole("heading", { name });
      await heading.hover();
      const link = heading.locator("a.anchor");
      await expect(link).toHaveCSS("opacity", "1");
      const [text, hash] = [await heading.boundingBox(), await link.boundingBox()];
      expect(hash?.x).toBeGreaterThanOrEqual(0);
      expect((hash?.x ?? 0) + (hash?.width ?? 0)).toBeLessThanOrEqual((text?.x ?? 0) + 0.5);
    }
  }
});

test("a published post asks before unsaved changes are lost", async ({ page }) => {
  await signIn(page, "Reino Reader");
  await page.getByRole("button", { name: "write" }).click();
  await page.getByLabel("title").fill("Second thoughts");
  await page.getByLabel("post in markdown").fill("One.");
  await publish(page);
  await page.getByRole("link", { name: "edit" }).click();

  await page.getByLabel("post in markdown").fill("Two.");
  await page.getByRole("link", { name: "blog, front page" }).click();
  await page.getByRole("button", { name: "cancel" }).click();
  await expect(page.getByLabel("post in markdown")).toHaveValue("Two.");

  await page.getByRole("link", { name: "blog, front page" }).click();
  await page.getByRole("button", { name: "leave" }).click();
  await page.getByRole("link", { name: /Second thoughts/ }).click();
  await expect(page.getByText("One.")).toBeVisible();

  await page.getByRole("link", { name: "edit" }).click();
  await page.getByRole("button", { name: "more" }).click();
  await page.getByRole("button", { name: "delete" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "delete" }).click();
  await expect(page).toHaveURL("/");
  await expect(page.getByRole("link", { name: /Second thoughts/ })).toHaveCount(0);
});

test("a draft outlives a failed save, a change elsewhere and a trip out", async ({ page }) => {
  await signIn(page, "Dora Draft");
  await page.getByRole("button", { name: "write" }).click();
  const title = page.getByLabel("title");
  const body = page.getByLabel("post in markdown");
  const status = page.locator(".status");

  await page.getByRole("button", { name: "publish" }).click();
  await expect(page.getByText("give it a title first")).toBeVisible();
  await expect(title).toBeFocused();

  // One refused save, and the next keystroke tries again.
  await page.route("**/api/posts/*", (route) => route.fulfill({ status: 500, json: {} }), {
    times: 1,
  });
  await title.fill("Rough");
  await expect(page.getByText("not saved: the server answered 500")).toBeVisible();
  await body.fill("One.");
  await expect(status).toHaveText("saved");

  // Another tab gets there first, and this one only finds out as it saves.
  await page.route("**/version", (route) => route.abort());
  const other = await page.context().newPage();
  await other.goto(page.url());
  await other.getByLabel("post in markdown").fill("Theirs.");
  await expect(other.locator(".status")).toHaveText("saved");
  await body.fill("Mine.");
  await page.getByRole("button", { name: "resolve" }).click();
  await page.getByRole("button", { name: "load it" }).click();
  await expect(body).toHaveValue("Theirs.");

  // Leaving right after typing still saves.
  const address = page.url();
  await body.fill("Theirs and mine.");
  await page.getByRole("link", { name: "blog, front page" }).click();
  await expect(page).toHaveURL("/");
  await page.goto(address);
  await expect(body).toHaveValue("Theirs and mine.");
});

test("an open post follows changes made elsewhere", async ({ page }) => {
  await signIn(page, "Fia Follow");
  await page.getByRole("button", { name: "write" }).click();
  await page.getByLabel("title").fill("Followed");
  const body = page.getByLabel("post in markdown");
  const status = page.locator(".status");
  await body.fill("One. Two.");
  await expect(status).toHaveText("saved");
  await body.evaluate((area: HTMLTextAreaElement) => area.setSelectionRange(4, 4));

  const other = await page.context().newPage();
  const theirs = other.getByLabel("post in markdown");
  await other.goto(page.url());
  await theirs.fill("Zero. One. Two.");
  await expect(body).toHaveValue("Zero. One. Two.");
  await expect(status).toHaveText("updated");
  await expect(page.getByRole("region", { name: "preview" }).getByText("Zero.")).toBeVisible();
  expect(await body.evaluate((area: HTMLTextAreaElement) => area.selectionStart)).toBe(10);

  // A published post keeps unsaved text, and asks at once.
  await publish(page);
  await expect(page).toHaveURL(/\/posts\/followed$/);
  await page.getByRole("link", { name: "edit" }).click();
  await body.fill("Mine.");
  await other.reload();
  await theirs.fill("Theirs.");
  await other.getByRole("button", { name: "save", exact: true }).click();
  await expect(page.getByText("changed elsewhere, not saved")).toBeVisible();
  await expect(body).toHaveValue("Mine.");

  // A reader who comes back gets the latest text.
  const reader = await page.context().newPage();
  await reader.goto("/posts/followed");
  await expect(reader.getByText("Theirs.")).toBeVisible();
  await theirs.fill("Theirs again.");
  await other.getByRole("button", { name: "save", exact: true }).click();
  await expect(other.locator(".status")).toHaveText("saved");
  await reader.evaluate(() => window.dispatchEvent(new Event("focus")));
  await expect(reader.getByText("Theirs again.")).toBeVisible();
});

test("who reads a post changes without its unsaved text", async ({ page, browser }) => {
  await signIn(page, "Vera Visible");
  await page.getByRole("button", { name: "write" }).click();
  await page.getByLabel("title").fill("Two audiences");
  const body = page.getByLabel("post in markdown");
  await body.fill("Out there.");
  await publish(page);
  await page.getByRole("link", { name: "edit" }).click();

  await body.fill("Not yet.");
  await page.getByRole("button", { name: "who can read this: members only" }).click();
  await page.getByRole("button", { name: /^public/ }).click();
  await page.getByRole("button", { name: "make public" }).click();
  const outside = await stranger(browser);
  await outside.goto("/posts/two-audiences");
  await expect(outside.getByText("Out there.")).toBeVisible();

  await expect(page.getByText("not saved", { exact: true })).toBeVisible();
  await page.keyboard.press("ControlOrMeta+s");
  await expect(page.getByRole("button", { name: "save" })).toHaveAttribute("aria-disabled", "true");
  await outside.reload();
  await expect(outside.getByText("Not yet.")).toBeVisible();

  await page.getByRole("button", { name: "who can read this: public" }).click();
  await page.getByRole("button", { name: /^only you/ }).click();
  await page.getByRole("button", { name: "unpublish" }).click();
  await expect(page.getByRole("button", { name: "publish" })).toBeFocused();
  await outside.reload();
  await expect(outside.getByText("there is no public post here")).toBeVisible();
});

test("the profile menu holds the theme and sign out", async ({ page }) => {
  await signIn(page, "Tessa Theme");
  const profile = page.getByRole("button", { name: "profile: Tessa Theme" });
  const dark = page.getByRole("button", { name: "dark" });
  const html = page.locator("html");

  await profile.click();
  await dark.click();
  await expect(html).toHaveAttribute("data-theme", "dark");
  await page.keyboard.press("Escape");
  await expect(dark).toBeHidden();

  await page.reload();
  await expect(html).toHaveAttribute("data-theme", "dark");
  await profile.click();
  await expect(dark).toHaveAttribute("aria-pressed", "true");
  await page.getByRole("button", { name: "auto" }).click();
  await expect(html).not.toHaveAttribute("data-theme");

  await page.getByRole("button", { name: "sign out" }).click();
  await expect(page.getByRole("link", { name: "sign in" })).toBeVisible();
  await page.getByRole("button", { name: "settings" }).click();
  await expect(dark).toBeVisible();
});

test("an app is connected and disconnected", async ({ page, request }) => {
  const callback = "http://127.0.0.1:3011/status";
  const registered = await request.post("/oauth/register", {
    data: { client_name: "Test Agent", redirect_uris: [callback] },
  });
  const verifier = "a-verifier-that-is-long-enough-to-be-allowed-1234";
  const { client_id } = await registered.json();
  const ask = new URLSearchParams({
    response_type: "code",
    client_id,
    redirect_uri: callback,
    code_challenge: createHash("sha256").update(verifier).digest("base64url"),
    code_challenge_method: "S256",
    state: "a&b",
  });

  // The question waits behind the sign-in.
  await page.goto(`/connect/allow?${ask}`);
  await page.getByLabel("name").fill("Aili Agent");
  await page.getByRole("button", { name: "sign in" }).click();
  await expect(
    page.getByRole("heading", { name: "let Test Agent edit your posts?" }),
  ).toBeVisible();
  await page.getByRole("button", { name: "allow", exact: true }).click();
  await page.waitForURL(/code=/);
  const back = new URL(page.url()).searchParams;
  expect(back.get("state")).toBe("a&b");

  const code = back.get("code") ?? "";
  const token = await request.post("/oauth/token", {
    form: { grant_type: "authorization_code", client_id, code, code_verifier: verifier },
  });
  expect(token.ok()).toBe(true);

  await page.goto("/");
  await page.getByRole("button", { name: "profile: Aili Agent" }).click();
  await page.getByRole("link", { name: "write with an llm" }).click();
  await expect(page.getByText("http://127.0.0.1:3011/mcp", { exact: true })).toBeVisible();
  await page.getByRole("button", { name: "disconnect Test Agent" }).click();
  await expect(page.getByText("none yet.")).toBeVisible();
});
