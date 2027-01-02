// Amalgam hosting API worker.
// Holds the PingCore workspace key and the Supabase service key as Cloudflare secrets.
// Keys never reach a browser, are never logged, and raw upstream errors are never sent to players.

const SUPABASE_URL = "https://zpmxxokungnfoxzhkvbj.supabase.co";
const SUPABASE_ANON = "sb_publishable_9odk1Gwb78s03aq1m7UaUQ_Ej18Mu0C";
const PINGCORE_BASE = "https://app.pingcore.io/api";
const GAME_ID = 242; // Amalgam: The Shattered Realms on PingCore
const WORKSPACE_LIMITS = { memoryMb: 4096, servers: 2, cpuMillicores: 4000, cdnGb: 5 };

// Keep in sync with config.js in the site source (the page shows these to players).
// Prices set by CommanderDavid. Keep in sync with config.js. EUR and GBP use fixed approximate rates.
const CURRENCY_SYMBOL = { USD: "$", EUR: "\u20ac", GBP: "\u00a3" };
const PLANS = {
  shard: { id: "shard", name: "Shard", memoryMb: 2048, cpuMillicores: 2000, maxPlayers: 8, prices: { USD: { hourly: 0.02, monthly: 9.99 }, EUR: { hourly: 0.02, monthly: 9.19 }, GBP: { hourly: 0.02, monthly: 7.89 } } },
  seam: { id: "seam", name: "Seam", memoryMb: 3072, cpuMillicores: 2000, maxPlayers: 12, prices: { USD: { hourly: 0.03, monthly: 14.99 }, EUR: { hourly: 0.03, monthly: 13.79 }, GBP: { hourly: 0.02, monthly: 11.84 } } },
  realm: { id: "realm", name: "Realm", memoryMb: 4096, cpuMillicores: 2000, maxPlayers: 16, prices: { USD: { hourly: 0.04, monthly: 19.99 }, EUR: { hourly: 0.04, monthly: 18.39 }, GBP: { hourly: 0.03, monthly: 15.79 } } },
};

// Game editions for sale. Prices are set by CommanderDavid. Keep in sync with config.js (products).
// The Worker is the source of truth for the price, discount and split of a purchase.
const PRODUCTS = {
  "amalgam-game": { id: "amalgam-game", name: "Base", fullName: "Amalgam: The Shattered Realms - Base edition", price: 19.99, currency: "USD" },
  "amalgam-explorer": { id: "amalgam-explorer", name: "Explorer", fullName: "Amalgam: The Shattered Realms - Explorer edition", price: 29.99, currency: "USD" },
  "amalgam-collectors": { id: "amalgam-collectors", name: "Collector's", fullName: "Amalgam: The Shattered Realms - Collector's edition", price: 39.99, currency: "USD", collector: true },
};
// Creator store split and Collector's discount. Keep in sync with config.js (store).
const SPLIT = { creatorPercent: 50, ownerPercent: 50 };
const COLLECTORS_DISCOUNT_PERCENT = 5;
const LISTING_KINDS = ["skin", "mod", "modpack"];
const MAX_FILE_BYTES = 3 * 1024 * 1024;
const MAX_IMAGE_BYTES = 1024 * 1024;

const LOCATIONS = {
  20: "US - East - New York", 22: "Europe - Amsterdam", 23: "US - West - Los Angeles",
  25: "US - Central - Dallas", 26: "UK - London", 27: "Europe - Frankfurt",
  24: "Asia - Singapore", 29: "Brazil - Sao Paulo", 32: "Australia - Sydney",
};
const ACTIVE_STATUSES = new Set(["provisioning", "active", "stopped", "running", "starting", "stopping"]);
const SECRET_FIELDS = ["user_id", "pingcore_user_id", "pingcore_server_id", "pingcore_deployment_id", "pingcore_order_id", "payment_status"];

function cors(req) {
  const origin = req.headers.get("Origin") || "";
  const ok =
    origin === "https://amalgam-shattered-realms.pages.dev" ||
    /^https:\/\/[a-z0-9-]+\.amalgam-shattered-realms\.pages\.dev$/.test(origin) ||
    origin === "http://localhost:8788" || origin === "http://127.0.0.1:8788";
  const h = { "Access-Control-Allow-Methods": "GET,POST,OPTIONS", "Access-Control-Allow-Headers": "Authorization,Content-Type", Vary: "Origin" };
  if (ok) h["Access-Control-Allow-Origin"] = origin;
  return h;
}
function json(data, status, req) {
  return new Response(JSON.stringify(data), { status: status || 200, headers: { "Content-Type": "application/json; charset=utf-8", "Cache-Control": "no-store", ...(req ? cors(req) : {}) } });
}
function fail(message, status, req, extra) {
  return json({ ok: false, error: message, ...(extra || {}) }, status || 400, req);
}

async function sb(path, opts) {
  const o = opts || {};
  const k = o.service ? globalThis.__workerEnv.SUPABASE_SERVICE_ROLE_KEY : SUPABASE_ANON;
  const headers = { apikey: k, Authorization: `Bearer ${k}`, "Content-Type": "application/json", ...(o.headers || {}) };
  return fetch(SUPABASE_URL + path, { method: o.method || "GET", headers, body: o.body });
}
async function currentUser(req) {
  const auth = req.headers.get("Authorization") || "";
  if (!auth.startsWith("Bearer ")) return null;
  const r = await fetch(`${SUPABASE_URL}/auth/v1/user`, { headers: { apikey: SUPABASE_ANON, Authorization: auth } });
  if (!r.ok) return null;
  const u = await r.json();
  return u && u.id ? u : null;
}
// Workspace owner account. Checked by user id or email (email casing does not matter).
// Extra admins can be added with the ADMIN_EMAILS, ADMIN_USER_IDS or OWNER_USER_IDS worker vars/secrets.
const OWNER_EMAILS = ["dcooper22xbox@gmail.com"];
const OWNER_USER_IDS = ["0a2a1538-83a7-45be-baae-28f83ed6e6f1"];
function isAdmin(user, env) {
  if (!user) return false;
  const emails = [...OWNER_EMAILS, ...(env.ADMIN_EMAILS || "").split(",")]
    .map((s) => s.trim().toLowerCase()).filter(Boolean);
  const ids = [...OWNER_USER_IDS, ...((env.ADMIN_USER_IDS || "") + "," + (env.OWNER_USER_IDS || "")).split(",")]
    .map((s) => s.trim()).filter(Boolean);
  const emailOk = !!user.email && emails.includes(String(user.email).trim().toLowerCase());
  const idOk = !!user.id && ids.includes(String(user.id).trim());
  return emailOk || idOk;
}

