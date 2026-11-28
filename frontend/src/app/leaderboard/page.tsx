"use client";

import { useEffect, useState } from "react";
import { apiFetch, formatNumber } from "@/lib/api";
import { useI18n } from "@/lib/i18n";

const MODES = [
  { id: "richest", label: "🪙 Richest" },
  { id: "highest_level", label: "⭐ Highest Level" },
  { id: "most_wins", label: "🏆 Most Wins" },
  { id: "most_xp", label: "⚡ Most XP" },
  { id: "most_games", label: "🎮 Most Games" },
  { id: "guilds", label: "🏰 Top Guilds" },
  { id: "tournaments", label: "🥊 Tournaments" },
  { id: "prestige", label: "🌌 Prestige" },
];

export default function LeaderboardPage() {
  const { t } = useI18n();
  const [mode, setMode] = useState("richest");
  const [page, setPage] = useState(1);
  const [data, setData] = useState<any>(null);

  useEffect(() => {
    const playerCat = ["richest", "highest_level", "most_wins", "most_xp", "most_games"].includes(mode)
      ? mode
      : "richest";
    apiFetch(`/api/public/leaderboard?category=${playerCat}&page=${page}`)
      .then(setData)
      .catch(() => null);
  }, [mode, page]);

  const isPlayerBoard = ["richest", "highest_level", "most_wins", "most_xp", "most_games"].includes(mode);

  return (
    <div className="mx-auto max-w-7xl px-4 py-10 sm:px-6">
      <h1 className="text-3xl font-black neon-text">{t.leaderboard.title}</h1>
      <p className="mt-1 text-sm text-slate-400">{t.leaderboard.subtitle}</p>

      <div className="mt-6 flex flex-wrap gap-2">
        {MODES.map((m) => (
          <button
            key={m.id}
            onClick={() => {
              setMode(m.id);
              setPage(1);
            }}
            className={`rounded-xl px-4 py-2 text-xs font-semibold transition ${
              mode === m.id
                ? "bg-purple-600 text-white shadow-neon"
                : "border border-purple-500/20 bg-white/5 text-slate-300 hover:bg-purple-500/15"
            }`}
          >
            {m.label}
          </button>
        ))}
      </div>

      <div className="mt-6 glass-panel overflow-hidden rounded-2xl">
        {isPlayerBoard && (
          <div className="overflow-x-auto">
            <table className="w-full text-left text-sm">
              <thead className="border-b border-purple-500/20 bg-purple-950/30 text-xs uppercase text-purple-200">
                <tr>
                  <th className="px-5 py-3">{t.leaderboard.rank}</th>
                  <th className="px-5 py-3">{t.leaderboard.player}</th>
                  <th className="px-5 py-3">{t.leaderboard.level}</th>
                  <th className="px-5 py-3">{t.leaderboard.netWorth}</th>
                  <th className="px-5 py-3">{t.leaderboard.wins}</th>
                  <th className="px-5 py-3">{t.leaderboard.xp}</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-purple-500/10">
                {(data?.players || []).map((p: any, idx: number) => (
                  <tr key={p.user_id} className="hover:bg-white/5">
                    <td className="px-5 py-3 font-bold text-purple-300">
                      #{(page - 1) * 15 + idx + 1}
                    </td>
                    <td className="px-5 py-3 font-semibold text-white">{p.display_name}</td>
                    <td className="px-5 py-3 text-slate-300">Lv.{p.level}</td>
                    <td className="px-5 py-3 text-amber-300">🪙 {formatNumber(p.net_worth)}</td>
                    <td className="px-5 py-3 text-emerald-300">{formatNumber(p.total_wins)}</td>
                    <td className="px-5 py-3 text-indigo-300">{formatNumber(p.total_xp)} XP</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}

        {mode === "guilds" && (
          <div className="overflow-x-auto">
            <table className="w-full text-left text-sm">
              <thead className="border-b border-purple-500/20 bg-purple-950/30 text-xs uppercase text-purple-200">
                <tr>
                  <th className="px-5 py-3">#</th>
                  <th className="px-5 py-3">Guild</th>
                  <th className="px-5 py-3">{t.leaderboard.level}</th>
                  <th className="px-5 py-3">Treasury</th>
                  <th className="px-5 py-3">War Wins</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-purple-500/10">
                {(data?.guilds || []).map((g: any, idx: number) => (
                  <tr key={g.id} className="hover:bg-white/5">
                    <td className="px-5 py-3 font-bold text-purple-300">#{idx + 1}</td>
                    <td className="px-5 py-3 font-semibold text-white">[{g.tag}] {g.name}</td>
                    <td className="px-5 py-3 text-slate-300">Lv.{g.level}</td>
                    <td className="px-5 py-3 text-amber-300">🪙 {formatNumber(g.treasury)}</td>
                    <td className="px-5 py-3 text-emerald-300">{g.war_wins}W / {g.war_losses}L</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}

        {mode === "tournaments" && (
          <div className="overflow-x-auto">
            <table className="w-full text-left text-sm">
              <thead className="border-b border-purple-500/20 bg-purple-950/30 text-xs uppercase text-purple-200">
                <tr>
                  <th className="px-5 py-3">#</th>
                  <th className="px-5 py-3">{t.leaderboard.player}</th>
                  <th className="px-5 py-3">Titles Won</th>
                  <th className="px-5 py-3">Match Wins</th>
                  <th className="px-5 py-3">Total Coins</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-purple-500/10">
                {(data?.tournaments || []).map((item: any, idx: number) => (
                  <tr key={item.user_id} className="hover:bg-white/5">
                    <td className="px-5 py-3 font-bold text-purple-300">#{idx + 1}</td>
                    <td className="px-5 py-3 font-semibold text-white">{item.display_name}</td>
                    <td className="px-5 py-3 text-amber-300">{item.titles_won} 🏆</td>
                    <td className="px-5 py-3 text-emerald-300">{item.total_wins}</td>
                    <td className="px-5 py-3 text-purple-200">🪙 {formatNumber(item.total_rewards)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}

        {mode === "prestige" && (
          <div className="overflow-x-auto">
            <table className="w-full text-left text-sm">
              <thead className="border-b border-purple-500/20 bg-purple-950/30 text-xs uppercase text-purple-200">
                <tr>
                  <th className="px-5 py-3">#</th>
                  <th className="px-5 py-3">Ascendant</th>
                  <th className="px-5 py-3">Prestige</th>
                  <th className="px-5 py-3">Bonus</th>
                  <th className="px-5 py-3">Title</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-purple-500/10">
                {(data?.prestige || []).map((p: any, idx: number) => (
                  <tr key={p.user_id} className="hover:bg-white/5">
                    <td className="px-5 py-3 font-bold text-purple-300">#{idx + 1}</td>
                    <td className="px-5 py-3 font-semibold text-white">{p.display_name}</td>
                    <td className="px-5 py-3 text-fuchsia-300">Prestige {p.prestige_level}</td>
                    <td className="px-5 py-3 text-emerald-300">+{p.prestige_bonus_pct}%</td>
                    <td className="px-5 py-3 text-amber-300">{p.active_title || "-"}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </div>

      {isPlayerBoard && (
        <div className="mt-4 flex items-center justify-end gap-3">
          <button
            disabled={page <= 1}
            onClick={() => setPage((p) => Math.max(1, p - 1))}
            className="rounded-lg border border-purple-500/30 px-3 py-1.5 text-xs text-slate-200 disabled:opacity-40"
          >
            {t.leaderboard.prev}
          </button>
          <span className="text-xs text-slate-400">{t.leaderboard.page} {page}</span>
          <button
            onClick={() => setPage((p) => p + 1)}
            className="rounded-lg border border-purple-500/30 px-3 py-1.5 text-xs text-slate-200"
          >
            {t.leaderboard.next}
          </button>
        </div>
      )}
    </div>
  );
}
