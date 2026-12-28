// Clicks through the installed app on Windows: texts, trimming, retouching, sound, AI and history.
// The app has to run with --remote-debugging-port=9222, see .github/workflows/windows.yml.
// node scripts/test-window.mjs <folder with test files> <folder for screenshots>
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { copyFileSync, readdirSync, readFileSync, statSync } from "node:fs";
import { chromium } from "playwright-core";

const [folder, pictures] = process.argv.slice(2);

async function connect() {
  for (let i = 0; ; i++) {
    try {
      return await chromium.connectOverCDP("http://127.0.0.1:9222");
    } catch (e) {
      if (i === 30) throw e;
      await new Promise((done) => setTimeout(done, 1000));
    }
  }
}

const browser = await connect();
const page = browser.contexts()[0].pages()[0];
page.setDefaultTimeout(60_000);
const errors = [];
page.on("pageerror", (e) => errors.push(String(e)));
page.on("console", (m) => m.type() === "error" && errors.push(m.text()));

const button = (name) => page.getByRole("button", { name, exact: true });
/** Clicks a file in the grid. Its texts and tools show up on the right. */
async function pick(name) {
  await page.locator(".tiles").getByRole("button", { name, exact: true }).click();
  await card.getByRole("heading", { name, exact: true }).waitFor();
  return card;
}
const card = page.locator(".card");
/** Picks a tool from the menu of a file. */
async function tool(file, name) {
  await page.locator(".tiles").getByRole("button", { name: file, exact: true }).click({ button: "right" });
  await page.getByRole("menuitem", { name, exact: true }).click();
}
/** What the panel says about a file, once its preview is ready. */
async function says(name) {
  await pick(name);
  await card.getByText("Loading…").waitFor({ state: "detached" });
  return card.innerText();
}
const text = (what) => page.getByText(what).first().waitFor();
/** Names of the previews on disk, with the time when each was made. */
function keptPreviews() {
  const kept = `${process.env.LOCALAPPDATA}/io.github.ircys.kadrigo/kept`;
  const list = readdirSync(kept).map((name) => [name, statSync(`${kept}/${name}`).mtimeMs]);
  assert(list.length > 0, "no previews on disk");
  return list;
}
let count = 0;
const shot = (name) => page.screenshot({ path: `${pictures}/${++count}-${name}.png` });
const idle = () => page.waitForFunction(() => document.querySelector(".paper") && !document.querySelector(".paper.busy, .note"));
async function open(folder) {
  await button("Home").click();
  await drop(folder);
}
/** Says what the window hears from Windows when something happens to it. */
const happen = (kind, event, payload) =>
  page.evaluate((event) => window.__TAURI_INTERNALS__.invoke("plugin:event|emit_to", event), { target: { kind, label: "main" }, event, payload });
const drop = (path) => happen("Webview", "tauri://drag-drop", { paths: [path], position: { x: 0, y: 0 } });
async function fill(name, title, description, keywords) {
  await pick(name);
  await card.getByLabel("Title").fill(title);
  await card.getByLabel("Description").fill(description);
  await card.getByLabel("Keywords").fill(keywords);
}
/** Drags across a part of the picture. Positions go from 0 to 1. */
async function drag(...points) {
  const box = await page.locator(".paper").boundingBox();
  const [first, ...rest] = points.map(([x, y]) => [box.x + box.width * x, box.y + box.height * y]);
  await page.mouse.move(...first);
  await page.mouse.down();
  for (const point of rest) await page.mouse.move(...point, { steps: 5 });
  await page.mouse.up();
}
/** How many red pixels the picture in the window has. */
const red = (selector) =>
  page.evaluate((selector) => {
    const list = document.querySelectorAll(selector);
    const picture = list[list.length - 1];
    const canvas = new OffscreenCanvas(480, 270);
    const context = canvas.getContext("2d");
    context.drawImage(picture, 0, 0, 480, 270);
    const { data } = context.getImageData(0, 0, 480, 270);
    let sum = 0;
    for (let i = 0; i < data.length; i += 4) if (data[i] > 150 && data[i + 1] < 90) sum++;
    return sum;
  }, selector);

async function trim(name) {
  await tool(name, "Trim");
  await page.waitForFunction(() => document.querySelector(".stage video")?.readyState >= 2 && !document.querySelector(".note"));
}
async function straighten() {
  await trim("clip.mp4");
  await page.getByLabel("Straighten").fill("1.5");
  await button("Save as new clip").click();
}

