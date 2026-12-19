import { test, open, assert, eq } from "./harness.mjs";

const faq = `page "FAQ"
remember clicks as 0
show link "Jump" to "#do-i-have-to-raid"
show button "Count"
when button is clicked:
    increase clicks by 1
show "Clicks: {clicks}"
show details "Are beginners welcome?":
    show "Yes, very."
show details "More" open:
    show "Open from the start."
${Array.from({ length: 30 }, (_, i) => `show "Line ${i}"`).join("\n")}
show details "Do I have to raid?":
    show "No, play when you like."
`;

const isOpen = (page, text) => page.$eval(`summary:text-is("${text}")`, (s) => s.parentElement.open);

test("details: closed by default, open with `open`, toggles on click", async (page) => {
  await open(page, faq);
  eq(await isOpen(page, "Are beginners welcome?"), false, "closed at first");
  assert(!(await page.isVisible("text=Yes, very.")), "answer hidden");
  eq(await isOpen(page, "More"), true, "`open` starts open");
  await page.click("summary >> text=Are beginners welcome?");
  assert(await page.isVisible("text=Yes, very."), "answer shown after a click");
});

test("details: re-rendering keeps what the visitor opened or closed", async (page) => {
  await open(page, faq);
  await page.click("summary >> text=Are beginners welcome?");
  await page.click("summary >> text=More");
  await page.click("text=Count");
  await page.click("text=Count");
  assert(await page.isVisible("text=Clicks: 2"), "the app re-rendered");
  eq(await isOpen(page, "Are beginners welcome?"), true, "still open");
  eq(await isOpen(page, "More"), false, "still closed");
});

test("details: works with the keyboard", async (page) => {
  await open(page, faq);
  await page.focus("summary >> text=Are beginners welcome?");
  await page.keyboard.press("Enter");
  eq(await isOpen(page, "Are beginners welcome?"), true, "Enter opens it");
});

test("details: a jump target opens the question", async (page) => {
  await open(page, faq);
  await page.click("text=Jump");
  await page.waitForTimeout(150);
  eq(await isOpen(page, "Do I have to raid?"), true, "opened");
  assert(await page.isVisible("text=No, play when you like."), "answer visible");
});
