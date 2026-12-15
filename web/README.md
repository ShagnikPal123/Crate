# Crate Web: your library on your own private site

Listen to your Crate library from a phone or laptop. You host it yourself on Cloudflare, so your songs and your key stay yours. Nobody else's copy can see them.

## You need

- Node.js 22.13 or newer
- A free [Cloudflare](https://dash.cloudflare.com/sign-up) account with its email verified
- R2 (file storage) turned on: in the dashboard, open **Storage & databases > R2 > Overview** and finish the checkout. It has a free monthly allowance, but usage above it is billed, and the checkout usually asks for a card.
- Your music already added to the Crate desktop app

## Set up once (PowerShell, from the `web` folder)

```powershell
npx wrangler@4 login
npx wrangler@4 r2 bucket create crate-music
npx wrangler@4 deploy
node -e "console.log(require('crypto').randomBytes(32).toString('base64url'))" | Set-Clipboard
npx wrangler@4 secret put CRATE_KEY
```

The first `deploy` may ask you to pick a `workers.dev` name, then prints your site address. The fourth command copies a new random key to your clipboard without showing it. Save it in a password manager, then paste it when the fifth command asks.

## Send your songs

```powershell
$env:CRATE_KEY = Read-Host "Crate key"
node publish.mjs --url https://crate-web.YOURNAME.workers.dev --dry-run
node publish.mjs --url https://crate-web.YOURNAME.workers.dev
```

Paste your key when asked. Typing it this way keeps it out of PowerShell's saved command history.

`--dry-run` only shows the song count and size. Run the last command again after you add, remove or like songs. It uploads what is new and removes what you deleted.

## Listen

Open `https://crate-web.YOURNAME.workers.dev/#key=YOUR-KEY` once on each device. It stays unlocked for 90 days. On a phone, use "Add to Home Screen". On an iPhone the Home Screen version can ask for the key once more, because it keeps its own login.

That link is a password. Do not post or share it. If it leaks, run `npx wrangler@4 secret put CRATE_KEY` with a new key, which locks every device.

## Limits

- R2 is free up to 10 GB. The script stops above 9.5 GB unless you add `--allow-paid`.
- Files over 100 MB, and formats browsers cannot play (WMA, APE, WavPack, AIFF, DSD), are skipped and listed.
- ALAC inside `.m4a` plays in Safari but not in most other browsers.
- No equalizer, visualizer, lyrics or gapless playback here; those live in the desktop app.
- Only host music you have the right to copy, for your own listening.

## Test

```powershell
node test.mjs
```
