// Amalgam hosting API worker.
// Holds the PingCore owner key and the Supabase service key as Cloudflare secrets.
// Never returns either key to the browser, never logs them.

const SUPABASE_URL = "https://zpmxxokungnfoxzhkvbj.supabase.co";
const SUPABASE_ANON = "sb_publishable_9odk1Gwb78s03aq1m7UaUQ_Ej18Mu0C";
const PINGCORE_BASE = "https://app.pingcore.io/api";
const GAME_ID = 242; // Amalgam: The Shattered Realms on PingCore
const WORKSPACE_LIMITS = { memoryMb: 4096, servers: 2, cpuMillicores: 4000, cdnGb: 5 };

// Keep in sync with config.js in the site source (the page shows these to players).
const PLANS = {
  shard: { id: "shard", name: "Shard", memoryMb: 2048, cpuMillicores: 2000, maxPlayers: 8, hourlyUsd: 0.09, monthlyUsd: 5.99 },
  seam: { id: "seam", name: "Seam", memoryMb: 3072, cpuMillicores: 2000, maxPlayers: 12, hourlyUsd: 0.14, monthlyUsd: 8.99 },
  realm: { id: "realm", name: "Realm", memoryMb: 4096, cpuMillicores: 2000, maxPlayers: 16, hourlyUsd: 0.19, monthlyUsd: 11.99 },
};

const LOCATIONS = {
  20: "US - East - New York",
  22: "Europe - Amsterdam",
  23: "US - West - Los Angeles",
  25: "US - Central - Dallas",
  26: "UK - London",
  27: "Europe - Frankfurt",
  24: "Asia - Singapore",
  29: "Brazil - Sao Paulo",
  32: "Australia - Sydney",
};

const ACTIVE_STATUSES = new Set(["provisioning", "active", "stopped"]);

function cors(req) {
  const origin = req.headers.get("Origin") || "";
  const ok =
    origin === "https://amalgam-shattered-realms.pages.dev" ||
    /^https:\/\/[a-z0-9-]+\.amalgam-shattered-realms\.pages\.dev$/.test(origin) ||
    origin === "http://localhost:8788" ||
    origin === "http://127.0.0.1:8788";
  const h = {
    "Access-Control-Allow-Methods": "GET,POST,OPTIONS",
    "Access-Control-Allow-Headers": "Authorization,Content-Type",
    Vary: "Origin",
  };
  if (ok) h["Access-Control-Allow-Origin"] = origin;
  return h;
}

function json(data, status = 200, req) {
  return new Response(JSON.stringify(data), {
    status,
    headers: { "Content-Type": "application/json; charset=utf-8", "Cache-Control": "no-store", ...(req ? cors(req) : {}) },
  });
}

function fail(message, status = 400, req, extra = {}) {
  return json({ ok: false, error: message, ...extra }, status, req);
}

async function sb(path, opts = {}, key) {
  const k = key || (opts.service ? globalThis.__workerEnv.SUPABASE_SERVICE_ROLE_KEY : SUPABASE_ANON);
  const headers = { apikey: k, Authorization: `Bearer ${k}`, "Content-Type": "application/json", ...(opts.headers || {}) };
  delete opts.service;
  return fetch(SUPABASE_URL + path, { ...opts, headers });
}

async function currentUser(req) {
  const auth = req.headers.get("Authorization") || "";
  if (!auth.startsWith("Bearer ")) return null;
  const token = auth.slice(7);
  const r = await fetch(`${SUPABASE_URL}/auth/v1/user`, { headers: { apikey: SUPABASE_ANON, Authorization: `Bearer ${token}` } });
  if (!r.ok) return null;
  const u = await r.json();
  return u && u.id ? u : null;
}

function isAdmin(user, env) {
  const list = (env.ADMIN_EMAILS || "").split(",").map((s) => s.trim().toLowerCase()).filter(Boolean);
  return !!user.email && list.includes(user.email.toLowerCase());
}

async function pc(env, path, method = "GET", body) {
  if (!env.PINGCORE_API_KEY) {
    const e = new Error("hosting_not_configured");
    e.code = "hosting_not_configured";
    throw e;
  }
  const r = await fetch(PINGCORE_BASE + path, {
    method,
    headers: { Authorization: `Bearer ${env.PINGCORE_API_KEY}`, "Content-Type": "application/json", Accept: "application/json" },
    body: body ? JSON.stringify(body) : undefined,
  });
  let data = null;
  try { data = await r.json(); } catch (_) { /* not json */ }
  if (!r.ok) {
    const msg = (data && (data.message || data.error)) || `PingCore answered ${r.status}`;
    const e = new Error(typeof msg === "string" ? msg : JSON.stringify(msg));
    e.status = r.status;
    throw e;
  }
  return data;
}

