# VEXORA — Discord Gaming Ecosystem & Web Dashboard

**Powered by Nusa Studios** • *"Play • Earn • Level Up • Have Fun!"*

VEXORA v2.0 menggabungkan **Discord Gaming Bot (Rust + Twilight + Tokio + SQLx)**, **Backend REST API & WebSocket Real-Time Server (Axum + Redis/In-Memory Cache + Discord OAuth2)**, serta **Web Dashboard Modern (Next.js + TypeScript + Tailwind CSS + Recharts)**.

---

## Arsitektur Utama

1. **Unified Rust Core (`src/`)**
   - **21 Mini Games Asli** (`src/games/`): Tic Tac Toe, Rock Paper Scissors, Wordle, Hangman, Minesweeper, Connect Four, Blackjack, Quiz Battle, Trivia, Math Battle, Bingo, Werewolf, Mafia, Memory Match, Number Guessing, Reaction Test, Fishing, Mining, Slot Machine, Coin Flip, Dice Roll.
   - **Economy, Leveling & Achievements** (`src/economy/`, `src/leveling/`): Daily/Weekly streak, Work, Deposit/Withdraw, Transfer, Shop & Inventory, 24 Achievements, XP Boosters.
   - **RPG Adventure** (`src/rpg/`): `/rpg` — 6 Hero Classes, eksplorasi 5 zona (World, Forest, Cave, Dungeon, Castle), Turn-Based Battle & Bosses, Equipment `Common..Mythic`, upgrades & skill points.
   - **Virtual Pets** (`src/pets/`): `/pet` — Catch, Feed, Train, Evolve, Trade, dan Turn-Based Pet Battles (PvE/PvP).
   - **Character Cards & Gacha** (`src/cards/`): `/card` — Standard & Limited banners, transparent drop rates, 50-pull pity guarantee, packs, card upgrade, trading & PvE Card Duel.
   - **Guilds & Guild Wars** (`src/guilds/`): `/guild` — RBAC Roles (Master, Co-Leader, Officer, Member), Treasury, Upgrade, Pengumuman, Leaderboard & Guild Wars.
   - **Competitive Tournaments** (`src/tournaments/`): `/tournament` — Single Elimination, Double Elimination, Round Robin brackets, entry fee + auto-refund on cancel, dan leaderboard turnamen.
   - **Player Marketplace** (`src/marketplace/`): `/market` — Transaksi atomik anti double-purchase/double-spend, pajak 5%, dan listing expiry.
   - **Quests, Battle Pass, Events & Prestige** (`src/progression/`): `/quest`, `/battlepass` (20 Tiers Free+Premium), `/event` (Event Boss + Shop), `/prestige` (reset level menjaga aset permanen).
   - **Backend Web API + WebSocket** (`src/backend/`): Berjalan di `API_ADDR` (default `0.0.0.0:3001`), lengkap dengan Discord OAuth2, Signed HttpOnly Session Cookies, Rate Limiting, Server Config & Admin Telemetry.

2. **Database & Cache**
   - Default runtime menggunakan SQLite (`vexora_bot.db`) dengan migrasi SQLx otomatis (`migrations/0001_initial_schema.sql` dan `migrations/0002_ecosystem_schema.sql`).
   - Disediakan `database/postgres_schema.sql` dan `docker-compose.yml` (PostgreSQL 16 + Redis 7) untuk skala produksi.
   - Cache layer (`src/cache/`) terhubung ke Redis jika `REDIS_URL` aktif, atau otomatis menggunakan in-memory TTL cache tanpa mengganggu fitur.

3. **VEXORA Web Dashboard (`frontend/`) — Dev Lokal & Siap Deploy Terpisah**
   - Default language: **English (`en`)** dengan tombol switch langsung ke **Indonesian (`id`)**.
   - Folder `frontend/` berdiri sendiri tanpa dependensi build Rust sehingga bisa di-deploy terpisah ke **Vercel / Netlify / Cloudflare / Docker**, sambil tetap ada di repo ini untuk dev lokal (`pnpm run dev`).
   - Halaman Publik (tanpa login): `/`, `/explore` (Marketplace, Guilds, Tournaments, Card Banners), `/games`, `/leaderboard`, `/features`.
   - Dashboard Login Discord OAuth2: `/dashboard` (Overview, My Profile, My Economy, My Inventory, My Characters, My Pets, My Cards, My Guild, My Tournament, Quests & Pass, Achievements, Marketplace, Prestige, Transactions, Settings, Server Mgmt, Admin Panel).