async function pc(env, path, method, body) {
  if (!env.PINGCORE_API_KEY) { const e = new Error("no_key"); e.code = "not_configured"; throw e; }
  const r = await fetch(PINGCORE_BASE + path, {
    method: method || "GET",
    headers: { Authorization: `Bearer ${env.PINGCORE_API_KEY}`, "Content-Type": "application/json", Accept: "application/json" },
    body: body ? JSON.stringify(body) : undefined,
  });
  let data = null;
  try { data = await r.json(); } catch (_) { /* not json */ }
  if (!r.ok) { const e = new Error("upstream"); e.code = r.status === 403 || r.status === 401 ? "forbidden" : r.status === 404 ? "missing" : "upstream"; e.status = r.status; throw e; }
  return data;
}
function safeReason(code) {
  return code === "no_key" || code === "not_configured" ? "Hosting is not connected yet." :
    code === "forbidden" ? "The hosting key does not allow this action." :
    code === "missing" ? "This server is not on the host." : "The host did not answer. Try again.";
}

function extractPlayers(status) {
  const resp = status && status.pingQueryStatus && status.pingQueryStatus.response;
  if (!resp) return null;
  const seen = new Set();
  function scan(v, d) {
    if (d > 4 || v == null) return null;
    if (typeof v === "number") return v;
    if (typeof v === "string") { const m = v.match(/^\s*(\d{1,4})\s*\/\s*\d{1,4}\s*$/); return m ? Number(m[1]) : null; }
    if (typeof v === "object") {
      if (seen.has(v)) return null; seen.add(v);
      for (const k of Object.keys(v)) if (/^(players|players_?online|numplayers|player_?count|currentplayers|clients)$/i.test(k)) { const n = scan(v[k], d + 1); if (n != null) return n; }
      for (const k of Object.keys(v)) { const n = scan(v[k], d + 1); if (n != null) return n; }
    }
    return null;
  }
  const n = scan(resp, 0);
  return Number.isFinite(n) ? n : null;
}
function extractMemoryMb(tel) {
  // Best effort: look for a memory usage field in bytes.
  if (!tel) return null;
  const seen = new Set();
  function scan(v, d, keyHint) {
    if (d > 5 || v == null) return null;
    if (typeof v === "number" && keyHint && /mem(ory)?.*(usage|used|rss|total)/i.test(keyHint) && v > 100000) return Math.round(v / 1048576);
    if (typeof v === "object") {
      if (seen.has(v)) return null; seen.add(v);
      for (const k of Object.keys(v)) { const n = scan(v[k], d + 1, k); if (n != null) return n; }
    }
    return null;
  }
  return scan(tel, 0, "");
}

async function listOwn(env, user) {
  const r = await sb(`/rest/v1/amalgam_servers?user_id=eq.${encodeURIComponent(user.id)}&order=created_at.desc`, { service: true });
  if (!r.ok) throw new Error("read");
  return r.json();
}
async function getRow(env, id) {
  const r = await sb(`/rest/v1/amalgam_servers?id=eq.${encodeURIComponent(id)}`, { service: true });
  if (!r.ok) return null;
  return (await r.json())[0] || null;
}
async function updateRow(env, id, patch) {
  const r = await sb(`/rest/v1/amalgam_servers?id=eq.${encodeURIComponent(id)}`, { service: true, method: "PATCH", headers: { Prefer: "return=representation" }, body: JSON.stringify({ ...patch, updated_at: new Date().toISOString() }) });
  if (!r.ok) return null;
  return (await r.json())[0] || null;
}
async function addEvent(env, row, user, action, detail) {
  try {
    await sb(`/rest/v1/amalgam_events`, { service: true, method: "POST", body: JSON.stringify({ server_id: row.id, user_id: row.user_id, actor_email: (user && user.email) || null, action, detail: detail || null }) });
  } catch (_) { /* event log is best effort */ }
}
async function eventsFor(env, serverId, limit) {
  const r = await sb(`/rest/v1/amalgam_events?server_id=eq.${encodeURIComponent(serverId)}&order=created_at.desc&limit=${limit || 12}`, { service: true });
  if (!r.ok) return [];
  const rows = await r.json();
  return rows.map((e) => ({ action: e.action, detail: e.detail || null, at: e.created_at, actor: e.actor_email || "player" }));
}

