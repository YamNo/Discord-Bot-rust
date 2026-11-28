"use client";

import { useEffect, useState } from "react";
import { apiFetch, formatNumber } from "@/lib/api";
import { useI18n } from "@/lib/i18n";
import { Search } from "lucide-react";

export default function GamesPage() {
  const { t } = useI18n();
  const [data, setData] = useState<any>(null);
  const [category, setCategory] = useState("all");
  const [search, setSearch] = useState("");

  useEffect(() => {
    apiFetch("/api/public/games").then(setData).catch(() => null);
  }, []);

  const categories = [
    { id: "all", label: t.games.all },
    { id: "strategy", label: "Strategy & Board" },
    { id: "word_logic", label: "Word & Logic" },
    { id: "casino", label: "Casino & Luck" },
    { id: "arcade", label: "Arcade & Resource" },
    { id: "party", label: "Party & Social" },
  ];

  const games = (data?.games || []).filter((g: any) => {
    const matchCat = category === "all" || g.category_id === category;
    const q = search.trim().toLowerCase();
    const matchQ =
      !q ||
      g.name.toLowerCase().includes(q) ||
      g.description.toLowerCase().includes(q);
    return matchCat && matchQ;
  });

  return (
    <div className="mx-auto max-w-7xl px-4 py-10 sm:px-6">
      <div className="flex flex-col justify-between gap-4 md:flex-row md:items-end">
        <div>
          <h1 className="text-3xl font-black neon-text">{t.games.title}</h1>
          <p className="mt-1 text-sm text-slate-400">{t.games.subtitle}</p>
        </div>

        <div className="relative w-full md:w-72">
          <Search className="absolute left-3 top-2.5 h-4 w-4 text-slate-400" />
          <input
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            placeholder={t.games.search}
            className="w-full rounded-xl border border-purple-500/30 bg-[#0D0B18] py-2 pl-9 pr-3 text-sm text-white outline-none focus:border-purple-400"
          />
        </div>
      </div>

      <div className="mt-6 flex flex-wrap gap-2">
        {categories.map((c) => (
          <button
            key={c.id}
            onClick={() => setCategory(c.id)}
            className={`rounded-xl px-4 py-2 text-xs font-semibold transition ${
              category === c.id
                ? "bg-purple-600 text-white shadow-neon"
                : "border border-purple-500/20 bg-white/5 text-slate-300 hover:bg-purple-500/15"
            }`}
          >
            {c.label}
          </button>
        ))}
      </div>

      <div className="mt-6 grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
        {games.map((g: any) => (
          <div key={g.id} className="glass-panel glass-hover rounded-2xl p-5">
            <div className="flex items-start justify-between">
              <div className="flex items-center gap-3">
                <span className="flex h-11 w-11 items-center justify-center rounded-xl border border-purple-500/30 bg-purple-950/50 text-2xl">
                  {g.emoji}
                </span>
                <div>
                  <h3 className="font-bold text-white">{g.name}</h3>
                  <span className="text-[11px] font-medium text-purple-300">{g.category}</span>
                </div>
              </div>
              <span className="rounded-lg bg-black/40 px-2.5 py-1 text-[11px] font-semibold text-slate-300">
                {formatNumber(g.matches_played)} {t.games.plays}
              </span>
            </div>
            <p className="mt-3 text-xs leading-relaxed text-slate-300">{g.description}</p>
            <div className="mt-4 flex items-center justify-between border-t border-purple-500/15 pt-3 text-xs">
              <span className="text-amber-300">🪙 +{g.base_coins} {t.games.baseCoins}</span>
              <span className="text-indigo-300">✨ +{g.base_xp} {t.games.baseXp}</span>
              <code className="rounded bg-black/60 px-2 py-0.5 text-[11px] text-purple-300">
                /games game:{g.id}
              </code>
            </div>
          </div>
        ))}
      </div>

      {data?.rpg_classes && (
        <section className="mt-12">
          <h2 className="text-2xl font-extrabold text-white">{t.games.rpgTitle}</h2>
          <p className="mt-1 text-sm text-slate-400">{t.games.rpgDesc}</p>
          <div className="mt-5 grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
            {data.rpg_classes.map((cls: any) => (
              <div key={cls.id} className="glass-panel rounded-2xl p-5">
                <div className="flex items-center gap-3">
                  <span className="text-2xl">{cls.emoji}</span>
                  <div>
                    <h3 className="font-bold text-white">{cls.name}</h3>
                    <p className="text-xs text-purple-300">Skill: {cls.skill}</p>
                  </div>
                </div>
                <div className="mt-4 grid grid-cols-3 gap-2 text-xs text-slate-300">
                  <div className="rounded-lg bg-black/40 p-2">HP: <b>{cls.hp}</b></div>
                  <div className="rounded-lg bg-black/40 p-2">MP: <b>{cls.mp}</b></div>
                  <div className="rounded-lg bg-black/40 p-2">STR: <b>{cls.str}</b></div>
                  <div className="rounded-lg bg-black/40 p-2">DEF: <b>{cls.def}</b></div>
                  <div className="rounded-lg bg-black/40 p-2">AGI: <b>{cls.agi}</b></div>
                  <div className="rounded-lg bg-black/40 p-2">INT: <b>{cls.int}</b></div>
                </div>
              </div>
            ))}
          </div>
        </section>
      )}
    </div>
  );
}
