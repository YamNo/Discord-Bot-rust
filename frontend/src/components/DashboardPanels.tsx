"use client";

import { useState } from "react";
import { apiFetch, formatNumber, formatRelativeTime } from "@/lib/api";

export function ActionNotice({
  notice,
  onClear,
}: {
  notice: { ok: boolean; text: string } | null;
  onClear: () => void;
}) {
  if (!notice) return null;
  return (
    <div
      className={`mb-5 flex items-center justify-between rounded-xl border px-4 py-3 text-sm ${
        notice.ok
          ? "border-emerald-500/40 bg-emerald-950/40 text-emerald-200"
          : "border-rose-500/40 bg-rose-950/40 text-rose-200"
      }`}
    >
      <span>{notice.text}</span>
      <button onClick={onClear} className="ml-4 text-xs underline opacity-80">
        Tutup
      </button>
    </div>
  );
}

export function GuildPanel({
  data,
  onRefresh,
  notify,
}: {
  data: any;
  onRefresh: () => void;
  notify: (ok: boolean, text: string) => void;
}) {
  const [name, setName] = useState("");
  const [tag, setTag] = useState("");
  const [joinTarget, setJoinTarget] = useState("");
  const [depositAmt, setDepositAmt] = useState("250");
  const [announce, setAnnounce] = useState("");
  const [warTarget, setWarTarget] = useState("");

  const act = async (payload: any) => {
    try {
      await apiFetch("/api/me/guild/action", {
        method: "POST",
        body: JSON.stringify(payload),
      });
      notify(true, "Aksi Guild berhasil dijalankan!");
      onRefresh();
    } catch (e: any) {
      notify(false, e.message);
    }
  };

  if (!data?.guild) {
    return (
      <div className="grid gap-6 md:grid-cols-2">
        <div className="glass-panel rounded-2xl p-6">
          <h3 className="text-lg font-bold text-white">Buat Guild Baru (1,000 Coins)</h3>
          <div className="mt-4 space-y-3">
            <input
              value={name}
              onChange={(e) => setName(e.target.value)}
              placeholder="Nama Guild (contoh: Nusa Vanguard)"
              className="w-full rounded-xl border border-purple-500/30 bg-black/40 px-3 py-2 text-sm text-white"
            />
            <input
              value={tag}
              onChange={(e) => setTag(e.target.value)}
              placeholder="Tag 2-5 huruf (contoh: NUSA)"
              className="w-full rounded-xl border border-purple-500/30 bg-black/40 px-3 py-2 text-sm text-white"
            />
            <button
              onClick={() => act({ action: "create", name, tag })}
              className="rounded-xl bg-purple-600 px-4 py-2 text-xs font-bold text-white"
            >
              Create Guild
            </button>
          </div>
        </div>

        <div className="glass-panel rounded-2xl p-6">
          <h3 className="text-lg font-bold text-white">Gabung Guild yang Ada</h3>
          <div className="mt-4 flex gap-2">
            <input
              value={joinTarget}
              onChange={(e) => setJoinTarget(e.target.value)}
              placeholder="Masukkan Nama atau Tag Guild"
              className="flex-1 rounded-xl border border-purple-500/30 bg-black/40 px-3 py-2 text-sm text-white"
            />
            <button
              onClick={() => act({ action: "join", name: joinTarget })}
              className="rounded-xl bg-indigo-600 px-4 py-2 text-xs font-bold text-white"
            >
              Join
            </button>
          </div>
          <div className="mt-4 space-y-2">
            {(data?.leaderboard || []).slice(0, 5).map((g: any) => (
              <div key={g.id} className="flex justify-between rounded-lg bg-black/30 px-3 py-2 text-xs">
                <span className="text-white">[{g.tag}] {g.name}</span>
                <span className="text-purple-300">Lv.{g.level}</span>
              </div>
            ))}
          </div>
        </div>
      </div>
    );
  }

  return (
    <div className="space-y-6">
      <div className="glass-panel rounded-2xl p-6">
        <div className="flex flex-wrap items-center justify-between gap-4">
          <div>
            <span className="text-xs font-bold uppercase text-purple-300">
              [{data.guild.tag}] • Role: {data.membership?.role}
            </span>
            <h3 className="text-2xl font-black text-white">{data.guild.name}</h3>
            <p className="mt-1 text-xs text-slate-300">{data.guild.announcement}</p>
          </div>
          <div className="flex flex-wrap gap-2">
            <button
              onClick={() => act({ action: "upgrade" })}
              className="rounded-xl bg-purple-600 px-3.5 py-2 text-xs font-bold text-white"
            >
              Upgrade Guild
            </button>
            <button
              onClick={() => act({ action: "leave" })}
              className="rounded-xl border border-rose-500/40 px-3.5 py-2 text-xs font-semibold text-rose-300"
            >
              Leave Guild
            </button>
          </div>
        </div>

        <div className="mt-4 grid grid-cols-2 gap-3 sm:grid-cols-4 text-xs">
          <div className="rounded-xl bg-black/40 p-3">Level: <b>{data.guild.level}</b></div>
          <div className="rounded-xl bg-black/40 p-3">Treasury: <b className="text-amber-300">🪙 {formatNumber(data.guild.treasury)}</b></div>
          <div className="rounded-xl bg-black/40 p-3">War Wins: <b className="text-emerald-300">{data.guild.war_wins}</b></div>
          <div className="rounded-xl bg-black/40 p-3">Members: <b>{(data.members || []).length}</b></div>
        </div>

        <div className="mt-4 grid gap-3 md:grid-cols-3">
          <div className="flex gap-2">
            <input
              value={depositAmt}
              onChange={(e) => setDepositAmt(e.target.value)}
              className="w-28 rounded-xl border border-purple-500/30 bg-black/40 px-3 py-1.5 text-xs text-white"
            />
            <button
              onClick={() => act({ action: "deposit", amount: Number(depositAmt) || 0 })}
              className="rounded-xl bg-indigo-600 px-3 py-1.5 text-xs font-semibold text-white"
            >
              Deposit Treasury
            </button>
          </div>
          <div className="flex gap-2">
            <input
              value={announce}
              onChange={(e) => setAnnounce(e.target.value)}
              placeholder="Pengumuman baru..."
              className="flex-1 rounded-xl border border-purple-500/30 bg-black/40 px-3 py-1.5 text-xs text-white"
            />
            <button
              onClick={() => act({ action: "announce", announcement: announce })}
              className="rounded-xl border border-purple-500/40 px-3 py-1.5 text-xs text-purple-200"
            >
              Set Notice
            </button>
          </div>
          <div className="flex gap-2">
            <input
              value={warTarget}
              onChange={(e) => setWarTarget(e.target.value)}
              placeholder="Guild Tag Lawan..."
              className="flex-1 rounded-xl border border-purple-500/30 bg-black/40 px-3 py-1.5 text-xs text-white"
            />
            <button
              onClick={() => act({ action: "war_challenge", target_guild: warTarget, amount: 500 })}
              className="rounded-xl bg-rose-600 px-3 py-1.5 text-xs font-semibold text-white"
            >
              War!
            </button>
          </div>
        </div>
      </div>

      {data.wars?.length > 0 && (
        <div className="glass-panel rounded-2xl p-6">
          <h4 className="font-bold text-white">Guild Wars</h4>
          <div className="mt-3 space-y-2">
            {data.wars.map((w: any) => (
              <div key={w.id} className="flex flex-wrap items-center justify-between gap-2 rounded-xl bg-black/40 p-3 text-xs">
                <span>
                  War #{w.id} • Status: <b className="text-purple-300">{w.status}</b> • Score: {w.challenger_score} vs {w.defender_score}
                </span>
                <div className="flex gap-2">
                  {w.status === "pending" && w.defender_guild_id === data.guild.id && (
                    <button
                      onClick={() => act({ action: "war_accept", war_id: w.id })}
                      className="rounded-lg bg-emerald-600 px-3 py-1 font-semibold text-white"
                    >
                      Accept
                    </button>
                  )}
                  {w.status === "active" && (
                    <button
                      onClick={() => act({ action: "war_strike", war_id: w.id })}
                      className="rounded-lg bg-purple-600 px-3 py-1 font-semibold text-white"
                    >
                      ⚔️ Strike
                    </button>
                  )}
                </div>
              </div>
            ))}
          </div>
        </div>
      )}
    </div>
  );
}

