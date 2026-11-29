# Product Requirements Document (PRD)
**Project:** VEXORA — Discord Gaming Ecosystem & Web Dashboard
**Version:** 2.0.0
**Owner:** Nusa Studios
**Last Updated:** 2026-11-29

---

## 1. Ringkasan Produk
VEXORA adalah ekosistem Discord gaming **terpadu** yang menggabungkan:
- **Discord Bot** (Rust + Twilight + Tokio + SQLx) — 22 slash command siap pakai.
- **Backend REST API + WebSocket** (Axum 0.8) untuk sinkronisasi real-time dengan web.
- **Web Dashboard** (Next.js 14 + TypeScript + Tailwind + Recharts) dengan login Discord OAuth2.
- **Database** default SQLite, opsional PostgreSQL 16 + Redis 7 untuk skala produksi.

Tujuan: menjadikan server Discord komunitas gaming **semakin hidup** lewat mini games, RPG, pets, cards, guilds, tournaments, dan marketplace, lengkap dengan profil ekonomi & progression yang progresif.

**Tagline:** *"Play • Earn • Level Up • Have Fun!"*

---

## 2. Target Pengguna
| Persona | Kebutuhan |
|---|---|
| **Pemilik server Discord komunitas** | Bot all-in-one yang ringan, mudah invite, slash-command lengkap, dan punya dashboard web supaya admin bisa pantau data tanpa harus ngoding. |
| **Member / pemain** | Hiburan (mini games), progression (level, XP, achievements, battle pass), dan kompetisi (tournaments, guild wars, marketplace). |
| **Streamer / content creator** | Showcase RPG, pets, dan karakter mereka lewat halaman publik `/explore`. |
| **Developer / kontributor** | Repo monorepo terstruktur dengan migrasi SQL, test suite, dan panduan deploy terpisah. |

---

## 3. Fitur Inti

### 3.1 Modul Games (`src/games/`)
**22 Mini Games:** Tic Tac Toe, Rock Paper Scissors, Wordle, Hangman, Minesweeper, Connect Four, Blackjack, Quiz Battle, Trivia, Math Battle, Bingo, Werewolf, Mafia, Memory Match, Number Guessing, Reaction Test, Fishing, Mining, Slot Machine, Coin Flip, Dice Roll.
- Single-player & multiplayer session manager (`GameManager`).
- Anti-spam guard (`systems::AntiSpamGuard`) untuk mencegah flood command.

### 3.2 Economy & Leveling (`src/economy/`, `src/leveling/`)
- Daily/Weekly streak reward, `/work`.
- Deposit/Withdraw bank, `/transfer`, **pajak transfer**.
- **Shop & Inventory** item dengan kategori (`Common..Mythic`).
- 24 **Achievements** dengan trigger otomatis.
- XP Boosters (consumable) yang menambah multipliers sementara.

### 3.3 RPG Adventure (`src/rpg/`)
- `/rpg` — 6 **Hero Classes** (Warrior, Mage, Archer, Assassin, Paladin, Necromancer eksposur).
- 5 zona eksplorasi: World, Forest, Cave, Dungeon, Castle.
- Turn-based battle + Bosses (`RpgBattleManager`).
- Equipment tier `Common → Uncommon → Rare → Epic → Legendary → Mythic`.
- Skill points & upgrade equipment.

### 3.4 Virtual Pets (`src/pets/`)
- `/pet` — Catch, Feed, Train, Evolve, Trade.
- Turn-based pet battle PvE dan PvP.

### 3.5 Character Cards & Gacha (`src/cards/`)
- `/card` — Banner Standard & Limited, **drop rate transparan**, **50-pull pity guarantee**.
- Pack opening & upgrade, trading, PvE Card Duel.

### 3.6 Guilds & Guild Wars (`src/guilds/`)
- `/guild` — RBAC Roles: Master, Co-Leader, Officer, Member.
- Treasury, upgrade guild, pengumuman internal, leaderboard, Guild Wars (antar-guild).

### 3.7 Tournaments (`src/tournaments/`)
- `/tournament` — 3 bracket system: Single Elimination, Double Elimination, Round Robin.
- Entry fee + **auto-refund on cancel**.
- Live leaderboard turnamen.

