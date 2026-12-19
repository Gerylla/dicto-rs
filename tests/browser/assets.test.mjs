import fs from "node:fs";
import path from "node:path";
import { test, build, assert, eq } from "./harness.mjs";

// a real 2x2 PNG and a real font, so the browser can tell whether they loaded
const png = Buffer.from("iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAIAAAD91JpzAAAAFklEQVR4nGP4z8DAwMDAxMDAwMDAAAANHQEDK+mmyAAAAABJRU5ErkJggg==", "base64");
const font = fs.readFileSync(path.join(import.meta.dirname, "../../examples/website/unbounded-latin-700-normal.woff2"));

const project = {
  "styles/site.css": `@font-face{font-family:"Gilde";src:url("../fonts/gilde.woff2") format("woff2")}
.dicto-heading{font-family:"Gilde"}
.dicto-card.is-hero{background:url(img/papier.png)}`,
  "styles/img/papier.png": png,
  "fonts/gilde.woff2": font,
  "assets/bilder/wappen.png": png,
  "fotos/anna.png": png,
  "fotos/bert.png": png,
  "fotos/liste.txt": "nicht mitnehmen",
  "public/robots.txt": "User-agent: *\n",
  "public/og/vorschau.png": png,
  "package.json": "{}",
  "links.json": "{}",
  "notizen.txt": "intern",
};

const src = `page "Gilde"
theme "styles/site.css"
remember leute as "anna", "bert"
show heading "Willkommen"
show card as "hero":
    show image "assets/bilder/wappen.png"
for each name in leute:
    show image "fotos/{name}.png"
`;

test("assets: build copies what the app uses, with folders", async (page) => {
  const app = build(src, project);
  const files = (dir, base = "") => fs.readdirSync(dir, { withFileTypes: true }).flatMap((e) =>
    e.isDirectory() ? files(path.join(dir, e.name), `${base}${e.name}/`) : [`${base}${e.name}`]);
  eq(files(app.out).sort().join(" "),
    "assets/bilder/wappen.png fonts/gilde.woff2 fotos/anna.png fotos/bert.png index.html og/vorschau.png robots.txt styles/img/papier.png",
    "files in the build");

  await page.goto(app.url);
  await page.waitForSelector(".dicto-content");
  await page.waitForFunction(() => [...document.images].every((i) => i.complete));
  const sizes = await page.$$eval("img", (imgs) => imgs.map((i) => i.naturalWidth));
  eq(sizes.join(","), "2,2,2", "all images load");
  assert(await page.evaluate(async () => { await document.fonts.ready; return document.fonts.check('16px "Gilde"'); }), "the theme font loads");
  const bg = await page.$eval(".is-hero", (c) => getComputedStyle(c).backgroundImage);
  assert(bg.includes("styles/img/papier.png"), `background from the theme: ${bg}`);
  const ok = await page.evaluate(async () => (await fetch("img-check", { method: "HEAD" })).status);
  assert(ok === 404, "unknown files are not there");
});