export function ServerAdminPanels({
  mode,
  auth,
  notify,
}: {
  mode: "server" | "admin";
  auth: any;
  notify: (ok: boolean, text: string) => void;
}) {
  const [guildId, setGuildId] = useState(
    auth?.managed_guilds?.find((g: any) => g.bot_joined)?.id ||
      auth?.managed_guilds?.[0]?.id ||
      auth?.bot_guilds?.[0]?.id ||
      "global-server"
  );
  const [srv, setSrv] = useState<any>(null);
  const [adm, setAdm] = useState<any>(null);
  const [evName, setEvName] = useState("");
  const [evSlug, setEvSlug] = useState("");
  const [evBoss, setEvBoss] = useState("Void Overlord");

  const loadServer = async () => {
    try {
      const d = await apiFetch(`/api/servers/${guildId}/overview`);
      setSrv(d);
    } catch (e: any) {
      notify(false, e.message);
    }
  };

  const loadAdmin = async () => {
    try {
      const d = await apiFetch("/api/admin/overview");
      setAdm(d);
    } catch (e: any) {
      notify(false, e.message);
    }
  };

  if (mode === "server") {
    return (
      <div className="glass-panel rounded-2xl p-6 space-y-5">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h3 className="text-lg font-bold text-white">Server Management</h3>
            <p className="text-xs text-slate-400">
              Kelola welcome, level-up notification, XP/economy multiplier & pajak marketplace server Discord.
            </p>
          </div>
          <div className="flex gap-2">
            <input
              value={guildId}
              onChange={(e) => setGuildId(e.target.value)}
              placeholder="Discord Guild ID"
              className="rounded-xl border border-purple-500/30 bg-black/40 px-3 py-1.5 text-xs text-white"
            />
            <button
              onClick={loadServer}
              className="rounded-xl bg-purple-600 px-4 py-1.5 text-xs font-bold text-white"
            >
              Load Config
            </button>
          </div>
        </div>

        {srv?.settings && (
          <div className="grid gap-4 sm:grid-cols-3 text-xs">
            <div className="rounded-xl bg-black/40 p-4">
              <p className="text-slate-400">XP Multiplier</p>
              <p className="mt-1 text-lg font-bold text-white">{srv.settings.xp_multiplier}x</p>
            </div>
            <div className="rounded-xl bg-black/40 p-4">
              <p className="text-slate-400">Economy Multiplier</p>
              <p className="mt-1 text-lg font-bold text-amber-300">{srv.settings.economy_multiplier}x</p>
            </div>
            <div className="rounded-xl bg-black/40 p-4">
              <p className="text-slate-400">Market Tax</p>
              <p className="mt-1 text-lg font-bold text-purple-300">{srv.settings.market_tax_bps / 100}%</p>
            </div>
            <div className="sm:col-span-3 flex flex-wrap gap-2">
              <button
                onClick={async () => {
                  try {
                    const res = await apiFetch(`/api/servers/${guildId}/config`, {
                      method: "PUT",
                      body: JSON.stringify({
                        welcome_enabled: !srv.settings.welcome_enabled,
                        welcome_channel_id: srv.settings.welcome_channel_id,
                        level_up_notify: srv.settings.level_up_notify === 1,
                        xp_multiplier: srv.settings.xp_multiplier === 1 ? 1.5 : 1.0,
                        economy_multiplier: srv.settings.economy_multiplier,
                        market_tax_bps: srv.settings.market_tax_bps,
                      }),
                    });
                    setSrv((prev: any) => ({ ...prev, settings: res.settings }));
                    notify(true, "Konfigurasi server diperbarui!");
                  } catch (e: any) {
                    notify(false, e.message);
                  }
                }}
                className="rounded-xl bg-indigo-600 px-4 py-2 text-xs font-bold text-white"
              >
                Toggle Welcome & XP Boost ({srv.settings.xp_multiplier}x)
              </button>
            </div>
          </div>
        )}
      </div>
    );
  }

  return (
    <div className="glass-panel rounded-2xl p-6 space-y-5">
      <div className="flex items-center justify-between">
        <div>
          <h3 className="text-lg font-bold text-white">VEXORA Admin Control Center</h3>
          <p className="text-xs text-slate-400">Statistik global, audit logs, system health & pembuatan seasonal event.</p>
        </div>
        <button
          onClick={loadAdmin}
          className="rounded-xl bg-purple-600 px-4 py-2 text-xs font-bold text-white"
        >
          Refresh Telemetry
        </button>
      </div>

      {adm && (
        <>
          <div className="grid grid-cols-2 gap-3 sm:grid-cols-4 text-xs">
            <div className="rounded-xl bg-black/40 p-3">Users: <b>{formatNumber(adm.total_users)}</b></div>
            <div className="rounded-xl bg-black/40 p-3">Active 24h: <b>{formatNumber(adm.active_players_24h)}</b></div>
            <div className="rounded-xl bg-black/40 p-3">Transactions: <b>{formatNumber(adm.transactions_count)}</b></div>
            <div className="rounded-xl bg-black/40 p-3">Health: <b className="text-emerald-300">{adm.system_health?.status}</b> ({adm.system_health?.redis})</div>
          </div>

          <div className="rounded-xl border border-purple-500/20 bg-black/30 p-4 space-y-3">
            <p className="text-xs font-bold text-purple-200">Create Seasonal Event</p>
            <div className="grid gap-2 sm:grid-cols-3">
              <input
                value={evSlug}
                onChange={(e) => setEvSlug(e.target.value)}
                placeholder="Slug (e.g. cyber_winter)"
                className="rounded-lg border border-purple-500/30 bg-black/50 px-3 py-1.5 text-xs text-white"
              />
              <input
                value={evName}
                onChange={(e) => setEvName(e.target.value)}
                placeholder="Nama Event"
                className="rounded-lg border border-purple-500/30 bg-black/50 px-3 py-1.5 text-xs text-white"
              />
              <input
                value={evBoss}
                onChange={(e) => setEvBoss(e.target.value)}
                placeholder="Event Boss Name"
                className="rounded-lg border border-purple-500/30 bg-black/50 px-3 py-1.5 text-xs text-white"
              />
            </div>
            <button
              onClick={async () => {
                try {
                  await apiFetch("/api/admin/events", {
                    method: "POST",
                    body: JSON.stringify({
                      slug: evSlug || `ev_${Date.now()}`,
                      name: evName || "Cyber Festival",
                      theme: "Neon Purple & Silver",
                      description: "Event resmi dari Admin Dashboard Nusa Studios.",
                      currency_name: "Star Shards",
                      boss_name: evBoss || "Void Overlord",
                      duration_days: 7,
                    }),
                  });
                  notify(true, "Seasonal Event baru berhasil dibuat!");
                  loadAdmin();
                } catch (e: any) {
                  notify(false, e.message);
                }
              }}
              className="rounded-lg bg-fuchsia-600 px-4 py-1.5 text-xs font-bold text-white"
            >
              Launch Seasonal Event
            </button>
          </div>

          <div className="space-y-1.5 max-h-56 overflow-y-auto text-xs">
            {(adm.audit_logs || []).map((l: any) => (
              <div key={l.id} className="flex justify-between rounded-lg bg-black/30 px-3 py-2 text-slate-300">
                <span><b>{l.scope}</b> • {l.action} ({l.details || "-"})</span>
                <span className="text-slate-500">{formatRelativeTime(l.created_at)}</span>
              </div>
            ))}
          </div>
        </>
      )}
    </div>
  );
}