### 3.8 Marketplace (`src/marketplace/`)
- `/market` — Transaksi **atomik anti double-purchase/double-spend**.
- Pajak 5%, listing expiry otomatis.

### 3.9 Quest, Battle Pass, Events, Prestige (`src/progression/`)
- `/quest` — Quest harian & mingguan.
- `/battlepass` — 20 Tiers Free + Premium.
- `/event` — Event Boss + Event Shop musiman.
- `/prestige` — Reset level menjaga aset permanen (items, achievements, dll).

### 3.10 Backend API (`src/backend/`)
- Berjalan di `API_ADDR` (default `0.0.0.0:3001`).
- Endpoint utama:
  - `GET /api/health` — health check.
  - `GET /api/players/:id` — profil publik.
  - `POST /api/auth/login` & `/api/auth/callback` — Discord OAuth2 (HttpOnly + Signed session cookies).
  - `GET /api/players/me` — data lengkap pemain yang login.
  - `GET /api/leaderboard` — top 100.
  - `GET /api/marketplace/listings` — listing publik.
  - `GET /api/guilds` & `GET /api/tournaments` — list publik.
  - `WS /ws` — WebSocket real-time event (battle updates, transaction broadcast).
- **Rate limiting** (IP & user) via Tower middleware.
- **Admin telemetry** untuk user ID yang didaftarkan di `ADMIN_USER_IDS`.

### 3.11 Web Dashboard (`frontend/`)
- Halaman publik (tanpa login): `/`, `/explore`, `/games`, `/leaderboard`, `/features`.
- Dashboard login (`/dashboard`), 16 tab: Overview, My Profile, My Economy, My Inventory, My Characters, My Pets, My Cards, My Guild, My Tournament, Quests & Pass, Achievements, Marketplace, Prestige, Transactions, Settings, Server Mgmt, Admin Panel.
- **i18n bawaan:** default `en`, switch `id` (`/id/*`).

---

## 4. Non-Functional Requirements
- **Performa:** Slash command latency P95 ≤ 300 ms pada VPS 1 vCPU / 1 GB RAM.
- **Skalabilitas:** Single shard cukup untuk 500+ guild. Multi-shard via `twilight_gateway` siap dipakai bila token ada di shared mode.
- **Keamanan:**
  - Token & secret disimpan di `.env` (tidak di-commit).
  - HttpOnly + Secure cookie pada production (`SameSite=None` untuk cross-domain).
  - HMAC-signed session.
  - Rate limiting di Axum middleware.
- **Reliabilitas:** Auto-restart via **systemd**, health check via `docker compose` opsional, backup SQLite mingguan via webhook (`DB_BACKUP_WEBHOOK_URL`).
- **Observability:** log lewat `tracing`, level via `RUST_LOG=info,vexora_bot=debug`.
- **Portabilitas:** Dependensi minimum (SQLite default) — bisa jalan di VPS murah.

---

## 5. Arsitektur Teknis

```
┌─────────────────────────────────────────────────────────────────┐
│                        Discord Platform                         │
└─────────────────────────────────────────────────────────────────┘
                  ▲ Slash Commands / Events
                  │
┌─────────────────┴────────────────────────────────────────────────┐
│       VEXORA Bot (Rust)   ─ tokio runtime, twilight-gateway      │
│   ┌─────────┐ ┌─────────┐ ┌─────────┐ ┌──────────┐ ┌──────────┐  │
│   │ games/  │ │ economy │ │ rpg/pets│ │ cards/   │ │ guilds/  │  │
│   └─────────┘ └─────────┘ └─────────┘ └──────────┘ └──────────┘  │
│   ┌─────────┐ ┌─────────┐ ┌─────────┐ ┌──────────┐ ┌──────────┐  │
│   │ market. │ │ prog/   │ │ tourn.  │ │ back-end │ │ cache    │  │
│   └─────────┘ └─────────┘ └─────────┘ └──────────┘ └──────────┘  │
└─────────────────────────────────────────────────────────────────┬─┘
                              │                                     │
                              ▼                                     ▼
                   ┌──────────────────┐               ┌───────────────────┐
                   │   SQLite/Postgres│               │  Redis (opsional) │
                   └──────────────────┘               └───────────────────┘
                              ▲                                     ▲
                              │ HTTPS / WSS                          │
                              │                                     │
┌─────────────────────────────┴─────────────────────────────────────┴──────┐
│  Axum REST API + WebSocket  (0.0.0.0:3001)   ─  CORS, Auth, Rate Limit      │
└─────────────────────────────────────────────────────────────────────────┬─┘
                                     │                                       │
                                     ▼ HTTPS                                 │
┌───────────────────────────────────────────────────────────────────────────┐
│   Web Dashboard  (Next.js 14 + Tailwind + Recharts)   ← Vercel/Cloudflare  │
│   - Publik:   /  /explore  /games  /leaderboard  /features                 │
│   - Privat:   /dashboard (16 tab)   via Discord OAuth2                     │
└───────────────────────────────────────────────────────────────────────────┘
```

