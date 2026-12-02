import { NextResponse } from "next/server";

export const runtime = "nodejs";
export const dynamic = "force-dynamic";

const DEFAULT_PROOF_CHANNEL_ID = "1577309391462334514";

const TIER_META: Record<
  string,
  { badge: string; totalIdr: number; feeIdr: number; duration: string }
> = {
  basic: { badge: "⭐ Basic", totalIdr: 34_000, feeIdr: 2_000, duration: "30 hari" },
  pro: { badge: "💎 Pro", totalIdr: 83_000, feeIdr: 3_000, duration: "30 hari" },
  elite: { badge: "👑 Elite", totalIdr: 165_000, feeIdr: 5_000, duration: "Permanent" },
};

function getWebConfig() {
  const proofChannelId =
    process.env.PREMIUM_PROOF_CHANNEL_ID?.trim() || DEFAULT_PROOF_CHANNEL_ID;
  const webhookUrl = process.env.PREMIUM_PROOF_WEBHOOK_URL?.trim() || "";
  const paypalMeUrl = process.env.PAYPAL_ME_URL?.trim() || null;
  const paypalEmail = process.env.PAYPAL_EMAIL?.trim() || null;
  return { proofChannelId, webhookUrl, paypalMeUrl, paypalEmail };
}

function decodeDataUrl(
  dataUrl: string,
  purchaseId: number
): { filename: string; mime: string; bytes: Buffer } | { error: string } {
  const trimmed = dataUrl.trim();
  const sep = trimmed.indexOf(";base64,");
  if (sep < 0) return { error: "Format gambar bukti TF tidak valid." };
  const header = trimmed.slice(0, sep);
  const b64 = trimmed.slice(sep + ";base64,".length).replace(/\s+/g, "");
  const mime = header.replace(/^data:/i, "").toLowerCase();
  const extMap: Record<string, { ext: string; mime: string }> = {
    "image/png": { ext: "png", mime: "image/png" },
    "image/jpeg": { ext: "jpg", mime: "image/jpeg" },
    "image/jpg": { ext: "jpg", mime: "image/jpeg" },
    "image/webp": { ext: "webp", mime: "image/webp" },
    "image/gif": { ext: "gif", mime: "image/gif" },
  };
  const chosen = extMap[mime];
  if (!chosen) {
    return { error: "Format screenshot harus PNG, JPG, WEBP, atau GIF." };
  }
  const bytes = Buffer.from(b64, "base64");
  if (bytes.length === 0) return { error: "File gambar kosong." };
  if (bytes.length > 5 * 1024 * 1024) {
    return { error: "Ukuran gambar terlalu besar (maksimal 5 MB)." };
  }
  return {
    filename: `bukti-tf-${purchaseId}.${chosen.ext}`,
    mime: chosen.mime,
    bytes,
  };
}

export async function GET() {
  const cfg = getWebConfig();
  return NextResponse.json({
    proof_channel_id: cfg.proofChannelId,
    paypal_me_url: cfg.paypalMeUrl,
    paypal_email: cfg.paypalEmail,
    webhook_configured: Boolean(cfg.webhookUrl),
  });
}

