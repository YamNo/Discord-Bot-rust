"use client";

import { useCallback, useEffect, useState } from "react";
import { API_BASE, apiFetch, formatNumber, formatRelativeTime } from "@/lib/api";
import { useI18n } from "@/lib/i18n";
import { useRealtime, type RealtimePacket } from "@/hooks/useRealtime";
import { EconomyActivityChart, GameStatsBarChart } from "@/components/Charts";
import { ActionNotice, GuildPanel, ServerAdminPanels } from "@/components/DashboardPanels";
import { CardsMarketPanels, PetsPanel, PremiumPanel, AdminPremiumPanel, RpgPanel } from "@/components/DashboardExtraPanels";

const TAB_IDS = [
  "overview",
  "profile",
  "economy",
  "inventory",
  "characters",
  "pets",
  "cards",
  "guild",
  "tournaments",
  "quests",
  "achievements",
  "market",
  "prestige",
  "premium",
  "transactions",
  "settings",
  "server",
  "admin",
] as const;

export default function DashboardPage() {
  const { lang, t } = useI18n();
  const [auth, setAuth] = useState<any>(null);
  const [tab, setTab] = useState("overview");
  const [notice, setNotice] = useState<{ ok: boolean; text: string } | null>(null);
  const [data, setData] = useState<Record<string, any>>({});
  const [devId, setDevId] = useState("100001");
  const [ecoAmount, setEcoAmount] = useState("250");
  const [transferTo, setTransferTo] = useState("");
  const [tourneyName, setTourneyName] = useState("");
  const [bio, setBio] = useState("");
  const [themeAccent, setThemeAccent] = useState("neon-purple");

  const notify = useCallback((ok: boolean, text: string) => setNotice({ ok, text }), []);

  const loadAuth = useCallback(async () => {
    try {
      const me = await apiFetch("/api/auth/me");
      setAuth(me);
    } catch {
      setAuth({ authenticated: false });
    }
  }, []);

  const loadTabData = useCallback(async () => {
    if (!auth?.authenticated) return;
    try {
      const [ov, prof, econ, inv, chars, pets, cards, guild, tourn, quests, bp, ach, mkt, pres, txs, set, prem, premTiers] =
        await Promise.all([
          apiFetch("/api/me/overview"),
          apiFetch("/api/me/profile"),
          apiFetch("/api/me/economy"),
          apiFetch("/api/me/inventory"),
          apiFetch("/api/me/characters"),
          apiFetch("/api/me/pets"),
          apiFetch("/api/me/cards"),
          apiFetch("/api/me/guild"),
          apiFetch("/api/me/tournaments"),
          apiFetch("/api/me/quests"),
          apiFetch("/api/me/battlepass"),
          apiFetch("/api/me/achievements"),
          apiFetch("/api/public/market"),
          apiFetch("/api/me/prestige"),
          apiFetch("/api/me/transactions"),
          apiFetch("/api/me/settings"),
          apiFetch("/api/me/premium"),
          apiFetch("/api/public/premium/tiers"),
        ]);
      setData({ ov, prof, econ, inv, chars, pets, cards, guild, tourn, quests, bp, ach, mkt, pres, txs, set, prem, premTiers });
      if (set?.settings) {
        setBio(set.settings.bio || "");
        setThemeAccent(set.settings.theme_accent || "neon-purple");
      }
    } catch (e: any) {
      notify(false, e.message);
    }
  }, [auth?.authenticated, notify]);

  useEffect(() => {
    if (typeof window !== "undefined") {
      const params = new URLSearchParams(window.location.search);
      const authErr = params.get("auth_error");
      if (authErr) {
        notify(false, authErr);
        window.history.replaceState({}, "", window.location.pathname);
      }
    }
    loadAuth();
  }, [loadAuth, notify]);

  useEffect(() => {
    loadTabData();
  }, [loadTabData]);

  useRealtime(
    useCallback(
      (pkt: RealtimePacket) => {
        if (pkt.type !== "Connected" && auth?.authenticated) {
          loadTabData();
        }
      },
      [auth?.authenticated, loadTabData]
    )
  );

  if (!auth) {
    return (
      <div className="mx-auto max-w-4xl px-4 py-16 text-center text-slate-300">
        {t.dashboard.loading}
      </div>
    );
  }

  if (!auth.authenticated) {
    return (
      <div className="mx-auto max-w-xl px-4 py-16">
        <ActionNotice notice={notice} onClear={() => setNotice(null)} />
        <div className="glass-panel rounded-3xl p-8 text-center">
          <img
            src="/VEXORA_Profile_Fit.png"
            alt="VEXORA"
            className="mx-auto h-20 w-20 rounded-2xl border border-purple-400/50 object-cover shadow-neon"
          />
          <h1 className="mt-4 text-3xl font-black neon-text">{t.dashboard.loginTitle}</h1>
          <p className="mt-2 text-sm text-slate-300">{t.dashboard.loginDesc}</p>

          <a
            href={`${API_BASE}/api/auth/login`}
            className="mt-6 inline-block w-full rounded-xl bg-gradient-to-r from-purple-600 to-indigo-600 px-6 py-3 text-sm font-bold text-white shadow-neon hover:brightness-110"
          >
            {t.dashboard.loginBtn}
          </a>

          {auth.dev_auth_enabled && (
            <div className="mt-6 border-t border-purple-500/20 pt-5 text-left">
              <p className="text-xs font-semibold text-purple-300">{t.dashboard.devLabel}</p>
              <div className="mt-2 flex gap-2">
                <input
                  value={devId}
                  onChange={(e) => setDevId(e.target.value)}
                  placeholder="Discord User ID"
                  className="flex-1 rounded-xl border border-purple-500/30 bg-black/50 px-3 py-2 text-xs text-white"
                />
                <button
                  onClick={async () => {
                    try {
                      await apiFetch("/api/auth/dev-login", {
                        method: "POST",
                        body: JSON.stringify({ user_id: devId, display_name: `Player_${devId}` }),
                      });
                      await loadAuth();
                    } catch (e: any) {
                      notify(false, e.message);
                    }
                  }}
                  className="rounded-xl bg-slate-800 px-4 py-2 text-xs font-bold text-white hover:bg-purple-600"
                >
                  {t.dashboard.devBtn}
                </button>
              </div>
            </div>
          )}
        </div>
      </div>
    );
  }

  const ov = data.ov;
  const visibleTabs = TAB_IDS.filter((id) => id !== "admin" || auth.is_admin);

  return (
    <div className="mx-auto max-w-7xl px-4 py-8 sm:px-6">
      <ActionNotice notice={notice} onClear={() => setNotice(null)} />

      <div className="glass-panel mb-6 flex flex-wrap items-center justify-between gap-4 rounded-2xl p-5">
        <div className="flex items-center gap-3.5">
          <img
            src={auth.user?.avatar || "/VEXORA_Profile_Fit.png"}
            alt={auth.user?.display_name}
            className="h-12 w-12 rounded-2xl border border-purple-400/50 object-cover"
          />
          <div>
            <h1 className="text-xl font-black text-white">
              {ov?.player?.display_name || auth.user?.display_name}
            </h1>
            <p className="text-xs text-purple-300">
              Level {ov?.player?.level || 1} • Wallet 🪙 {formatNumber(ov?.player?.wallet)} • Bank 🏦 {formatNumber(ov?.player?.bank)}
            </p>
          </div>
        </div>
        <button
          onClick={async () => {
            await apiFetch("/api/auth/logout", { method: "POST" });
            loadAuth();
          }}
          className="rounded-xl border border-rose-500/40 px-4 py-2 text-xs font-semibold text-rose-300 hover:bg-rose-500/10"
        >
          {t.dashboard.logout}
        </button>
      </div>

      <div className="mb-6 flex flex-wrap gap-2">
        {visibleTabs.map((id) => (
          <button
            key={id}
            onClick={() => setTab(id)}
            className={`rounded-xl px-3.5 py-2 text-xs font-semibold transition ${
              tab === id
                ? "bg-purple-600 text-white shadow-neon"
                : "border border-purple-500/20 bg-white/5 text-slate-300 hover:bg-purple-500/15"
            }`}
          >
            {t.dashboard.tabs[id]}
          </button>
        ))}
      </div>

      {tab === "overview" && ov && (
        <div className="space-y-6">
          <div className="grid grid-cols-2 gap-4 sm:grid-cols-4">
            <div className="glass-panel rounded-2xl p-4"><p className="text-xs text-slate-400">Global Rank</p><p className="mt-1 text-2xl font-black text-white">#{ov.rank}</p></div>
            <div className="glass-panel rounded-2xl p-4"><p className="text-xs text-slate-400">Win Rate</p><p className="mt-1 text-2xl font-black text-emerald-300">{ov.win_rate?.toFixed(1)}%</p></div>
            <div className="glass-panel rounded-2xl p-4"><p className="text-xs text-slate-400">Battle Pass</p><p className="mt-1 text-2xl font-black text-purple-300">Tier {ov.battle_pass?.level}/20</p></div>
            <div className="glass-panel rounded-2xl p-4"><p className="text-xs text-slate-400">Pets / Cards</p><p className="mt-1 text-2xl font-black text-amber-300">{ov.pets_count} / {ov.cards_album?.unique_owned || 0}</p></div>
          </div>
          <div className="grid gap-6 lg:grid-cols-2">
            <div className="glass-panel rounded-2xl p-5">
              <h3 className="mb-3 text-sm font-bold text-white">Economy Flow Chart</h3>
              <EconomyActivityChart data={ov.activity_chart || []} />
            </div>
            <div className="glass-panel rounded-2xl p-5">
              <h3 className="mb-3 text-sm font-bold text-white">Game Wins vs Losses</h3>
              <GameStatsBarChart data={ov.game_stats || []} />
            </div>
          </div>
        </div>
      )}

      {tab === "profile" && data.prof && (
        <div className="glass-panel rounded-2xl p-6 space-y-4">
          <h3 className="text-lg font-bold text-white">
            {lang === "id" ? "Profil Pemain & Statistik" : "Player Profile & Statistics"}
          </h3>
          <div className="grid grid-cols-2 gap-3 sm:grid-cols-4 text-xs">
            <div className="rounded-xl bg-black/40 p-3">Games Played: <b>{data.prof.player.games_played}</b></div>
            <div className="rounded-xl bg-black/40 p-3">Wins: <b className="text-emerald-300">{data.prof.player.total_wins}</b></div>
            <div className="rounded-xl bg-black/40 p-3">Best Streak: <b>{data.prof.player.best_win_streak}</b></div>
            <div className="rounded-xl bg-black/40 p-3">Active Title: <b className="text-purple-300">{data.prof.player.active_title || "-"}</b></div>
          </div>
        </div>
      )}

      {tab === "economy" && (
        <div className="glass-panel rounded-2xl p-6 space-y-5">
          <div className="flex flex-wrap gap-2">
            {["daily", "weekly", "work"].map((actName) => (
              <button
                key={actName}
                onClick={async () => {
                  try {
                    const r = await apiFetch("/api/me/economy/action", { method: "POST", body: JSON.stringify({ action: actName }) });
                    notify(true, r.receipt?.title || (lang === "id" ? "Berhasil!" : "Success!"));
                    loadTabData();
                  } catch (e: any) {
                    notify(false, e.message);
                  }
                }}
                className="rounded-xl bg-purple-600 px-4 py-2 text-xs font-bold uppercase text-white"
              >
                Claim {actName}
              </button>
            ))}
          </div>
          <div className="grid gap-3 sm:grid-cols-3">
            <input value={ecoAmount} onChange={(e) => setEcoAmount(e.target.value)} placeholder="Amount" className="rounded-xl border border-purple-500/30 bg-black/40 px-3 py-2 text-xs text-white" />
            <input value={transferTo} onChange={(e) => setTransferTo(e.target.value)} placeholder={lang === "id" ? "Target User ID (untuk Transfer)" : "Target User ID (for Transfer)"} className="rounded-xl border border-purple-500/30 bg-black/40 px-3 py-2 text-xs text-white" />
            <div className="flex gap-2">
              {["deposit", "withdraw", "transfer"].map((a) => (
                <button
                  key={a}
                  onClick={async () => {
                    try {
                      const r = await apiFetch("/api/me/economy/action", {
                        method: "POST",
                        body: JSON.stringify({ action: a, amount: Number(ecoAmount) || 0, to_user_id: transferTo }),
                      });
                      notify(true, r.receipt?.title || (lang === "id" ? "Berhasil!" : "Success!"));
                      loadTabData();
                    } catch (e: any) {
                      notify(false, e.message);
                    }
                  }}
                  className="rounded-xl border border-purple-500/40 px-3 py-2 text-xs font-semibold capitalize text-purple-200"
                >
                  {a}
                </button>
              ))}
            </div>
          </div>
        </div>
      )}

      {tab === "inventory" && data.inv && (
        <div className="space-y-6">
          <div className="glass-panel rounded-2xl p-6">
            <h3 className="text-lg font-bold text-white">VEXORA Shop Catalog</h3>
            <div className="mt-4 grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
              {(data.inv.shop_catalog || []).map((it: any) => (
                <div key={it.id} className="rounded-xl border border-purple-500/20 bg-black/40 p-4 text-xs">
                  <div className="flex justify-between font-bold text-white">
                    <span>{it.emoji} {it.name}</span>
                    <span className="text-amber-300">🪙 {formatNumber(it.price)}</span>
                  </div>
                  <p className="mt-1 text-slate-400">{it.description}</p>
                  <button
                    onClick={async () => {
                      try {
                        await apiFetch("/api/me/shop/buy", { method: "POST", body: JSON.stringify({ item_id: it.id, quantity: 1 }) });
                        notify(true, lang === "id" ? `Membeli ${it.name}!` : `Purchased ${it.name}!`);
                        loadTabData();
                      } catch (e: any) {
                        notify(false, e.message);
                      }
                    }}
                    className="mt-3 rounded-lg bg-purple-600 px-3 py-1 font-bold text-white"
                  >
                    Buy 1x
                  </button>
                </div>
              ))}
            </div>
          </div>
          <div className="glass-panel rounded-2xl p-6">
            <h4 className="font-bold text-white">Owned Items ({(data.inv.items || []).length})</h4>
            <div className="mt-3 grid gap-2 sm:grid-cols-3 text-xs">
              {(data.inv.items || []).map((own: any) => (
                <div key={own.item_id} className="flex items-center justify-between rounded-xl bg-black/40 p-3">
                  <span>{own.item_id} (x{own.quantity})</span>
                  <button
                    onClick={async () => {
                      try {
                        const r = await apiFetch("/api/me/inventory/use", { method: "POST", body: JSON.stringify({ item_id: own.item_id }) });
                        notify(true, r.receipt?.title || "Used!");
                        loadTabData();
                      } catch (e: any) {
                        notify(false, e.message);
                      }
                    }}
                    className="rounded bg-indigo-600 px-2.5 py-1 font-semibold text-white"
                  >
                    Use
                  </button>
                </div>
              ))}
            </div>
          </div>
        </div>
      )}

      {tab === "characters" && <RpgPanel data={data.chars} onRefresh={loadTabData} notify={notify} />}
      {tab === "pets" && <PetsPanel data={data.pets} onRefresh={loadTabData} notify={notify} />}
      {tab === "cards" && <CardsMarketPanels mode="cards" cardsData={data.cards} marketData={data.mkt} onRefresh={loadTabData} notify={notify} />}
      {tab === "market" && <CardsMarketPanels mode="market" cardsData={data.cards} marketData={data.mkt} onRefresh={loadTabData} notify={notify} />}
      {tab === "guild" && <GuildPanel data={data.guild} onRefresh={loadTabData} notify={notify} />}

      {tab === "tournaments" && data.tourn && (
        <div className="glass-panel rounded-2xl p-6 space-y-4">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <h3 className="text-lg font-bold text-white">Competitive Tournaments</h3>
            <div className="flex gap-2">
              <input value={tourneyName} onChange={(e) => setTourneyName(e.target.value)} placeholder="Nama Turnamen..." className="rounded-xl border border-purple-500/30 bg-black/40 px-3 py-1.5 text-xs text-white" />
              <button
                onClick={async () => {
                  try {
                    await apiFetch("/api/me/tournaments/action", { method: "POST", body: JSON.stringify({ action: "create", name: tourneyName || "VEXORA Open Cup", game_id: "tictactoe", format: "single_elim", max_players: 8, entry_fee: 100, reward_pool: 1000 }) });
                    notify(true, "Turnamen dibuat!");
                    loadTabData();
                  } catch (e: any) {
                    notify(false, e.message);
                  }
                }}
                className="rounded-xl bg-purple-600 px-3.5 py-1.5 text-xs font-bold text-white"
              >
                Create Cup
              </button>
            </div>
          </div>
          <div className="grid gap-3 md:grid-cols-2">
            {(data.tourn.tournaments || []).map((t: any) => (
              <div key={t.id} className="rounded-xl bg-black/40 p-4 text-xs flex justify-between items-center">
                <div>
                  <b className="text-white">{t.name}</b>
                  <p className="text-slate-400">{t.game_id} • {t.format} • Status: {t.status} • Pool 🪙{t.reward_pool}</p>
                </div>
                {t.status === "registration" && (
                  <button
                    onClick={async () => {
                      const joined = data.tourn.joined_ids?.includes(t.id);
                      try {
                        await apiFetch("/api/me/tournaments/action", { method: "POST", body: JSON.stringify({ action: joined ? "leave" : "join", tournament_id: t.id }) });
                        notify(true, joined ? "Keluar turnamen & refund diproses." : "Berhasil join turnamen!");
                        loadTabData();
                      } catch (e: any) {
                        notify(false, e.message);
                      }
                    }}
                    className="rounded-lg bg-indigo-600 px-3 py-1.5 font-bold text-white"
                  >
                    {data.tourn.joined_ids?.includes(t.id) ? "Leave" : "Join"}
                  </button>
                )}
              </div>
            ))}
          </div>
        </div>
      )}

      {tab === "quests" && data.quests && data.bp && (
        <div className="grid gap-6 lg:grid-cols-2">
          <div className="glass-panel rounded-2xl p-6 space-y-4">
            <div className="flex justify-between items-center">
              <h3 className="text-lg font-bold text-white">Daily & Weekly Quests</h3>
              <div className="flex gap-2">
                <button
                  onClick={async () => {
                    try {
                      const r = await apiFetch("/api/me/quests/action", { method: "POST", body: JSON.stringify({ action: "claim" }) });
                      notify(true, `Claimed ${r.claimed_count} quests (+${r.coins}🪙)!`);
                      loadTabData();
                    } catch (e: any) {
                      notify(false, e.message);
                    }
                  }}
                  className="rounded-lg bg-emerald-600 px-3 py-1 text-xs font-bold text-white"
                >
                  Claim All
                </button>
                <button
                  onClick={async () => {
                    try {
                      const r = await apiFetch("/api/me/quests/action", { method: "POST", body: JSON.stringify({ action: "reroll" }) });
                      notify(true, r.message);
                      loadTabData();
                    } catch (e: any) {
                      notify(false, e.message);
                    }
                  }}
                  className="rounded-lg border border-purple-500/40 px-3 py-1 text-xs text-purple-200"
                >
                  Reroll
                </button>
              </div>
            </div>
            {(data.quests.quests || []).map((q: any) => (
              <div key={q.id} className="rounded-xl bg-black/40 p-3 text-xs">
                <div className="flex justify-between">
                  <b className="text-white">[{q.cadence.toUpperCase()}] {q.title}</b>
                  <span className="text-purple-300">{q.progress}/{q.target} {q.claimed ? "✅" : ""}</span>
                </div>
              </div>
            ))}
          </div>

          <div className="glass-panel rounded-2xl p-6 space-y-4">
            <div className="flex justify-between items-center">
              <h3 className="text-lg font-bold text-white">Battle Pass Season 1 (Tier {data.bp.battle_pass.level}/20)</h3>
              <div className="flex gap-2">
                <button
                  onClick={async () => {
                    try {
                      const r = await apiFetch("/api/me/battlepass/action", { method: "POST", body: JSON.stringify({ action: "claim" }) });
                      notify(true, `Claimed ${r.claimed_count} tiers (+${r.coins}🪙)!`);
                      loadTabData();
                    } catch (e: any) {
                      notify(false, e.message);
                    }
                  }}
                  className="rounded-lg bg-purple-600 px-3 py-1 text-xs font-bold text-white"
                >
                  Claim Rewards
                </button>
                {data.bp.battle_pass.premium_unlocked === 0 && (
                  <button
                    onClick={async () => {
                      try {
                        await apiFetch("/api/me/battlepass/action", { method: "POST", body: JSON.stringify({ action: "unlock_premium" }) });
                        notify(true, "Premium Battle Pass aktif!");
                        loadTabData();
                      } catch (e: any) {
                        notify(false, e.message);
                      }
                    }}
                    className="rounded-lg bg-amber-600 px-3 py-1 text-xs font-bold text-white"
                  >
                    Unlock Premium (2500🪙)
                  </button>
                )}
              </div>
            </div>
            <div className="grid gap-2 sm:grid-cols-2 max-h-80 overflow-y-auto text-xs">
              {(data.bp.tiers || []).map((t: any) => (
                <div key={t.tier} className={`rounded-xl p-2.5 ${t.tier <= data.bp.battle_pass.level ? "border border-purple-500/40 bg-purple-950/30" : "bg-black/40"}`}>
                  <b className="text-white">Tier {t.tier}</b>
                  <p className="text-slate-300">Free: {t.free_reward_label}</p>
                  <p className="text-amber-300">Prem: {t.premium_reward_label}</p>
                </div>
              ))}
            </div>
          </div>
        </div>
      )}

      {tab === "achievements" && data.ach && (
        <div className="glass-panel rounded-2xl p-6 space-y-4">
          <div className="flex justify-between items-center">
            <h3 className="text-lg font-bold text-white">Achievements ({(data.ach.achievements || []).length})</h3>
            <button
              onClick={async () => {
                try {
                  const r = await apiFetch("/api/me/achievements/claim", { method: "POST" });
                  notify(true, `Claimed ${r.claimed_count} achievements (+${r.coins}🪙)!`);
                  loadTabData();
                } catch (e: any) {
                  notify(false, e.message);
                }
              }}
              className="rounded-xl bg-purple-600 px-4 py-2 text-xs font-bold text-white"
            >
              Claim All Unlocked
            </button>
          </div>
          <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3 text-xs">
            {(data.ach.achievements || []).map((a: any) => (
              <div key={a.id} className={`rounded-xl p-4 ${a.unlocked ? "border border-emerald-500/40 bg-emerald-950/20" : "bg-black/40"}`}>
                <b className="text-white">{a.badge} {a.name}</b>
                <p className="mt-1 text-slate-400">{a.description}</p>
                <p className="mt-2 text-purple-300">{a.progress_current}/{a.progress_target} • {a.claimed ? "Claimed" : a.unlocked ? "Ready to Claim!" : "Locked"}</p>
              </div>
            ))}
          </div>
        </div>
      )}

      {tab === "prestige" && data.pres && (
        <div className="glass-panel rounded-2xl p-6 space-y-4">
          <h3 className="text-xl font-black text-white">Prestige Ascension</h3>
          <p className="text-sm text-slate-300">
            {lang === "id"
              ? `Reset Level ke 1 & XP ke 0 saat Level ${data.pres.min_level}+ untuk bonus +10% Coins/XP permanen & Title eksklusif. Item, Pet, Kartu & Saldo tetap aman!`
              : `Reset Level to 1 & XP to 0 at Level ${data.pres.min_level}+ for a permanent +10% Coins/XP boost & exclusive Title. Items, Pets, Cards & Coins remain safe!`}
          </p>
          <p className="text-xs text-purple-300">Current Level: {data.pres.player.level} • Prestige Level: {data.pres.player.prestige_level}</p>
          <button
            disabled={!data.pres.eligible}
            onClick={async () => {
              try {
                await apiFetch("/api/me/prestige/confirm", { method: "POST", body: JSON.stringify({ confirmed: true }) });
                notify(true, lang === "id" ? "Prestige berhasil!" : "Prestige Ascension completed!");
                loadTabData();
              } catch (e: any) {
                notify(false, e.message);
              }
            }}
            className="rounded-xl bg-fuchsia-600 px-5 py-2.5 text-xs font-bold text-white disabled:opacity-40"
          >
            Confirm Prestige Ascension
          </button>
        </div>
      )}

      {tab === "transactions" && data.txs && (
        <div className="glass-panel rounded-2xl p-6">
          <h3 className="mb-3 text-lg font-bold text-white">Transaction History</h3>
          <div className="space-y-2 max-h-96 overflow-y-auto text-xs">
            {(data.txs.economy_transactions || []).map((tx: any) => (
              <div key={tx.id} className="flex justify-between rounded-xl bg-black/40 px-4 py-2.5">
                <span className="text-slate-200"><b>{tx.tx_type}</b> ({tx.metadata || "-"})</span>
                <span className={tx.amount >= 0 ? "text-emerald-300 font-bold" : "text-rose-300 font-bold"}>
                  {tx.amount >= 0 ? `+${tx.amount}` : tx.amount} 🪙 • {formatRelativeTime(tx.created_at)}
                </span>
              </div>
            ))}
          </div>
        </div>
      )}

      {tab === "settings" && (
        <div className="glass-panel max-w-xl rounded-2xl p-6 space-y-4">
          <h3 className="text-lg font-bold text-white">Dashboard Profile Settings</h3>
          <textarea value={bio} onChange={(e) => setBio(e.target.value)} rows={3} className="w-full rounded-xl border border-purple-500/30 bg-black/40 p-3 text-xs text-white" />
          <select value={themeAccent} onChange={(e) => setThemeAccent(e.target.value)} className="w-full rounded-xl border border-purple-500/30 bg-[#0D0B18] p-2.5 text-xs text-white">
            <option value="neon-purple">Neon Purple (VEXORA Default)</option>
            <option value="silver-cyber">Silver Cyber</option>
            <option value="indigo-void">Indigo Void</option>
          </select>
          <button
            onClick={async () => {
              try {
                await apiFetch("/api/me/settings", { method: "PUT", body: JSON.stringify({ bio, theme_accent: themeAccent, notifications_enabled: true, trade_enabled: true }) });
                notify(true, lang === "id" ? "Pengaturan disimpan!" : "Settings saved!");
              } catch (e: any) {
                notify(false, e.message);
              }
            }}
            className="rounded-xl bg-purple-600 px-5 py-2 text-xs font-bold text-white"
          >
            Save Settings
          </button>
        </div>
      )}

      {tab === "premium" && (
        <PremiumPanel auth={auth} data={data.prem} tiers={data.premTiers} onRefresh={loadTabData} notify={notify} lang={lang} />
      )}

      {tab === "server" && <ServerAdminPanels mode="server" auth={auth} notify={notify} />}
      {tab === "admin" && auth.is_admin && (
        <div className="space-y-6">
          <ServerAdminPanels mode="admin" auth={auth} notify={notify} />
          <AdminPremiumPanel auth={auth} notify={notify} />
        </div>
      )}
    </div>
  );
}