**Stack:**
- Rust (`edition = "2024"`), Tokio, Twilight 0.18, SQLx 0.9 (sqlite + postgres), Axum 0.8.
- Next.js 14, React 18, TypeScript 5.8, Tailwind 3.4, Recharts 2.15, pnpm.
- Redis 7, PostgreSQL 16 (opsional via `docker compose`).

---

## 6. Konfigurasi Environment
Lihat `frontend/README.md` dan `.env.example`. Variabel penting:
- `DISCORD_TOKEN`, `DISCORD_APPLICATION_ID`, `DISCORD_CLIENT_SECRET`.
- `DISCORD_REDIRECT_URI` (dev: `http://localhost:3001/api/auth/callback`).
- `DATABASE_URL` (default SQLite: `sqlite://vexora_bot.db?mode=rwc`).
- `REDIS_URL` opsional (`redis://127.0.0.1:6379`).
- `SESSION_SECRET` (≥ 32 karakter random).
- `FRONTEND_URL`, `CORS_ORIGINS`, `API_ADDR`.
- `BOT_STATUS`, `RUST_LOG`, `ADMIN_USER_IDS`.

---

## 7. Acceptance Criteria (Verifikasi)
- [ ] `cargo check --tests` lulus.
- [ ] `cargo clippy --all-targets` lulus.
- [ ] `cargo test --release` lulus — 22 mini game berfungsi.
- [ ] `pnpm exec tsc --noEmit` lulus.
- [ ] `pnpm run build` lulus — Next.js production-ready.
- [ ] Bot online ≥ 24 jam non-stop pada VPS 1 GB RAM dengan average CPU < 70%.
- [ ] Dashboard publik dapat diakses tanpa login (`/`).
- [ ] OAuth2 login Discord berhasil dan mengembalikan cookie secure.

---

## 8. Roadmap (High-Level)
| Phase | Target |
|---|---|
| **v2.0** ✅ | Full release Rust + Web + semua 22 mini games. |
| **v2.1** | Multi-shard gateway, plugin system untuk mini-game ke-23+. |
| **v2.2** | Multi-language generator (Bahasa Jepang, Mandarin). |
| **v3.0** | Mobile app wrapper + Push notification untuk event boss. |

---

## 9. Risiko & Mitigasi
| Risiko | Mitigasi |
|---|---|
| VPS 1 GB RAM mati saat Rust compile | Build di GitHub Actions / lokal PC lalu upload binary ke server. |
| Database corruption (SQLite write) | Mode `?mode=rwc` + WAL journal + backup mingguan otomatis. |
| Token Discord bocor | `.env` di `.gitignore`, backup `.env.example` tanpa secret, secret di secret manager production. |
| DDoS / spam command | Rate limit middleware Axum + AntiSpamGuard. |
| Cookie session dicuri | `HttpOnly; Secure; SameSite=None` + HMAC signing. |

---

## 10. Lisensi & Kredit
Lisensi lihat file `LICENSE`. Dikembangkan oleh **Nusa Studios**. Powered by Rust, Twilight, Tokio, Axum, dan Next.js.
