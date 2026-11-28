"use client";

import { useI18n } from "@/lib/i18n";
import {
  Area,
  AreaChart,
  Bar,
  BarChart,
  CartesianGrid,
  ResponsiveContainer,
  Tooltip,
  XAxis,
  YAxis,
} from "recharts";

export function EconomyActivityChart({
  data,
}: {
  data: Array<{ label: string; earned: number; spent: number }>;
}) {
  const { t } = useI18n();
  if (!data || data.length === 0) {
    return (
      <div className="flex h-56 items-center justify-center rounded-xl border border-purple-500/20 bg-black/30 px-4 text-center text-sm text-slate-400">
        {t.dashboard.chartEmptyEco}
      </div>
    );
  }

  return (
    <div className="h-64 w-full">
      <ResponsiveContainer width="100%" height="100%">
        <AreaChart data={data}>
          <defs>
            <linearGradient id="vexoraEarned" x1="0" y1="0" x2="0" y2="1">
              <stop offset="5%" stopColor="#a855f7" stopOpacity={0.65} />
              <stop offset="95%" stopColor="#a855f7" stopOpacity={0.02} />
            </linearGradient>
            <linearGradient id="vexoraSpent" x1="0" y1="0" x2="0" y2="1">
              <stop offset="5%" stopColor="#6366f1" stopOpacity={0.5} />
              <stop offset="95%" stopColor="#6366f1" stopOpacity={0.02} />
            </linearGradient>
          </defs>
          <CartesianGrid strokeDasharray="3 3" stroke="rgba(168,85,247,0.12)" />
          <XAxis dataKey="label" stroke="#94a3b8" fontSize={12} />
          <YAxis stroke="#94a3b8" fontSize={12} />
          <Tooltip
            contentStyle={{
              backgroundColor: "#0d0b18",
              border: "1px solid rgba(168,85,247,0.45)",
              borderRadius: "10px",
              color: "#f8fafc",
            }}
          />
          <Area
            type="monotone"
            dataKey="earned"
            name="Coins Earned"
            stroke="#c084fc"
            fillOpacity={1}
            fill="url(#vexoraEarned)"
          />
          <Area
            type="monotone"
            dataKey="spent"
            name="Coins Spent"
            stroke="#818cf8"
            fillOpacity={1}
            fill="url(#vexoraSpent)"
          />
        </AreaChart>
      </ResponsiveContainer>
    </div>
  );
}

export function GameStatsBarChart({
  data,
}: {
  data: Array<{ game_id: string; wins: number; losses: number }>;
}) {
  const { t } = useI18n();
  if (!data || data.length === 0) {
    return (
      <div className="flex h-56 items-center justify-center rounded-xl border border-purple-500/20 bg-black/30 px-4 text-center text-sm text-slate-400">
        {t.dashboard.chartEmptyGames}
      </div>
    );
  }

  return (
    <div className="h-64 w-full">
      <ResponsiveContainer width="100%" height="100%">
        <BarChart data={data.slice(0, 8)}>
          <CartesianGrid strokeDasharray="3 3" stroke="rgba(168,85,247,0.12)" />
          <XAxis dataKey="game_id" stroke="#94a3b8" fontSize={11} />
          <YAxis stroke="#94a3b8" fontSize={12} />
          <Tooltip
            contentStyle={{
              backgroundColor: "#0d0b18",
              border: "1px solid rgba(168,85,247,0.45)",
              borderRadius: "10px",
              color: "#f8fafc",
            }}
          />
          <Bar dataKey="wins" name="Wins" fill="#a855f7" radius={[4, 4, 0, 0]} />
          <Bar dataKey="losses" name="Losses" fill="#475569" radius={[4, 4, 0, 0]} />
        </BarChart>
      </ResponsiveContainer>
    </div>
  );
}
