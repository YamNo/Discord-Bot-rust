"use client";

import Link from "next/link";
import { useEffect, useState } from "react";
import { apiFetch, formatNumber } from "@/lib/api";
import { useI18n } from "@/lib/i18n";
import { useRealtime } from "@/hooks/useRealtime";
import {
  Coins,
  Crown,
  Flame,
  Gamepad2,
  Shield,
  Sparkles,
  Store,
  Swords,
  Trophy,
  Users,
} from "lucide-react";

interface PublicStats {
  total_players: number;
  total_games_played: number;
  total_coins_circulation: number;
  total_guilds: number;
  active_tournaments: number;
  active_listings: number;
  total_pets: number;
  total_cards: number;
  total_characters: number;
  mini_games_count: number;
  redis_active: boolean;
  uptime_secs: number;
}

export default function HomePage() {
  const { t } = useI18n();
  const [stats, setStats] = useState<PublicStats | null>(null);
  const [eventData, setEventData] = useState<any>(null);
  const { connected, events } = useRealtime();

  useEffect(() => {
    apiFetch<PublicStats>("/api/public/stats").then(setStats).catch(() => null);
    apiFetch("/api/public/events").then(setEventData).catch(() => null);
  }, []);

  const inviteUrl =
    process.env.NEXT_PUBLIC_DISCORD_INVITE || "https://discord.com/oauth2/authorize";

  const modules = [
    { icon: Gamepad2, title: t.home.m1Title, desc: t.home.m1Desc },
    { icon: Swords, title: t.home.m2Title, desc: t.home.m2Desc },
    { icon: Sparkles, title: t.home.m3Title, desc: t.home.m3Desc },
    { icon: Shield, title: t.home.m4Title, desc: t.home.m4Desc },
    { icon: Trophy, title: t.home.m5Title, desc: t.home.m5Desc },
    { icon: Store, title: t.home.m6Title, desc: t.home.m6Desc },
  ];

  return (
    <div className="mx-auto max-w-7xl px-4 py-10 sm:px-6">
      <section className="glass-panel relative overflow-hidden rounded-3xl p-6 sm:p-10">
        <div className="grid items-center gap-8 lg:grid-cols-12">
          <div className="lg:col-span-7">
            <div className="mb-4 inline-flex items-center gap-2 rounded-full border border-purple-500/40 bg-purple-950/60 px-3.5 py-1 text-xs font-semibold text-purple-200">
              <span
                className={`h-2 w-2 rounded-full ${
                  connected ? "bg-emerald-400 animate-pulse" : "bg-amber-400"
                }`}
              />
              {t.home.badge}
            </div>
            <h1 className="text-4xl font-black tracking-tight sm:text-5xl lg:text-6xl">
              <span className="neon-text">VEXORA</span>
              <span className="mt-2 block text-2xl font-bold text-slate-200 sm:text-3xl">
                {t.home.tagline}
              </span>
            </h1>
            <p className="mt-4 max-w-2xl text-sm leading-relaxed text-slate-300 sm:text-base">
              {t.home.subtitle}
            </p>
            <div className="mt-7 flex flex-wrap gap-3">
              <Link
                href="/dashboard"
                className="rounded-xl bg-gradient-to-r from-purple-600 via-fuchsia-600 to-indigo-600 px-6 py-3 text-sm font-bold text-white shadow-neon transition hover:brightness-110"
              >
                {t.home.ctaDashboard}
              </Link>
              <Link
                href="/explore"
                className="rounded-xl border border-purple-400/50 bg-purple-950/50 px-5 py-3 text-sm font-semibold text-purple-100 transition hover:bg-purple-600/30"
              >
                {t.home.ctaExplore}
              </Link>
              <a
                href={inviteUrl}
                target="_blank"
                rel="noreferrer"
                className="rounded-xl border border-purple-400/40 bg-white/5 px-5 py-3 text-sm font-semibold text-slate-100 transition hover:bg-purple-500/20"
              >
                {t.home.ctaInvite}
              </a>
              <Link
                href="/games"
                className="rounded-xl border border-slate-700 bg-black/40 px-5 py-3 text-sm font-semibold text-slate-300 hover:border-purple-500/40 hover:text-white"
              >
                {t.home.ctaGames}
              </Link>
            </div>
          </div>

          <div className="lg:col-span-5">
            <div className="relative overflow-hidden rounded-2xl border border-purple-500/40 bg-black/60 shadow-neon">
              <img
                src="/VEXORA_Banner_Fit.png"
                alt="VEXORA Gaming Ecosystem Banner"
                className="h-60 w-full object-cover sm:h-72"
              />
              <div className="flex items-center justify-between border-t border-purple-500/30 bg-[#090814]/90 px-4 py-3">
                <div className="flex items-center gap-2.5">
                  <img
                    src="/VEXORA_Profile_Fit.png"
                    alt="VEXORA Avatar"
                    className="h-9 w-9 rounded-full border border-purple-400 object-cover"
                  />
                  <div>
                    <p className="text-xs font-bold text-white">VEXORA#Bot</p>
                    <p className="text-[11px] text-purple-300">{t.home.botStatus}</p>
                  </div>
                </div>
                <span className="rounded-md border border-emerald-500/40 bg-emerald-500/15 px-2.5 py-1 text-[11px] font-semibold text-emerald-300">
                  {t.home.liveSync}
                </span>
              </div>
            </div>
          </div>
        </div>
      </section>

      <section className="mt-8 grid grid-cols-2 gap-4 sm:grid-cols-3 lg:grid-cols-6">
        {[
          { label: t.home.statPlayers, value: stats?.total_players ?? 0, icon: Users },
          { label: t.home.statGames, value: stats?.total_games_played ?? 0, icon: Gamepad2 },
          { label: t.home.statCoins, value: stats?.total_coins_circulation ?? 0, icon: Coins },
          { label: t.home.statGuilds, value: stats?.total_guilds ?? 0, icon: Shield },
          { label: t.home.statPetsCards, value: (stats?.total_pets ?? 0) + (stats?.total_cards ?? 0), icon: Crown },
          { label: t.home.statMarket, value: stats?.active_listings ?? 0, icon: Store },
        ].map((stat) => (
          <div key={stat.label} className="glass-panel glass-hover rounded-2xl p-4">
            <div className="flex items-center justify-between text-purple-300">
              <span className="text-xs font-medium text-slate-400">{stat.label}</span>
              <stat.icon className="h-4 w-4 text-purple-400" />
            </div>
            <p className="mt-2 text-2xl font-extrabold text-white">
              {formatNumber(stat.value)}
            </p>
          </div>
        ))}
      </section>

      {eventData?.event && (
        <section className="mt-8 glass-panel rounded-2xl border-fuchsia-500/40 p-6">
          <div className="flex flex-col justify-between gap-4 md:flex-row md:items-center">
            <div>
              <div className="flex items-center gap-2 text-xs font-bold uppercase tracking-wider text-fuchsia-300">
                <Flame className="h-4 w-4" /> {t.home.eventBadge}
              </div>
              <h2 className="mt-1 text-2xl font-extrabold text-white">
                {eventData.event.name}
              </h2>
              <p className="mt-1 text-sm text-slate-300">{eventData.event.description}</p>
            </div>
            <div className="min-w-[240px] rounded-xl border border-purple-500/30 bg-black/40 p-4">
              <div className="flex justify-between text-xs font-semibold text-purple-200">
                <span>Boss: {eventData.event.boss_name}</span>
                <span>
                  {formatNumber(eventData.event.boss_hp)} / {formatNumber(eventData.event.boss_max_hp)} HP
                </span>
              </div>
              <div className="mt-2 h-2.5 overflow-hidden rounded-full bg-slate-800">
                <div
                  className="h-full rounded-full bg-gradient-to-r from-purple-500 to-fuchsia-500"
                  style={{
                    width: `${Math.max(
                      4,
                      Math.min(100, (eventData.event.boss_hp / Math.max(1, eventData.event.boss_max_hp)) * 100)
                    )}%`,
                  }}
                />
              </div>
            </div>
          </div>
        </section>
      )}

      <section className="mt-10">
        <div className="mb-6 flex items-end justify-between">
          <div>
            <h2 className="text-2xl font-extrabold text-white">{t.home.ecoTitle}</h2>
            <p className="text-sm text-slate-400">{t.home.ecoDesc}</p>
          </div>
          <Link href="/features" className="text-xs font-semibold text-purple-300 hover:underline">
            {t.home.viewDocs}
          </Link>
        </div>

        <div className="grid gap-4 md:grid-cols-2 lg:grid-cols-3">
          {modules.map((mod) => (
            <div key={mod.title} className="glass-panel glass-hover rounded-2xl p-5">
              <div className="mb-3 inline-flex rounded-xl border border-purple-500/30 bg-purple-950/60 p-2.5 text-purple-300">
                <mod.icon className="h-5 w-5" />
              </div>
              <h3 className="text-lg font-bold text-white">{mod.title}</h3>
              <p className="mt-2 text-sm leading-relaxed text-slate-300">{mod.desc}</p>
            </div>
          ))}
        </div>
      </section>

      <section className="mt-10 glass-panel rounded-2xl p-6">
        <div className="flex items-center justify-between">
          <h3 className="text-base font-bold text-white">{t.home.wsTitle}</h3>
          <span className="text-xs text-slate-400">
            {connected ? t.home.wsConnected : t.home.wsReconnecting}
          </span>
        </div>
        <div className="mt-3 grid gap-2 sm:grid-cols-2 lg:grid-cols-3">
          {events.length === 0 ? (
            <p className="text-xs text-slate-400">{t.home.wsEmpty}</p>
          ) : (
            events.slice(0, 6).map((ev, i) => (
              <div
                key={i}
                className="rounded-xl border border-purple-500/20 bg-black/40 px-3 py-2 text-xs text-slate-300"
              >
                <span className="font-bold text-purple-300">{ev.type}</span>{" "}
                <span className="text-slate-400">
                  {ev.payload ? JSON.stringify(ev.payload).slice(0, 64) : ""}
                </span>
              </div>
            ))
          )}
        </div>
      </section>
    </div>
  );
}
