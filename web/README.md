# Crate Web: your library on your own private site

Listen to your Crate library from a phone or laptop. You host it yourself on Cloudflare, so your songs and your key stay yours. Nobody else's copy can see them.

## You need

- Node.js 22.13 or newer
- A free [Cloudflare](https://dash.cloudflare.com/sign-up) account with its email verified. No card needed: this uses Workers and KV storage on the free plan.
- Your music already added to the Crate desktop app

## Set up once (PowerShell, from the `web` folder)

```powershell
npx wrangler@4 login
npx wrangler@4 deploy
node -e "console.log(require('crypto').randomBytes(32).toString('base64url'))" | Set-Clipboard
npx wrangler@4 secret put CRATE_KEY
```

The first `deploy` creates your storage, may ask you to pick a `workers.dev` name, then prints your site address. It also writes your storage id into `wrangler.jsonc`; leave that out if you commit. The third command copies a new random key to your clipboard without showing it. Save it in a password manager, then paste it when the fourth command asks.

## Send your songs

```powershell
$env:CRATE_KEY = Read-Host "Crate key"
node publish.mjs --url https://crate-web.YOURNAME.workers.dev --dry-run
node publish.mjs --url https://crate-web.YOURNAME.workers.dev
```

Paste your key when asked. Typing it this way keeps it out of PowerShell's saved command history.

`--dry-run` only shows the song count and size. Run the last command again after you add, remove or like songs. It uploads what is new and removes what you deleted. Changes can take about a minute to reach your phone.

## Listen

Open `https://crate-web.YOURNAME.workers.dev/#key=YOUR-KEY` once on each device. It stays unlocked for 90 days. On a phone, use "Add to Home Screen". On an iPhone the Home Screen version can ask for the key once more, because it keeps its own login.

That link is a password. Do not post or share it. If it leaks, run `npx wrangler@4 secret put CRATE_KEY` with a new key, which locks every device.

## Limits

- KV's free plan holds 1 GB, roughly 120 songs at 8 MB each. The script stops above 950 MB unless you add `--allow-paid`, which needs Cloudflare's Workers Paid plan.
- The free plan also allows 1,000 uploads and 100,000 reads a day. Past a free limit, things stop working until the next day (UTC); you are not billed.
- Files over 25 MB (many FLACs), and formats browsers cannot play (WMA, APE, WavPack, AIFF, DSD), are skipped and listed.
- ALAC inside `.m4a` plays in Safari but not in most other browsers.
- No equalizer, visualizer, lyrics or gapless playback here; those live in the desktop app.
- Only host music you have the right to copy, for your own listening.

## Test

```powershell
node test.mjs
```
