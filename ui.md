# UI / UX Specification — VEXORA Web Dashboard

> Spesifikasi tampilan dan perilaku Web Dashboard VEXORA (`frontend/`).
> Berlaku untuk build `vexora-dashboard` v2.0 ke atas.

---

## Daftar Isi
1. [Prinsip Desain](#1-prinsip-desain)
2. [Tech Stack](#2-tech-stack)
3. [Information Architecture](#3-information-architecture)
4. [Halaman Publik](#4-halaman-publik)
5. [Dashboard Login](#5-dashboard-login)
6. [Komponen Inti](#6-komponen-inti)
7. [Token & Warna](#7-token--warna)
8. [i18n](#8-i18n)
9. [Accessibility](#9-accessibility)
10. [Performance Budget](#10-performance-budget)

---

## 1. Prinsip Desain
1. **First-class Discord-native feel** — pakai accent color Discord (`#5865F2`) sebagai primary, vibe gaming via gradient gelap/biru-ungu.
2. **Mobile-first** — minimal lebar nyaman di 360 px (ponsel standar).
3. **Data-dense, but not cluttered** — pakai kartu (card) dengan hierarchical typography.
4. **Realtime-aware** — angka dan event penting otomatis ter-update via WebSocket (`/ws`).
5. **Public-first privacy** — semua halaman publik bisa diakses tanpa login; data privat hanya muncul setelah OAuth2 login.
6. **Bahasa default EN, switch ke ID one-click** — Indonesia jadi prioritas karena target market utama.

---

## 2. Tech Stack
| Layer | Tools |
|---|---|
| Framework | **Next.js 14** (App Router) |
| Language | **TypeScript 5.8** (`tsc --noEmit` clean) |
| Styling | **Tailwind CSS 3.4** + custom theme |
| Charts | **Recharts 2.15** (line, area, bar, donut) |
| Icons | **lucide-react** (stroke icons) |
| Package Manager | **pnpm** |
| Hosting | Stand-alone → **Vercel / Netlify / Cloudflare** (recommended). |

---

## 3. Information Architecture

```
/                              Landing page
/explore                       Marketplace, Guilds, Tournaments, Cards (public)
/games                         Catalog 22 mini games
/leaderboard                   Global top players (public)
/features                      Feature highlights & screenshot

/dashboard                     Discord OAuth2 gate
  /overview                    Snapshot: saldo, level, recent activity
  /profile                     Public profile card + edit
  /economy                     Wallet, bank, transfer log
  /inventory                   Items, equipment, consumables
  /characters                  RPG hero, class choice, equipment
  /pets                        Pet list, evolution line
  /cards                       Banner pull history, owned cards
  /guild                       Guild info + member list (jika user di guild)
  /tournament                  Tournament registrations + bracket
  /quests                      Active daily/weekly quests
  /battlepass                  Tier progress premium/free
  /achievements                24 achievements w/ progress bar
  /marketplace                 My listings, watchlist
  /prestige                    Prestige stats, multipliers
  /transactions                Wallet log + marketplace log
  /settings                    Language, notif, security

/server                        Server management (admin)
/admin                         Admin Panel (ADMIN_USER_IDS only)
```

---

## 4. Halaman Publik

### 4.1 Landing (`/`)
**Komposisi (top → bottom):**
1. Hero — background gradient dengan maskot VEXORA, headline "_Play • Earn • Level Up • Have Fun!_".
2. CTA — tombol **Invite Bot** dan **Open Dashboard**.
3. Highlight cards (3 kolom): 22 Mini Games, RPG Adventure, Guild Wars.
4. Live stats counter: total players, total guilds, transactions 24 jam.
5. Footer — link `vxora.my.id`, Discord support invite, repo link.

### 4.2 Explore (`/explore`)
4 tab:
- **Marketplace** — grid listing dengan harga & tier badge.
- **Guilds** — top 10 guild dengan trophy & member count.
- **Tournaments** — upcoming + live bracket preview.
- **Cards** — featured banner + drop rate preview.

### 4.3 Games (`/games`)
- Grid 22 game card dengan ikon dan deskripsi singkat.
- Klik → modal "coming soon" kalau game belum di-deploy web-nya; atau → `/play/<game>` kalau sudah playable.

### 4.4 Leaderboard (`/leaderboard`)
- Top-100 list dengan filter kategori (level, coin, RPG rank, tournament wins).
- Avatar bulat + rank number + value.

### 4.5 Features (`/features`)
- Showcase layar dashboard dengan caption fitur unggulan.

---

## 5. Dashboard Login

**Flow OAuth2:**
1. User klik **Login with Discord** → redirect ke `https://discord.com/oauth2/authorize?...`.
2. Discord callback → `https://api.vxora.my.id/api/auth/callback`.
3. Backend Axum validasi code, exchange ke access token, fetch user profile, buat session HMAC-signed, set cookie `HttpOnly; Secure; SameSite=None`.
4. Redirect kembali ke `/dashboard/overview`.

**Empty states** untuk user baru (saldo 0, belum punya karakter) wajib dirender dengan CTA jelas, bukan blank.

---

## 5.1 Halaman Terkait Fitur Baru

| Halaman | Elemen baru | Perilaku |
|---|---|---|
| `/dashboard/settings` | Kartu **Reminders** | Toggle DM + daily/quests/events, tombol **Send test**. Sumber: `GET/PUT /api/me/reminders`. |
| `/server` | Panel **Notifications & Multipliers** | Isi `welcome_enabled`, `welcome_channel_id`, `level_up_notify`, `xp_multiplier`, `economy_multiplier`, `reminder_enabled`, `reminder_channel_id`. Sumber: `PUT /api/servers/{guild_id}/config`. |
| `/dashboard/guild` | Aksi admin | Tombol/aksi **Kick**, **Change role**, **Announce** hanya aktif jika peran user memenuhi RBAC (Officer/Co-Leader). |
| `/dashboard/tournament` | Status match | Badge `pending`/`confirmed`/`disputed`; tombol **Confirm**/**Dispute** hanya untuk peserta terkait, **Resolve** hanya untuk kreator. |
| `/dashboard/cards` | Duel PvP | Daftar duel masuk/keluar dengan tombol **Accept**/**Decline** dan riwayat pemenang. |

**Aturan UX:**
- Aksi yang butuh konfirmasi (kick, resolve sengketa) memakai modal konfirmasi, bukan langsung eksekusi.
- Tampilkan state `pending confirmation` pada match dengan jelas agar tidak dianggap selesai.
- Multiplier tampil sebagai `1.0x–5.0x` dengan helper text bahwa hanya reward mini-game yang terdampak.
- Semua toast sukses/gagal memakai `<Toast>`; error permission menampilkan pesan spesifik ("Butuh Manage Server" / "Butuh role Co-Leader").

---

## 6. Komponen Inti

| Komponen | Lokasi penggunaan | Props utama |
|---|---|---|
| `<CardShell>` | semua halaman dashboard | `title`, `accent`, `children`. |
| `<StatTile>` | overview, leaderboard | `label`, `value`, `delta`, `tone`. |
| `<TierBadge>` | inventory, cards, equipment | `tier: Common..Mythic` → warna otomatis. |
| `<CoinAmount>` | economy, marketplace | animasi count-up saat value berubah. |
| `<LeaderboardRow>` | leaderboard, guild | `rank`, `user`, `score`, `change`. |
| `<PullAnimation>` | cards gacha | animasi SSR-friendly + reveal sequence. |
| `<TournamentBracket>` | tournament | single/double-elim layout koordinat. |
| `<Toast>` | settings, success feedback | 3 detik auto-dismiss. |
| `<NavRail>` | dashboard layout kiri | collapsible di mobile. |
| `<DiscordAvatar>` | wherever user shown | fallback initial. |

---

## 7. Token & Warna

### Warna (Tailwind theme extension)
| Token | Hex | Penggunaan |
|---|---|---|
| `--brand-primary` | `#5865F2` | CTA utama (warna Discord). |
| `--brand-primary-hover` | `#4752C4` | hover/active state CTA. |
| `--brand-accent` | `#B794F6` | gradient highlight. |
| `--surface-0` | `#0B0D17` | background utama (dark). |
| `--surface-1` | `#141729` | card. |
| `--surface-2` | `#1E2238` | hover surface. |
| `--text-primary` | `#E4E6F0` | body text on dark. |
| `--text-secondary` | `#9CA3B5` | muted text. |
| `--success` | `#10B981` | gain/positive. |
| `--danger` | `#EF4444` | loss/error. |
| `--warning` | `#F59E0B` | caution/cooldown. |

### Tier colors (RPG/Card/Equipment)
| Tier | Color |
|---|---|
| Common | `#9CA3AF` (abu) |
| Uncommon | `#10B981` (hijau) |
| Rare | `#3B82F6` (biru) |
| Epic | `#A855F7` (ungu) |
| Legendary | `#F59E0B` (kuning/emas) |
| Mythic | `#EF4444 → #B91C1C` (gradient merah) |

### Typography
- Heading: **Inter / Plus Jakarta Sans** 600–700.
- Body: **Inter** 400/500.
- Numeric tabular untuk tabel data.

### Spacing scale
- 4 / 8 / 12 / 16 / 24 / 32 / 48 px.

### Radius
- Small: 6 px, Card: 12 px, Modal: 16 px.

---

## 8. i18n
- Default bahasa: **English (`en`)**.
- Dukungan kedua: **Indonesian (`id`)** via switch button di header.
- Locale disimpan di cookie `NEXT_LOCALE`.
- Semua string di-wrap `t("key")`; tidak boleh ada hard-coded English di JSX.
- Untuk locale lain, lihat roadmap PRD (v2.2).

**Contoh komponen switcher:**
```tsx
<button aria-label="Switch language">
  {locale === "en" ? "🇮🇩 ID" : "🇺🇸 EN"}
</button>
```

---

## 9. Accessibility
- Semua button semantic `<button>` (bukan `<div>`).
- Modal trap focus + ESC untuk close.
- Color contrast min **4.5:1** untuk text di surface.
- Icon-only button wajib punya `aria-label`.
- Reduced-motion respected (`prefers-reduced-motion`) — turn off animasi pull gacha di `PullAnimation`.

---

## 10. Performance Budget
| Metric | Target |
|---|---|
| First Contentful Paint (FCP) | ≤ 1.2 s |
| Largest Contentful Paint (LCP) | ≤ 2.5 s |
| Cumulative Layout Shift (CLS) | ≤ 0.05 |
| Time to Interactive (TTI) | ≤ 3.0 s |
| JS bundle (initial) | ≤ 180 KB gzip |
| Recharts dashboard route | lazy-loaded chunk. |

**Strategi:**
- Code-splitting per route dashboard tab.
- Image di-`next/image` dengan size sesuai viewport.
- WebSocket reconnect exponential backoff.
- Cache fetcher lewat SWR/React Query (opsional) untuk `/api/players/me`.

---

## 11. Deploy Strategy
- `frontend/` di-deploy terpisah ke **Vercel** dengan root directory `frontend/`.
- Domain production: `https://vxora.my.id` (FE), `https://api.vxora.my.id` (Rust API).
- Env var wajib di Vercel:
  - `NEXT_PUBLIC_SITE_URL=https://vxora.my.id`
  - `NEXT_PUBLIC_API_URL=https://api.vxora.my.id`
  - `NEXT_PUBLIC_WS_URL=wss://api.vxora.my.id/ws`
  - `NEXT_PUBLIC_DISCORD_INVITE=...` (lihat `frontend/README.md`).
- Discord OAuth Redirect URI di Developer Portal:
  - Production: `https://api.vxora.my.id/api/auth/callback`
  - Local dev: `http://localhost:3001/api/auth/callback`

---

## Lampiran: Wireframe Outline

```
┌────────────────────────────┐
│ NAV  [logo] [EN|ID] [☰]   │
├──────────┬─────────────────┤
│ SIDEBAR  │   CONTENT       │
│ ─ home   │ ┌─────────────┐ │
│ ─ mark.  │ │ StatTile x4 │ │
│ ─ guild  │ └─────────────┘ │
│ ─ quest  │ ┌─────────────┐ │
│ ─ ...    │ │ Chart panel │ │
│          │ └─────────────┘ │
│          │ ┌─────────────┐ │
│          │ │ Leaderboard │ │
│          │ └─────────────┘ │
└──────────┴─────────────────┘
```
