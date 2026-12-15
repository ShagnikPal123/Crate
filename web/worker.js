// Private Crate: one secret key gates one R2 bucket. public/ is served by Cloudflare and holds no data.
const COOKIE_DAYS = 90;
const TYPES = { mp3: "audio/mpeg", m4a: "audio/mp4", aac: "audio/aac", flac: "audio/flac", wav: "audio/wav", ogg: "audio/ogg", opus: "audio/ogg", jpg: "image/jpeg", json: "application/json" };
const FILE = /^(library\.json|songs\/[a-f0-9]{64}\.(mp3|m4a|aac|flac|wav|ogg|opus)|art\/[a-f0-9]{1,64}(_s)?\.jpg)$/;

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
  return !!m && Number(m[1]) > Date.now() && (await same(secret, m[2], await hmac(secret, m[1])));
}

async function serve(request, env, key) {
  const head = await env.BUCKET.head(key);
  if (!head) return json({ error: "not found" }, 404);
  const headers = {
    "Content-Type": TYPES[key.split(".").pop()],
    "Accept-Ranges": "bytes",
    // Songs and art are named by their hash, so they never change. library.json does.
    "Cache-Control": key === "library.json" ? "private, no-store" : "private, max-age=31536000, immutable",
    "X-Content-Type-Options": "nosniff",
  };
  let range, status = 200;
  const m = /^bytes=(\d*)-(\d*)$/.exec(request.headers.get("Range") || "");
  if (m && (m[1] || m[2])) {
    const start = m[1] ? Number(m[1]) : Math.max(head.size - Number(m[2]), 0);
    const end = m[1] && m[2] ? Math.min(Number(m[2]), head.size - 1) : head.size - 1;
    if (start > end || start >= head.size) return new Response(null, { status: 416, headers: { "Content-Range": `bytes */${head.size}` } });
    range = { offset: start, length: end - start + 1 };
    status = 206;
    headers["Content-Range"] = `bytes ${start}-${end}/${head.size}`;
  }
  headers["Content-Length"] = String(range ? range.length : head.size);
  if (request.method === "HEAD") return new Response(null, { status, headers });
  const object = await env.BUCKET.get(key, range ? { range } : {});
  return new Response(object.body, { status, headers });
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
      const exp = String(Date.now() + COOKIE_DAYS * 864e5);
      return json({ ok: true }, 200, { "Set-Cookie": cookie(`${exp}.${await hmac(secret, exp)}`, COOKIE_DAYS * 86400) });
    }
    if (pathname === "/api/logout" && method === "POST") return json({ ok: true }, 200, { "Set-Cookie": cookie("", 0) });

    // The publish script sends the key itself. A browser cookie can only read.
    const auth = request.headers.get("Authorization") || "";
    const owner = auth.startsWith("Bearer ") && (await same(secret, auth.slice(7), secret));
    if (!owner && !(await hasCookie(request, secret))) return json({ error: "locked" }, 401);

    if (pathname === "/api/files" && method === "GET" && owner) {
      const files = [];
      let cursor;
      do {
        const page = await env.BUCKET.list({ cursor });
        files.push(...page.objects.map((o) => ({ key: o.key, size: o.size })));
        cursor = page.truncated ? page.cursor : undefined;
      } while (cursor);
      return json(files);
    }

    const key = pathname.startsWith("/api/file/") ? pathname.slice("/api/file/".length) : "";
    if (!FILE.test(key)) return json({ error: "not found" }, 404);
    if (method === "GET" || method === "HEAD") return serve(request, env, key);
    if (owner && method === "PUT") { await env.BUCKET.put(key, request.body); return json({ ok: true }); }
    if (owner && method === "DELETE") { await env.BUCKET.delete(key); return json({ ok: true }); }
    return json({ error: "not allowed" }, 405);
  },
};
