"use client";

import { useState } from "react";
import { API_BASE, apiFetch, formatNumber, formatRelativeTime } from "@/lib/api";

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

const TIER_STYLES: Record<string, string> = {
  basic: "from-sky-500/20 to-cyan-500/10 border-sky-400/40 text-sky-200",
  pro: "from-purple-500/20 to-indigo-500/10 border-purple-400/40 text-purple-200",
  elite: "from-amber-500/20 to-rose-500/10 border-amber-400/40 text-amber-200",
};

const TIER_ICONS: Record<string, string> = { basic: "⭐", pro: "💎", elite: "👑" };

export function PremiumPanel({
  data,
  tiers,
  onRefresh,
  notify,
  lang,
}: {
  data: any;
  tiers: any;
  onRefresh: () => void;
  notify: (ok: boolean, text: string) => void;
  lang: string;
}) {
  const id = lang === "id";
  const [proof, setProof] = useState("");
  const [proofImages, setProofImages] = useState<Record<number, { dataUrl: string; name: string }>>({});
  const [uploadingId, setUploadingId] = useState<number | null>(null);
  const active = data?.active_tier;
  const entitlement = data?.entitlement;
  const purchases: any[] = data?.purchases || [];
  const tierDefs: any[] = tiers?.tiers || [];
  const proofChannelId = tiers?.proof_channel_id || "1577309391462334514";
  const proofChannelUrl = tiers?.proof_channel_url || "https://discord.gg/Nu4a9ytera";

  const handleSelectProofFile = (purchaseId: number, file: File | null) => {
    if (!file) return;
    if (!file.type.startsWith("image/")) {
      notify(false, id ? "File harus berupa gambar screenshot (PNG/JPG/WEBP)." : "File must be an image screenshot (PNG/JPG/WEBP).");
      return;
    }
    const reader = new FileReader();
    reader.onload = () => {
      const rawDataUrl = typeof reader.result === "string" ? reader.result : "";
      if (!rawDataUrl) return;
      if (file.size <= 900 * 1024) {
        setProofImages((prev) => ({ ...prev, [purchaseId]: { dataUrl: rawDataUrl, name: file.name } }));
        return;
      }
      const img = new Image();
      img.onload = () => {
        const maxDim = 1400;
        const scale = Math.min(1, maxDim / Math.max(img.width, img.height));
        const canvas = document.createElement("canvas");
        canvas.width = Math.round(img.width * scale);
        canvas.height = Math.round(img.height * scale);
        const ctx2d = canvas.getContext("2d");
        if (ctx2d) {
          ctx2d.drawImage(img, 0, 0, canvas.width, canvas.height);
          const compressed = canvas.toDataURL("image/jpeg", 0.85);
          setProofImages((prev) => ({ ...prev, [purchaseId]: { dataUrl: compressed, name: file.name } }));
        } else {
          setProofImages((prev) => ({ ...prev, [purchaseId]: { dataUrl: rawDataUrl, name: file.name } }));
        }
      };
      img.src = rawDataUrl;
    };
    reader.readAsDataURL(file);
  };

  const createInvoice = async (tier: string) => {
    try {
      const r = await apiFetch("/api/me/premium/create", {
        method: "POST",
        body: JSON.stringify({ tier }),
      });
      notify(
        true,
        id
          ? `Invoice #${r.purchase.id} dibuat! Scan QRIS lalu upload screenshot bukti TF di bawah.`
          : `Invoice #${r.purchase.id} created! Scan QRIS then upload your transfer screenshot below.`,
      );
      onRefresh();
    } catch (e: any) {
      notify(false, e.message);
    }
  };

  const submitProof = async (purchaseId: number) => {
    const selectedImg = proofImages[purchaseId];
    if (!selectedImg && !proof.trim()) {
      notify(
        false,
        id
          ? "Pilih gambar screenshot bukti transfer atau isi referensi QRIS terlebih dahulu."
          : "Please select a transfer screenshot or enter a QRIS reference first.",
      );
      return;
    }
    setUploadingId(purchaseId);
    try {
      const r = await apiFetch("/api/me/premium/proof", {
        method: "POST",
        body: JSON.stringify({
          purchase_id: purchaseId,
          proof,
          image_data_url: selectedImg?.dataUrl || null,
        }),
      });
      notify(
        true,
        id
          ? `Bukti TF & screenshot berhasil dikirim ke channel Discord #${r.proof_channel_id || proofChannelId}! Menunggu approve admin.`
          : `Transfer proof & screenshot sent to Discord channel #${r.proof_channel_id || proofChannelId}! Waiting for admin approval.`,
      );
      setProof("");
      setProofImages((prev) => {
        const next = { ...prev };
        delete next[purchaseId];
        return next;
      });
      onRefresh();
    } catch (e: any) {
      notify(false, e.message);
    } finally {
      setUploadingId(null);
    }
  };

  return (
    <div className="space-y-6">
      <div className="glass-panel rounded-2xl p-6">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h3 className="text-lg font-bold text-white">{id ? "👑 Langganan Premium" : "👑 Premium Membership"}</h3>
            <p className="text-xs text-slate-400">
              {id
                ? "Bonus XP & Coin permanen, bonus /daily lebih besar, dan badge eksklusif. Bayar via QRIS, admin approve."
                : "Permanent XP & Coin bonuses, bigger /daily payouts, and an exclusive badge. Pay via QRIS, admin approves."}
            </p>
          </div>
          {active && entitlement && (
            <span className="rounded-xl border border-amber-400/40 bg-amber-500/10 px-3 py-1.5 text-xs font-bold text-amber-200">
              {TIER_ICONS[active.tier] || "👑"} {active.name} • {id ? "aktif" : "active"} •{" "}
              {formatRelativeTime(entitlement.expires_at)}
            </span>
          )}
        </div>
      </div>

      <div className="grid gap-4 md:grid-cols-3">
        {tierDefs.map((t: any) => {
          const isActive = active?.tier === t.tier;
          return (
            <div
              key={t.tier}
              className={`glass-panel rounded-2xl border p-5 ${TIER_STYLES[t.tier] || "border-purple-400/40"} ${
                isActive ? "shadow-neon" : ""
              }`}
            >
              <div className="flex items-center justify-between">
                <h4 className="text-base font-black text-white">
                  {TIER_ICONS[t.tier]} {t.name}
                </h4>
                {isActive && (
                  <span className="rounded bg-white/10 px-2 py-0.5 text-[10px] font-bold uppercase">ACTIVE</span>
                )}
              </div>
              <p className="mt-2 text-2xl font-black text-white">
                ${(t.price_usd_cents / 100).toFixed(2)}
                <span className="ml-1 text-xs font-semibold text-slate-400">/ 30 {id ? "hari" : "days"}</span>
              </p>
              <ul className="mt-3 space-y-1 text-xs text-slate-300">
                {(t.perks || []).map((p: string, i: number) => (
                  <li key={i}>• {p}</li>
                ))}
              </ul>
              <button
                onClick={() => createInvoice(t.tier)}
                className="mt-4 w-full rounded-xl bg-gradient-to-r from-purple-600 to-indigo-600 px-4 py-2 text-xs font-bold text-white hover:brightness-110"
              >
                {id ? "Beli via QRIS" : "Buy with QRIS"}
              </button>
            </div>
          );
        })}
      </div>

      <div className="grid gap-4 lg:grid-cols-2">
        <div className="glass-panel rounded-2xl p-5">
          <h4 className="text-sm font-bold text-white">QRIS {id ? "Pembayaran Manual" : "Manual Payment"}</h4>
          <p className="mt-1 text-xs text-slate-400">
            {id
              ? `Scan QRIS di bawah, lalu arahkan ke channel Discord (${proofChannelId}) untuk mengirim screenshot bukti transfer (sertakan nomor invoice), dan/atau isi referensi di sebelah kanan.`
              : `Scan the QRIS below, then open Discord channel (${proofChannelId}) to send your transfer screenshot (include your invoice ID), and/or paste the reference on the right.`}
          </p>
          <img
            src={`${API_BASE}/assets/qris.png`}
            alt="QRIS"
            className="mt-3 mx-auto h-44 w-44 rounded-xl border border-purple-400/30 object-contain bg-white/5"
          />
          <p className="mt-2 text-center text-[11px] text-slate-400">Merchant FAHPS • NMID ID1026576996890</p>
          <a
            href={proofChannelUrl}
            target="_blank"
            rel="noreferrer"
            className="mt-3 block w-full rounded-xl bg-indigo-600 px-3 py-2 text-center text-xs font-bold text-white hover:brightness-110"
          >
            📩 {id ? `Kirim Bukti TF ke Channel (${proofChannelId})` : `Send Transfer Proof to Channel (${proofChannelId})`}
          </a>
        </div>

        <div className="glass-panel rounded-2xl p-5 space-y-3">
          <h4 className="text-sm font-bold text-white">{id ? "Invoice Saya" : "My Invoices"}</h4>
          {purchases.length === 0 && (
            <p className="text-xs text-slate-400">{id ? "Belum ada invoice premium." : "No premium invoices yet."}</p>
          )}
          <div className="space-y-2 max-h-72 overflow-y-auto">
            {purchases.map((p: any) => (
              <div key={p.id} className="rounded-xl border border-purple-500/20 bg-black/40 p-3 text-xs">
                <div className="flex items-center justify-between">
                  <b className="text-white">#{p.id} {TIER_ICONS[p.tier]} {p.tier}</b>
                  <span className="text-amber-300">${(p.amount_usd_cents / 100).toFixed(2)}</span>
                </div>
                <p className="mt-1 text-slate-400">
                  {id ? "Status" : "Status"}: <b className="text-purple-200">{p.status}</b>
                </p>
                {(p.status === "pending_payment" || p.status === "submitted") && (
                  <div className="mt-2 flex flex-col gap-2">
                    <label className="flex cursor-pointer items-center justify-between rounded-lg border border-dashed border-purple-400/50 bg-purple-500/10 px-3 py-2 text-xs text-purple-200 hover:bg-purple-500/20">
                      <span>
                        📷{" "}
                        {proofImages[p.id]
                          ? proofImages[p.id].name
                          : id
                            ? "Pilih Screenshot Bukti TF (PNG/JPG)"
                            : "Choose Transfer Screenshot (PNG/JPG)"}
                      </span>
                      <input
                        type="file"
                        accept="image/png,image/jpeg,image/webp,image/gif"
                        className="hidden"
                        onChange={(e) => handleSelectProofFile(p.id, e.target.files?.[0] || null)}
                      />
                    </label>
                    {proofImages[p.id] && (
                      <div className="relative rounded-lg border border-purple-500/30 bg-black/60 p-2">
                        <img
                          src={proofImages[p.id].dataUrl}
                          alt="Preview Bukti TF"
                          className="mx-auto max-h-40 rounded object-contain"
                        />
                        <button
                          type="button"
                          onClick={() =>
                            setProofImages((prev) => {
                              const next = { ...prev };
                              delete next[p.id];
                              return next;
                            })
                          }
                          className="mt-1 w-full rounded bg-rose-600/30 py-1 text-[11px] font-semibold text-rose-200 hover:bg-rose-600/50"
                        >
                          ✕ {id ? "Hapus Gambar" : "Remove Image"}
                        </button>
                      </div>
                    )}
                    <input
                      value={proof}
                      onChange={(e) => setProof(e.target.value)}
                      placeholder={
                        id
                          ? "Catatan / ID transaksi (opsional jika upload SS)"
                          : "Note / QRIS ref (optional when uploading SS)"
                      }
                      className="rounded-lg border border-purple-500/30 bg-black/50 px-2.5 py-1.5 text-xs text-white"
                    />
                    <div className="flex flex-wrap gap-2">
                      <button
                        disabled={uploadingId === p.id}
                        onClick={() => submitProof(p.id)}
                        className="flex-1 rounded-lg bg-emerald-600 px-3 py-1.5 font-bold text-white disabled:opacity-50"
                      >
                        {uploadingId === p.id
                          ? id
                            ? "⏳ Mengirim..."
                            : "⏳ Sending..."
                          : id
                            ? "📤 Upload SS & Kirim ke Channel"
                            : "📤 Upload SS & Send to Channel"}
                      </button>
                      <a
                        href={proofChannelUrl}
                        target="_blank"
                        rel="noreferrer"
                        className="rounded-lg border border-indigo-400/40 bg-indigo-600/20 px-3 py-1.5 font-bold text-indigo-200 hover:bg-indigo-600/40"
                      >
                        💬 {id ? "Buka Channel" : "Open Channel"}
                      </a>
                    </div>
                  </div>
                )}
              </div>
            ))}
          </div>
        </div>
      </div>

      <div className="glass-panel rounded-2xl p-5 text-xs text-slate-300">
        <b className="text-white">top.gg {id ? "Vote Bonus" : "Vote Bonus"}</b>
        <p className="mt-1">
          {id
            ? "Vote bot di top.gg untuk mendapat Premium Basic gratis selama 1 jam. Maksimal dihitung sekali per 12 jam."
            : "Vote for the bot on top.gg to get 1 hour of free Basic Premium. Counted at most once every 12 hours."}
        </p>
        <div className="mt-3 flex flex-wrap gap-2">
          <a
            href="https://top.gg/bot/1576247127825326092/vote"
            target="_blank"
            rel="noreferrer"
            className="rounded-xl bg-indigo-600 px-4 py-2 text-xs font-bold text-white"
          >
            🗳️ {id ? "Vote di top.gg" : "Vote on top.gg"}
          </a>
          <button
            onClick={async () => {
              try {
                const r = await apiFetch("/api/me/premium/claim-vote", { method: "POST" });
                if (r.granted) {
                  notify(true, id ? "Vote terdeteksi! Premium Basic 1 jam aktif." : "Vote detected! Basic Premium active for 1 hour.");
                  onRefresh();
                } else {
                  notify(false, id ? "Belum ada vote terbaru (atau masih cooldown 12 jam)." : "No recent vote found (or 12h cooldown).");
                }
              } catch (e: any) {
                notify(false, e.message);
              }
            }}
            className="rounded-xl border border-purple-500/40 px-4 py-2 text-xs font-bold text-purple-200"
          >
            ✅ {id ? "Cek Vote Saya" : "Check My Vote"}
          </button>
        </div>
      </div>
    </div>
  );
}