/** Stands in for Ollama, so describing with AI can be tested without a model. */
const asked = [];
const ollama = createServer(async (request, response) => {
  let body = "";
  for await (const part of request) body += part;
  const texts = {
    language: "English",
    title: "Red box on a gray wall",
    description: "A plain red box stands in front of a gray wall in even light, seen from the front.",
    keywords: ["box", "red", "wall"],
    adobe_category: "Graphic Resources",
    shutterstock_categories: ["Objects"],
    brands: [],
    person: false,
  };
  if (request.url === "/api/chat") asked.push(JSON.parse(body));
  const answers = {
    "/api/tags": { models: [{ name: "seeing:4b" }, { name: "blind:8b" }] },
    "/api/show": { capabilities: body.includes("seeing") ? ["completion", "vision"] : ["completion"] },
    "/api/chat": { message: { role: "assistant", content: JSON.stringify(texts) }, done_reason: "stop" },
  };
  response.end(JSON.stringify(answers[request.url]));
});
await new Promise((done) => ollama.listen(11434, "127.0.0.1", done));

try {
  await page.evaluate(() => {
    localStorage.setItem("guide", "seen");
    localStorage.removeItem("version");
  });
  await page.reload();
  await text(/^What's new in Kadrigo/);
  await shot("what is new");
  await button("Got it").click();
  await page.reload();
  await button("Choose folder").waitFor();
  assert.equal(await page.getByText("What's new in Kadrigo").count(), 0);
  await page.waitForTimeout(1000);
  await drop(folder);
  await button("Write myself").click();
  await fill("photo.jpg", "Red box", "A red box on a gray wall.", "box, wall");
  await button("Save 1 file").click();
  await text("1 file saved, with CSV files");
  await shot("saved");

  await trim("clip.mp4");
  await button("Play").click();
  await page.waitForTimeout(1000);
  await button("Pause").click();
  await button("Start here").click();
  const start = await page.getByRole("slider", { name: "Start" }).getAttribute("aria-valuenow");
  assert(Number(start) > 0.3, `the clip did not play: ${start}`);
  await shot("trim");
  await button("Save as new clip").click();
  await text("Saved Trimmed");

  await straighten();
  await text("Straightening: ");
  await text(/^Saved Trimmed.clip-straight1\.mp4/);

  await trim("clip.mp4");
  await button("Next frame").click();
  await button("Save frame as photo").click();
  await text("Saved Frames");

  await tool("clip.mp4", "Retouch");
  await idle();
  await page.waitForFunction(() => document.querySelectorAll(".paper video")[1]?.readyState >= 2);
  await page.waitForTimeout(500);
  assert((await red(".paper video")) > 100, "no red box in the clip");
  await drag([0.42, 0.42], [0.5, 0.5], [0.6, 0.625]);
  await text("Following the selected area");
  await shot("following");
  await idle();
  await page.waitForTimeout(1500);
  await shot("removed");
  assert.equal(await page.locator(".error").count(), 0, await page.locator("footer").last().innerText());
  assert.equal(await red(".paper video"), 0, "the red box is still in the clip");
  await button("Next frame").click();
  await page.waitForTimeout(500);
  assert.equal(await red(".paper video"), 0, "the red box is back in the next frame");
  await button("Save as new clip").click();
  await text("Saved Retouched");

  await tool("photo.jpg", "Retouch");
  await idle();
  const photo = ".paper canvas:first-child";
  assert((await red(photo)) > 100, "no red box in the photo");
  await button("Rectangle").click();
  await drag([0.41, 0.42], [0.5, 0.5], [0.56, 0.585]);
  await idle();
  assert.equal(await red(photo), 0, "the red box is still in the photo");
  await button("Straighten").click();
  await page.getByLabel("Angle").fill("-1.5");
  await text("Working");
  await idle();
  await text("2446 × 1376");
  assert.equal(await red(photo), 0, "the red box came back after turning the photo");
  await shot("photo");
  await button("Save as new photo").click();
  await text("Saved Retouched");
  await text("Looks almost the same as");
  await shot("list");

  await card.getByRole("button", { name: "Compare" }).click();
  await page.waitForFunction(() => {
    const pictures = [...document.querySelectorAll(".pane img")];
    return pictures.length === 2 && pictures.every((picture) => picture.naturalWidth > 1000);
  });
  await shot("compare");
  await button("Done").click();

  await page.getByLabel("Select photo.jpg", { exact: true }).check();
  await page.getByLabel(/^Select .*photo-edit1\.jpg/).check();
  await button("Copy the description from photo.jpg to the others").click();
  await text("Description copied to 1 file.");
  await shot("selected files");
  await button("Undo").click();
  await button("Clear selection").click();

  await page.getByRole("tab", { name: "Whole folder" }).click();
  await button("Add").click();
  await page.locator("dialog").getByLabel("Name").fill("Studio");
  await page.locator("dialog").getByLabel("Keywords").fill("studio, indoors");
  await button("Save").click();
  await button("Studio").click();
  await text("Template “Studio” added");
  await pick("photo.jpg");
  assert.deepEqual(await card.locator(".word").allInnerTexts(), ["box", "wall", "studio", "indoors"]);
  await shot("template");
  await button("Undo").click();
  assert.deepEqual(await card.locator(".word").allInnerTexts(), ["box", "wall"]);

  assert.match(await says("clip.mp4"), /25 fps · sound/);
  await button("Settings").click();
  await page.getByLabel("Clips without sound").check();
  await button("Done").click();
  await fill("clip.mp4", "Ściana", "A red box and a gray wall.", "wall, żółty");
  await button("Save 1 file").click();
  await text("1 file saved, with CSV files");
  await open(`${folder} - tagged`);
  await text("2 files already had a title, description and keywords.");
  assert.equal(await (await pick("clip.mp4")).getByLabel("Title").inputValue(), "Ściana");
  assert.deepEqual(await card.locator(".word").allInnerTexts(), ["wall", "żółty"]);
  assert.doesNotMatch(await says("clip.mp4"), /sound/);
  await shot("saved copies");

  const phone = `${folder} z telefonu`;
  await drop(`${phone}\\phone.heic`);
  assert.match(await says("phone.heic"), /Copy: phone\.jpg · JPG in sRGB/);
  await button("Write myself").click();
  await trim("phone fast.mp4");
  await page.getByLabel("Speed").selectOption({ label: "2× slower, 25 fps" });
  await text("Selected: 3.0 s, 6.0 s in slow motion");
  await page.getByLabel("Straighten").fill("-2");
  await shot("slow motion");
  await button("Save as new clip").click();
  await text("Straightening: ");
  await text(/^Saved Trimmed.phone fast-slow1\.mp4/);
  assert.doesNotMatch(await says(/fast-slow1/), /50 fps|sound/);
  await tool("phone sky.jpg", "Retouch");
  await idle();
  await button("Dust").click();
  await text("Found 1 dark spot.");
  await shot("dust");
  await button("Remove 1 spot").click();
  await text("No dust found");
  await button("Save as new photo").click();
  await text(/^Saved Retouched.phone sky-edit1\.jpg/);
  await tool("phone dusty.mp4", "Retouch");
  await idle();
  await button("Dust").click();
  await text("Found 1 dark spot.");
  await shot("dust in a clip");
  await button("Remove 1 spot").click();
  await text("The dust has been removed.");
  await button("Save as new clip").click();
  await text(/^Saved Retouched.phone dusty-edit1\.mp4/);
  assert.match(await says("logo.png"), /empty background is not accepted by Shutterstock/);
  assert.match(await says("old camera.avi"), /Copy: old camera\.mp4 · MP4 in H\.264/);
  await trim("old camera.avi");
  await button("Next frame").click();
  await button("Start here").click();
  await shot("clip in another file");
  await button("Save as new clip").click();
  await text(/^Saved Trimmed.old camera-cut1\.mp4/);
  await button("Feedback").click();
  const details = await page.getByLabel("Details for a bug report").inputValue();
  assert.match(details, /Files: .*1 AVI[^]*System: Windows 1[01] \(\d/);
  await shot("feedback");
  await button("Close").click();
  await button("Agencies").click();
  await page.locator("dialog").getByLabel("Pond5", { exact: true }).check();
  await page.locator("dialog").getByLabel("Adobe Stock", { exact: true }).uncheck();
  await shot("agencies");
  await button("Done").click();
  await fill("phone.heic", "Green and orange", "Two flat colors.", "green, orange");
  await button("Save 1 file").click();
  await text("1 file saved, with CSV files");
  const csv = readdirSync(`${phone} - tagged`).filter((name) => name.endsWith(".csv"));
  assert.deepEqual(csv.sort(), ["pond5.csv", "shutterstock.csv"]);
  assert.match(readFileSync(`${phone} - tagged/pond5.csv`, "utf8"), /phone\.jpg,Green and orange,Two flat colors\.,"green, orange",,,no/);
  await button("More options for the folder").click();
  await shot("menu of the folder");
  await page.getByRole("menuitem", { name: "Save only the CSV" }).click();
  await text(/^CSV for 1 file saved next to the originals/);
  assert.match(readFileSync(`${phone}/pond5.csv`, "utf8"), /phone\.heic,Green and orange/);
  await tool("phone.heic", "Remove metadata");
  await text(/^1 copy without metadata saved/);
  assert.deepEqual(readdirSync(`${phone} - clean`), ["phone.heic"]);
  await shot("without metadata");
  await open(`${phone} - tagged`);
  await text("1 file already had a title, description and keywords.");
  assert.match(await says("phone.jpg"), /1200 × 1800/);
  await shot("photo from a phone");

  // Nothing is saved here, so the texts have to come back on their own.
  await button(folder).click();
  await pick("photo.jpg");
  await page.getByRole("tab", { name: "Whole folder" }).click();
  await button("Add to all").waitFor();
  await fill("photo.jpg", "Kept without saving", "A red box on a gray wall.", "box, wall");
  await page.waitForTimeout(1500);
  const before = keptPreviews();
  await page.reload();
  await button(folder).click();
  assert.equal(await (await pick("photo.jpg")).getByLabel("Title").inputValue(), "Kept without saving");
  assert.deepEqual(keptPreviews(), before, "previews were made again");
  await shot("folders");

  copyFileSync(`${folder}\\photo.jpg`, `${folder}\\added later.jpg`);
  await text("1 new file in the folder.");
  await page.getByLabel("Search files").fill("kept box");
  assert.deepEqual(await page.locator(".tile .name").allInnerTexts(), ["photo.jpg"]);
  await shot("search");
  await page.getByLabel("Search files").fill("");
  assert.match(await says("added later.jpg"), /2560 × 1440/);
  await button("Check for updates").click();
  await text(/^(You have the latest version|Version [\d.]+ is available)$/);
  await button("Settings").click();
  await shot("settings");
  // The folder opens again in the other language.
  await page.locator("dialog").getByLabel("Language").selectOption("pl");
  await page.getByRole("heading", { name: "Ustawienia" }).waitFor();
  await button("Gotowe").click();
  await pick("photo.jpg");
  await text("Do zapisania");
  await shot("in Polish");
  await button("Ustawienia").click();
  await page.locator("dialog").getByLabel("Język").selectOption("en");
  await page.getByRole("heading", { name: "Settings" }).waitFor();
  await page.locator("dialog").getByRole("button", { name: /^(Change|Set up)$/ }).first().click();
  await page.locator("dialog").getByRole("radio", { name: "Gemini" }).check();
  await page.getByLabel("Gemini API key").fill("not-a-real-key");
  await button("Use Gemini").click();
  await text("The API key is invalid or has been deleted.");
  await shot("wrong key");
  await page.locator("dialog").getByRole("radio", { name: "Local" }).check();
  await page.getByLabel("Model").waitFor();
  await page.locator("dialog option", { hasText: "seeing:4b" }).waitFor({ state: "attached" });
  assert.equal(await page.getByLabel("Model").locator("option").count(), 1, "a model that cannot see is on the list");
  await shot("local model");
  await button("Use this model").click();
  await button("Done").click();
  await (await pick("photo.jpg")).getByRole("button", { name: "Describe again" }).click();
  await page.waitForFunction(() => document.querySelector(".card input")?.value === "Red box on a gray wall");
  assert.equal(asked[0].model, "seeing:4b");
  assert.equal(asked[0].messages[1].images.length, 1);
  await shot("described");

  await button("History").click();
  await page.locator(".past").first().waitFor();
  await shot("history");
  assert.deepEqual(errors, []);

  await open(folder);
  await straighten();
  await text("Straightening: ");
  await happen("Window", "tauri://close-requested", null);
  await text("Close Kadrigo now?");
  assert.equal(await page.evaluate(() => document.activeElement.textContent), "Keep working", "Enter would close the app");
  await shot("closing");
  await Promise.all([page.waitForEvent("close"), button("Close").click()]);
  console.log("The window works.");
} catch (e) {
  console.log(errors.join("\n"));
  await shot("failed").catch(() => {});
  console.log(await page.locator("body").innerText().catch(() => "The window is closed."));
  throw e;
} finally {
  ollama.close();
  await browser.close();
}
