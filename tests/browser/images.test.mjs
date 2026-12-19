import { test, open, eq } from "./harness.mjs";

test("images: described as sets the alternative text", async (page) => {
  await open(page, `page "Guild"
remember people as "Anna", "Bert"
show image "crest.png" described as "Our crest"
show image "ornament.svg"
for each name in people:
    show image "photos/{name}.png" described as "Photo of {name}"
`);
  const alts = await page.$$eval("img", (imgs) => imgs.map((i) => i.getAttribute("alt")));
  eq(JSON.stringify(alts), JSON.stringify(["Our crest", "", "Photo of Anna", "Photo of Bert"]), "alt texts");
});
