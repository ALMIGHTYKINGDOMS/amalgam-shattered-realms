// Amalgam site config. Change prices and plans here.
// Keep the same plans in the worker (docs/amalgam/amalgam-hosting/worker.js, PLANS).
window.AMALGAM_CONFIG = {
  apiBase: "https://amalgam-hosting-api.amalgam-essentials.workers.dev",
  supabaseUrl: "https://zpmxxokungnfoxzhkvbj.supabase.co",
  supabaseAnonKey: "sb_publishable_9odk1Gwb78s03aq1m7UaUQ_Ej18Mu0C",

  // Hero media. Drop a 20-30 s clip at assets/hero.mp4. It loops muted.
  // Until it exists, the page plays a motion hero made from real game frames.
  hero: {
    video: "assets/hero.mp4",
    poster: "assets/hero-poster.jpg",
    frames: ["assets/frame-0.jpg", "assets/frame-1.jpg", "assets/frame-2.jpg", "assets/frame-3.jpg", "assets/frame-4.jpg"],
  },

  currencies: ["USD", "EUR", "GBP"],

  // PingCore game 242 allows 2048 to 8192 MB in 256 MB steps and 2 CPU cores.
  // The current PingCore workspace holds 4 GB memory and 2 servers, so 4 GB is the top plan.
  plans: [
    {
      id: "shard", name: "Shard", memoryMb: 2048, cpuMillicores: 2000, maxPlayers: 8,
      hourlyUsd: 0.09, monthlyUsd: 5.99, tagline: "For a small group of friends.",
      includes: ["Up to 8 players", "2 GB RAM and 2 CPU cores", "Any of the 9 server locations", "Panel on this site: start, stop, restart, console, activity log", "Supporter thank-you credit (opt-in)"],
    },
    {
      id: "seam", name: "Seam", memoryMb: 3072, cpuMillicores: 2000, maxPlayers: 12,
      hourlyUsd: 0.14, monthlyUsd: 8.99, tagline: "A bigger realm with room to build.",
      includes: ["Up to 12 players", "3 GB RAM and 2 CPU cores", "Any of the 9 server locations", "Panel on this site: start, stop, restart, console, activity log", "Supporter thank-you credit (opt-in)"],
    },
    {
      id: "realm", name: "Realm", memoryMb: 4096, cpuMillicores: 2000, maxPlayers: 16,
      hourlyUsd: 0.19, monthlyUsd: 11.99, tagline: "The full Amalgam player count.",
      includes: ["Up to 16 players", "4 GB RAM and 2 CPU cores", "Any of the 9 server locations", "Panel on this site: start, stop, restart, console, activity log", "Supporter thank-you credit (opt-in)"],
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
