import { test, open, assert, eq } from "./harness.mjs";

const filler = (n) => Array.from({ length: n }, (_, i) => `show "Line ${i + 1}"`).join("\n");

const landing = `page "Guild"
show link "About" to "#about-us"
show link "Contact" to "#contact"
show heading "About us"
${filler(40)}
show heading "FAQ"
show heading "FAQ"
${filler(40)}
show heading "Contact"
${filler(40)}
`;

// How far is the element from the top of the window? 0 = scrolled to it.
const offset = (page, id) => page.evaluate((id) => Math.round(document.getElementById(id).getBoundingClientRect().top), id);
const settle = (page) => page.waitForTimeout(150);

test("anchors: headings get ids from their text", async (page) => {
  await open(page, landing);
  const ids = await page.$$eval("h1", (hs) => hs.map((h) => h.id));
  eq(ids.join(" "), "about-us faq faq-2 contact", "heading ids");
});

test("anchors: a link to #contact scrolls there and stays", async (page) => {
  await open(page, landing);
  await page.click("text=Contact");
  await settle(page);
  eq(new URL(page.url()).hash, "#contact", "hash");
  assert(Math.abs(await offset(page, "contact")) < 5, "the heading should be at the top of the window");
  assert(await page.evaluate(() => scrollY) > 100, "the page must not jump back to the top");
});

test("anchors: opening the page with #contact scrolls there", async (page) => {
  await open(page, landing, { hash: "#contact" });
  await settle(page);
  assert(Math.abs(await offset(page, "contact")) < 5, "the heading should be at the top of the window");
});

test("anchors: back button returns to the previous anchor", async (page) => {
  await open(page, landing);
  await page.click("text=Contact");
  await settle(page);
  await page.evaluate(() => { location.hash = "#about-us"; });
  await settle(page);
  assert(Math.abs(await offset(page, "about-us")) < 5, "at #about-us");
  await page.goBack();
  await settle(page);
  eq(new URL(page.url()).hash, "#contact", "hash after back");
  assert(Math.abs(await offset(page, "contact")) < 5, "back at #contact");
});

test("anchors: #top goes to the top", async (page) => {
  await open(page, landing + `show link "Up" to "#top"\n`);
  await page.click("text=Contact");
  await settle(page);
  await page.click("text=Up");
  await settle(page);
  eq(await page.evaluate(() => scrollY), 0, "scroll position");
});

const pages = `page "App"
screen "Start":
    show heading "Welcome"
    show link "Go to the end" to "#the-end"
    ${filler(40).split("\n").join("\n    ")}
    show heading "The end"
    ${filler(40).split("\n").join("\n    ")}
screen "Help":
    show heading "Help topics"
    ${filler(40).split("\n").join("\n    ")}
    show heading "Last topic"
    show link "Up" to "#help-topics"
`;

test("anchors: an anchor stays on the current page", async (page) => {
  await open(page, pages, { hash: "#/help" });
  await page.click("text=Up");
  await settle(page);
  eq(new URL(page.url()).hash, "#help-topics", "hash");
  assert(await page.isVisible("#last-topic"), "still on the Help page");
  assert(!(await page.isVisible("#welcome")), "the Start page is not shown");
});

test("anchors: back from an anchor keeps its page, back again changes the page", async (page) => {
  await open(page, pages);
  await page.click("text=Go to the end");
  await settle(page);
  await page.click(".dicto-nav-link >> text=Help");
  await settle(page);
  assert(await page.isVisible("#help-topics"), "on Help");
  eq(await page.evaluate(() => scrollY), 0, "a new page starts at the top");
  await page.goBack();
  await settle(page);
  eq(new URL(page.url()).hash, "#the-end", "hash after back");
  assert(await page.isVisible("#welcome"), "back on Start");
  assert(Math.abs(await offset(page, "the-end")) < 5, "scrolled to #the-end");
});

test("anchors: page links still work", async (page) => {
  await open(page, pages);
  await page.click(".dicto-nav-link >> text=Help");
  await settle(page);
  eq(new URL(page.url()).hash, "#/help", "hash");
  assert(await page.isVisible("#help-topics"), "on Help");
});
