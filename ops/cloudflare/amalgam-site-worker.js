// Amalgam website edge worker.
// Serves the published site files from the public GitHub repository so the
// site updates on every push to main. Only published site files are allowed.
// Successful responses are kept in the Cloudflare edge cache for 5 minutes.
const OWNER = "ALMIGHTYKINGDOMS";
const REPO = "amalgam-shattered-realms";
const BRANCH = "main";
const ALLOWED = /^\/(?:[a-z][a-z-]*\.html|style\.css|assets\/[A-Za-z0-9][A-Za-z0-9._-]*)$/;
const TYPES = {
  html: "text/html; charset=utf-8",
  css: "text/css; charset=utf-8",
  svg: "image/svg+xml",
  png: "image/png",
  ico: "image/x-icon",
};
const SOURCES = [
  (path) => `https://raw.githubusercontent.com/${OWNER}/${REPO}/${BRANCH}/website${path}`,
  (path) => `https://cdn.jsdelivr.net/gh/${OWNER}/${REPO}@${BRANCH}/website${path}`,
];

async function fromSource(path) {
  let status = 502;
  for (const source of SOURCES) {
    try {
      const res = await fetch(source(path), { headers: { "user-agent": "amalgam-site-worker" } });
      if (res.ok) return { res, status: 200 };
      status = res.status === 404 ? 404 : 502;
    } catch (error) {
      status = 502;
    }
  }
  return { res: null, status };
}

export default {
  async fetch(request, env, ctx) {
    if (request.method !== "GET" && request.method !== "HEAD") {
      return new Response("Method not allowed\n", { status: 405, headers: { allow: "GET, HEAD" } });
    }
    const url = new URL(request.url);
    const path = url.pathname === "/" ? "/index.html" : url.pathname;
    const isHead = request.method === "HEAD";
    if (!ALLOWED.test(path)) {
      const body =
        '<!doctype html><meta charset="utf-8"><title>Not found</title><p>Not found. <a href="/">Go home</a>.</p>';
      return new Response(isHead ? null : body, {
        status: 404,
        headers: { "content-type": "text/html; charset=utf-8" },
      });
    }
    const cache = caches.default;
    const cacheKey = new Request(`${url.origin}${path}`, { method: "GET" });
    try {
      const hit = await cache.match(cacheKey);
      if (hit) return isHead ? new Response(null, { status: hit.status, headers: hit.headers }) : hit;
    } catch (error) {
      // Cache API is optional; fall through to the sources.
    }
    const { res, status } = await fromSource(path);
    if (!res) {
      return new Response(isHead ? null : "Site file unavailable\n", {
        status,
        headers: { "content-type": "text/plain; charset=utf-8", "cache-control": "no-store" },
      });
    }
    const ext = path.split(".").pop();
    const headers = {
      "content-type": TYPES[ext] || "application/octet-stream",
      "cache-control": "public, max-age=300",
      "x-content-type-options": "nosniff",
      "referrer-policy": "strict-origin-when-cross-origin",
    };
    if (isHead) return new Response(null, { status: 200, headers });
    const response = new Response(res.body, { status: 200, headers });
    try {
      ctx.waitUntil(cache.put(cacheKey, response.clone()).catch(() => {}));
    } catch (error) {
      // Ignore cache write errors.
    }
    return response;
  },
};