export async function POST(req: Request) {
  const cfg = getWebConfig();
  if (!cfg.webhookUrl) {
    return NextResponse.json({
      delivered: false,
      webhook_configured: false,
      proof_channel_id: cfg.proofChannelId,
    });
  }

  let body: any;
  try {
    body = await req.json();
  } catch {
    return NextResponse.json(
      { delivered: false, webhook_configured: true, error: "Payload JSON tidak valid." },
      { status: 400 }
    );
  }

  const purchaseId = Number(body?.purchase_id || 0);
  const tierKey = String(body?.tier || "basic").toLowerCase();
  const method = String(body?.payment_method || "qris").toLowerCase();
  const isPaypal = method === "paypal";
  const amountUsdCents = Number(body?.amount_usd_cents || 0);
  const guildId = String(body?.guild_id || "").trim() || "Personal";
  const userId = String(body?.user_id || "").trim();
  const proofText = String(body?.proof || "").trim() || `Server ID: ${guildId}`;

  const tierInfo = TIER_META[tierKey] || {
    badge: tierKey.toUpperCase(),
    totalIdr: Math.round((amountUsdCents / 100) * 16_000),
    feeIdr: 0,
    duration: tierKey === "elite" ? "Permanent" : "30 hari",
  };

  const idrSuffix = isPaypal
    ? ""
    : ` / Rp ${tierInfo.totalIdr.toLocaleString("id-ID")} (+fee Rp ${tierInfo.feeIdr.toLocaleString("id-ID")})`;
  const methodLabel = isPaypal ? "PayPal" : "QRIS Indonesia";

  let decodedImg: { filename: string; mime: string; bytes: Buffer } | null = null;
  if (typeof body?.image_data_url === "string" && body.image_data_url.trim()) {
    const res = decodeDataUrl(body.image_data_url, purchaseId);
    if ("error" in res) {
      return NextResponse.json(
        { delivered: false, webhook_configured: true, error: res.error },
        { status: 400 }
      );
    }
    decodedImg = res;
  }

  const buyerVal = userId ? `<@${userId}> (\`${userId}\`)` : String(body?.username || "Web User");
  const embed: Record<string, any> = {
    title: `🧾 Premium Invoice #${purchaseId}`,
    description: decodedImg
      ? `📩 **Screenshot bukti transfer (${methodLabel}) dikirim dari Web Dashboard!**`
      : `🧾 **Bukti transfer (${methodLabel}) dikirim dari Web Dashboard.**`,
    color: 0xf59e0b,
    fields: [
      { name: "Server ID", value: `\`${guildId}\``, inline: true },
      { name: "Buyer", value: buyerVal, inline: true },
      {
        name: "Paket",
        value: `${tierInfo.badge} — $${(amountUsdCents / 100).toFixed(2)}${idrSuffix} (${tierInfo.duration})`,
        inline: true,
      },
      { name: "Metode", value: methodLabel, inline: true },
      { name: "Bukti / Ref", value: proofText, inline: false },
    ],
    footer: {
      text: `Approve: /premium approve invoice_id:${purchaseId} | Channel #${cfg.proofChannelId}`,
    },
    timestamp: new Date().toISOString(),
  };

  const payload: Record<string, any> = {
    username: "VEXORA Payment Proof",
    embeds: [embed],
  };

  if (decodedImg) {
    embed.image = { url: `attachment://${decodedImg.filename}` };
    payload.attachments = [
      {
        id: 0,
        filename: decodedImg.filename,
        description: "Screenshot bukti transfer",
      },
    ];
  }

  try {
    let discordRes: Response;
    if (decodedImg) {
      const form = new FormData();
      form.append("payload_json", JSON.stringify(payload));
      const blob = new Blob([new Uint8Array(decodedImg.bytes)], { type: decodedImg.mime });
      form.append("files[0]", blob, decodedImg.filename);
      discordRes = await fetch(cfg.webhookUrl, { method: "POST", body: form });
    } else {
      discordRes = await fetch(cfg.webhookUrl, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(payload),
      });
    }

    if (!discordRes.ok) {
      const errTxt = await discordRes.text().catch(() => "");
      return NextResponse.json({
        delivered: false,
        webhook_configured: true,
        proof_channel_id: cfg.proofChannelId,
        error: `Discord Webhook HTTP ${discordRes.status}: ${errTxt.slice(0, 200)}`,
      });
    }

    return NextResponse.json({
      delivered: true,
      webhook_configured: true,
      proof_channel_id: cfg.proofChannelId,
    });
  } catch (err: any) {
    return NextResponse.json({
      delivered: false,
      webhook_configured: true,
      proof_channel_id: cfg.proofChannelId,
      error: err?.message || "Gagal menghubungi Discord Webhook dari Next.js server.",
    });
  }
}
