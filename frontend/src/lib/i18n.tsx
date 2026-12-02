"use client";

import React, { createContext, useContext, useEffect, useState } from "react";

export type Lang = "en" | "id";

const TRANSLATIONS = {
  en: {
    nav: {
      home: "Home",
      explore: "Explore",
      games: "Games",
      leaderboard: "Leaderboard",
      features: "Docs & Features",
      dashboard: "Dashboard",
      support: "Support",
      invite: "Invite Bot",
      login: "Login Discord",
    },
    footer: {
      subtitle: "Play • Earn • Level Up • Have Fun! — Powered by Nusa Studios",
      games: "21+ Mini Games",
      explore: "Public Market & Guilds",
      rankings: "Global Rankings",
      docs: "Docs & Premium",
      dashboard: "Player Dashboard",
      donate: "Donate (QRIS & PayPal)",
      support: "Support Server",
    },
    support: {
      badge: "Support & Donation • Nusa Studios",
      title: "Support & Donate to VEXORA",
      subtitle:
        "Help keep VEXORA fast, ad-free, and online 24/7. Scan QRIS Indonesia (IDR) or PayPal (USD) to donate, or join our official Discord Support Server for help and feature requests.",
      qrisTitle: "Donate via QRIS Indonesia (IDR)",
      qrisSubtitle: "Scan with GoPay, OVO, DANA, ShopeePay, BCA, Mandiri, BRI, or any Indonesian QRIS app.",
      paypalTitle: "Donate via PayPal (USD)",
      paypalSubtitle: "International support? Scan this PayPal QR code directly from the PayPal app.",
      downloadPaypal: "Download PayPal QR (.png)",
      merchantLabel: "Merchant",
      nmidLabel: "NMID",
      downloadQris: "Download QRIS (.png)",
      discordTitle: "Discord Support Server",
      discordDesc:
        "Need help setting up VEXORA in your server, reporting a bug, or confirming your donation? Join our official community server directly.",
      joinDiscord: "Join Discord Support Server",
      botCmdTitle: "Quick Discord Command",
      botCmdDesc: "Use /support anywhere in Discord to display both QRIS & PayPal donation QR cards plus Support Server invite link.",
      inviteBot: "Invite VEXORA to Server",
      openDash: "Open Player Dashboard",
    },
    home: {
      badge: "Nusa Studios Official Gaming Bot & Ecosystem",
      tagline: "Play • Earn • Level Up • Have Fun!",
      subtitle:
        "Next-gen Discord Gaming Ecosystem powered by Rust, Tokio, SQLx, and Next.js. Real-time sync between Discord Slash Commands and this public Web Dashboard.",
      ctaDashboard: "Open Player Dashboard",
      ctaExplore: "Explore Public Arena",
      ctaInvite: "Invite VEXORA to Discord",
      ctaGames: "Browse 21+ Mini Games",
      liveSync: "LIVE SYNC",
      botStatus: "Playing Mini Games | /help",
      statPlayers: "Total Players",
      statGames: "Games Played",
      statCoins: "Coins Supply",
      statGuilds: "Active Guilds",
      statPetsCards: "Pets & Cards",
      statMarket: "Market Listings",
      eventBadge: "Active Seasonal Event",
      ecoTitle: "Ecosystem Architecture",
      ecoDesc: "Every match, dungeon, guild war, and trade in Discord syncs live with this website.",
      viewDocs: "View Full Docs →",
      m1Title: "21+ Interactive Mini Games",
      m1Desc: "Tic Tac Toe, Wordle, Blackjack, Minesweeper, Werewolf, Mafia, Fishing, Mining & multiplayer rooms.",
      m2Title: "Full RPG Adventure",
      m2Desc: "6 Hero Classes, explore World/Dungeon/Castle, Turn-Based Boss Battles, Equipment Common..Mythic & Upgrades.",
      m3Title: "Virtual Pets & Gacha Cards",
      m3Desc: "Catch & evolve virtual pets, pull Character Cards with transparent rates & 50-pull pity, and battle.",
      m4Title: "Guilds & Guild Wars",
      m4Desc: "Build your community with Treasury, RBAC roles, Guild Leveling, and live Guild War strikes.",
      m5Title: "Competitive Tournaments",
      m5Desc: "Single Elimination, Double Elimination & Round Robin brackets with entry fees and prize pools.",
      m6Title: "Marketplace & Quests",
      m6Desc: "Anti-double-spend trading for items/pets/cards, Daily & Weekly Quests, 20-Tier Battle Pass & Prestige.",
    },
    explore: {
      title: "Public Community Explorer",
      subtitle: "Browse live Marketplace listings, Guilds, Competitive Tournaments, and Card Gacha Banners openly.",
      tabMarket: "Marketplace",
      tabGuilds: "Guilds & Wars",
      tabTournaments: "Tournaments",
      tabCards: "Card Banners",
      searchPlaceholder: "Search item title or key...",
      allCategories: "All Categories",
      buyLoginHint: "Login via Discord in Dashboard to buy or trade items.",
      goDashboard: "Open in Dashboard",
      noMarket: "No active marketplace listings right now.",
      noGuilds: "No guilds created yet. Use /guild create in Discord!",
      noTournaments: "No tournaments scheduled yet. Use /tournament create!",
    },
    games: {
      title: "21+ Interactive Mini Games",
      subtitle: "Play in Discord via /games — Coin, XP, Quest & Battle Pass progress sync automatically.",
      search: "Search mini game...",
      all: "All Games",
      plays: "plays",
      baseCoins: "Base Coins",
      baseXp: "XP",
      rpgTitle: "6 RPG Hero Classes",
      rpgDesc: "Start your adventure in Discord via /rpg create and explore Forest, Cave, Dungeon & Castle.",
    },
    leaderboard: {
      title: "Global Leaderboards",
      subtitle: "Live public rankings for top players, guilds, tournament champions, and Prestige legends.",
      prev: "Prev",
      next: "Next",
      page: "Page",
      rank: "Rank",
      player: "Player",
      level: "Level",
      netWorth: "Net Worth",
      wins: "Wins",
      xp: "Total XP",
    },
    features: {
      badge: "About VEXORA • Powered by Nusa Studios",
      title: "Integrated Discord Gaming & Public Web Platform",
      desc: "VEXORA combines Rust + Tokio speed with Discord Components V2, transactional SQL persistence, Redis/TTL caching, an Axum REST + WebSocket API, and a decoupled Next.js frontend with Discord OAuth2.",
      cmdsTitle: "Slash Commands Reference",
      freeTag: "Free Public Ecosystem",
      freeTitle: "VEXORA Standard Access",
      premTag: "Virtual Coin Season Pass",
      premTitle: "VEXORA Battle Pass Season 1",
      openDash: "Open Web Dashboard",
    },
    dashboard: {
      loading: "Loading VEXORA Dashboard session...",
      loginTitle: "VEXORA Web Dashboard",
      loginDesc: "Sign in with Discord OAuth2 to manage inventory, pets, RPG heroes, cards, guilds, tournaments & server configuration.",
      loginBtn: "Sign in with Discord OAuth2",
      devLabel: "Local Development Login",
      devBtn: "Dev Sign In",
      logout: "Logout",
      tabs: {
        overview: "Overview",
        profile: "My Profile",
        economy: "My Economy",
        inventory: "My Inventory",
        characters: "My Characters",
        pets: "My Pets",
        cards: "My Cards",
        guild: "My Guild",
        tournaments: "My Tournament",
        quests: "Quests & Pass",
        achievements: "Achievements",
        market: "Marketplace",
        prestige: "Prestige",
        transactions: "Transactions",
        settings: "Settings",
        premium: "Premium",
        server: "Server Mgmt",
        admin: "Admin Panel",
      },
      chartEmptyEco: "No economy history yet — play games or claim /daily in Discord!",
      chartEmptyGames: "Per-game stats appear after completing your first match.",
    },
  },
  id: {
    nav: {
      home: "Beranda",
      explore: "Jelajah",
      games: "Game",
      leaderboard: "Peringkat",
      features: "Fitur & Docs",
      dashboard: "Dashboard",
      support: "Support",
      invite: "Invite Bot",
      login: "Login Discord",
    },
    footer: {
      subtitle: "Play • Earn • Level Up • Have Fun! — Ditenagai oleh Nusa Studios",
      games: "21+ Mini Games",
      explore: "Market & Guild Publik",
      rankings: "Peringkat Global",
      docs: "Dokumentasi & Pass",
      dashboard: "Dashboard Pemain",
      donate: "Donasi (QRIS & PayPal)",
      support: "Server Support",
    },
    support: {
      badge: "Dukungan & Donasi • Nusa Studios",
      title: "Support & Donasi VEXORA",
      subtitle:
        "Bantu VEXORA terus berkembang, cepat, dan online 24 jam. Scan kode QRIS Indonesia (Rupiah) atau PayPal (USD) untuk donasi sukarela, atau gabung ke Discord Support Server resmi.",
      qrisTitle: "Donasi via QRIS Indonesia (Rp)",
      qrisSubtitle: "Scan melalui GoPay, OVO, DANA, ShopeePay, BCA, Mandiri, BRI, atau aplikasi berlogo QRIS lainnya.",
      paypalTitle: "Donasi via PayPal (USD)",
      paypalSubtitle: "Pembayaran internasional? Scan kode QR PayPal di bawah langsung dari aplikasi PayPal.",
      downloadPaypal: "Unduh QR PayPal (.png)",
      merchantLabel: "Merchant",
      nmidLabel: "NMID",
      downloadQris: "Unduh QRIS (.png)",
      discordTitle: "Discord Support Server",
      discordDesc:
        "Butuh bantuan setup bot di server kamu, ingin melapor bug, request fitur baru, atau konfirmasi donasi? Langsung gabung ke Discord resmi Nusa Studios.",
      joinDiscord: "Gabung Discord Support",
      botCmdTitle: "Perintah Cepat di Discord",
      botCmdDesc: "Ketik /support di Discord untuk langsung memunculkan kartu QRIS & PayPal donasi beserta link server support.",
      inviteBot: "Invite VEXORA ke Server",
      openDash: "Buka Dashboard Pemain",
    },
    home: {
      badge: "Bot Gaming & Ekosistem Resmi Nusa Studios",
      tagline: "Play • Earn • Level Up • Have Fun!",
      subtitle:
        "Ekosistem Discord Gaming Bot modern berbasis Rust, Tokio, SQLx, dan Next.js. Tersinkron real-time antara Slash Command Discord dan Web Dashboard publik ini.",
      ctaDashboard: "Buka Dashboard Pemain",
      ctaExplore: "Jelajah Arena Publik",
      ctaInvite: "Invite VEXORA ke Discord",
      ctaGames: "Lihat 21+ Mini Games",
      liveSync: "SINKRON LIVE",
      botStatus: "Playing Mini Games | /help",
      statPlayers: "Total Pemain",
      statGames: "Game Dimainkan",
      statCoins: "Peredaran Coins",
      statGuilds: "Guild Aktif",
      statPetsCards: "Pet & Kartu",
      statMarket: "Listing Market",
      eventBadge: "Event Musiman Aktif",
      ecoTitle: "Arsitektur Ekosistem",
      ecoDesc: "Seluruh progres game, dungeon, guild war, dan transaksi Discord langsung tersinkron ke web.",
      viewDocs: "Lihat Dokumentasi →",
      m1Title: "21+ Mini Games Interaktif",
      m1Desc: "Tic Tac Toe, Wordle, Blackjack, Minesweeper, Werewolf, Mafia, Fishing, Mining & room multiplayer.",
      m2Title: "RPG Adventure Lengkap",
      m2Desc: "6 Class Hero, eksplorasi World/Dungeon/Castle, Turn-Based Boss Battle, Equipment Common..Mythic & Upgrade.",
      m3Title: "Pet Virtual & Kartu Gacha",
      m3Desc: "Tangkap & evolusikan Pet, gacha Kartu Karakter dengan rate transparan & pity 50-pull, lalu bertarung.",
      m4Title: "Guild & Perang Guild",
      m4Desc: "Bangun komunitas dengan Treasury, Role RBAC, Leveling Guild, dan perang Guild War real-time.",
      m5Title: "Turnamen Kompetitif",
      m5Desc: "Bracket Single Elimination, Double Elimination & Round Robin lengkap dengan biaya masuk & hadiah.",
      m6Title: "Marketplace & Quest",
      m6Desc: "Jual-beli aman anti double-spend, Quest Harian/Mingguan, Battle Pass 20 Tier & Prestige.",
    },
    explore: {
      title: "Penjelajah Komunitas Publik",
      subtitle: "Lihat Marketplace aktif, Guild, Turnamen kompetitif, dan Banner Gacha secara terbuka tanpa perlu login.",
      tabMarket: "Marketplace",
      tabGuilds: "Guild & War",
      tabTournaments: "Turnamen",
      tabCards: "Banner Kartu",
      searchPlaceholder: "Cari nama item atau key...",
      allCategories: "Semua Kategori",
      buyLoginHint: "Login lewat Discord di Dashboard untuk membeli atau membuat listing.",
      goDashboard: "Buka di Dashboard",
      noMarket: "Belum ada listing marketplace aktif saat ini.",
      noGuilds: "Belum ada Guild. Buat di Discord lewat /guild create!",
      noTournaments: "Belum ada turnamen terjadwal. Buat lewat /tournament create!",
    },
    games: {
      title: "21+ Mini Games Interaktif",
      subtitle: "Mainkan di Discord lewat /games — hadiah Coin, XP, Quest & Battle Pass otomatis bertambah.",
      search: "Cari mini game...",
      all: "Semua Game",
      plays: "dimainkan",
      baseCoins: "Base Coins",
      baseXp: "XP",
      rpgTitle: "6 Hero Class RPG",
      rpgDesc: "Mulai petualangan RPG lewat /rpg create di Discord dan jelajahi Forest, Cave, Dungeon & Castle.",
    },
    leaderboard: {
      title: "Peringkat Global",
      subtitle: "Papan peringkat publik real-time untuk pemain terbaik, guild, juara turnamen, dan Prestige.",
      prev: "Seb.",
      next: "Lanjut",
      page: "Halaman",
      rank: "Rank",
      player: "Pemain",
      level: "Level",
      netWorth: "Kekayaan",
      wins: "Menang",
      xp: "Total XP",
    },
    features: {
      badge: "Tentang VEXORA • Ditenagai Nusa Studios",
      title: "Platform Gaming Discord & Web Publik Terintegrasi",
      desc: "VEXORA memadukan kecepatan Rust + Tokio dengan Discord Components V2, database SQL transaksional, caching Redis/TTL, API REST + WebSocket Axum, serta frontend Next.js yang terpisah dan siap deploy.",
      cmdsTitle: "Referensi Slash Commands",
      freeTag: "Ekosistem Publik Gratis",
      freeTitle: "Akses Standar VEXORA",
      premTag: "Season Pass Koin Virtual",
      premTitle: "Battle Pass VEXORA Season 1",
      openDash: "Buka Web Dashboard",
    },
    dashboard: {
      loading: "Memuat sesi VEXORA Dashboard...",
      loginTitle: "Dashboard Web VEXORA",
      loginDesc: "Masuk menggunakan Discord OAuth2 untuk mengelola inventory, pet, hero RPG, kartu, guild, turnamen & konfigurasi server.",
      loginBtn: "Masuk dengan Discord OAuth2",
      devLabel: "Mode Development Lokal",
      devBtn: "Dev Sign In",
      logout: "Keluar",
      tabs: {
        overview: "Ringkasan",
        profile: "Profil Saya",
        economy: "Ekonomi Saya",
        inventory: "Inventory & Shop",
        characters: "Karakter RPG",
        pets: "Pet Saya",
        cards: "Kartu & Gacha",
        guild: "Guild Saya",
        tournaments: "Turnamen",
        quests: "Quest & Pass",
        achievements: "Achievement",
        market: "Marketplace",
        prestige: "Prestige",
        transactions: "Riwayat Transaksi",
        settings: "Pengaturan",
        premium: "Premium",
        server: "Kelola Server",
        admin: "Admin Panel",
      },
      chartEmptyEco: "Belum ada riwayat ekonomi — mainkan game atau klaim /daily di Discord!",
      chartEmptyGames: "Statistik per game muncul setelah kamu menyelesaikan match pertama.",
    },
  },
} as const;

interface I18nCtx {
  lang: Lang;
  setLang: (lang: Lang) => void;
  t: (typeof TRANSLATIONS)["en"];
}

const LanguageContext = createContext<I18nCtx>({
  lang: "en",
  setLang: () => {},
  t: TRANSLATIONS.en,
});

export function LanguageProvider({ children }: { children: React.ReactNode }) {
  // Default language is always English ("en")
  const [lang, setLangState] = useState<Lang>("en");

  useEffect(() => {
    try {
      const saved = window.localStorage.getItem("vexora_lang");
      if (saved === "id" || saved === "en") {
        setLangState(saved);
      }
    } catch {
      // ignore storage unavailability
    }
  }, []);

  const setLang = (next: Lang) => {
    setLangState(next);
    try {
      window.localStorage.setItem("vexora_lang", next);
    } catch {
      // ignore
    }
  };

  return (
    <LanguageContext.Provider
      value={{
        lang,
        setLang,
        t: TRANSLATIONS[lang] as (typeof TRANSLATIONS)["en"],
      }}
    >
      {children}
    </LanguageContext.Provider>
  );
}

export function useI18n() {
  return useContext(LanguageContext);
}