async function enrich(env, row, opts) {
  const withExtra = !opts || opts.extra !== false;
  const out = {
    id: row.id, name: row.name, planId: row.plan_id,
    planName: (PLANS[row.plan_id] && PLANS[row.plan_id].name) || row.plan_id,
    memoryMb: row.memory_mb, cpuMillicores: row.cpu_millicores, maxPlayers: row.max_players,
    locationId: row.location_id, locationName: row.location_name,
    hourlyUsd: Number(row.hourly_usd), monthlyUsd: Number(row.monthly_usd), currency: row.currency || "USD",
    currencySymbol: CURRENCY_SYMBOL[row.currency || "USD"] || "$",
    status: row.status, paymentStatus: row.payment_status || "unpaid",
    live: false, running: null, address: null, playersOnline: null, memoryUsedMb: null,
    uptimeSeconds: null, createdAt: row.created_at, ownerEmail: row.owner_email || null,
  };
  const hasKey = !!env.PINGCORE_API_KEY;
  let serverId = row.pingcore_server_id;
  if (hasKey && !serverId && row.pingcore_deployment_id) {
    try {
      const d = await pc(env, `/brand/servers/deployments/${row.pingcore_deployment_id}`);
      const dep = d && d.data && d.data.deployment;
      const s = dep && Array.isArray(dep.servers) && dep.servers[0];
      if (s && s.gameServerId) {
        serverId = s.gameServerId;
        const st = dep.status === "active" ? "active" : row.status;
        await updateRow(env, row.id, { pingcore_server_id: serverId, status: st });
        out.status = st;
      } else if (dep && dep.status === "failed") { await updateRow(env, row.id, { status: "error" }); out.status = "error"; }
    } catch (e) { out.note = "Could not check the host. Try again."; }
  }
  if (hasKey && serverId) {
    try {
      const jobs = [pc(env, `/gameservers/${serverId}`), pc(env, `/gameservers/${serverId}/context/status`)];
      if (withExtra) jobs.push(pc(env, `/gameservers/${serverId}/telemetry`).catch(() => null));
      const res = await Promise.all(jobs);
      const srv = (res[0] && res[0].data && res[0].data.server) || {};
      const ctx = (res[1] && res[1].data && res[1].data.context) || {};
      const conn = srv.connection || {};
      out.address = conn.connectAddress || (conn.ip && conn.gamePort ? `${conn.ip}:${conn.gamePort}` : null);
      out.running = ctx.processStatus ? ctx.processStatus.status === "running" : null;
      out.status = out.running === true ? "running" : out.running === false ? "stopped" : out.status;
      out.playersOnline = extractPlayers(ctx);
      out.maxPlayers = srv.players || out.maxPlayers;
      out.memoryUsedMb = withExtra ? extractMemoryMb(res[2]) : null;
      out.live = true;
    } catch (e) { out.note = "Live status is not ready. Retrying soon."; out.live = false; }
  } else if (!hasKey) {
    out.note = "Hosting is not connected yet.";
  }
  if (out.status === "failed") out.status = "error";
  // Uptime and short-lived starting/stopping states from our own events.
  const evs = await eventsFor(env, row.id, 8);
  if (evs.length && out.status !== "awaiting_payment") {
    const last = evs.find((e) => ["start", "restart", "stop"].includes(e.action));
    if (last) {
      const age = (Date.now() - new Date(last.at).getTime()) / 1000;
      if (age < 45) {
        if (last.action === "stop" && out.status !== "stopped") out.status = "stopping";
        if ((last.action === "start" || last.action === "restart") && out.status !== "running" && out.status !== "stopped") out.status = "starting";
      }
      if (out.running === true && (last.action === "start" || last.action === "restart")) out.uptimeSeconds = Math.max(0, Math.floor(age));
      const first = evs.filter((e) => (e.action === "start" || e.action === "restart") && new Date(e.at).getTime() <= Date.now());
      if (out.running === true && first.length) {
        const latestStart = Math.max(...first.map((e) => new Date(e.at).getTime()));
        out.uptimeSeconds = Math.max(0, Math.floor((Date.now() - latestStart) / 1000));
      }
    }
  }
  if (!out.address && !out.running && out.status === "active") out.status = "offline";
  if (opts && opts.events) out.events = evs;
  return out;
}

function findPlan(id) { return Object.prototype.hasOwnProperty.call(PLANS, id) ? PLANS[id] : null; }

// Create or find the PingCore customer for an Amalgam account. Uses documented /brand/users endpoints.
async function ensureCustomer(env, user) {
  const r = await sb(`/rest/v1/amalgam_customers?user_id=eq.${encodeURIComponent(user.id)}`, { service: true });
  let link = r.ok ? (await r.json())[0] : null;
  if (link && link.pingcore_user_id) return link;
  if (!env.PINGCORE_API_KEY) return null;
  try {
    let id = null;
    const found = await pc(env, `/brand/users?search=${encodeURIComponent(user.email || "")}&length=10`);
    const users = (found && found.data && (found.data.users || found.data.result || found.data)) || [];
    if (Array.isArray(users)) {
      const hit = users.find((u) => u && (u.email || "").toLowerCase() === (user.email || "").toLowerCase());
      if (hit) id = hit.id || hit.userId || hit.brandUserId;
    }
    if (!id) {
      const created = await pc(env, `/brand/users`, "POST", { email: user.email });
      const u = (created && (created.data && (created.data.user || created.data) || created)) || {};
      id = u.id || u.userId || u.brandUserId || null;
    }
    if (!id) return null;
    const saved = await sb(`/rest/v1/amalgam_customers`, { service: true, method: "POST", headers: { Prefer: "resolution=merge-duplicates,return=representation" }, body: JSON.stringify({ user_id: user.id, email: user.email || null, pingcore_user_id: id }) });
    link = saved.ok ? (await saved.json())[0] : { user_id: user.id, pingcore_user_id: id };
    return link;
  } catch (e) { return null; }
}

// Storefront checkout: PingCore permission brand.storefront.checkout.
// The public PingCore API reference and docs do not list the storefront endpoint path,
// so the path is a Worker var (PINGCORE_STOREFRONT_CHECKOUT_PATH). Without it we stop
// and say so; no payment is ever faked.
async function startCheckout(env, user, plan, order, body) {
  if (!env.PINGCORE_API_KEY) return { available: false, reason: "Hosting is not connected yet." };
  const link = await ensureCustomer(env, user);
  if (!link || !link.pingcore_user_id) {
    return { available: false, reason: "Could not make the customer account on the host. Check the key permission Create customer accounts (brand.users.create) and Allow User Registration in PingCore Settings." };
  }
  const path = (env.PINGCORE_STOREFRONT_CHECKOUT_PATH || "").trim();
  if (!path) {
    return { available: false, reason: "Checkout is not switched on yet. The site owner must add the storefront checkout endpoint (PingCore permission brand.storefront.checkout) and turn on Stripe in PingCore." };
  }
  try {
    const res = await pc(env, path, "POST", {
      userId: link.pingcore_user_id, email: user.email, gameId: GAME_ID,
      memoryMb: plan.memoryMb, players: plan.maxPlayers, planId: plan.id, price: (plan.prices || {})[currency] || { hourly: 0.02, monthly: 9.99 },
      currency: (plan.prices && Object.prototype.hasOwnProperty.call(plan.prices, String(body.currency || ""))) ? String(body.currency) : "USD", promoCode: body.promoCode || undefined,
      returnUrl: "https://amalgam-shattered-realms.pages.dev/panel?paid=1&order=" + order.id,
      cancelUrl: "https://amalgam-shattered-realms.pages.dev/plans?cancelled=1",
    });
    const d = (res && (res.data || res)) || {};
    const url = d.checkoutUrl || d.url || d.redirectUrl || d.checkout_url || null;
    const orderId = d.orderId || d.id || null;
    if (!url) return { available: false, reason: "The host did not return a checkout page. Try again later." };
    if (orderId) await updateRow(env, order.id, { pingcore_order_id: String(orderId), pingcore_user_id: link.pingcore_user_id });
    return { available: true, url, orderId: orderId ? String(orderId) : null };
  } catch (e) {
    if (e.code === "forbidden") return { available: false, reason: "The hosting key lacks the Sell through your own website permission (brand.storefront.checkout)." };
    if (e.code === "missing") return { available: false, reason: "Checkout is not switched on yet. Turn on the storefront checkout endpoint in PingCore." };
    return { available: false, reason: "Checkout did not answer. Try again later." };
  }
}

