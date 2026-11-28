"use client";

import { useState } from "react";
import { apiFetch, formatNumber, formatRelativeTime } from "@/lib/api";

export function PetsPanel({
  data,
  onRefresh,
  notify,
}: {
  data: any;
  onRefresh: () => void;
  notify: (ok: boolean, text: string) => void;
}) {
  const act = async (payload: any) => {
    try {
      const res = await apiFetch("/api/me/pets/action", {
        method: "POST",
        body: JSON.stringify(payload),
      });
      notify(true, res.message || res.report || "Aksi Pet selesai!");
      onRefresh();
    } catch (e: any) {
      notify(false, e.message);
    }
  };

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap gap-2">
        <button onClick={() => act({ action: "catch" })} className="rounded-xl bg-purple-600 px-4 py-2 text-xs font-bold text-white">
          🐾 Catch Pet
        </button>
        <button onClick={() => act({ action: "feed" })} className="rounded-xl bg-indigo-600 px-4 py-2 text-xs font-bold text-white">
          🍖 Feed Active Pet
        </button>
        <button onClick={() => act({ action: "train" })} className="rounded-xl border border-purple-500/40 px-4 py-2 text-xs font-bold text-purple-200">
          🏋️ Train
        </button>
        <button onClick={() => act({ action: "evolve" })} className="rounded-xl border border-fuchsia-500/40 px-4 py-2 text-xs font-bold text-fuchsia-200">
          ✨ Evolve
        </button>
        <button onClick={() => act({ action: "battle", mode: "pve" })} className="rounded-xl bg-rose-600 px-4 py-2 text-xs font-bold text-white">
          ⚔️ PvE Pet Battle
        </button>
      </div>

      <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
        {(data?.pets || []).map((p: any) => (
          <div key={p.id} className={`glass-panel rounded-2xl p-5 ${p.is_active ? "border-purple-400 shadow-neon" : ""}`}>
            <div className="flex items-start justify-between">
              <div>
                <h4 className="font-bold text-white">{p.nickname}</h4>
                <p className="text-xs text-purple-300">{p.rarity} • Stage {p.evolution_stage} • Lv.{p.level}</p>
              </div>
              {p.is_active ? (
                <span className="rounded bg-purple-600/30 px-2 py-0.5 text-[10px] font-bold text-purple-200">ACTIVE</span>
              ) : (
                <button onClick={() => act({ action: "set_active", pet_id: p.id })} className="rounded border border-purple-500/30 px-2 py-0.5 text-[10px] text-slate-300">
                  Set Active
                </button>
              )}
            </div>
            <div className="mt-3 grid grid-cols-2 gap-2 text-xs text-slate-300">
              <div className="rounded bg-black/40 p-2">HP: <b>{p.max_hp}</b></div>
              <div className="rounded bg-black/40 p-2">ATK: <b>{p.attack}</b></div>
              <div className="rounded bg-black/40 p-2">DEF: <b>{p.defense}</b></div>
              <div className="rounded bg-black/40 p-2">SPD: <b>{p.speed}</b></div>
            </div>
            <p className="mt-2 text-[11px] text-slate-400">Skill: {p.skill_name} • Hunger {p.hunger}%</p>
          </div>
        ))}
      </div>
    </div>
  );
}

