# Crate Web: your library on your own private site

Listen to your Crate library from a phone or laptop. You host it yourself on Cloudflare, so your songs and your key stay yours. Nobody else's copy can see them.

It has Home with mixes, search, albums, artists, playlists, Liked Songs, a queue you can reorder, synced lyrics with English translations, a visualizer, shuffle, repeat and playback speed.

## You need

- Node.js 22.13 or newer
- A free [Cloudflare](https://dash.cloudflare.com/sign-up) account with its email verified. No card needed: this uses Workers and KV storage on the free plan.
- Your music already added to the Crate desktop app

## Set up once

If you do not have the code yet, get it as shown in the [main README](../README.md#get-it-and-run-it), and add your music in the desktop app. Then, in PowerShell from the `Crate` folder:

```powershell
cd web
npx wrangler@4 login
npx wrangler@4 deploy
node setup.mjs --url https://crate-web.YOURNAME.workers.dev
```

The first `deploy` creates your storage, may ask you to pick a `workers.dev` name, then prints your site address. It also writes your storage id into `wrangler.jsonc`; leave that out if you commit. `setup.mjs` copies a new random key to your clipboard, gives it to your site and sends your songs, covers and lyrics. Save the key in a password manager when it tells you to.

## Send new songs later

**From the desktop app:** open Settings, find **Your phone**, and enter your site's address and key once. Windows keeps the key in its own password store. After that:

- New songs are sent by themselves when you add them or press **Rescan all**. You can turn that off.
- **Send to phone** in All Songs or Settings sends right away.
- Songs you delete on your phone move to your PC's Recycle Bin within a few minutes, while Crate is open.

**From a terminal:**

```powershell
cd web
node publish.mjs --url https://crate-web.YOURNAME.workers.dev
```

Paste your key when asked. It stays hidden, and it is not saved in PowerShell's history. Add `--dry-run` to only see the song count and size.

Run it again after you add, remove or like songs. It uploads what is new and removes what you deleted. Changes can take about a minute to reach your phone.

It also looks up missing lyrics on LRCLIB and translates lyrics in other alphabets with MyMemory, which allows about 5,000 characters a day for free. If the allowance runs out, run it again the next day and it carries on where it stopped. `--no-lookup`, or turning off online lookup in Crate, skips both.

## Update the site itself

After you download a newer Crate, run `npx wrangler@4 deploy` from the `web` folder. Your songs and key stay.

## Listen

Open your site address and paste your key once on each device. It stays unlocked until you have not opened it for 90 days.

**On an iPhone:** open the site in Safari, tap Share, then **Add to Home Screen**, and leave **Open as Web App** on. Open Crate from its new icon and paste the key once more, because the Home Screen version keeps its own login.

- Music keeps playing when you lock the phone or switch apps. Play, pause, next and previous work from the lock screen, Control Center, AirPods and other headsets.
- Sound goes wherever your phone is playing: AirPods, Bluetooth, a speaker or the phone itself. The output button opens Apple's own list.
- **Gestures:** swipe between Home, Search and Library, and swipe right on an album or playlist to go back. Swipe the player, its bar, the lyrics or the visualizer to change songs. Swipe a song right to add it to the priority queue or left to remove or delete it, or hold it for its menu. Pull the bar up to open the player and pull down to close it. In the queue, swipe right for priority, left to remove, and drag the lines to move a song. Pull a page down to check for new songs.
- Likes and playlists you make on the phone are saved to your site and show up on your other devices there. They do not change the desktop app.
- Tap repeat to repeat the list or the song. Hold it to choose how many times the song repeats.
- Crate notices what you add, finish, repeat and skip, and plays songs you enjoy a bit more often in mixes and after a list ends. This is kept on your site and your devices only. Settings shows it and can start it over.
- The gap between songs is yours to choose in Settings. While an iPhone is locked the gap stays short, because it stops apps that go quiet.
- Choose where translations go, or turn them off, in Settings.

`https://your-site/#key=YOUR-KEY` also unlocks a device. That link is a password, so do not post or share it. If it leaks, run `node setup.mjs --url https://your-site --new-key`, which locks every device.

## Limits

- KV's free plan holds 1 GB, roughly 120 songs at 8 MB each. The script stops above 950 MB unless you add `--allow-paid`, which needs Cloudflare's Workers Paid plan.
- The free plan also allows 1,000 uploads and 100,000 reads a day. Past a free limit, things stop working until the next day (UTC); you are not billed.
- Files over 25 MB (many FLACs), and formats browsers cannot play (WMA, APE, WavPack, AIFF, DSD), are skipped and listed.
- ALAC inside `.m4a` plays in Safari but not in most other browsers.
- No equalizer or volume boost here; those live in the desktop app. An iPhone stops music that runs through an equalizer or boost in the browser when it locks, so Crate Web plays songs directly.
- Only host music you have the right to copy, for your own listening.

## Test

```powershell
node test.mjs
```
