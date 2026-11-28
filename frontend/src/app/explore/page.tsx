"use client";

import Link from "next/link";
import { useEffect, useState } from "react";
import { apiFetch, formatNumber, formatRelativeTime } from "@/lib/api";
import { useI18n } from "@/lib/i18n";
import { Search, Shield, Sparkles, Store, Trophy } from "lucide-react";

export default function ExplorePage() {
  const { t } = useI18n();
  const [tab, setTab] = useState<"market" | "guilds" | "tournaments" | "cards">("market");
  const [market, setMarket] = useState<any>(null);
  const [guilds, setGuilds] = useState<any>(null);
  const [tournaments, setTournaments] = useState<any>(null);
  const [cards, setCards] = useState<any>(null);
  const [category, setCategory] = useState("");
  const [search, setSearch] = useState("");

  useEffect(() => {
    const q = new URLSearchParams();
    if (category) q.set("category", category);
    if (search.trim()) q.set("search", search.trim());
    apiFetch(`/api/public/market?${q.toString()}`).then(setMarket).catch(() => null);
  }, [category, search]);

  useEffect(() => {
    apiFetch("/api/public/guilds").then(setGuilds).catch(() => null);
    apiFetch("/api/public/tournaments").then(setTournaments).catch(() => null);
    apiFetch("/api/public/cards/banners").then(setCards).catch(() => null);
  }, []);

  return (
    <div className="mx-auto max-w-7xl px-4 py-10 sm:px-6">
      <div className="flex flex-col justify-between gap-4 md:flex-row md:items-end">
        <div>
          <h1 className="text-3xl font-black neon-text">{t.explore.title}</h1>
          <p className="mt-1 text-sm text-slate-400">{t.explore.subtitle}</p>
        </div>
        <Link
          href="/dashboard"
          className="rounded-xl bg-purple-600 px-4 py-2 text-xs font-bold text-white shadow-neon hover:brightness-110"
        >
          {t.explore.goDashboard}
        </Link>
      </div>

      <div className="mt-6 flex flex-wrap gap-2">
        {[
          { id: "market", label: t.explore.tabMarket, icon: Store },
          { id: "guilds", label: t.explore.tabGuilds, icon: Shield },
          { id: "tournaments", label: t.explore.tabTournaments, icon: Trophy },
          { id: "cards", label: t.explore.tabCards, icon: Sparkles },
        ].map((item) => (
          <button
            key={item.id}
            onClick={() => setTab(item.id as any)}
            className={`flex items-center gap-2 rounded-xl px-4 py-2 text-xs font-semibold transition ${
              tab === item.id
                ? "bg-purple-600 text-white shadow-neon"
                : "border border-purple-500/20 bg-white/5 text-slate-300 hover:bg-purple-500/15"
            }`}
          >
            <item.icon className="h-3.5 w-3.5" />
            {item.label}
          </button>
        ))}
      </div>

      {tab === "market" && (
        <div className="mt-6 space-y-5">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div className="flex flex-wrap gap-2">
              {["", "equipment", "pet", "card", "item"].map((cat) => (
                <button
                  key={cat || "all"}
                  onClick={() => setCategory(cat)}
                  className={`rounded-lg px-3 py-1.5 text-xs font-semibold capitalize ${
                    category === cat
                      ? "bg-indigo-600 text-white"
                      : "border border-purple-500/20 bg-black/40 text-slate-300"
                  }`}
                >
                  {cat || t.explore.allCategories}
                </button>
              ))}
            </div>
            <div className="relative w-full sm:w-64">
              <Search className="absolute left-3 top-2.5 h-3.5 w-3.5 text-slate-400" />
              <input
                value={search}
                onChange={(e) => setSearch(e.target.value)}
                placeholder={t.explore.searchPlaceholder}
                className="w-full rounded-xl border border-purple-500/30 bg-[#0D0B18] py-2 pl-9 pr-3 text-xs text-white"
              />
            </div>
          </div>

          <p className="text-xs text-purple-300">{t.explore.buyLoginHint}</p>

          {(market?.listings || []).length === 0 ? (
            <div className="glass-panel rounded-2xl p-8 text-center text-sm text-slate-400">
              {t.explore.noMarket}
            </div>
          ) : (
            <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
              {(market?.listings || []).map((l: any) => (
                <div key={l.id} className="glass-panel rounded-2xl p-4 text-xs">
                  <div className="flex justify-between">
                    <b className="text-white">#{l.id} {l.title}</b>
                    <span className="rounded bg-purple-950/60 px-2 py-0.5 text-purple-300">{l.rarity}</span>
                  </div>
                  <p className="mt-1 text-slate-400">
                    {l.item_category} • Exp: {formatRelativeTime(l.expires_at)}
                  </p>
                  <div className="mt-3 flex items-center justify-between">
                    <span className="text-sm font-bold text-amber-300">🪙 {formatNumber(l.price)}</span>
                    <Link
                      href="/dashboard"
                      className="rounded-lg bg-purple-600 px-3 py-1 font-semibold text-white"
                    >
                      {t.explore.goDashboard}
                    </Link>
                  </div>
                </div>
              ))}
            </div>
          )}
        </div>
      )}

      {tab === "guilds" && (
        <div className="mt-6 space-y-6">
          {(guilds?.guilds || []).length === 0 ? (
            <div className="glass-panel rounded-2xl p-8 text-center text-sm text-slate-400">
              {t.explore.noGuilds}
            </div>
          ) : (
            <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
              {(guilds?.guilds || []).map((g: any) => (
                <div key={g.id} className="glass-panel rounded-2xl p-5 text-xs">
                  <span className="text-[11px] font-bold text-purple-300">[{g.tag}] • Lv.{g.level}</span>
                  <h3 className="mt-1 text-lg font-bold text-white">{g.name}</h3>
                  <p className="mt-1 text-slate-400 line-clamp-2">{g.announcement}</p>
                  <div className="mt-3 flex justify-between border-t border-purple-500/15 pt-3 text-slate-300">
                    <span>Treasury: <b className="text-amber-300">🪙 {formatNumber(g.treasury)}</b></span>
                    <span>Wars: <b className="text-emerald-300">{g.war_wins}W / {g.war_losses}L</b></span>
                  </div>
                </div>
              ))}
            </div>
          )}
        </div>
      )}

      {tab === "tournaments" && (
        <div className="mt-6">
          {(tournaments?.tournaments || []).length === 0 ? (
            <div className="glass-panel rounded-2xl p-8 text-center text-sm text-slate-400">
              {t.explore.noTournaments}
            </div>
          ) : (
            <div className="grid gap-4 md:grid-cols-2">
              {(tournaments?.tournaments || []).map((item: any) => (
                <div key={item.id} className="glass-panel rounded-2xl p-5 text-xs">
                  <div className="flex justify-between">
                    <h3 className="text-base font-bold text-white">{item.name}</h3>
                    <span className="rounded bg-purple-600/30 px-2.5 py-0.5 font-semibold uppercase text-purple-200">
                      {item.status}
                    </span>
                  </div>
                  <p className="mt-1 text-slate-400">
                    Game: <b>{item.game_id}</b> • Format: <b>{item.format}</b> • Max: {item.max_players}
                  </p>
                  <p className="mt-2 text-amber-300 font-bold">
                    Prize Pool: 🪙 {formatNumber(item.reward_pool)} (Entry: {formatNumber(item.entry_fee)})
                  </p>
                </div>
              ))}
            </div>
          )}
        </div>
      )}

      {tab === "cards" && (
        <div className="mt-6 space-y-6">
          <div className="grid gap-4 md:grid-cols-2">
            {(cards?.banners || []).map((b: any) => (
              <div key={b.id} className="glass-panel rounded-2xl p-6 text-xs">
                <span className="rounded bg-fuchsia-600/30 px-2 py-0.5 font-bold uppercase text-fuchsia-200">
                  {b.id} banner
                </span>
                <h3 className="mt-2 text-lg font-bold text-white">{b.name}</h3>
                <p className="mt-1 text-slate-300">{b.description}</p>
                <p className="mt-3 text-purple-300">{b.rates_summary}</p>
                <p className="mt-2 text-amber-300 font-semibold">
                  1x: 🪙 {b.single_cost} • 10x: 🪙 {b.multi_cost} • Guarantee Pity: {b.pity_max}
                </p>
              </div>
            ))}
          </div>

          <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
            {(cards?.catalog || []).map((c: any) => (
              <div key={c.card_id} className="glass-panel rounded-xl p-4 text-xs">
                <div className="flex justify-between">
                  <b className="text-white">{c.name}</b>
                  <span className="text-purple-300">{c.rarity}</span>
                </div>
                <p className="text-slate-400">{c.series}</p>
                <p className="mt-2 text-slate-300">ATK {c.attack} / DEF {c.defense}</p>
                <p className="text-indigo-300">{c.ability}</p>
              </div>
            ))}
          </div>
        </div>
      )}
    </div>
  );
}