---

## Cara Setup & Menjalankan

### 1. Konfigurasi Environment Backend (`.env`) & Domain `vxora.my.id`
Salin `.env.example` ke `.env` lalu lengkapi kredensial:
```env
DISCORD_TOKEN=your_discord_bot_token
DISCORD_APPLICATION_ID=your_discord_application_id
DISCORD_CLIENT_SECRET=your_discord_oauth2_client_secret

# Lokal Dev:
DISCORD_REDIRECT_URI=http://localhost:3001/api/auth/callback
FRONTEND_URL=http://localhost:3000
CORS_ORIGINS=http://localhost:3000,https://vxora.my.id,https://www.vxora.my.id

# Production (vxora.my.id + api.vxora.my.id):
# DISCORD_REDIRECT_URI=https://api.vxora.my.id/api/auth/callback
# FRONTEND_URL=https://vxora.my.id

SESSION_SECRET=ganti_dengan_string_acak_minimal_32_karakter
DATABASE_URL=sqlite://vexora_bot.db?mode=rwc
```
> Di Discord Developer Portal -> **OAuth2**, tambahkan Redirect URI `http://localhost:3001/api/auth/callback` (lokal) dan `https://api.vxora.my.id/api/auth/callback` (production). Panduan lengkap DNS & Vercel untuk `vxora.my.id` tersedia di `frontend/README.md`.

> **Server Members Intent wajib aktif** (Developer Portal -> Bot -> Privileged Gateway Intents) agar notifikasi sambutan anggota baru berfungsi. Tanpa intent ini bot gagal start.

### 2. Rekomendasi Hosting 1 GB RAM / 1 vCPU / 15 GB NVMe
- **Sangat Cukup** untuk menjalankan binary release **Bot Discord + Axum REST API + WebSocket + SQLite**.
- Pisahkan Web Dashboard (`frontend/`) ke **Vercel** (gratis) agar server 1 GB RAM fokus 100% ke Rust Bot + API.
- **Jangan** menjalankan `cargo build --release` langsung di server 1 GB RAM; compile binary Linux-nya di PC / GitHub Actions terlebih dahulu lalu upload binary `vexora-bot` + `.env` ke server. Lihat `frontend/README.md` untuk panduan deploy terpisah.

### 2. Jalankan PostgreSQL + Redis (Opsional via Docker)
```bash
docker compose up -d postgres redis
```

### 3. Jalankan Bot Discord + Web API Backend (Rust)
```bash
cargo test --release
cargo build --release
cargo run --release
```
Bot Discord akan online dengan 22 Slash Commands sekaligus menyalakan Axum API & WebSocket di `http://localhost:3001`.

### 4. Jalankan Web Dashboard (Next.js)
```bash
cd frontend
cp .env.local.example .env.local
pnpm install
pnpm run build
pnpm run start
```
Buka `http://localhost:3000` di browser.

---

### 5. Update ke VPS
1. Build binary Linux di PC/CI (jangan di VPS 1 GB): `cargo build --release --target x86_64-unknown-linux-musl`.
2. Backup DB: `sqlite3 vexora_bot.db ".backup 'vexora_bot-backup-$(date +%F).db'"`.
3. Upload binary + `.env` (jangan timpa `.env` produksi) via `scp`/`rsync`.
4. `sudo systemctl restart vexora-bot` lalu cek `journalctl -u vexora-bot -f`; migrasi SQLx otomatis saat startup.
5. Frontend: `git pull && pnpm install && pnpm run build` lalu restart proses, atau push ke Vercel.
6. Rollback: kembalikan binary sebelumnya + restore backup DB.

Runbook lengkap ada di [`prd.md`](./prd.md) bagian **6.1 Deployment & Update VPS**.

---

## Ringkasan Verifikasi
- `cargo check --tests`
- `cargo clippy --all-targets`
- `cargo test --release`
- `frontend`: `pnpm exec tsc --noEmit` & `pnpm run build`