function extractPlayers(status) {
  const resp = status && status.pingQueryStatus && status.pingQueryStatus.response;
  if (!resp) return null;
  const seen = new Set();
  function scan(v, depth) {
    if (depth > 4 || v == null) return null;
    if (typeof v === "number") return v;
    if (typeof v === "string") {
      const m = v.match(/^\s*(\d{1,4})\s*\/\s*\d{1,4}\s*$/);
      return m ? Number(m[1]) : null;
    }
    if (typeof v === "object") {
      if (seen.has(v)) return null;
      seen.add(v);
      for (const k of Object.keys(v)) {
        if (/^(players|players_?online|numplayers|player_?count|currentplayers|clients)$/i.test(k)) {
          const n = scan(v[k], depth + 1);
          if (n != null) return n;
        }
      }
      for (const k of Object.keys(v)) {
        const n = scan(v[k], depth + 1);
        if (n != null) return n;
      }
    }
    return null;
  }
  const n = scan(resp, 0);
  return Number.isFinite(n) ? n : null;
}

async function listOwn(env, user) {
  const r = await sb(`/rest/v1/amalgam_servers?user_id=eq.${encodeURIComponent(user.id)}&order=created_at.desc`, { service: true });
  if (!r.ok) throw new Error("Could not read servers");
  return r.json();
}

async function getRow(env, id) {
  const r = await sb(`/rest/v1/amalgam_servers?id=eq.${encodeURIComponent(id)}`, { service: true });
  if (!r.ok) return null;
  const rows = await r.json();
  return rows[0] || null;
}

async function updateRow(env, id, patch) {
  const r = await sb(`/rest/v1/amalgam_servers?id=eq.${encodeURIComponent(id)}`, {
    service: true, method: "PATCH", headers: { Prefer: "return=representation" }, body: JSON.stringify({ ...patch, updated_at: new Date().toISOString() }),
  });
  if (!r.ok) return null;
  const rows = await r.json();
  return rows[0] || null;
}

// Resolve a provisioning deployment to its game server id and enrich with live data.
async function enrich(env, row) {
  const out = {
    id: row.id,
    name: row.name,
    planId: row.plan_id,
    planName: (PLANS[row.plan_id] && PLANS[row.plan_id].name) || row.plan_id,
    memoryMb: row.memory_mb,
    cpuMillicores: row.cpu_millicores,
    maxPlayers: row.max_players,
    locationId: row.location_id,
    locationName: row.location_name,
    hourlyUsd: Number(row.hourly_usd),
    monthlyUsd: Number(row.monthly_usd),
    status: row.status,
    live: false,
    running: null,
    address: null,
    playersOnline: null,
    createdAt: row.created_at,
    ownerEmail: row.owner_email || null,
  };
  const hasKey = !!env.PINGCORE_API_KEY;
  let serverId = row.pingcore_server_id;
  let statusNote = null;
  if (hasKey && !serverId && row.pingcore_deployment_id) {
    try {
      const d = await pc(env, `/brand/servers/deployments/${row.pingcore_deployment_id}`);
      const dep = d && d.data && d.data.deployment;
      const s = dep && Array.isArray(dep.servers) && dep.servers[0];
      if (s && s.gameServerId) {
        serverId = s.gameServerId;
        await updateRow(env, row.id, { pingcore_server_id: serverId, status: dep.status === "active" ? "active" : row.status });
        out.status = dep.status === "active" ? "active" : row.status;
      } else if (dep && dep.status === "failed") {
        await updateRow(env, row.id, { status: "failed" });
        out.status = "failed";
      }
    } catch (e) { statusNote = "PingCore did not answer the deployment check."; }
  }
  if (hasKey && serverId) {
    try {
      const [sRes, stRes] = await Promise.all([
        pc(env, `/gameservers/${serverId}`),
        pc(env, `/gameservers/${serverId}/context/status`),
      ]);
      const srv = (sRes && sRes.data && sRes.data.server) || {};
      const ctx = (stRes && stRes.data && stRes.data.context) || {};
      const conn = srv.connection || {};
      out.address = conn.connectAddress || (conn.ip && conn.gamePort ? `${conn.ip}:${conn.gamePort}` : null);
      out.running = ctx.processStatus ? ctx.processStatus.status === "running" : null;
      out.status = out.running === true ? "running" : out.running === false ? "stopped" : out.status;
      out.playersOnline = extractPlayers(ctx);
      out.maxPlayers = srv.players || out.maxPlayers;
      out.live = true;
    } catch (e) {
      statusNote = "PingCore did not answer the live status check.";
      out.live = false;
    }
  } else if (!hasKey) {
    statusNote = "Hosting is not connected yet.";
  }
  if (statusNote) out.note = statusNote;
  return out;
}

