// Tests for the Dicto runtime in a real browser (Chromium via Playwright).
//
//   cargo build
//   cd tests/browser && npm install && npx playwright install chromium
//   npm test                 # all tests
//   npm test -- anchors      # only tests whose name contains "anchors"
//
// Each test compiles a small Dicto app with the real compiler (`target/debug/dicto`,
// or the path in DICTO), serves it over HTTP and drives it in the browser.

import { chromium } from "playwright";
import fs from "node:fs";
import { tests, assert, stop } from "./harness.mjs";

const here = import.meta.dirname;
for (const f of fs.readdirSync(here).filter((f) => f.endsWith(".test.mjs")).sort()) {
  await import(`./${f}`);
}
for (const f of fs.readdirSync(here).filter((f) => f.endsWith(".test.mjs")).sort()) {
  await import(`./${f}`);
}

const filter = process.argv[2];
const browser = await chromium.launch(process.env.DICTO_CHROME ? { executablePath: process.env.DICTO_CHROME } : {});
let failed = 0;
for (const t of tests) {
  if (filter && !t.name.includes(filter)) continue;
  const context = await browser.newContext({ viewport: { width: 900, height: 500 } });
  const page = await context.newPage();
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  try {
    await t.fn(page, context);
    assert(errors.length === 0, `errors in the page: ${errors.join("; ")}`);
    console.log(`  ok   ${t.name}`);
  } catch (e) {
    failed++;
    console.log(`  FAIL ${t.name}\n       ${e.message.split("\n").join("\n       ")}`);
  }
  await context.close();
}
await browser.close();
stop();
console.log(failed ? `\n${failed} test(s) failed` : "\nall tests passed");
process.exit(failed ? 1 : 0);