export function RpgPanel({
  data,
  onRefresh,
  notify,
}: {
  data: any;
  onRefresh: () => void;
  notify: (ok: boolean, text: string) => void;
}) {
  const [name, setName] = useState("");
  const [cls, setCls] = useState("warrior");

  const act = async (payload: any) => {
    try {
      await apiFetch("/api/me/characters/action", { method: "POST", body: JSON.stringify(payload) });
      notify(true, "Karakter RPG diperbarui!");
      onRefresh();
    } catch (e: any) {
      notify(false, e.message);
    }
  };

  if (!data?.character) {
    return (
      <div className="glass-panel max-w-lg rounded-2xl p-6 space-y-4">
        <h3 className="text-lg font-bold text-white">Buat Karakter RPG</h3>
        <input
          value={name}
          onChange={(e) => setName(e.target.value)}
          placeholder="Nama Hero (contoh: Kaelen)"
          className="w-full rounded-xl border border-purple-500/30 bg-black/40 px-3 py-2 text-sm text-white"
        />
        <select
          value={cls}
          onChange={(e) => setCls(e.target.value)}
          className="w-full rounded-xl border border-purple-500/30 bg-[#0D0B18] px-3 py-2 text-sm text-white"
        >
          <option value="warrior">Warrior</option>
          <option value="mage">Mage</option>
          <option value="assassin">Assassin</option>
          <option value="archer">Archer</option>
          <option value="paladin">Paladin</option>
          <option value="berserker">Berserker</option>
        </select>
        <button onClick={() => act({ action: "create", name: name || "VexoraHero", class_id: cls })} className="rounded-xl bg-purple-600 px-5 py-2 text-xs font-bold text-white">
          Create Character
        </button>
      </div>
    );
  }

  const ch = data.character;
  const st = data.stats;
  return (
    <div className="space-y-6">
      <div className="glass-panel rounded-2xl p-6">
        <div className="flex flex-wrap items-center justify-between gap-4">
          <div>
            <span className="text-xs font-bold uppercase text-purple-300">{ch.class_id} • Zone: {ch.current_zone}</span>
            <h3 className="text-2xl font-black text-white">{ch.name} (Lv.{ch.level})</h3>
          </div>
          <span className="rounded-xl border border-purple-500/40 bg-purple-950/50 px-3 py-1.5 text-xs font-bold text-purple-200">
            Skill Points: {ch.skill_points}
          </span>
        </div>

        {st && (
          <div className="mt-4 grid grid-cols-2 gap-3 sm:grid-cols-6 text-xs">
            {[
              { k: "hp", label: `HP ${st.max_hp}` },
              { k: "mp", label: `MP ${st.max_mp}` },
              { k: "str", label: `STR ${st.strength}` },
              { k: "def", label: `DEF ${st.defense}` },
              { k: "agi", label: `AGI ${st.agility}` },
              { k: "int", label: `INT ${st.intelligence}` },
            ].map((s) => (
              <div key={s.k} className="rounded-xl bg-black/40 p-3 flex flex-col justify-between gap-2">
                <b className="text-white">{s.label}</b>
                {ch.skill_points > 0 && (
                  <button onClick={() => act({ action: "allocate_skill", stat: s.k })} className="rounded bg-purple-600 py-1 text-[10px] font-bold text-white">
                    +1 Pt
                  </button>
                )}
              </div>
            ))}
          </div>
        )}
      </div>

      <div className="glass-panel rounded-2xl p-6">
        <h4 className="font-bold text-white">RPG Equipment</h4>
        <div className="mt-3 grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
          {(data?.equipment || []).map((eq: any) => (
            <div key={eq.id} className="rounded-xl border border-purple-500/20 bg-black/40 p-4 text-xs">
              <div className="flex justify-between">
                <b className="text-white">{eq.name} +{eq.upgrade_level}</b>
                <span className="text-purple-300">{eq.rarity}</span>
              </div>
              <p className="mt-1 text-slate-400">Slot: {eq.slot} • PWR: {eq.power}</p>
              <div className="mt-3 flex gap-2">
                {!eq.equipped && (
                  <button onClick={() => act({ action: "equip", equip_id: eq.id })} className="rounded bg-indigo-600 px-3 py-1 font-semibold text-white">
                    Equip
                  </button>
                )}
                <button onClick={() => act({ action: "upgrade", equip_id: eq.id })} className="rounded border border-purple-500/40 px-3 py-1 text-purple-200">
                  Upgrade
                </button>
              </div>
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}

export function CardsMarketPanels({
  mode,
  cardsData,
  marketData,
  onRefresh,
  notify,
}: {
  mode: "cards" | "market";
  cardsData: any;
  marketData: any;
  onRefresh: () => void;
  notify: (ok: boolean, text: string) => void;
}) {
  const [cat, setCat] = useState("item");
  const [itemRef, setItemRef] = useState("");
  const [price, setPrice] = useState("250");

  if (mode === "cards") {
    const act = async (payload: any) => {
      try {
        await apiFetch("/api/me/cards/action", { method: "POST", body: JSON.stringify(payload) });
        notify(true, "Aksi Kartu / Gacha selesai!");
        onRefresh();
      } catch (e: any) {
        notify(false, e.message);
      }
    };
    return (
      <div className="space-y-6">
        <div className="glass-panel rounded-2xl p-6 flex flex-wrap items-center justify-between gap-4">
          <div>
            <h3 className="text-lg font-bold text-white">Character Card Album & Gacha</h3>
            <p className="text-xs text-slate-400">
              Owned: {cardsData?.album?.unique_owned || 0}/{cardsData?.album?.total_catalog || 20} • Power Bonus: +{cardsData?.album?.passive_power_bonus_pct || 0}% • Standard Pity: {cardsData?.album?.completion_pct?.toFixed(0) || 0}%
            </p>
          </div>
          <div className="flex flex-wrap gap-2">
            <button onClick={() => act({ action: "gacha", banner_id: "standard", count: 1 })} className="rounded-xl bg-purple-600 px-3.5 py-2 text-xs font-bold text-white">
              Gacha 1x (150🪙)
            </button>
            <button onClick={() => act({ action: "gacha", banner_id: "limited", count: 10 })} className="rounded-xl bg-fuchsia-600 px-3.5 py-2 text-xs font-bold text-white">
              Limited 10x (1980🪙)
            </button>
            <button onClick={() => act({ action: "pack" })} className="rounded-xl bg-indigo-600 px-3.5 py-2 text-xs font-bold text-white">
              Open Pack (450🪙)
            </button>
            <button onClick={() => act({ action: "battle" })} className="rounded-xl border border-purple-500/40 px-3.5 py-2 text-xs font-bold text-purple-200">
              ⚔️ Card Battle
            </button>
          </div>
        </div>

        <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
          {(cardsData?.cards || []).map((c: any) => (
            <div key={c.id} className="glass-panel rounded-2xl p-4 text-xs">
              <div className="flex justify-between">
                <b className="text-white">{c.name}</b>
                <span className="text-purple-300">{c.rarity}</span>
              </div>
              <p className="text-[11px] text-slate-400">{c.series} • Lv.{c.level} • x{c.copies}</p>
              <p className="mt-2 text-slate-300">ATK {c.attack} / DEF {c.defense}</p>
              <p className="text-purple-300">{c.ability}</p>
              {c.copies >= 2 && (
                <button onClick={() => act({ action: "upgrade", card_id: c.card_id })} className="mt-3 w-full rounded-lg bg-purple-600 py-1.5 font-bold text-white">
                  Upgrade Card
                </button>
              )}
            </div>
          ))}
        </div>
      </div>
    );
  }

  return (
    <div className="space-y-6">
      <div className="glass-panel rounded-2xl p-6 space-y-3">
        <h3 className="text-lg font-bold text-white">Jual ke Marketplace (5% Tax)</h3>
        <div className="grid gap-2 sm:grid-cols-4">
          <select value={cat} onChange={(e) => setCat(e.target.value)} className="rounded-xl border border-purple-500/30 bg-[#0D0B18] px-3 py-2 text-xs text-white">
            <option value="item">Shop Item Key</option>
            <option value="equipment">RPG Equipment ID</option>
            <option value="pet">Pet ID</option>
            <option value="card">Card ID</option>
          </select>
          <input value={itemRef} onChange={(e) => setItemRef(e.target.value)} placeholder="ID / Key Item" className="rounded-xl border border-purple-500/30 bg-black/40 px-3 py-2 text-xs text-white" />
          <input value={price} onChange={(e) => setPrice(e.target.value)} placeholder="Harga Coins" className="rounded-xl border border-purple-500/30 bg-black/40 px-3 py-2 text-xs text-white" />
          <button
            onClick={async () => {
              try {
                await apiFetch("/api/market/create", { method: "POST", body: JSON.stringify({ category: cat, item_ref: itemRef, price: Number(price) || 100 }) });
                notify(true, "Listing Marketplace dibuat!");
                onRefresh();
              } catch (e: any) {
                notify(false, e.message);
              }
            }}
            className="rounded-xl bg-purple-600 px-4 py-2 text-xs font-bold text-white"
          >
            Create Listing
          </button>
        </div>
      </div>

      <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
        {(marketData?.listings || []).map((l: any) => (
          <div key={l.id} className="glass-panel rounded-2xl p-4 text-xs">
            <div className="flex justify-between">
              <b className="text-white">#{l.id} {l.title}</b>
              <span className="text-purple-300">{l.rarity}</span>
            </div>
            <p className="mt-1 text-slate-400">{l.item_category} • Expires {formatRelativeTime(l.expires_at)}</p>
            <div className="mt-3 flex items-center justify-between">
              <span className="text-sm font-bold text-amber-300">🪙 {formatNumber(l.price)}</span>
              <div className="flex gap-2">
                <button
                  onClick={async () => {
                    try {
                      await apiFetch("/api/market/buy", { method: "POST", body: JSON.stringify({ listing_id: l.id }) });
                      notify(true, `Berhasil membeli ${l.title}!`);
                      onRefresh();
                    } catch (e: any) {
                      notify(false, e.message);
                    }
                  }}
                  className="rounded-lg bg-emerald-600 px-3 py-1 font-bold text-white"
                >
                  Buy
                </button>
                <button
                  onClick={async () => {
                    try {
                      await apiFetch("/api/market/cancel", { method: "POST", body: JSON.stringify({ listing_id: l.id }) });
                      notify(true, "Listing dibatalkan.");
                      onRefresh();
                    } catch (e: any) {
                      notify(false, e.message);
                    }
                  }}
                  className="rounded-lg border border-slate-600 px-2.5 py-1 text-slate-300"
                >
                  Cancel
                </button>
              </div>
            </div>
          </div>
        ))}
      </div>
    </div>
  );
}
