// Lets the installed app update itself with the same installer, published on this computer as version 99.
// The app has to run with KADRIGO_UPDATES=http://127.0.0.1:8123 and --remote-debugging-port=9222.
// node scripts/test-update.mjs <installer> <folder for screenshots>
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { createServer } from "node:http";
import { chromium } from "playwright-core";

const [installer, pictures] = process.argv.slice(2);
const file = readFileSync(installer);
const files = {
  "/update.json": JSON.stringify({ version: "99.0.0", sha256: createHash("sha256").update(file).digest("hex") }),
  "/Kadrigo-setup.exe": file,
};
const site = createServer((request, response) => response.end(files[request.url]));
await new Promise((done) => site.listen(8123, "127.0.0.1", done));

async function connect() {
  for (let i = 0; ; i++) {
    try {
      const browser = await chromium.connectOverCDP("http://127.0.0.1:9222");
      const page = browser.contexts()[0].pages()[0];
      await page.getByRole("button", { name: "Check for updates" }).waitFor({ timeout: 5000 });
      return { browser, page };
    } catch (e) {
      if (i === 60) throw e;
      await new Promise((done) => setTimeout(done, 1000));
    }
  }
}

const before = await connect();
const wait = { timeout: 60_000 };
await before.page.getByRole("button", { name: "Check for updates" }).click();
await before.page.getByRole("button", { name: "Install version 99.0.0" }).waitFor(wait);
await before.page.screenshot({ path: `${pictures}/update.png` });
await Promise.all([before.page.waitForEvent("close", wait), before.page.getByRole("button", { name: "Install version 99.0.0" }).click()]);
const after = await connect();
assert.equal(await after.page.getByRole("heading", { name: "Kadrigo" }).count(), 1);
await after.browser.close();
site.close();
console.log("The app updated itself and opened again.");