// Payment seam for game purchases and store listings. Payment is not connected yet.
// Later: PingCore storefront checkout (brand.storefront.checkout) or Stripe Checkout.
// Return { available: true, url } to send the buyer to a real payment page. Never fake a payment.
async function startGamePayment(env, user, purchase, meta) {
  return { available: false, reason: "Payment is not connected yet." };
}

function round2(n) { return Math.round((Number(n) + Number.EPSILON) * 100) / 100; }
// All money maths lives here on the server. Never trust a price from the browser.
function pricing(subtotal, discountPercent) {
  const sub = round2(subtotal);
  const dp = Math.max(0, Math.min(100, Number(discountPercent) || 0));
  const discountAmount = round2(sub * dp / 100);
  const total = round2(sub - discountAmount);
  const creatorAmount = round2(total * SPLIT.creatorPercent / 100);
  const ownerAmount = round2(total - creatorAmount);
  return { subtotal: sub, discountPercent: dp, discountAmount, total, creatorPercent: SPLIT.creatorPercent, ownerPercent: SPLIT.ownerPercent, creatorAmount, ownerAmount, currency: "USD" };
}
function paidEditions(rows) {
  const out = [];
  for (const r of rows) if (r.status === "paid" && PRODUCTS[r.product_id] && !out.includes(r.product_id)) out.push(r.product_id);
  return out;
}
function isCollector(rows) { return paidEditions(rows).includes("amalgam-collectors"); }
function entitlementFrom(rows) {
  const owned = paidEditions(rows);
  const collector = owned.includes("amalgam-collectors");
  return { productId: "amalgam-game", paid: owned.length > 0, ownedProductIds: owned, collector, discountPercent: collector ? COLLECTORS_DISCOUNT_PERCENT : 0 };
}
function catalogFor(rows) {
  const owned = paidEditions(rows);
  const disc = owned.includes("amalgam-collectors") ? COLLECTORS_DISCOUNT_PERCENT : 0;
  const editions = Object.values(PRODUCTS).map((p) => ({
    id: p.id, name: p.name, fullName: p.fullName, basePrice: p.price,
    ...pricing(p.price, disc), owned: owned.includes(p.id),
  }));
  return { currency: "USD", discountPercent: disc, editions };
}
function publicPurchase(p) {
  const sym = CURRENCY_SYMBOL[p.currency || "USD"] || "$";
  return {
    id: p.id, productId: p.product_id, productName: p.product_name || (PRODUCTS[p.product_id] ? PRODUCTS[p.product_id].fullName : p.product_id),
    status: p.status, price: Number(p.price), subtotal: Number(p.subtotal == null ? p.price : p.subtotal),
    discountPercent: Number(p.discount_percent || 0), discountAmount: Number(p.discount_amount || 0),
    creatorPercent: Number(p.creator_percent || SPLIT.creatorPercent), ownerPercent: Number(p.owner_percent || SPLIT.ownerPercent),
    creatorAmount: Number(p.creator_amount == null ? round2(Number(p.price) * SPLIT.creatorPercent / 100) : p.creator_amount),
    ownerAmount: Number(p.owner_amount == null ? round2(Number(p.price) - round2(Number(p.price) * SPLIT.creatorPercent / 100)) : p.owner_amount),
    listingId: p.listing_id || null, note: p.note || null, currency: p.currency || "USD", currencySymbol: sym,
    createdAt: p.created_at, paidAt: p.paid_at || null,
  };
}
async function listPurchases(env, userId) {
  const r = await sb(`/rest/v1/amalgam_purchases?user_id=eq.${encodeURIComponent(userId)}&order=created_at.desc`, { service: true });
  if (!r.ok) throw new Error("read");
  return r.json();
}
function publicListing(l, withReview) {
  const out = {
    id: l.id, title: l.title, kind: l.kind, description: l.description,
    price: Number(l.price), currency: l.currency || "USD", currencySymbol: CURRENCY_SYMBOL[l.currency || "USD"] || "$",
    creatorName: l.creator_name, hasImage: !!l.has_image, createdAt: l.created_at,
  };
  if (withReview) { out.status = l.status; out.reviewNote = l.review_note || null; out.fileName = l.file_name || null; out.fileSize = l.file_size || null; out.creatorUserId = l.creator_user_id; }
  return out;
}
function cleanBase64(data) {
  const s = String(data || "");
  const i = s.indexOf("base64,");
  const raw = i >= 0 ? s.slice(i + 7) : s;
  if (!/^[A-Za-z0-9+/=\s]+$/.test(raw.slice(0, 200))) return null;
  const b = raw.replace(/\s+/g, "");
  if (!b || b.length % 4 !== 0) return null;
  return b;
}
function base64Size(b64) {
  let pad = 0;
  if (b64.endsWith("==")) pad = 2; else if (b64.endsWith("=")) pad = 1;
  return Math.floor(b64.length * 3 / 4) - pad;
}
function safeFileName(n) { return String(n || "file").replace(/[^\w.\- ]+/g, "_").slice(0, 80) || "file"; }
function safeType(t) { return String(t || "application/octet-stream").replace(/[^\w.+/-]+/g, "").slice(0, 80) || "application/octet-stream"; }
function decodeBase64(b64) {
  const bin = atob(b64);
  const bytes = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
  return bytes;
}

