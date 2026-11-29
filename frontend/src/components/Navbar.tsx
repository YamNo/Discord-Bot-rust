"use client";

import Link from "next/link";
import { usePathname } from "next/navigation";
import { useEffect, useState } from "react";
import { API_BASE, apiFetch } from "@/lib/api";
import { useI18n } from "@/lib/i18n";
import { Compass, Gamepad2, Globe, HeartHandshake, LayoutDashboard, Menu, Sparkles, Trophy, X } from "lucide-react";

export function Navbar() {
  const pathname = usePathname();
  const { lang, setLang, t } = useI18n();
  const [open, setOpen] = useState(false);
  const [auth, setAuth] = useState<{
    authenticated: boolean;
    user?: { display_name: string; avatar?: string | null; user_id: string };
  }>({ authenticated: false });

  useEffect(() => {
    apiFetch("/api/auth/me")
      .then((d) => setAuth(d))
      .catch(() => setAuth({ authenticated: false }));
  }, [pathname]);

  const navLinks = [
    { href: "/", label: t.nav.home, icon: Sparkles },
    { href: "/explore", label: t.nav.explore, icon: Compass },
    { href: "/games", label: t.nav.games, icon: Gamepad2 },
    { href: "/leaderboard", label: t.nav.leaderboard, icon: Trophy },
    { href: "/features", label: t.nav.features, icon: Sparkles },
    { href: "/support", label: t.nav.support, icon: HeartHandshake },
    { href: "/dashboard", label: t.nav.dashboard, icon: LayoutDashboard },
  ];

  const inviteUrl =
    process.env.NEXT_PUBLIC_DISCORD_INVITE || "https://discord.com/oauth2/authorize";

  return (
    <header className="sticky top-0 z-50 border-b border-purple-500/20 bg-[#07060F]/85 backdrop-blur-xl">
      <div className="mx-auto flex max-w-7xl items-center justify-between px-4 py-3 sm:px-6">
        <Link href="/" className="flex items-center gap-3">
          <img
            src="/Logo_transpa.png"
            alt="VEXORA Logo"
            className="h-10 w-10 rounded-xl border border-purple-400/40 bg-black/50 object-cover p-0.5 shadow-neon"
          />
          <div>
            <div className="flex items-center gap-2">
              <span className="text-lg font-extrabold tracking-wider neon-text">VEXORA</span>
              <span className="rounded-full border border-purple-500/40 bg-purple-950/60 px-2 py-0.5 text-[10px] font-semibold uppercase tracking-widest text-purple-300">
                v2.0
              </span>
            </div>
            <p className="text-[11px] text-slate-400">Powered by Nusa Studios</p>
          </div>
        </Link>

        <nav className="hidden items-center gap-1 lg:flex">
          {navLinks.map((item) => {
            const active = pathname === item.href;
            return (
              <Link
                key={item.href}
                href={item.href}
                className={`rounded-lg px-3 py-2 text-sm font-medium transition ${
                  active
                    ? "border border-purple-500/50 bg-purple-600/25 text-white shadow-neon"
                    : "text-slate-300 hover:bg-white/5 hover:text-purple-200"
                }`}
              >
                {item.label}
              </Link>
            );
          })}
        </nav>

        <div className="hidden items-center gap-2.5 lg:flex">
          {/* Language Switcher EN / ID (Default: EN) */}
          <div className="flex items-center rounded-lg border border-purple-500/30 bg-black/40 p-0.5 text-[11px] font-bold">
            <Globe className="mx-1.5 h-3.5 w-3.5 text-purple-300" />
            <button
              type="button"
              onClick={() => setLang("en")}
              className={`rounded-md px-2 py-1 transition ${
                lang === "en" ? "bg-purple-600 text-white" : "text-slate-400 hover:text-white"
              }`}
            >
              EN
            </button>
            <button
              type="button"
              onClick={() => setLang("id")}
              className={`rounded-md px-2 py-1 transition ${
                lang === "id" ? "bg-purple-600 text-white" : "text-slate-400 hover:text-white"
              }`}
            >
              ID
            </button>
          </div>

          <a
            href={inviteUrl}
            target="_blank"
            rel="noreferrer"
            className="rounded-lg border border-slate-600/50 bg-white/5 px-3 py-2 text-xs font-semibold text-slate-200 transition hover:border-purple-400/60 hover:text-white"
          >
            {t.nav.invite}
          </a>
          {auth.authenticated && auth.user ? (
            <Link
              href="/dashboard"
              className="flex items-center gap-2 rounded-lg border border-purple-500/50 bg-purple-600/20 px-3 py-1.5 text-xs font-semibold text-purple-100 hover:bg-purple-600/35"
            >
              <img
                src={auth.user.avatar || "/VEXORA_Profile_Fit.png"}
                alt={auth.user.display_name}
                className="h-6 w-6 rounded-full object-cover"
              />
              <span>{auth.user.display_name}</span>
            </Link>
          ) : (
            <a
              href={`${API_BASE}/api/auth/login`}
              className="rounded-lg bg-gradient-to-r from-purple-600 to-indigo-600 px-4 py-2 text-xs font-semibold text-white shadow-neon transition hover:brightness-110"
            >
              {t.nav.login}
            </a>
          )}
        </div>

        <button
          onClick={() => setOpen((v) => !v)}
          className="rounded-lg border border-purple-500/30 p-2 text-slate-200 lg:hidden"
          aria-label="Toggle Menu"
        >
          {open ? <X className="h-5 w-5" /> : <Menu className="h-5 w-5" />}
        </button>
      </div>

      {open && (
        <div className="border-t border-purple-500/20 bg-[#090814] px-4 py-3 lg:hidden">
          <div className="flex flex-col gap-2">
            <div className="mb-1 flex items-center justify-between rounded-lg border border-purple-500/20 bg-black/40 px-3 py-2">
              <span className="text-xs font-semibold text-slate-300">Language</span>
              <div className="flex gap-1 text-xs font-bold">
                <button
                  onClick={() => setLang("en")}
                  className={`rounded px-2.5 py-1 ${lang === "en" ? "bg-purple-600 text-white" : "text-slate-400"}`}
                >
                  EN
                </button>
                <button
                  onClick={() => setLang("id")}
                  className={`rounded px-2.5 py-1 ${lang === "id" ? "bg-purple-600 text-white" : "text-slate-400"}`}
                >
                  ID
                </button>
              </div>
            </div>

            {navLinks.map((item) => (
              <Link
                key={item.href}
                href={item.href}
                onClick={() => setOpen(false)}
                className="rounded-lg px-3 py-2 text-sm text-slate-200 hover:bg-purple-600/20"
              >
                {item.label}
              </Link>
            ))}
            <a
              href={`${API_BASE}/api/auth/login`}
              className="mt-1 rounded-lg bg-purple-600 px-3 py-2 text-center text-sm font-semibold text-white"
            >
              {t.nav.login}
            </a>
          </div>
        </div>
      )}
    </header>
  );
}