function findPlan(id) {
  return Object.prototype.hasOwnProperty.call(PLANS, id) ? PLANS[id] : null;
}

async function handle(req, env) {
  const url = new URL(req.url);
  const p = url.pathname.replace(/\/+$/, "") || "/";
  const method = req.method;

  if (method === "OPTIONS") return new Response(null, { status: 204, headers: cors(req) });

  if (p === "/api/health") {
    return json({ ok: true, pingcoreConfigured: !!env.PINGCORE_API_KEY, supabaseConfigured: !!env.SUPABASE_SERVICE_ROLE_KEY, gameId: GAME_ID }, 200, req);
  }

  const user = await currentUser(req);
  if (!user) return fail("Sign in with your Amalgam account first.", 401, req);

  if (p === "/api/me") {
    return json({ ok: true, user: { id: user.id, email: user.email }, isAdmin: isAdmin(user, env) }, 200, req);
  }

  if (p === "/api/servers" && method === "GET") {
    const rows = await listOwn(env, user);
    const servers = [];
    for (const row of rows) servers.push(await enrich(env, row));
    return json({ ok: true, servers, hostingReady: !!env.PINGCORE_API_KEY, limits: WORKSPACE_LIMITS }, 200, req);
  }

  if (p === "/api/orders" && method === "POST") {
    let body = {};
    try { body = await req.json(); } catch (_) { return fail("Invalid request body.", 400, req); }
    const plan = findPlan(String(body.planId || ""));
    if (!plan) return fail("Pick a valid plan.", 400, req);
    const locId = Number(body.locationId);
    if (!Object.prototype.hasOwnProperty.call(LOCATIONS, String(locId))) return fail("Pick a valid server location.", 400, req);
    const name = String(body.name || "").trim().slice(0, 40);
    if (name.length < 2) return fail("Give the server a name of 2 to 40 characters.", 400, req);

    const rows = await listOwn(env, user);
    const active = rows.filter((r) => r.status !== "cancelled" && r.status !== "failed");
    if (active.length >= WORKSPACE_LIMITS.servers) {
      return fail(`The current hosting plan allows ${WORKSPACE_LIMITS.servers} servers per player.`, 409, req);
    }

    const insert = await sb(`/rest/v1/amalgam_servers`, {
      service: true, method: "POST", headers: { Prefer: "return=representation" },
      body: JSON.stringify({
        user_id: user.id, owner_email: user.email || null, name, plan_id: plan.id,
        memory_mb: plan.memoryMb, cpu_millicores: plan.cpuMillicores, max_players: plan.maxPlayers,
        location_id: locId, location_name: LOCATIONS[String(locId)],
        hourly_usd: plan.hourlyUsd, monthly_usd: plan.monthlyUsd, status: "awaiting_payment",
      }),
    });
    if (!insert.ok) return fail("Could not save the order.", 500, req);
    const row = (await insert.json())[0];
    return json({
      ok: true,
      order: { id: row.id, name: row.name, planId: row.plan_id, status: row.status, hourlyUsd: Number(row.hourly_usd), monthlyUsd: Number(row.monthly_usd), locationName: row.location_name },
      payment: "Payment is not open yet.",
      costNote: `Cost so far is a quote: $${Number(plan.hourlyUsd).toFixed(2)} per hour or $${Number(plan.monthlyUsd).toFixed(2)} per month. No money was taken.`,
    }, 201, req);
  }

  const mServer = p.match(/^\/api\/servers\/([0-9a-f-]{36})(?:\/(start|stop|restart|logs))?$/);
  if (mServer) {
    const row = await getRow(env, mServer[1]);
    if (!row) return fail("Server not found.", 404, req);
    if (row.user_id !== user.id) return fail("Server not found.", 404, req);
    const action = mServer[2];

    if (!action && method === "GET") {
      return json({ ok: true, server: await enrich(env, row) }, 200, req);
    }
    if (action === "logs" && method === "GET") {
      if (!row.pingcore_server_id) return fail("This server is not running yet. Its log starts when the server is created.", 409, req);
      if (!env.PINGCORE_API_KEY) return fail("Hosting is not connected yet.", 503, req, { code: "hosting_not_configured" });
      try {
        const r = await pc(env, `/gameservers/${row.pingcore_server_id}/console/logs`);
        const logs = Array.isArray(r && r.logs) ? r.logs.slice(-200) : [];
        return json({ ok: true, logs }, 200, req);
      } catch (e) {
        return fail("Could not read the console log: " + e.message, e.status || 502, req);
      }
    }
    if (action === "start" || action === "restart" || action === "stop") {
      if (!row.pingcore_server_id) return fail("This server is not created yet. An admin must create it first.", 409, req);
      if (!env.PINGCORE_API_KEY) return fail("Hosting is not connected yet.", 503, req, { code: "hosting_not_configured" });
      try {
        // PingCore starts a stopped server with the restart action.
        const path = action === "stop" ? `/gameservers/${row.pingcore_server_id}/actions/stop` : `/gameservers/${row.pingcore_server_id}/actions/restart`;
        const r = await pc(env, path, "POST", {});
        return json({ ok: true, action, result: (r && (r.data || r.message)) || "Sent to the server." }, 200, req);
      } catch (e) {
        return fail("Hosting did not accept the action: " + e.message, e.status || 502, req);
      }
    }
    return fail("Unknown action.", 404, req);
  }

  if (p === "/api/admin/servers" && method === "GET") {
    if (!isAdmin(user, env)) return fail("Admin access only.", 403, req);
    const r = await sb(`/rest/v1/amalgam_servers?order=created_at.desc`, { service: true });
    if (!r.ok) return fail("Could not read servers.", 500, req);
    const rows = await r.json();
    const servers = [];
    for (const row of rows) servers.push(await enrich(env, row));
    const usedServers = rows.filter((r2) => ACTIVE_STATUSES.has(r2.status)).length;
    const usedMemoryMb = rows.filter((r2) => ACTIVE_STATUSES.has(r2.status)).reduce((a, b) => a + b.memory_mb, 0);
    const pending = rows.filter((r2) => r2.status === "awaiting_payment").length;
    return json({
      ok: true, servers, hostingReady: !!env.PINGCORE_API_KEY,
      usage: { servers: usedServers, memoryMb: usedMemoryMb, pendingOrders: pending, limits: WORKSPACE_LIMITS },
    }, 200, req);
  }

  const mAdmin = p.match(/^\/api\/admin\/servers\/([0-9a-f-]{36})\/provision$/);
  if (mAdmin && method === "POST") {
    if (!isAdmin(user, env)) return fail("Admin access only.", 403, req);
    const row = await getRow(env, mAdmin[1]);
    if (!row) return fail("Order not found.", 404, req);
    if (row.pingcore_deployment_id) return fail("This order already has a hosting deployment.", 409, req);
    if (!env.PINGCORE_API_KEY) return fail("Set the PINGCORE_API_KEY secret on this worker first.", 503, req, { code: "hosting_not_configured" });
    try {
      let specId = Number(env.PINGCORE_DEPLOYMENT_SPEC_ID || 0);
      if (!specId) {
        const specs = await pc(env, `/brand/servers/deployment-specs?gameId=${GAME_ID}`);
        const list = (specs && specs.data && specs.data.specs) || [];
        const spec = list.find((s) => s.active) || list[0];
        specId = spec && spec.specId;
      }
      if (!specId) return fail("No deployment spec exists for this game. Upload the server files and create a spec in PingCore first.", 409, req);
      const created = await pc(env, `/brand/servers/deployments`, "POST", {
        gameId: GAME_ID, deploymentSpecId: specId, locationId: row.location_id, count: 1,
        memoryMb: row.memory_mb, players: row.max_players, cpuMillicores: row.cpu_millicores, friendlyName: `Amalgam - ${row.name}`,
      });
      const depId = created && created.data && created.data.brandDeploymentId;
      if (!depId) return fail("Hosting did not return a deployment id.", 502, req);
      await updateRow(env, row.id, { pingcore_deployment_id: depId, status: "provisioning" });
      return json({ ok: true, deploymentId: depId, jobId: created.data.jobId || null, note: "Deployment queued on PingCore." }, 200, req);
    } catch (e) {
      return fail("Hosting did not create the server: " + e.message, e.status || 502, req);
    }
  }

  return fail("Not found.", 404, req);
}

export default {
  async fetch(req, env) {
    globalThis.__workerEnv = env;
    try {
      return await handle(req, env);
    } catch (e) {
      return json({ ok: false, error: "Server error." }, 500, req);
    }
  },
};