async function handle(req, env) {
  const url = new URL(req.url);
  const p = url.pathname.replace(/\/+$/, "") || "/";
  const method = req.method;
  if (method === "OPTIONS") return new Response(null, { status: 204, headers: cors(req) });
  if (p === "/api/health") return json({ ok: true, pingcoreConfigured: !!env.PINGCORE_API_KEY, supabaseConfigured: !!env.SUPABASE_SERVICE_ROLE_KEY, storefrontPathSet: !!env.PINGCORE_STOREFRONT_CHECKOUT_PATH, gameId: GAME_ID }, 200, req);

  // Public store browse: live listings and their pictures only.
  if (p === "/api/store/listings" && method === "GET") {
    const r = await sb(`/rest/v1/amalgam_listings?status=eq.live&order=created_at.desc`, { service: true });
    if (!r.ok) return fail("Could not read listings.", 500, req);
    const rows = await r.json();
    return json({ ok: true, listings: rows.map((l) => publicListing(l, false)), split: SPLIT, collectorDiscountPercent: COLLECTORS_DISCOUNT_PERCENT }, 200, req);
  }
  const mImage = p.match(/^\/api\/store\/listings\/([0-9a-f-]{36})\/image$/);
  if (mImage && method === "GET") {
    const r = await sb(`/rest/v1/amalgam_listing_files?listing_id=eq.${mImage[1]}`, { service: true });
    const row = r.ok ? (await r.json())[0] : null;
    if (!row || !row.image_b64) return fail("No picture.", 404, req);
    try {
      return new Response(decodeBase64(row.image_b64), { status: 200, headers: { "Content-Type": row.image_type || "image/jpeg", "Cache-Control": "public, max-age=300" } });
    } catch (_) { return fail("No picture.", 404, req); }
  }

  const user = await currentUser(req);
  if (!user) return fail("Sign in with your Amalgam account first.", 401, req);

  if (p === "/api/me") return json({ ok: true, user: { id: user.id, email: user.email }, isAdmin: isAdmin(user, env) }, 200, req);

  if (p === "/api/purchases" && method === "GET") {
    let rows;
    try { rows = await listPurchases(env, user.id); } catch (_) { return fail("Could not read purchases.", 500, req); }
    return json({ ok: true, purchases: rows.map(publicPurchase), entitlement: entitlementFrom(rows), catalog: catalogFor(rows) }, 200, req);
  }

  if (p === "/api/purchases" && method === "POST") {
    let body = {};
    try { body = await req.json(); } catch (_) { body = {}; }
    let rows;
    try { rows = await listPurchases(env, user.id); } catch (_) { return fail("Could not read purchases.", 500, req); }
    const collector = isCollector(rows);
    const disc = collector ? COLLECTORS_DISCOUNT_PERCENT : 0;

    // Store listing purchase. Price, discount and split come from the server only.
    const listingId = body.listingId ? String(body.listingId) : "";
    if (listingId) {
      if (!/^[0-9a-f-]{36}$/.test(listingId)) return fail("Pick a valid listing.", 400, req);
      const lr = await sb(`/rest/v1/amalgam_listings?id=eq.${encodeURIComponent(listingId)}`, { service: true });
      const listing = lr.ok ? (await lr.json())[0] : null;
      if (!listing || listing.status !== "live") return fail("This listing is not for sale.", 404, req);
      if (listing.creator_user_id === user.id) return fail("You cannot buy your own listing.", 400, req);
      let purchase = rows.find((r) => r.listing_id === listingId && (r.status === "pending" || r.status === "paid"));
      if (purchase && purchase.status === "paid") {
        return json({ ok: true, purchase: publicPurchase(purchase), payment: { available: false, reason: "This account already bought this listing." }, entitlement: entitlementFrom(rows), catalog: catalogFor(rows) }, 200, req);
      }
      if (!purchase) {
        const pr = pricing(listing.price, disc);
        const insert = await sb(`/rest/v1/amalgam_purchases`, {
          service: true, method: "POST", headers: { Prefer: "return=representation" },
          body: JSON.stringify({
            user_id: user.id, buyer_email: user.email || null,
            product_id: "store-listing", product_name: listing.title,
            status: "pending", price: pr.total, currency: "USD",
            subtotal: pr.subtotal, discount_percent: pr.discountPercent, discount_amount: pr.discountAmount,
            creator_percent: pr.creatorPercent, owner_percent: pr.ownerPercent,
            creator_amount: pr.creatorAmount, owner_amount: pr.ownerAmount,
            listing_id: listing.id, seller_user_id: listing.creator_user_id,
          }),
        });
        if (!insert.ok) return fail("Could not save the purchase.", 500, req);
        purchase = (await insert.json())[0];
      }
      const payment = await startGamePayment(env, user, purchase, { listingId: listing.id });
      return json({ ok: true, purchase: publicPurchase(purchase), payment, entitlement: entitlementFrom(rows), catalog: catalogFor(rows) }, 201, req);
    }

    // Edition purchase.
    const product = PRODUCTS[String(body.productId || "")];
    if (!product) return fail("Pick a valid edition.", 400, req);
    if (paidEditions(rows).includes(product.id)) {
      const ownedRow = rows.find((r) => r.status === "paid" && r.product_id === product.id);
      return json({ ok: true, purchase: publicPurchase(ownedRow), payment: { available: false, reason: "This account already owns this edition." }, entitlement: entitlementFrom(rows), catalog: catalogFor(rows) }, 200, req);
    }
    let purchase = rows.find((r) => r.product_id === product.id && r.status === "pending");
    if (!purchase) {
      const pr = pricing(product.price, disc);
      const insert = await sb(`/rest/v1/amalgam_purchases`, {
        service: true, method: "POST", headers: { Prefer: "return=representation" },
        body: JSON.stringify({
          user_id: user.id, buyer_email: user.email || null,
          product_id: product.id, product_name: product.fullName,
          status: "pending", price: pr.total, currency: product.currency,
          subtotal: pr.subtotal, discount_percent: pr.discountPercent, discount_amount: pr.discountAmount,
          creator_percent: pr.creatorPercent, owner_percent: pr.ownerPercent,
          creator_amount: pr.creatorAmount, owner_amount: pr.ownerAmount,
        }),
      });
      if (!insert.ok) return fail("Could not save the purchase.", 500, req);
      purchase = (await insert.json())[0];
    }
    const payment = await startGamePayment(env, user, purchase, { productId: product.id });
    rows = await listPurchases(env, user.id).catch(() => rows);
    return json({ ok: true, purchase: publicPurchase(purchase), payment, entitlement: entitlementFrom(rows), catalog: catalogFor(rows) }, 201, req);
  }

  // Creator account and listings.
  if (p === "/api/creator/me" && method === "GET") {
    const r = await sb(`/rest/v1/amalgam_creators?user_id=eq.${encodeURIComponent(user.id)}`, { service: true });
    const row = r.ok ? (await r.json())[0] : null;
    return json({ ok: true, creator: row ? { displayName: row.display_name, makes: row.makes, licenceAccepted: !!row.licence_accepted, status: row.status } : null }, 200, req);
  }

  if (p === "/api/creator/apply" && method === "POST") {
    let body = {};
    try { body = await req.json(); } catch (_) { return fail("Invalid request.", 400, req); }
    const displayName = String(body.displayName || "").trim().slice(0, 60);
    const makes = String(body.makes || "").trim().slice(0, 300);
    if (displayName.length < 2) return fail("Enter a creator name of 2 to 60 characters.", 400, req);
    if (makes.length < 2) return fail("Say what you make (skins, mods or modpacks).", 400, req);
    if (body.licenceAccepted !== true) return fail("Tick the licence box to apply.", 400, req);
    const saved = await sb(`/rest/v1/amalgam_creators`, {
      service: true, method: "POST", headers: { Prefer: "resolution=merge-duplicates,return=representation" },
      body: JSON.stringify({ user_id: user.id, display_name: displayName, makes, licence_accepted: true, status: "pending", updated_at: new Date().toISOString() }),
    });
    if (!saved.ok) return fail("Could not save your application.", 500, req);
    const row = (await saved.json())[0];
    return json({ ok: true, creator: { displayName: row.display_name, makes: row.makes, licenceAccepted: true, status: row.status } }, 201, req);
  }

  if (p === "/api/creator/listings" && method === "GET") {
    const r = await sb(`/rest/v1/amalgam_listings?creator_user_id=eq.${encodeURIComponent(user.id)}&order=created_at.desc`, { service: true });
    if (!r.ok) return fail("Could not read your listings.", 500, req);
    return json({ ok: true, listings: (await r.json()).map((l) => publicListing(l, true)) }, 200, req);
  }

  if (p === "/api/creator/listings" && method === "POST") {
    const cr = await sb(`/rest/v1/amalgam_creators?user_id=eq.${encodeURIComponent(user.id)}`, { service: true });
    const creator = cr.ok ? (await cr.json())[0] : null;
    if (!creator) return fail("Apply for a creator account first.", 409, req);
    if (creator.status === "rejected") return fail("Your creator application was rejected.", 403, req);
    let body = {};
    try { body = await req.json(); } catch (_) { return fail("Invalid request.", 400, req); }
    const title = String(body.title || "").trim().slice(0, 80);
    const kind = String(body.kind || "");
    const description = String(body.description || "").trim().slice(0, 600);
    const price = round2(Number(body.price));
    if (title.length < 2) return fail("Give the listing a title of 2 to 80 characters.", 400, req);
    if (!LISTING_KINDS.includes(kind)) return fail("Pick skin, mod or modpack.", 400, req);
    if (description.length < 5) return fail("Add a short description of 5 to 600 characters.", 400, req);
    if (!Number.isFinite(price) || price < 0 || price > 9999) return fail("Enter a price from 0 to 9999.", 400, req);
    const f = body.file || {};
    const fileB64 = cleanBase64(f.dataBase64);
    if (!fileB64) return fail("Attach a file for the listing.", 400, req);
    const fileSize = base64Size(fileB64);
    if (fileSize < 1) return fail("The file is empty.", 400, req);
    if (fileSize > MAX_FILE_BYTES) return fail("The file is too large. The limit is 3 MB.", 413, req);
    let imgB64 = null, imgSize = 0, imgName = null, imgType = null;
    if (body.image && body.image.dataBase64) {
      imgB64 = cleanBase64(body.image.dataBase64);
      if (!imgB64) return fail("The picture could not be read.", 400, req);
      imgSize = base64Size(imgB64);
      if (imgSize > MAX_IMAGE_BYTES) return fail("The picture is too large. The limit is 1 MB.", 413, req);
      imgName = safeFileName(body.image.name);
      imgType = safeType(body.image.type);
    }
    const insert = await sb(`/rest/v1/amalgam_listings`, {
      service: true, method: "POST", headers: { Prefer: "return=representation" },
      body: JSON.stringify({
        creator_user_id: user.id, creator_name: creator.display_name, title, kind, description,
        price, currency: "USD", status: "in_review",
        file_name: safeFileName(f.name), file_type: safeType(f.type), file_size: fileSize, has_image: !!imgB64,
      }),
    });
    if (!insert.ok) return fail("Could not save the listing.", 500, req);
    const listing = (await insert.json())[0];
    const fr = await sb(`/rest/v1/amalgam_listing_files`, {
      service: true, method: "POST", headers: { Prefer: "return=representation" },
      body: JSON.stringify({ listing_id: listing.id, file_name: safeFileName(f.name), file_type: safeType(f.type), file_size: fileSize, file_b64: fileB64, image_name: imgName, image_type: imgType, image_size: imgB64 ? imgSize : null, image_b64: imgB64 }),
    });
    if (!fr.ok) {
      await sb(`/rest/v1/amalgam_listings?id=eq.${encodeURIComponent(listing.id)}`, { service: true, method: "DELETE" });
      return fail("Could not store the listing file.", 500, req);
    }
    return json({ ok: true, listing: publicListing(listing, true), note: "Listing saved for review. It goes live after an admin approves it." }, 201, req);
  }

  if (p === "/api/admin/purchases" && method === "GET") {
    if (!isAdmin(user, env)) return fail("Admin access only.", 403, req);
    const r = await sb(`/rest/v1/amalgam_purchases?order=created_at.desc`, { service: true });
    if (!r.ok) return fail("Could not read purchases.", 500, req);
    const rows = await r.json();
    return json({ ok: true, purchases: rows.map((x) => ({ ...publicPurchase(x), userId: x.user_id, email: x.buyer_email || null })) }, 200, req);
  }

  const mAdminPaid = p.match(/^\/api\/admin\/purchases\/([0-9a-f-]{36})\/paid$/);
  if (mAdminPaid && method === "POST") {
    if (!isAdmin(user, env)) return fail("Admin access only.", 403, req);
    const r = await sb(`/rest/v1/amalgam_purchases?id=eq.${encodeURIComponent(mAdminPaid[1])}`, {
      service: true, method: "PATCH", headers: { Prefer: "return=representation" },
      body: JSON.stringify({ status: "paid", paid_at: new Date().toISOString(), updated_at: new Date().toISOString() }),
    });
    if (!r.ok) return fail("Could not update the purchase.", 500, req);
    const row = (await r.json())[0];
    if (!row) return fail("Purchase not found.", 404, req);
    return json({ ok: true, purchase: { ...publicPurchase(row), userId: row.user_id, email: row.buyer_email || null } }, 200, req);
  }

  if (p === "/api/admin/listings" && method === "GET") {
    if (!isAdmin(user, env)) return fail("Admin access only.", 403, req);
    const r = await sb(`/rest/v1/amalgam_listings?order=created_at.desc`, { service: true });
    if (!r.ok) return fail("Could not read listings.", 500, req);
    return json({ ok: true, listings: (await r.json()).map((l) => publicListing(l, true)) }, 200, req);
  }

  const mAdminListing = p.match(/^\/api\/admin\/listings\/([0-9a-f-]{36})\/(approve|reject|remove)$/);
  if (mAdminListing && method === "POST") {
    if (!isAdmin(user, env)) return fail("Admin access only.", 403, req);
    const action = mAdminListing[2];
    let body = {};
    try { body = await req.json(); } catch (_) { body = {}; }
    const reason = String(body.reason || "").trim().slice(0, 300);
    if (action === "reject" && reason.length < 2) return fail("Give a reason for the rejection.", 400, req);
    const patch = action === "approve"
      ? { status: "live", review_note: null }
      : action === "reject"
        ? { status: "rejected", review_note: reason }
        : { status: "removed", review_note: reason || null };
    const r = await sb(`/rest/v1/amalgam_listings?id=eq.${encodeURIComponent(mAdminListing[1])}`, {
      service: true, method: "PATCH", headers: { Prefer: "return=representation" },
      body: JSON.stringify({ ...patch, reviewed_by: user.email || null, reviewed_at: new Date().toISOString(), updated_at: new Date().toISOString() }),
    });
    if (!r.ok) return fail("Could not update the listing.", 500, req);
    const row = (await r.json())[0];
    if (!row) return fail("Listing not found.", 404, req);
    return json({ ok: true, listing: publicListing(row, true) }, 200, req);
  }

  if (p === "/api/servers" && method === "GET") {
    const rows = await listOwn(env, user);
    const servers = [];
    for (const row of rows) servers.push(await enrich(env, row, { events: false }));
    return json({ ok: true, servers, hostingReady: !!env.PINGCORE_API_KEY, limits: WORKSPACE_LIMITS, serverTime: new Date().toISOString() }, 200, req);
  }

  if (p === "/api/orders" && method === "POST") {
    let body = {};
    try { body = await req.json(); } catch (_) { return fail("Invalid request.", 400, req); }
    const plan = findPlan(String(body.planId || ""));
    if (!plan) return fail("Pick a valid plan.", 400, req);
    const currency = Object.prototype.hasOwnProperty.call(plan.prices, String(body.currency || "")) ? String(body.currency) : "USD";
    const price = plan.prices[currency];
    const locId = Number(body.locationId);
    if (!Object.prototype.hasOwnProperty.call(LOCATIONS, String(locId))) return fail("Pick a valid server location.", 400, req);
    const name = String(body.name || "").trim().slice(0, 40);
    if (name.length < 2) return fail("Give the server a name of 2 to 40 characters.", 400, req);
    const rows = await listOwn(env, user);
    const active = rows.filter((r) => !["cancelled", "error"].includes(r.status));
    if (active.length >= WORKSPACE_LIMITS.servers) return fail(`Your hosting allows ${WORKSPACE_LIMITS.servers} servers per player.`, 409, req);

    const insert = await sb(`/rest/v1/amalgam_servers`, {
      service: true, method: "POST", headers: { Prefer: "return=representation" },
      body: JSON.stringify({
        user_id: user.id, owner_email: user.email || null, name, plan_id: plan.id,
        memory_mb: plan.memoryMb, cpu_millicores: plan.cpuMillicores, max_players: plan.maxPlayers,
        location_id: locId, location_name: LOCATIONS[String(locId)],
        hourly_usd: price.hourly, monthly_usd: price.monthly, currency, status: "awaiting_payment",
      }),
    });
    if (!insert.ok) return fail("Could not save the order.", 500, req);
    const row = (await insert.json())[0];
    await addEvent(env, row, user, "order", `${plan.name} plan, ${LOCATIONS[String(locId)]}`);
    const checkout = await startCheckout(env, user, plan, row, body);
    if (checkout.available && checkout.orderId) await addEvent(env, row, user, "checkout", "Checkout page opened");
    return json({
      ok: true,
      order: { id: row.id, name: row.name, planId: row.plan_id, status: row.status, hourlyUsd: Number(row.hourly_usd), monthlyUsd: Number(row.monthly_usd), currency, currencySymbol: CURRENCY_SYMBOL[currency] || "$", locationName: row.location_name },
      checkout,
      costNote: `Estimate: ${CURRENCY_SYMBOL[currency] || "$"}${Number(price.hourly).toFixed(2)} per hour or ${CURRENCY_SYMBOL[currency] || "$"}${Number(price.monthly).toFixed(2)} per month. The final price is set at checkout by the site owner.`,
    }, 201, req);
  }

  const mServer = p.match(/^\/api\/servers\/([0-9a-f-]{36})(?:\/(start|stop|restart|logs|events))?$/);
  if (mServer) {
    const row = await getRow(env, mServer[1]);
    if (!row || row.user_id !== user.id) return fail("Server not found.", 404, req);
    const action = mServer[2];
    if (!action && method === "GET") return json({ ok: true, server: await enrich(env, row, { events: true }) }, 200, req);
    if (action === "events" && method === "GET") return json({ ok: true, events: await eventsFor(env, row.id, 25) }, 200, req);
    if (action === "logs" && method === "GET") {
      if (!row.pingcore_server_id) return fail("This server is not created yet. Its log starts when it is created.", 409, req);
      if (!env.PINGCORE_API_KEY) return fail("Hosting is not connected yet.", 503, req);
      try {
        const r = await pc(env, `/gameservers/${row.pingcore_server_id}/console/logs`);
        const logs = Array.isArray(r && r.logs) ? r.logs.slice(-300).map((l) => ({ timestamp: l.timestamp || "", level: l.level || "", message: String(l.message || "").slice(0, 500) })) : [];
        return json({ ok: true, logs }, 200, req);
      } catch (e) { return fail(safeReason(e.code), e.status === 409 ? 409 : 502, req); }
    }
    if (action === "start" || action === "restart" || action === "stop") {
      if (!row.pingcore_server_id) return fail("This server is not created yet. It starts when the site owner creates it.", 409, req);
      if (!env.PINGCORE_API_KEY) return fail("Hosting is not connected yet.", 503, req);
      try {
        const path = action === "stop" ? `/gameservers/${row.pingcore_server_id}/actions/stop` : `/gameservers/${row.pingcore_server_id}/actions/restart`;
        await pc(env, path, "POST", {});
        await addEvent(env, row, user, action, action === "start" ? "Start sent" : action === "stop" ? "Stop sent" : "Restart sent");
        return json({ ok: true, action, result: action === "stop" ? "Stop sent." : action === "start" ? "Start sent." : "Restart sent." }, 200, req);
      } catch (e) { return fail(safeReason(e.code), e.status === 409 ? 409 : 502, req); }
    }
    return fail("Unknown action.", 404, req);
  }

  if (p === "/api/admin/servers" && method === "GET") {
    if (!isAdmin(user, env)) return fail("Admin access only.", 403, req);
    const r = await sb(`/rest/v1/amalgam_servers?order=created_at.desc`, { service: true });
    if (!r.ok) return fail("Could not read servers.", 500, req);
    const rows = await r.json();
    const servers = [];
    for (const row of rows) servers.push(await enrich(env, row, { extra: false }));
    const used = rows.filter((x) => ACTIVE_STATUSES.has(x.status) || x.status === "running");
    const accounts = {};
    for (const row of rows) {
      const key = row.user_id;
      const a = accounts[key] || (accounts[key] = { userId: key, email: row.owner_email || "-", servers: 0, activeServers: 0, memoryMb: 0, hourlyUsd: 0, monthlyUsd: 0, pendingOrders: 0 });
      a.servers += 1;
      if (ACTIVE_STATUSES.has(row.status) || row.status === "running") { a.activeServers += 1; a.memoryMb += row.memory_mb; }
      a.hourlyUsd += Number(row.hourly_usd); a.monthlyUsd += Number(row.monthly_usd);
      if (row.status === "awaiting_payment") a.pendingOrders += 1;
    }
    return json({
      ok: true, servers, accounts: Object.values(accounts), hostingReady: !!env.PINGCORE_API_KEY,
      usage: { servers: used.length, memoryMb: used.reduce((a, b) => a + b.memory_mb, 0), pendingOrders: rows.filter((x) => x.status === "awaiting_payment").length, limits: WORKSPACE_LIMITS },
    }, 200, req);
  }

  const mAdmin = p.match(/^\/api\/admin\/servers\/([0-9a-f-]{36})\/provision$/);
  if (mAdmin && method === "POST") {
    if (!isAdmin(user, env)) return fail("Admin access only.", 403, req);
    const row = await getRow(env, mAdmin[1]);
    if (!row) return fail("Order not found.", 404, req);
    if (row.pingcore_deployment_id) return fail("This order already has a hosting deployment.", 409, req);
    if (!env.PINGCORE_API_KEY) return fail("Set the PINGCORE_API_KEY secret on this worker first.", 503, req);
    try {
      let specId = Number(env.PINGCORE_DEPLOYMENT_SPEC_ID || 0);
      if (!specId) {
        const specs = await pc(env, `/brand/servers/deployment-specs?gameId=${GAME_ID}`);
        const list = (specs && specs.data && specs.data.specs) || [];
        const spec = list.find((s) => s.active) || list[0];
        specId = spec && spec.specId;
      }
      if (!specId) return fail("No server template exists for this game. Upload the server files and make a deployment spec in PingCore first.", 409, req);
      const created = await pc(env, `/brand/servers/deployments`, "POST", {
        gameId: GAME_ID, deploymentSpecId: specId, locationId: row.location_id, count: 1,
        memoryMb: row.memory_mb, players: row.max_players, cpuMillicores: row.cpu_millicores, friendlyName: `Amalgam - ${row.name}`,
      });
      const depId = created && created.data && created.data.brandDeploymentId;
      if (!depId) return fail("The host did not return a deployment id.", 502, req);
      await updateRow(env, row.id, { pingcore_deployment_id: depId, status: "provisioning" });
      await addEvent(env, row, user, "provision", "Server creation queued");
      return json({ ok: true, deploymentId: depId, jobId: created.data.jobId || null, note: "Server creation queued on the host." }, 200, req);
    } catch (e) { return fail(safeReason(e.code), e.status || 502, req); }
  }
  return fail("Not found.", 404, req);
}

export default {
  async fetch(req, env) {
    globalThis.__workerEnv = env;
    try { return await handle(req, env); }
    catch (_) { return json({ ok: false, error: "Server error. Try again." }, 500, req); }
  },
};
