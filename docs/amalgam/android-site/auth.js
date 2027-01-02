// Amalgam account session helpers. Uses Supabase Auth (email + password).
// The browser only holds the public anon key. No private key is in this file.
(function () {
  const C = window.AMALGAM_CONFIG;
  const KEY = "amalgam_session";

  function load() {
    try { return JSON.parse(localStorage.getItem(KEY) || "null"); } catch (_) { return null; }
  }
  function save(s) { localStorage.setItem(KEY, JSON.stringify(s)); }
  function clear() { localStorage.removeItem(KEY); }

  async function authCall(path, body) {
    const r = await fetch(C.supabaseUrl + path, {
      method: body === undefined ? "GET" : "POST",
      headers: { apikey: C.supabaseAnonKey, "Content-Type": "application/json" },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
    let data = null;
    try { data = await r.json(); } catch (_) {}
    if (!r.ok) {
      const msg = (data && (data.msg || data.error_description || data.message || data.error)) || "Sign in failed.";
      throw new Error(msg);
    }
    return data;
  }

  function keep(tok) {
    const s = {
      access_token: tok.access_token,
      refresh_token: tok.refresh_token,
      expires_at: Date.now() + (tok.expires_in || 3600) * 1000 - 30000,
      email: tok.user ? tok.user.email : (load() || {}).email,
    };
    save(s);
    return s;
  }

  async function signUp(email, password) {
    const d = await authCall("/auth/v1/signup", { email, password });
    if (d.access_token) return keep(d);
    if (d.session && d.session.access_token) return keep(d.session);
    throw new Error("Account made. Check your email, or try signing in.");
  }
  async function signIn(email, password) {
    const d = await authCall("/auth/v1/token?grant_type=password", { email, password });
    return keep(d);
  }
  async function refresh() {
    const s = load();
    if (!s || !s.refresh_token) return null;
    try {
      const d = await authCall("/auth/v1/token?grant_type=refresh_token", { refresh_token: s.refresh_token });
      return keep(d);
    } catch (_) { clear(); return null; }
  }
  async function session() {
    const s = load();
    if (!s) return null;
    if (Date.now() < s.expires_at) return s;
    return refresh();
  }

  async function api(path, opts = {}) {
    let s = await session();
    if (!s) throw new Error("Sign in with your Amalgam account first.");
    const call = () => fetch(C.apiBase + path, {
      method: opts.method || "GET",
      headers: { Authorization: "Bearer " + s.access_token, "Content-Type": "application/json" },
      body: opts.body ? JSON.stringify(opts.body) : undefined,
    });
    let r = await call();
    if (r.status === 401) {
      s = await refresh();
      if (!s) throw new Error("Your session ended. Sign in again.");
      r = await call();
    }
    let data = null;
    try { data = await r.json(); } catch (_) {}
    if (!r.ok) throw new Error((data && data.error) || "Request failed.");
    return data;
  }

  window.AmalgamAuth = { signUp, signIn, refresh, session, clear, api, currentEmail: () => (load() || {}).email || "" };
})();
