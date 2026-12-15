// One-time setup after `wrangler deploy`: makes your key, gives it to your site, then sends your songs.
// Usage: node setup.mjs --url https://crate-web.you.workers.dev [--new-key]
// The key goes to your clipboard and to Cloudflare. It is never printed or saved to disk.
import { spawnSync } from "node:child_process";
import { randomBytes } from "node:crypto";
import { join } from "node:path";
import { createInterface } from "node:readline/promises";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

const here = fileURLToPath(new URL(".", import.meta.url));
const { values: opt } = parseArgs({ options: { url: { type: "string" }, "new-key": { type: "boolean" } } });
const die = (msg) => { console.error(`\n${msg}`); process.exit(1); };
const status = async (headers) => (await fetch(new URL("/api/files", opt.url), { headers }).catch((e) => die(`Cannot reach ${opt.url}: ${e.message}`))).status;

if (!opt.url?.startsWith("https://")) die("Need --url https://your-site");
// 503 means the site has no key yet, 401 means it has one.
const now = await status({});
if (now === 401 && !opt["new-key"]) die("This site already has a key. Use publish.mjs to send songs, or add --new-key to replace the key and lock every device.");
if (now !== 401 && now !== 503) die(`${opt.url} answered ${now}, so it does not look like Crate Web.`);

const key = randomBytes(32).toString("base64url");
const clip = { win32: "clip", darwin: "pbcopy" }[process.platform] ?? "xclip -selection clipboard";
if (spawnSync(clip, { shell: true, input: key, stdio: ["pipe", "ignore", "ignore"] }).status !== 0) die("Could not copy to the clipboard. Nothing was changed.");

const ask = createInterface({ input: process.stdin, output: process.stdout });
console.log("\nYour new key is copied to the clipboard.\nPaste it into your password manager or a private note NOW. It is not shown or saved anywhere else.");
await ask.question("\nSaved it? Press Enter to continue (Ctrl+C cancels) ");
ask.close();

console.log("\nGiving the key to your site...");
if (spawnSync("npx --yes wrangler@4 secret put CRATE_KEY", { shell: true, cwd: here, input: key, stdio: ["pipe", "inherit", "inherit"] }).status !== 0) die("Cloudflare did not accept the key. Run this again.");

console.log("\nWaiting for the key to start working...");
// A new key reaches Cloudflare's servers one by one, so wait for several good answers in a row.
for (let good = 0, tries = 0; good < 5; tries++) {
  if (tries > 90) die("The key is set but not working yet. Wait a few minutes, then use publish.mjs.");
  good = (await status({ Authorization: `Bearer ${key}` })) === 200 ? good + 1 : 0;
  await new Promise((r) => setTimeout(r, 2000));
}

const publish = () => spawnSync(process.execPath, ["--no-warnings", join(here, "publish.mjs"), "--url", opt.url], { env: { ...process.env, CRATE_KEY: key }, stdio: "inherit" }).status;
if (publish() !== 0 && publish() !== 0) die("The key works, but sending songs stopped. Use publish.mjs to continue.");
console.log(`\nAll set. On your phone, open ${opt.url} and paste your key.`);
