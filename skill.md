# Skill & Command Catalogue — VEXORA Bot

> Daftar lengkap skill (slash commands), handler, dan modul yang membentuk ekosistem VEXORA.
> Berlaku untuk build `vexora-bot` v2.0 ke atas.

---

## Daftar Isi
1. [Cara Mengundang Bot](#1-cara-mengundang-bot)
2. [Slash Command Daftar Publik](#2-slash-command-daftar-publik)
3. [Per-Modul Skill](#3-per-modul-skill)
   - Games & Multiplayer
   - Economy, Banking & Shop
   - Leveling & Achievements
   - RPG Adventure
   - Virtual Pets
   - Character Cards & Gacha
   - Guilds & Guild Wars
   - Tournaments
   - Marketplace
   - Quest, Battle Pass, Events, Prestige
4. [Sistem Pendukung](#4-sistem-pendukung)
5. [Permission & Rate Limit](#5-permission--rate-limit)
6. [Cara Maintenance & Extensibility](#6-cara-maintenance--extensibility)

---

## 1. Cara Mengundang Bot
Buat invite link dari **Discord Developer Portal → OAuth2 → URL Generator**:
- Scopes: `bot`, `applications.commands`
- Bot Permissions (minimal gerakan VEXORA): `2147568640`
  (= Send Messages, Embed Links, Read Message History, Use Slash Commands, Connect, Speak, Add Reactions, Manage Roles untuk reaction-role jika diaktifkan.)

Setelah dapat URL dengan `client_id=YOUR_APP_ID`, paste di browser. Bot langsung online di server dan semua 22 slash command langsung tersedia.

---

## 2. Slash Command Daftar Publik

| # | Command | Modul | Tujuan |
|---|---------|-------|--------|
| 1 | `/help` | core | Tampilkan menu bantuan interaktif. |
| 2 | `/menu` | core | Menu utama VEXORA (embed dengan tombol). |
| 3 | `/profile [user]` | leveling | Lihat XP, level, achievement, class. |
| 4 | `/balance` / `/bal` | economy | Saldo wallet + bank. |
| 5 | `/daily` | economy | Klaim hadiah harian (reset 00:00 UTC). |
| 6 | `/weekly` | economy | Klaim hadiah mingguan (reset Senin 00:00 UTC). |
| 7 | `/work` | economy | Kerja acak untuk memperoleh coin. |
| 8 | `/deposit <amount\|all>` | economy | Taruh coin ke bank. |
| 9 | `/withdraw <amount\|all>` | economy | Tarik coin dari bank. |
| 10 | `/transfer <user> <amount>` | economy | Kirim coin ke user lain (+ pajak). |
| 11 | `/shop` | economy | Buka toko item. |
| 12 | `/inventory` / `/inv` | economy | Lihat item & equipment. |
| 13 | `/use <item>` | economy | Pakai item (XP Booster dsb). |
| 14 | `/achievements` | leveling | Lihat 24 achievement + progress. |
| 15 | `/leaderboard [category]` | leveling | Top 100 sesuai kategori. |
| 16 | `/rpg` | rpg | Mulai petualangan RPG (explore/class/battle). |
| 17 | `/pet` | pets | Catch, Feed, Train, Evolve, Trade, Battle. |
| 18 | `/card` | cards | Pull banner, pack, upgrade, duel PvP (`duel`/`duels`). |
| 19 | `/guild` | guilds | Buat / kelola / wars, plus admin `kick` `role` `announce`. |
| 20 | `/tournament` | tournaments | Daftar / buat / bracket, plus `report` `confirm` `dispute` `resolve`. |
| 21 | `/market` / `/marketplace` | marketplace | Beli / jual item. |
| 22 | `/quest` ` /battlepass /event /prestige` | progression | Quest, BP tiers, event boss, prestige. |
| 23 | `/reminder` | notifications | Opt-in DM & channel reminders (`on` `off` `status` `channel` `test`). |

> Catatan: daftar final mengikuti handler di `src/handlers/` — bisa bertambah dengan sub-command.

---

## 3. Per-Modul Skill

### Games (`src/games/`)
**22 Mini Games**, semua otomatis melalui `GameManager`:

| Game | Single | Multiplayer | Skill utama |
|---|---|---|---|
| Tic Tac Toe | ✓ | ✓ | Mini-max bot, duel user-vs-user. |
| Rock Paper Scissors | ✓ | ✓ | RNG deterministik, anti-cheat. |
| Wordle | ✓ | – | 5-letter English dictionary. |
| Hangman | ✓ | – | Random kategori kata. |
| Minesweeper | ✓ | – | Board generator + flood-fill. |
| Connect Four | ✓ | ✓ | Min-max + tetap kalah dari server. |
| Blackjack | ✓ | – | Standard 21 rules. |
| Quiz Battle | ✓ | ✓ | Bank soal 200+ pertanyaan. |
| Trivia | ✓ | – | Topik campuran. |
| Math Battle | ✓ | ✓ | Random arithmetic race. |
| Bingo | ✓ | ✓ | Multiplayer card draw. |
| Werewolf | – | ✓ | Social deduction lobby. |
| Mafia | – | ✓ | Vote phase + moderator bot. |
| Memory Match | ✓ | – | Card matching. |
| Number Guessing | ✓ | – | Hot/cold clue. |
| Reaction Test | ✓ | – | Latensi click test. |
| Fishing | ✓ | – | RNG catch rate berdasar level. |
| Mining | ✓ | – | Pickaxe tier mempengaruhi yield. |
| Slot Machine | ✓ | – | 5-reel RNG. |
| Coin Flip | ✓ | – | Double-or-nothing mini-game. |
| Dice Roll | ✓ | – | 1–100 RNG. |

**Cara pakai (contoh):** `/games tictactoe @user` → duel PvP. Bot akan buka private thread, track state, lalu mengumumkan winner.

**Skill developer:** Tambah game baru =
1. Buat `src/games/my_game.rs` dengan struct `MyGame`.
2. Implementasi `GameSession` trait (start/handle_input/end).
3. Daftarkan di `GameManager::register`.
4. Tambah slash command di `src/commands/games.rs`.

---

### Economy, Banking & Shop (`src/economy/`)
- **Wallet ↔ Bank split** supaya tidak semua uang bisa di-raid guild war.
- **Daily/Weekly streak** dengan bonus berjenjang.
- **Tax transfer** otomatis (rate configurable).
- **Shop** dengan seasonal item dan limited time offers.
- **Inventory** menyimpan item stackable & equipment.

**Cooldown & limit:**
| Action | Cooldown |
|---|---|
| `/daily` | 22 jam (reset 00:00 UTC) |
| `/weekly` | 7 hari |
| `/work` | 10 menit |
| `/transfer` | 5 menit per target |

---

### Leveling & Achievements (`src/leveling/`)
- XP gained dari semua aktivitas (games, daily, work, dll).
- **24 Achievement** dengan trigger event-based (`AchievementEngine`):
  Contoh: First Win, Millionaire, Streak 30, First Guild Master, Mythic Pull, Pet Evolver, Tournament Champion.
- **XP Booster** item yang aktif sementara (1× → 5× lebih tinggi).

---

### RPG (`src/rpg/`)
- 6 **Hero Classes**: Warrior, Mage, Archer, Assassin, Paladin, Necromancer.
- 5 zona progresif: **World → Forest → Cave → Dungeon → Castle**.
- **Boss** di Castle setiap minggu dengan reward mythic.
- **Equipment** Common → Mythic, **Skill Points** untuk allocate.
- **Crafting** di `/rpg craft <recipe>`.

---

### Pets (`src/pets/`)
- **Catch** dengan umpan (`/pet catch`).
- **Feed / Train** untuk menaikkan stat & loyalty.
- **Evolve** saat level threshold tercapai.
- **Trade** aman via `/pet trade @user` (anti-scam flow).
- **Battle** PvE (story) dan PvP (`/pet battle @user`).

---

### Cards & Gacha (`src/cards/`)
- **Banner Standard** (permanent) dan **Limited** (event-based).
- **Transparent drop rate** tercantum di embed banner.
- **Pity System**: dijamin mythic dalam 50 pull.
- **Pack** dan **Card Upgrade** menggabungkan duplicate.
- **PvE Card Duel** melawan NPC AI (`/card battle`).
- **PvP Card Duel** (`/card duel user:@x card_id:...`) — tersimpan di tabel `card_duels`, berlaku 10 menit, Accept lewat `/card duels` atau tombol; reward idempoten dan tidak melewati multiplier server.

---

### Guilds (`src/guilds/`)
- **Roles**: Master, Co-Leader, Officer, Member (RBAC penuh).
- **Treasury** bersama + log transaksi transparan.
- **Upgrade** level guild dengan benefit kolektif.
- **Pengumuman** pin di channel khusus (`/guild announce`).
- **Admin**: `/guild kick user:@x` (min. Officer) dan `/guild role user:@x role:<member|officer|co_leader>` (min. Co-Leader; Master tidak bisa diubah).
- **Guild Wars**: declare war → contest resource → winner ambil hadiah.

---

### Tournaments (`src/tournaments/`)
- 3 bracket: **Single Elimination**, **Double Elimination**, **Round Robin**.
- **Entry fee** dari wallet, **auto-refund** bila turnamen di-cancel.
- **Lapor hasil**: `/tournament report match:<id> winner:@x [score:]` — hanya mencatat, tidak mengubah bracket.
- **Konfirmasi**: `/tournament confirm match:<id>` oleh lawan memfinalisasi sekali (poin, eliminasi, ronde berikutnya, reward juara).
- **Sengketa**: `/tournament dispute match:<id>`, lalu `/tournament resolve match:<id> winner:@x` oleh kreator/admin.
- **Live leaderboard** di dashboard publik.

---

### Marketplace (`src/marketplace/`)
- Listing dengan **price** dan **durasi** (default 7 hari).
- Transaksi **atomik**: buyer amount dicadangkan saat `confirm`, sukses → transfer, batal → refund.
- **Pajak 5%** masuk ke treasury server.

---

### Quest, Battle Pass, Events, Prestige (`src/progression/`)
- **Quest**: harian (3 aktif) + mingguan (5 aktif). Reset otomatis.
- **Battle Pass**: 20 tier Free + 20 tier Premium (dapat dibeli).
- **Event Boss**: musiman, drop token untuk event shop.
- **Prestige**: setelah cap level (misal 100), reset level → trophy permanen + multiplier bonus.

---

## 4. Sistem Pendukung (`src/systems/`)
- `MultiplayerManager` — manages lobby, timeouts, dan matchmaking antar-user.
- `AntiSpamGuard` — pelacakan per-user dan per-channel untuk cooldown otomatis dan rate limit.
- `BotContext` — shared `Arc<...>` state dipakai handler sehingga semua modul share state DB + cache.
- `reminders::spawn_reminder_worker` — tiap 15 menit mengantrekan daily/quest/event ke `notification_outbox` dan mengirim DM/channel dengan dedupe, rate limit 6 jam, dan retry backoff.
- `notifications` (`src/notifications/`) — helper kirim pesan channel/DM, welcome (`GuildMemberAdd`), dan pengumuman level-up (hormati `server_settings`).

### Server Reward Multipliers
- `xp_multiplier` & `economy_multiplier` dari `server_settings` diterapkan **hanya** pada reward mini-game di `settle_solo`/`settle_multiplayer`.
- Nilai diklem `0.1–5.0`; sesi tanpa guild (DM) memakai `1.0`.

---

## 5. Permission & Rate Limit
- **Slash command rate**: setiap interaction diproses via Axum middleware; user yang hit > 5 cmd/sec di-threadsame akan di-reject dengan embed "Please slow down".
- **Admin command** (delete market listing, kick guild member, dst) hanya untuk user di `ADMIN_USER_IDS`.
- **Guild admin** (`/guild kick|role|announce`) mengikuti RBAC guild, bukan `ADMIN_USER_IDS`: Officer untuk kick/announce, Co-Leader untuk role.
- **Reminder channel** (`/reminder channel`) memerlukan permission Discord **Manage Server** / **Administrator**.
- **Privileged intent**: `GUILD_MEMBERS` harus aktif di Discord Developer Portal untuk welcome notification.
- **OAuth role-based** di dashboard: `ADMIN_USER_IDS` mendapat tab `Admin Panel`.

---

## 6. Cara Maintenance & Extensibility
- **Tambah command baru:**
  1. Buat folder modul di `src/<modul>/`.
  2. Tambah handler di `src/handlers/handle_event.rs`.
  3. Register slash command di modul commands.
  4. Build → test → deploy via systemd restart.

- **Tambah tabel baru:**
  1. Tambah migrasi SQL baru di `migrations/0003_xxx.sql`.
  2. Update model di `src/models/`.
  3. Re-run migrasi otomatis saat startup (`Database::connect_and_migrate`).

- **Backup mingguan:** set `DB_BACKUP_WEBHOOK_URL` ke URL Discord webhook atau HTTP endpoint untuk menerima backup JSON mingguan (interval `DB_BACKUP_INTERVAL_HOURS`).

- **Hot reload config:** perubahan `.env` butuh `systemctl restart vexora-bot.service`.
