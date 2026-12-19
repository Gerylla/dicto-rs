import { test, open, assert, eq } from "./harness.mjs";

const app = `page "Guild"
remember contact as "Novus Orbis"
show button "Copy name"
when button is clicked:
    copy contact
    notify "Name copied" in green
`;

test("copy: puts the text on the clipboard, then the next actions run", async (page, context) => {
  await context.grantPermissions(["clipboard-read", "clipboard-write"]);
  await open(page, app);
  await page.click("text=Copy name");
  await page.waitForSelector("text=Name copied");
  eq(await page.evaluate(() => navigator.clipboard.readText()), "Novus Orbis", "clipboard");
});

test("copy: if copying fails, an error shows and the next actions don't run", async (page) => {
  await page.addInitScript(() => {
    Object.defineProperty(navigator, "clipboard", { value: { writeText: () => Promise.reject(new Error("denied")) } });
    document.execCommand = () => false;
  });
  await open(page, app);
  await page.click("text=Copy name");
  await page.waitForSelector(".dicto-toast");
  const toasts = await page.$$eval(".dicto-toast", (ts) => ts.map((t) => t.textContent));
  eq(toasts.join("|"), "Copying didn't work.", "only the error");
});

test("copy: falls back to the old way without the clipboard API", async (page) => {
  await page.addInitScript(() => {
    Object.defineProperty(navigator, "clipboard", { value: undefined });
    window.__copied = null;
    document.execCommand = (cmd) => { window.__copied = document.activeElement.value; return cmd === "copy"; };
  });
  await open(page, app);
  await page.click("text=Copy name");
  await page.waitForSelector("text=Name copied");
  eq(await page.evaluate(() => window.__copied), "Novus Orbis", "copied via execCommand");
  assert(!(await page.$("textarea")), "the helper field is gone again");
});
