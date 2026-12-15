// Private Crate: one secret key gates one KV store. public/ is served by Cloudflare and holds no data.
const MAX_FILE = 25 * 1024 * 1024; // KV's limit per value
const COOKIE_DAYS = 90;
const MAX_STATE = 512 * 1024; // likes and playlists made on the site
const TYPES = { mp3: "audio/mpeg", m4a: "audio/mp4", aac: "audio/aac", flac: "audio/flac", wav: "audio/wav", ogg: "audio/ogg", opus: "audio/ogg", jpg: "image/jpeg", json: "application/json" };
const FILE = /^((?:library|lyrics|state)\.json|songs\/[a-f0-9]{64}\.(mp3|m4a|aac|flac|wav|ogg|opus)|art\/[a-f0-9]{1,64}(_s)?\.jpg)$/;

const enc = new TextEncoder();
const hex = (buf) => [...new Uint8Array(buf)].map((b) => b.toString(16).padStart(2, "0")).join("");

async function hmac(secret, msg) {
  const key = await crypto.subtle.importKey("raw", enc.encode(secret), { name: "HMAC", hash: "SHA-256" }, false, ["sign"]);
  return hex(await crypto.subtle.sign("HMAC", key, enc.encode(msg)));
}

// Compares HMACs, so timing says nothing about the secret.
async function same(secret, a, b) {
  return (await hmac(secret, a)) === (await hmac(secret, b));
}

const json = (body, status = 200, headers = {}) => Response.json(body, { status, headers });
const cookie = (value, age) => `crate=${value}; Max-Age=${age}; Path=/; HttpOnly; Secure; SameSite=Strict`;

async function hasCookie(request, secret) {
  const m = /(?:^|;\s*)crate=(\d+)\.([a-f0-9]{64})/.exec(request.headers.get("Cookie") || "");
  return !!m && Number(m[1]) > Date.now() && (await same(secret, m[2], await hmac(secret, m[1]))) ? Number(m[1]) : 0;
}
async function newCookie(secret) {
  const exp = String(Date.now() + COOKIE_DAYS * 864e5);
  return cookie(`${exp}.${await hmac(secret, exp)}`, COOKIE_DAYS * 86400);
}

async function serve(request, env, key) {
  // Songs and art are named by their hash, so they never change. The .json files do.
  const fixed = !key.endsWith(".json");
  const { value, metadata } = await env.MUSIC.getWithMetadata(key, { type: "stream", cacheTtl: fixed ? 86400 : 30 });
  if (!value) return json({ error: "not found" }, 404);
  const size = metadata.size;
  const headers = {
    "Content-Type": TYPES[key.split(".").pop()],
    "Accept-Ranges": "bytes",
    "Cache-Control": fixed ? "private, max-age=31536000, immutable" : "private, no-store",
    "X-Content-Type-Options": "nosniff",
  };
  let start = 0, end = size - 1, status = 200;
  const m = /^bytes=(\d*)-(\d*)$/.exec(request.headers.get("Range") || "");
  if (m && (m[1] || m[2])) {
    start = m[1] ? Number(m[1]) : Math.max(size - Number(m[2]), 0);
    end = m[1] && m[2] ? Math.min(Number(m[2]), size - 1) : size - 1;
    if (start > end || start >= size) {
      await value.cancel();
      return new Response(null, { status: 416, headers: { "Content-Range": `bytes */${size}` } });
    }
    status = 206;
    headers["Content-Range"] = `bytes ${start}-${end}/${size}`;
  }
  const length = end - start + 1;
  headers["Content-Length"] = String(length);
  if (request.method === "HEAD") {
    await value.cancel();
    return new Response(null, { status, headers });
  }
  // KV cannot read part of a value, so a partial request loads the song and returns a slice of it.
  if (length < size) return new Response(new Uint8Array(await new Response(value).arrayBuffer(), start, length), { status, headers });
  return new Response(value.pipeThrough(new FixedLengthStream(size)), { status, headers });
}

export default {
  async fetch(request, env) {
    const secret = env.CRATE_KEY;
    if (!secret || secret.length < 24) return json({ error: "Set CRATE_KEY (24+ characters). See web/README.md." }, 503);
    const { pathname } = new URL(request.url);
    const method = request.method;

    if (pathname === "/api/login" && method === "POST") {
      const body = await request.json().catch(() => null);
      if (typeof body?.key !== "string" || !(await same(secret, body.key, secret))) return json({ error: "wrong key" }, 401);
      return json({ ok: true }, 200, { "Set-Cookie": await newCookie(secret) });
    }
    if (pathname === "/api/logout" && method === "POST") return json({ ok: true }, 200, { "Set-Cookie": cookie("", 0) });

    // The publish script sends the key itself. A browser cookie can read, and can only write state.json.
    const auth = request.headers.get("Authorization") || "";
    const owner = auth.startsWith("Bearer ") && (await same(secret, auth.slice(7), secret));
    const until = owner ? 0 : await hasCookie(request, secret);
    if (!owner && !until) return json({ error: "locked" }, 401);

    if (pathname === "/api/files" && method === "GET" && owner) {
      const files = [];
      let cursor;
      do {
        const page = await env.MUSIC.list({ cursor });
        files.push(...page.keys.map((k) => ({ key: k.name, size: k.metadata.size })));
        cursor = page.list_complete ? undefined : page.cursor;
      } while (cursor);
      return json(files);
    }

    const key = pathname.startsWith("/api/file/") ? pathname.slice("/api/file/".length) : "";
    if (!FILE.test(key)) return json({ error: "not found" }, 404);
    if (method === "GET" || method === "HEAD") {
      const res = await serve(request, env, key);
      // Opening Crate starts the 90 days over, so a device you use never asks for the key again.
      if (until && key === "library.json" && until - Date.now() < (COOKIE_DAYS - 1) * 864e5) res.headers.append("Set-Cookie", await newCookie(secret));
      return res;
    }
    const state = key === "state.json" && method === "PUT";
    if (state || (owner && (method === "PUT" || method === "DELETE"))) {
      const body = method === "PUT" ? await request.arrayBuffer() : null;
      if (state) {
        let value = null;
        if (body.byteLength <= MAX_STATE) try { value = JSON.parse(new TextDecoder().decode(body)); } catch { /* not JSON */ }
        if (!value || typeof value !== "object" || Array.isArray(value)) return json({ error: "not valid" }, 400);
      }
      if (body?.byteLength > MAX_FILE) return json({ error: "over 25 MB" }, 413);
      // A full store or a used-up daily allowance throws. Pass the reason on to the publish script.
      try {
        if (body) await env.MUSIC.put(key, body, { metadata: { size: body.byteLength } });
        else await env.MUSIC.delete(key);
      } catch (e) { return json({ error: String(e.message || e) }, 507); }
      return json({ ok: true });
    }
    return json({ error: "not allowed" }, 405);
  },
};
