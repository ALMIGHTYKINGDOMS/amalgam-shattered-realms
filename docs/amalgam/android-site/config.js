// Amalgam site config. Change prices and plans here.
// Keep the same plans and prices in the worker (docs/amalgam/amalgam-hosting/worker.js, PLANS).
// Prices are set by CommanderDavid. EUR and GBP use fixed approximate rates (1 USD = 0.92 EUR = 0.79 GBP).
window.AMALGAM_CONFIG = {
  apiBase: "https://amalgam-hosting-api.amalgam-essentials.workers.dev",
  supabaseUrl: "https://zpmxxokungnfoxzhkvbj.supabase.co",
  supabaseAnonKey: "sb_publishable_9odk1Gwb78s03aq1m7UaUQ_Ej18Mu0C",

  // Hero media. The hero art is assets/hero-art.jpg (clean fallback).
  // Drop a 20-30 s clip at assets/hero.mp4 to play a muted looping clip over it.
  // Add good frames here only if there are two or more; the motion layer stays off while empty.
  hero: {
    video: "assets/hero.mp4",
    poster: "assets/hero-poster.jpg",
    frames: [],
  },

  // Game editions for sale. Prices are set by CommanderDavid.
  // Keep the same ids, names and prices in the worker (PRODUCTS). The worker is the price source for a purchase.
  products: [
    {
      id: "amalgam-game", name: "Base", price: 19.99, currency: "USD",
      tagline: "The full game.",
      includes: ["The full Amalgam game", "Singleplayer on Android (0.1.1 build s10)", "All base races, classes and skills", "All free updates to the base game"],
    },
    {
      id: "amalgam-explorer", name: "Explorer", price: 29.99, currency: "USD",
      tagline: "Everything in Base, plus a starter set.",
      includes: ["Everything in Base", "Starter set", "2 extra origins", "2 extra classes", "3 extra skill branches"],
    },
    {
      id: "amalgam-collectors", name: "Collector's", price: 39.99, currency: "USD",
      tagline: "Everything in Explorer, plus more.",
      includes: ["Everything in Explorer", "A larger skill branch set", "Extra starter looks", "Supporter badge", "5% off future realms and store listings"],
    },
  ],

  // Store split and Collector's discount. The worker holds the same numbers and computes all money on the server.
  store: {
    creatorPercent: 50,
    ownerPercent: 50,
    collectorDiscountPercent: 5,
  },

  currencies: [
    { code: "USD", symbol: "$" },
    { code: "EUR", symbol: "€" },
    { code: "GBP", symbol: "£" },
  ],

  // PingCore game 242 allows 2048 to 8192 MB in 256 MB steps and 2 CPU cores.
  // The current PingCore workspace holds 4 GB memory and 2 servers, so 4 GB is the top plan.
  // Cost basis: PingCore $3.50 per GB per month, x 1.45 resource multiplier = about $5.08 per GB per month.
  // Retail: Shard 2 GB $9.99/mo, Seam 3 GB $14.99/mo, Realm 4 GB $19.99/mo. Prices are set by CommanderDavid.
  plans: [
    {
      id: "shard", name: "Shard", memoryMb: 2048, cpuMillicores: 2000, maxPlayers: 8,
      prices: {
        USD: { hourly: 0.02, monthly: 9.99 },
        EUR: { hourly: 0.02, monthly: 9.19 },
        GBP: { hourly: 0.02, monthly: 7.89 },
      },
      tagline: "For a small group of friends.",
      includes: ["Up to 8 players", "2 GB memory (RAM) for your server", "2 CPU cores", "Any of the 9 server locations", "Your own control page on this site: start, stop, restart, server log, activity log", "Supporter thank-you credit (opt-in)"],
    },
    {
      id: "seam", name: "Seam", memoryMb: 3072, cpuMillicores: 2000, maxPlayers: 12,
      prices: {
        USD: { hourly: 0.03, monthly: 14.99 },
        EUR: { hourly: 0.03, monthly: 13.79 },
        GBP: { hourly: 0.02, monthly: 11.84 },
      },
      tagline: "A bigger realm with room to build.",
      includes: ["Up to 12 players", "3 GB memory (RAM) for your server", "2 CPU cores", "Any of the 9 server locations", "Your own control page on this site: start, stop, restart, server log, activity log", "Supporter thank-you credit (opt-in)"],
    },
    {
      id: "realm", name: "Realm", memoryMb: 4096, cpuMillicores: 2000, maxPlayers: 16,
      prices: {
        USD: { hourly: 0.04, monthly: 19.99 },
        EUR: { hourly: 0.04, monthly: 18.39 },
        GBP: { hourly: 0.03, monthly: 15.79 },
      },
      tagline: "The full Amalgam player count.",
      includes: ["Up to 16 players", "4 GB memory (RAM) for your server", "2 CPU cores", "Any of the 9 server locations", "Your own control page on this site: start, stop, restart, server log, activity log", "Supporter thank-you credit (opt-in)"],
    },
  ],

  locations: [
    { id: 23, name: "US - West - Los Angeles" },
    { id: 20, name: "US - East - New York" },
    { id: 25, name: "US - Central - Dallas" },
    { id: 22, name: "Europe - Amsterdam" },
    { id: 26, name: "UK - London" },
    { id: 27, name: "Europe - Frankfurt" },
    { id: 24, name: "Asia - Singapore" },
    { id: 29, name: "Brazil - Sao Paulo" },
    { id: 32, name: "Australia - Sydney" },
  ],
};