export function AdminPremiumPanel({
  notify,
}: {
  notify: (ok: boolean, text: string) => void;
}) {
  const [data, setData] = useState<any>(null);
  const [note, setNote] = useState("");
  const [grantUserId, setGrantUserId] = useState("");
  const [grantTier, setGrantTier] = useState("basic");
  const [grantDays, setGrantDays] = useState("30");

  const grantAccount = async () => {
    try {
      await apiFetch("/api/admin/premium/grant", {
        method: "POST",
        body: JSON.stringify({
          user_id: grantUserId.trim(),
          tier: grantTier,
          days: Number(grantDays) || 30,
        }),
      });
      notify(true, `Premium ${grantTier} (${grantDays || 30} hari) diaktifkan untuk ${grantUserId.trim()}!`);
      setGrantUserId("");
      load();
    } catch (e: any) {
      notify(false, e.message);
    }
  };

  const load = async () => {
    try {
      setData(await apiFetch("/api/admin/premium/purchases"));
    } catch (e: any) {
      notify(false, e.message);
    }
  };

  const review = async (purchaseId: number, action: "approve" | "reject") => {
    try {
      await apiFetch(`/api/admin/premium/${purchaseId}/${action}`, {
        method: "POST",
        body: JSON.stringify({ note }),
      });
      notify(true, action === "approve" ? `Invoice #${purchaseId} disetujui!` : `Invoice #${purchaseId} ditolak.`);
      setNote("");
      load();
    } catch (e: any) {
      notify(false, e.message);
    }
  };

  return (
    <div className="glass-panel rounded-2xl p-6 space-y-4">
      <div className="flex items-center justify-between">
        <div>
          <h3 className="text-lg font-bold text-white">Premium Invoice Review &amp; Grant</h3>
          <p className="text-xs text-slate-400">
            Approve pembayaran QRIS manual atau tambahkan akun Premium langsung via Discord User ID (atau pakai `/premium grant` di Discord).
          </p>
        </div>
        <button onClick={load} className="rounded-xl bg-purple-600 px-4 py-2 text-xs font-bold text-white">
          Load Invoices
        </button>
      </div>

      <div className="rounded-xl border border-purple-500/20 bg-black/30 p-3 space-y-2 text-xs">
        <p className="font-bold text-purple-200">👑 Add / Grant Premium Account</p>
        <div className="grid gap-2 sm:grid-cols-4">
          <input
            value={grantUserId}
            onChange={(e) => setGrantUserId(e.target.value)}
            placeholder="Discord User ID"
            className="rounded-lg border border-purple-500/30 bg-black/50 px-2.5 py-1.5 text-white sm:col-span-2"
          />
          <select
            value={grantTier}
            onChange={(e) => setGrantTier(e.target.value)}
            className="rounded-lg border border-purple-500/30 bg-black/50 px-2.5 py-1.5 text-white"
          >
            <option value="basic">Basic ($2)</option>
            <option value="pro">Pro ($5)</option>
            <option value="elite">Elite ($10)</option>
          </select>
          <input
            type="number"
            min={1}
            max={3650}
            value={grantDays}
            onChange={(e) => setGrantDays(e.target.value)}
            placeholder="Days (30)"
            className="rounded-lg border border-purple-500/30 bg-black/50 px-2.5 py-1.5 text-white"
          />
        </div>
        <button
          onClick={grantAccount}
          className="rounded-lg bg-indigo-600 px-3 py-1.5 font-bold text-white hover:brightness-110"
        >
          Activate Premium
        </button>
      </div>

      {data && (
        <>
          <div className="grid grid-cols-3 gap-3 text-xs">
            <div className="rounded-xl bg-black/40 p-3">Pending: <b className="text-amber-300">{data.pending_count}</b></div>
            <div className="rounded-xl bg-black/40 p-3">Approved: <b className="text-emerald-300">{data.approved_count}</b></div>
            <div className="rounded-xl bg-black/40 p-3">Rejected: <b className="text-rose-300">{data.rejected_count}</b></div>
          </div>
          <input
            value={note}
            onChange={(e) => setNote(e.target.value)}
            placeholder="Catatan admin untuk reject (opsional)"
            className="w-full rounded-xl border border-purple-500/30 bg-black/40 px-3 py-2 text-xs text-white"
          />
          <div className="space-y-2 max-h-96 overflow-y-auto">
            {(data.pending || []).length === 0 && (
              <p className="text-xs text-slate-400">Tidak ada invoice premium yang menunggu review.</p>
            )}
            {(data.pending || []).map((p: any) => (
              <div key={p.id} className="rounded-xl border border-purple-500/20 bg-black/40 p-3 text-xs">
                <div className="flex items-center justify-between">
                  <b className="text-white">#{p.id} • {TIER_ICONS[p.tier]} {p.tier} • user {p.user_id}</b>
                  <span className="text-amber-300">${(p.amount_usd_cents / 100).toFixed(2)}</span>
                </div>
                <p className="mt-1 text-slate-400">
                  Status: <b className="text-purple-200">{p.status}</b> • Proof: {p.proof || "-"}
                </p>
                <div className="mt-2 flex gap-2">
                  <button
                    onClick={() => review(p.id, "approve")}
                    className="rounded-lg bg-emerald-600 px-3 py-1.5 font-bold text-white"
                  >
                    Approve
                  </button>
                  <button
                    onClick={() => review(p.id, "reject")}
                    className="rounded-lg bg-rose-600 px-3 py-1.5 font-bold text-white"
                  >
                    Reject
                  </button>
                </div>
              </div>
            ))}
          </div>
        </>
      )}
    </div>
  );
}
