"use client";

import Link from "next/link";
import { useI18n } from "@/lib/i18n";

export function Footer() {
  const { t } = useI18n();
  const supportUrl =
    process.env.NEXT_PUBLIC_SUPPORT_URL || "https://discord.gg/Nu4a9ytera";

  return (
    <footer className="mt-16 border-t border-purple-500/20 bg-[#06050D]/90 py-10">
      <div className="mx-auto flex max-w-7xl flex-col items-start justify-between gap-6 px-4 sm:px-6 md:flex-row md:items-center">
        <div className="flex items-center gap-3">
          <img
            src="/Logo_transpa.png"
            alt="VEXORA"
            className="h-9 w-9 rounded-lg border border-purple-500/30 object-cover"
          />
          <div>
            <p className="text-sm font-bold tracking-wide text-slate-100">
              VEXORA Gaming Ecosystem
            </p>
            <p className="text-xs text-purple-300">{t.footer.subtitle}</p>
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-5 text-xs text-slate-400">
          <Link href="/explore" className="hover:text-purple-300">
            {t.footer.explore}
          </Link>
          <Link href="/games" className="hover:text-purple-300">
            {t.footer.games}
          </Link>
          <Link href="/leaderboard" className="hover:text-purple-300">
            {t.footer.rankings}
          </Link>
          <Link href="/features" className="hover:text-purple-300">
            {t.footer.docs}
          </Link>
          <Link href="/dashboard" className="hover:text-purple-300">
            {t.footer.dashboard}
          </Link>
          <Link href="/support" className="hover:text-purple-300">
            {t.footer.donate}
          </Link>
          <a
            href={supportUrl}
            target="_blank"
            rel="noreferrer"
            className="hover:text-purple-300"
          >
            {t.footer.support}
          </a>
        </div>
      </div>
    </footer>
  );
}
