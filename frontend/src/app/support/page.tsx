"use client";

import Link from "next/link";
import { useI18n } from "@/lib/i18n";
import { Download, ExternalLink, HeartHandshake, MessageSquareHeart, QrCode, ShieldCheck } from "lucide-react";

export default function SupportPage() {
  const { t } = useI18n();
  const supportUrl =
    process.env.NEXT_PUBLIC_SUPPORT_URL || "https://discord.gg/Nu4a9ytera";
  const inviteUrl =
    process.env.NEXT_PUBLIC_DISCORD_INVITE || "https://discord.com/oauth2/authorize";

  return (
    <div className="mx-auto max-w-7xl space-y-8 px-4 py-10 sm:px-6">
      <section className="glass-panel rounded-3xl p-8">
        <div className="inline-flex items-center gap-2 rounded-full border border-purple-500/40 bg-purple-950/60 px-3.5 py-1 text-xs font-semibold text-purple-200">
          <HeartHandshake className="h-3.5 w-3.5 text-pink-400" />
          {t.support.badge}
        </div>
        <h1 className="mt-3 text-3xl font-black neon-text sm:text-4xl">
          {t.support.title}
        </h1>
        <p className="mt-3 max-w-3xl text-sm leading-relaxed text-slate-300">
          {t.support.subtitle}
        </p>
      </section>

      <div className="grid gap-6 lg:grid-cols-12">
        {/* QRIS & PayPal Donation Cards */}
        <section className="glass-panel flex flex-col items-center rounded-3xl p-6 text-center lg:col-span-6 sm:p-8 space-y-6">
          <div className="flex flex-col items-center">
            <div className="mb-3 inline-flex items-center gap-2 rounded-full border border-emerald-500/30 bg-emerald-500/10 px-3 py-1 text-xs font-bold text-emerald-300">
              <QrCode className="h-3.5 w-3.5" />
              {t.support.qrisTitle}
            </div>
            <p className="max-w-md text-xs text-slate-300 sm:text-sm">
              {t.support.qrisSubtitle}
            </p>

            <div className="mt-4 w-full max-w-xs overflow-hidden rounded-2xl border-4 border-white/95 bg-white p-2 shadow-[0_0_32px_rgba(168,85,247,0.3)]">
              <img
                src="/qris.png"
                alt="QRIS Donasi VEXORA - FAHPS (NMID: ID1026576996890)"
                className="h-auto w-full rounded-xl object-contain"
              />
            </div>

            <div className="mt-4 grid w-full max-w-sm grid-cols-2 gap-3 rounded-2xl border border-purple-500/25 bg-black/40 p-3.5 text-left text-xs">
              <div>
                <p className="text-slate-400">{t.support.merchantLabel}</p>
                <p className="mt-0.5 font-extrabold text-white">FAHPS (A01)</p>
              </div>
              <div>
                <p className="text-slate-400">{t.support.nmidLabel}</p>
                <p className="mt-0.5 font-mono font-bold text-purple-300">ID1026576996890</p>
              </div>
            </div>

            <div className="mt-3 flex flex-wrap justify-center gap-2 text-[11px] font-semibold text-slate-300">
              {["GoPay", "OVO", "DANA", "ShopeePay", "BCA", "Mandiri", "BRI", "All QRIS"].map((m) => (
                <span
                  key={m}
                  className="rounded-lg border border-purple-500/25 bg-purple-950/35 px-2.5 py-1"
                >
                  {m}
                </span>
              ))}
            </div>

            <a
              href="/qris.png"
              download="QRIS-VEXORA-FAHPS.png"
              className="mt-4 inline-flex items-center gap-2 rounded-xl border border-purple-400/40 bg-white/5 px-4 py-2.5 text-xs font-bold text-purple-100 transition hover:bg-purple-600/30"
            >
              <Download className="h-4 w-4" />
              {t.support.downloadQris}
            </a>
          </div>

          <div className="w-full border-t border-purple-500/25 pt-6 flex flex-col items-center">
            <div className="mb-3 inline-flex items-center gap-2 rounded-full border border-sky-500/30 bg-sky-500/10 px-3 py-1 text-xs font-bold text-sky-300">
              <QrCode className="h-3.5 w-3.5" />
              {t.support.paypalTitle}
            </div>
            <p className="max-w-md text-xs text-slate-300 sm:text-sm">
              {t.support.paypalSubtitle}
            </p>
            <div className="mt-4 w-full max-w-xs overflow-hidden rounded-2xl border-4 border-white/95 bg-white p-2 shadow-[0_0_32px_rgba(14,165,233,0.28)]">
              <img
                src="/paypal.png"
                alt="PayPal QR Donasi VEXORA"
                className="h-auto w-full rounded-xl object-contain"
              />
            </div>
            <a
              href="/paypal.png"
              download="PayPal-QR-VEXORA.png"
              className="mt-4 inline-flex items-center gap-2 rounded-xl border border-sky-400/40 bg-sky-500/10 px-4 py-2.5 text-xs font-bold text-sky-100 transition hover:bg-sky-600/30"
            >
              <Download className="h-4 w-4" />
              {t.support.downloadPaypal}
            </a>
          </div>
        </section>

        {/* Discord Support & Community Card */}
        <section className="flex flex-col gap-6 lg:col-span-6">
          <div className="glass-panel rounded-3xl p-6 sm:p-8">
            <div className="inline-flex items-center gap-2 rounded-full border border-indigo-400/35 bg-indigo-500/15 px-3 py-1 text-xs font-bold text-indigo-300">
              <MessageSquareHeart className="h-3.5 w-3.5" />
              {t.support.discordTitle}
            </div>
            <h2 className="mt-3 text-2xl font-extrabold text-white">
              Nusa Studios • Discord Server
            </h2>
            <p className="mt-2 text-sm leading-relaxed text-slate-300">
              {t.support.discordDesc}
            </p>

            <div className="mt-5 rounded-2xl border border-indigo-500/30 bg-black/45 p-4 text-xs text-slate-300">
              <p className="text-slate-400">Official Discord Invite Link</p>
              <p className="mt-1 font-mono text-sm font-bold text-indigo-300 break-all">
                {supportUrl}
              </p>
            </div>

            <div className="mt-5 flex flex-wrap gap-3">
              <a
                href={supportUrl}
                target="_blank"
                rel="noreferrer"
                className="inline-flex items-center gap-2 rounded-xl bg-gradient-to-r from-indigo-600 to-purple-600 px-5 py-3 text-sm font-bold text-white shadow-neon transition hover:brightness-110"
              >
                <ExternalLink className="h-4 w-4" />
                {t.support.joinDiscord}
              </a>
              <a
                href={inviteUrl}
                target="_blank"
                rel="noreferrer"
                className="inline-flex items-center gap-2 rounded-xl border border-purple-500/40 bg-white/5 px-5 py-3 text-sm font-bold text-slate-100 transition hover:bg-purple-600/25"
              >
                {t.support.inviteBot}
              </a>
            </div>
          </div>

          <div className="glass-panel rounded-3xl p-6 sm:p-8">
            <div className="flex items-center gap-2 text-sm font-bold text-purple-200">
              <ShieldCheck className="h-4 w-4 text-emerald-400" />
              {t.support.botCmdTitle}
            </div>
            <p className="mt-2 text-sm text-slate-300">{t.support.botCmdDesc}</p>
            <div className="mt-4 flex items-center justify-between rounded-xl border border-purple-500/30 bg-black/50 px-4 py-3">
              <code className="text-sm font-bold text-purple-300">/support</code>
              <Link
                href="/dashboard"
                className="text-xs font-bold text-cyan-300 hover:underline"
              >
                {t.support.openDash} →
              </Link>
            </div>
          </div>
        </section>
      </div>
    </div>
  );
}
