"use client";

import Link from "next/link";
import { useI18n } from "@/lib/i18n";

export default function FeaturesPage() {
  const { lang, t } = useI18n();

  const commands = lang === "id" ? [
    { cmd: "/help, /menu, /games, /join, /lang", desc: "Pusat bantuan, launcher utama, gabung room kode, ganti bahasa (EN/ID) & 21 mini games multiplayer/solo." },
    { cmd: "/profile, /balance, /daily, /shop, /inventory, /stats", desc: "Profil gaming lengkap, ekonomi bank/wallet, shop booster & statistik detail." },
    { cmd: "/rpg create|profile|adventure|dungeon|battle|inventory|equipment|skill", desc: "6 Hero Class, eksplorasi World/Forest/Cave/Dungeon/Castle, Boss & Gear Common..Mythic." },
    { cmd: "/pet catch|collection|profile|train|feed|evolve|battle", desc: "Koleksi pet virtual, evolution stages, trading & turn-based battle PvE/PvP." },
    { cmd: "/card collection|pack|gacha|upgrade|trade|album", desc: "Kartu karakter Common..Limited, rate transparan, 50-pull pity & card duel." },
    { cmd: "/tournament create|join|leave|bracket|leaderboard", desc: "Turnamen kompetitif Single/Double Elimination & Round Robin dengan prize pool." },
    { cmd: "/guild create|join|invite|profile|members|upgrade|war", desc: "Komunitas Guild RBAC, Treasury, pengumuman & perang Guild War real-time." },
    { cmd: "/market browse|sell|buy|listings|history", desc: "Marketplace antar pemain anti double-buy dengan pajak 5% & auto-expiry." },
    { cmd: "/quest, /battlepass, /event, /achievement, /prestige", desc: "Daily/Weekly Quests, Battle Pass 20 Tiers, Event Boss musiman & Prestige." },
    { cmd: "/premium, /vote", desc: "Membership Premium (Basic/Pro/Elite via QRIS & bukti TF ke channel) serta /vote top.gg untuk 1 jam Basic Premium gratis." },
    { cmd: "/support", desc: "Donasi QRIS (FAHPS) & link resmi Discord Support Server Vexora." },
  ] : [
    { cmd: "/help, /menu, /games, /join, /lang", desc: "Help center, main interactive hub, join room by code, language switcher (EN/ID) & 21 solo/multiplayer mini games." },
    { cmd: "/profile, /balance, /daily, /shop, /inventory, /stats", desc: "Full gaming profile card, wallet & bank economy, boosters & match statistics." },
    { cmd: "/rpg create|profile|adventure|dungeon|battle|inventory|equipment|skill", desc: "6 Hero Classes, World/Forest/Cave/Dungeon/Castle zones, Bosses & Common..Mythic gear." },
    { cmd: "/pet catch|collection|profile|train|feed|evolve|battle", desc: "Catch virtual pets, feed, train, evolve stages, trade & PvE/PvP battles." },
    { cmd: "/card collection|pack|gacha|upgrade|trade|album", desc: "Common..Limited character cards, transparent gacha rates, 50-pull pity & card duels." },
    { cmd: "/tournament create|join|leave|bracket|leaderboard", desc: "Single/Double Elimination & Round Robin tournaments with auto entry-fee refunds." },
    { cmd: "/guild create|join|invite|profile|members|upgrade|war", desc: "RBAC Guild communities, Treasury vault, announcements, leveling & Guild Wars." },
    { cmd: "/market browse|sell|buy|listings|history", desc: "Atomic player marketplace preventing double-buys with 5% tax & auto-expiry." },
    { cmd: "/quest, /battlepass, /event, /achievement, /prestige", desc: "Daily/Weekly Quests, 20-Tier Battle Pass, Seasonal Boss Events & Prestige." },
    { cmd: "/premium, /vote", desc: "Premium Membership (Basic/Pro/Elite via QRIS proof channel) plus /vote on top.gg for 1 hour of free Basic Premium." },
    { cmd: "/support", desc: "QRIS donation card & official Vexora Discord Support Server invite link." },
  ];

  const freeList = lang === "id" ? [
    "• Akses seluruh 21+ Mini Games & Multiplayer Room",
    "• Full RPG Adventure, Pets, Gacha Cards & Quests",
    "• Free Track Battle Pass + Tournament & Guild Arena",
    "• Akses penuh Player Web Dashboard via Discord OAuth2",
  ] : [
    "• Full access to all 21+ Mini Games & Multiplayer Lobbies",
    "• Complete RPG Adventure, Virtual Pets, Gacha Cards & Quests",
    "• Free Battle Pass track, Tournaments & Guild Wars",
    "• Live Web Dashboard & Public Explorer with Discord OAuth2",
  ];

  const premList = lang === "id" ? [
    "• Unlock langsung menggunakan 2,500 Vexora Coins (non pay-to-win)",
    "• Bonus coins & 2x XP Chips ekstra di setiap tier Battle Pass",
    "• Title eksklusif musiman di Tier 20: Neon Sovereign",
    "• Dukungan Server Multiplier & Event Config untuk Admin Server",
  ] : [
    "• Unlockable directly with 2,500 Vexora Coins (fair play)",
    "• Bonus coins & 2x XP Chips across Battle Pass milestone tiers",
    "• Exclusive seasonal Tier 20 Title: Neon Sovereign",
    "• Server XP/Economy multiplier & Seasonal Event creation tools",
  ];

  return (
    <div className="mx-auto max-w-7xl px-4 py-10 sm:px-6 space-y-10">
      <section className="glass-panel rounded-3xl p-8">
        <span className="text-xs font-bold uppercase tracking-widest text-purple-300">
          {t.features.badge}
        </span>
        <h1 className="mt-2 text-3xl font-black neon-text sm:text-4xl">
          {t.features.title}
        </h1>
        <p className="mt-3 max-w-3xl text-sm leading-relaxed text-slate-300">
          {t.features.desc}
        </p>
      </section>

      <section>
        <h2 className="text-2xl font-extrabold text-white">{t.features.cmdsTitle}</h2>
        <div className="mt-4 grid gap-4 md:grid-cols-2">
          {commands.map((g) => (
            <div key={g.cmd} className="glass-panel rounded-2xl p-5">
              <code className="text-xs font-bold text-purple-300">{g.cmd}</code>
              <p className="mt-2 text-sm text-slate-300">{g.desc}</p>
            </div>
          ))}
        </div>
      </section>

      <section className="grid gap-6 md:grid-cols-2">
        <div className="glass-panel rounded-2xl p-6">
          <span className="rounded-full bg-slate-800 px-3 py-1 text-xs font-semibold text-slate-200">
            {t.features.freeTag}
          </span>
          <h3 className="mt-3 text-xl font-bold text-white">{t.features.freeTitle}</h3>
          <ul className="mt-3 space-y-2 text-sm text-slate-300">
            {freeList.map((line) => <li key={line}>{line}</li>)}
          </ul>
        </div>

        <div className="glass-panel rounded-2xl border-purple-400/50 p-6 shadow-neon">
          <span className="rounded-full bg-purple-600/30 px-3 py-1 text-xs font-semibold text-purple-200">
            {t.features.premTag}
          </span>
          <h3 className="mt-3 text-xl font-bold text-white">{t.features.premTitle}</h3>
          <ul className="mt-3 space-y-2 text-sm text-slate-300">
            {premList.map((line) => <li key={line}>{line}</li>)}
          </ul>
          <Link
            href="/dashboard"
            className="mt-5 inline-block rounded-xl bg-purple-600 px-5 py-2.5 text-xs font-bold text-white hover:brightness-110"
          >
            {t.features.openDash}
          </Link>
        </div>
      </section>
    </div>
  );
}
