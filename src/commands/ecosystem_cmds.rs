use crate::cards::CardService;
use crate::commands::ecosystem_views;
use crate::commands::views;
use crate::guilds::{GuildRole, GuildService};
use crate::handlers::BotContext;
use crate::leveling::LevelingService;
use crate::marketplace::MarketplaceService;
use crate::models::{
    GameId, Player, RpgClass, RpgZone, VexoraError, VexoraResult,
};
use crate::pets::PetService;
use crate::premium::{PremiumService, PremiumTier};
use crate::progression::{BattlePassService, EventService, PrestigeService, QuestService};
use crate::rpg::RpgService;
use crate::tournaments::TournamentService;
use crate::utils::formatting::format_coins;
use crate::utils::theme::{
    COLOR_PURPLE, COLOR_SUCCESS, v2_container, v2_response, v2_response_with_attachments, v2_text,
};
use crate::utils::{Lang, tr};
use std::sync::Arc;
use twilight_model::{
    application::{
        command::{Command, CommandType},
        interaction::{
            Interaction,
            application_command::{CommandData, CommandDataOption, CommandOptionValue},
        },
    },
    http::interaction::InteractionResponse,
};
use twilight_util::builder::command::{
    BooleanBuilder, CommandBuilder, IntegerBuilder, StringBuilder, SubCommandBuilder, UserBuilder,
};

pub fn build_ecosystem_commands() -> Vec<Command> {
    let game_choices: Vec<(&str, &str)> = GameId::ALL
        .into_iter()
        .filter(|g| g.supports_multiplayer())
        .map(|g| (g.display_name(), g.as_str()))
        .collect();

    vec![
        CommandBuilder::new("rpg", "Sistem RPG Adventure, Dungeon, Equipment & Skills", CommandType::ChatInput)
            .option(
                SubCommandBuilder::new("create", "Buat karakter RPG baru")
                    .option(StringBuilder::new("name", "Nama karakter RPG").required(true))
                    .option(
                        StringBuilder::new("class", "Pilih Class RPG")
                            .required(true)
                            .choices([
                                ("Warrior", "warrior"),
                                ("Mage", "mage"),
                                ("Assassin", "assassin"),
                                ("Archer", "archer"),
                                ("Paladin", "paladin"),
                                ("Berserker", "berserker"),
                            ]),
                    ),
            )
            .option(SubCommandBuilder::new("profile", "Lihat profil & status karakter RPG"))
            .option(
                SubCommandBuilder::new("adventure", "Jelajahi zona RPG & bertarung")
                    .option(
                        StringBuilder::new("zone", "Pilih zona eksplorasi").choices([
                            ("Astral Plains (World)", "world"),
                            ("Whispering Forest", "forest"),
                            ("Obsidian Cave", "cave"),
                            ("Abyssal Dungeon", "dungeon"),
                            ("Eclipse Citadel (Castle)", "castle"),
                        ]),
                    ),
            )
            .option(SubCommandBuilder::new("dungeon", "Masuki Abyssal Dungeon RPG"))
            .option(
                SubCommandBuilder::new("battle", "Lawan monster atau Boss RPG")
                    .option(BooleanBuilder::new("boss", "Tantang Boss secara langsung?")),
            )
            .option(SubCommandBuilder::new("inventory", "Lihat item RPG & equipment"))
            .option(SubCommandBuilder::new("equipment", "Kelola & upgrade equipment RPG"))
            .option(
                SubCommandBuilder::new("skill", "Alokasikan Skill Points karakter")
                    .option(
                        StringBuilder::new("stat", "Stat yang ingin ditingkatkan").choices([
                            ("HP (+20)", "hp"),
                            ("MP (+15)", "mp"),
                            ("Strength (+3)", "str"),
                            ("Defense (+3)", "def"),
                            ("Agility (+3)", "agi"),
                            ("Intelligence (+3)", "int"),
                        ]),
                    ),
            )
            .build(),

        CommandBuilder::new("pet", "Sistem Virtual Pet: Catch, Train, Feed, Evolve & Battle", CommandType::ChatInput)
            .option(SubCommandBuilder::new("catch", "Tangkap Virtual Pet baru (120 Coins)"))
            .option(SubCommandBuilder::new("collection", "Lihat seluruh koleksi Pet milikmu"))
            .option(SubCommandBuilder::new("profile", "Lihat profil & stat Active Pet"))
            .option(SubCommandBuilder::new("train", "Latih Pet untuk EXP & peningkatan stat"))
            .option(SubCommandBuilder::new("feed", "Beri makan Pet (40 Coins)"))
            .option(SubCommandBuilder::new("evolve", "Evolusikan Pet ke Stage berikutnya"))
            .option(
                SubCommandBuilder::new("battle", "Turn-based Pet Battle (PvE/PvP/Dungeon/Boss Raid)")
                    .option(
                        StringBuilder::new("mode", "Mode pertarungan Pet").choices([
                            ("PvE Wild Battle", "pve"),
                            ("PvP Duel", "pvp"),
                            ("Pet Dungeon", "dungeon"),
                            ("Boss Raid", "boss_raid"),
                        ]),
                    )
                    .option(UserBuilder::new("opponent", "Pemain lawan untuk mode PvP")),
            )
            .build(),

        CommandBuilder::new("tournament", "Turnamen Kompetitif, Bracket & Hall of Fame", CommandType::ChatInput)
            .option(
                SubCommandBuilder::new("create", "Buat turnamen kompetitif baru")
                    .option(StringBuilder::new("name", "Nama turnamen").required(true))
                    .option(
                        StringBuilder::new("game", "Jenis mini game")
                            .required(true)
                            .choices(game_choices),
                    )
                    .option(
                        StringBuilder::new("format", "Format bracket").choices([
                            ("Single Elimination", "single_elim"),
                            ("Double Elimination", "double_elim"),
                            ("Round Robin", "round_robin"),
                        ]),
                    )
                    .option(IntegerBuilder::new("max_players", "Maksimal peserta (4-32)").min_value(4).max_value(32))
                    .option(IntegerBuilder::new("entry_fee", "Biaya pendaftaran (Coins)").min_value(0).max_value(50_000))
                    .option(IntegerBuilder::new("reward_pool", "Total hadiah awal (Coins)").min_value(200).max_value(500_000)),
            )
            .option(
                SubCommandBuilder::new("join", "Gabung ke sebuah turnamen")
                    .option(IntegerBuilder::new("id", "ID Turnamen").required(true).min_value(1)),
            )
            .option(
                SubCommandBuilder::new("leave", "Keluar dari turnamen selama tahap registrasi")
                    .option(IntegerBuilder::new("id", "ID Turnamen").required(true).min_value(1)),
            )
            .option(
                SubCommandBuilder::new("bracket", "Lihat bracket, jadwal match & status turnamen")
                    .option(IntegerBuilder::new("id", "ID Turnamen (kosong = terbaru)").min_value(1)),
            )
            .option(
                SubCommandBuilder::new("report", "Laporkan hasil match (menunggu konfirmasi lawan)")
                    .option(IntegerBuilder::new("match", "ID Match").required(true).min_value(1))
                    .option(UserBuilder::new("winner", "Pemenang match").required(true))
                    .option(StringBuilder::new("score", "Skor pertandingan (opsional)").max_length(64)),
            )
            .option(
                SubCommandBuilder::new("confirm", "Konfirmasi hasil match yang dilaporkan lawan")
                    .option(IntegerBuilder::new("match", "ID Match").required(true).min_value(1)),
            )
            .option(
                SubCommandBuilder::new("dispute", "Sanggah hasil match yang dilaporkan lawan")
                    .option(IntegerBuilder::new("match", "ID Match").required(true).min_value(1)),
            )
            .option(
                SubCommandBuilder::new("resolve", "Selesaikan sengketa match (kreator turnamen/admin)")
                    .option(IntegerBuilder::new("match", "ID Match").required(true).min_value(1))
                    .option(UserBuilder::new("winner", "Pemenang resmi match").required(true)),
            )
            .option(SubCommandBuilder::new("leaderboard", "Papan peringkat juara turnamen"))
            .build(),

        CommandBuilder::new("guild", "Sistem Guild Komunitas, Treasury & Guild War", CommandType::ChatInput)
            .option(
                SubCommandBuilder::new("create", "Buat Guild baru (500 Coins)")
                    .option(StringBuilder::new("name", "Nama Guild (3-24 huruf)").required(true))
                    .option(StringBuilder::new("tag", "Tag Guild (2-5 huruf/angka)").required(true)),
            )
            .option(
                SubCommandBuilder::new("join", "Gabung ke Guild berdasarkan Nama atau Tag")
                    .option(StringBuilder::new("query", "Nama atau Tag Guild").required(true)),
            )
            .option(
                SubCommandBuilder::new("invite", "Undang pemain ke Guild milikmu")
                    .option(UserBuilder::new("user", "Pemain yang ingin diundang").required(true)),
            )
            .option(SubCommandBuilder::new("profile", "Lihat profil Guild, Treasury & War"))
            .option(SubCommandBuilder::new("members", "Lihat daftar anggota & kontribusi Guild"))
            .option(
                SubCommandBuilder::new("kick", "Keluarkan anggota Guild (minimal Officer)")
                    .option(UserBuilder::new("user", "Anggota yang ingin dikeluarkan").required(true)),
            )
            .option(
                SubCommandBuilder::new("role", "Ubah role anggota Guild (minimal Co-Leader)")
                    .option(UserBuilder::new("user", "Anggota target").required(true))
                    .option(
                        StringBuilder::new("role", "Role baru untuk anggota")
                            .required(true)
                            .choices([
                                ("Member", "member"),
                                ("Officer", "officer"),
                                ("Co-Leader", "co_leader"),
                            ]),
                    ),
            )
            .option(
                SubCommandBuilder::new("announce", "Pasang pengumuman Guild (minimal Officer)")
                    .option(
                        StringBuilder::new("text", "Isi pengumuman Guild")
                            .required(true)
                            .max_length(280),
                    ),
            )
            .option(SubCommandBuilder::new("upgrade", "Upgrade level Guild menggunakan Treasury"))
            .option(
                SubCommandBuilder::new("war", "Tantang Guild lain dalam Guild War!")
                    .option(StringBuilder::new("target", "Nama atau Tag Guild lawan").required(true))
                    .option(IntegerBuilder::new("wager", "Taruhan Treasury Guild").min_value(0).max_value(100_000)),
            )
            .build(),

        CommandBuilder::new("card", "Sistem Koleksi Kartu Karakter, Gacha & Album", CommandType::ChatInput)
            .option(SubCommandBuilder::new("collection", "Lihat koleksi kartu yang kamu miliki"))
            .option(SubCommandBuilder::new("pack", "Beli & buka Card Pack (3 kartu, 400 Coins)"))
            .option(
                SubCommandBuilder::new("gacha", "Tarik Gacha Kartu dengan sistem Pity transparan")
                    .option(
                        StringBuilder::new("banner", "Pilih banner Gacha").choices([
                            ("Astral Standard Banner (150c)", "standard"),
                            ("Neon Limited Banner (220c)", "limited"),
                        ]),
                    )
                    .option(BooleanBuilder::new("multi", "Tarik 10x sekaligus (Guaranteed Rare+)?")),
            )
            .option(
                SubCommandBuilder::new("upgrade", "Upgrade kartu menggunakan salinan duplikat")
                    .option(StringBuilder::new("card_id", "ID Kartu (contoh: u_blade)").required(true)),
            )
            .option(
                SubCommandBuilder::new("trade", "Kirim 1 salinan kartu ke pemain lain")
                    .option(UserBuilder::new("user", "Penerima kartu").required(true))
                    .option(StringBuilder::new("card_id", "ID Kartu").required(true)),
            )
            .option(
                SubCommandBuilder::new("duel", "Tantang pemain lain ke duel kartu PvP")
                    .option(UserBuilder::new("user", "Pemain yang ditantang").required(true))
                    .option(StringBuilder::new("card_id", "ID kartu milikmu (contoh: u_blade)").required(true)),
            )
            .option(SubCommandBuilder::new("duels", "Lihat tantangan duel masuk & keluar"))
            .option(SubCommandBuilder::new("album", "Lihat progres & bonus koleksi Card Album"))
            .build(),

        CommandBuilder::new("battlepass", "Battle Pass Season 1, Misi & Klaim Reward", CommandType::ChatInput)
            .option(SubCommandBuilder::new("missions", "Lihat misi pengumpul Battle Pass EXP"))
            .option(SubCommandBuilder::new("rewards", "Lihat progres level & tier Battle Pass"))
            .option(SubCommandBuilder::new("claim", "Klaim seluruh hadiah Battle Pass yang terbuka"))
            .build(),

        CommandBuilder::new("market", "Marketplace Perdagangan Item Virtual Antar Pemain", CommandType::ChatInput)
            .option(
                SubCommandBuilder::new("browse", "Jelajahi item yang dijual di Marketplace")
                    .option(
                        StringBuilder::new("category", "Filter kategori").choices([
                            ("Semua", "all"),
                            ("Weapon / Armor / Accessory", "weapon"),
                            ("Pets", "pet"),
                            ("Cards", "card"),
                            ("Cosmetics / Items", "cosmetic"),
                        ]),
                    )
                    .option(StringBuilder::new("search", "Kata kunci pencarian")),
            )
            .option(
                SubCommandBuilder::new("sell", "Buat listing penjualan baru di Marketplace")
                    .option(
                        StringBuilder::new("category", "Jenis aset yang dijual")
                            .required(true)
                            .choices([
                                ("RPG Equipment (masukkan ID)", "equipment"),
                                ("Virtual Pet (masukkan ID)", "pet"),
                                ("Character Card (masukkan Card ID)", "card"),
                                ("Shop/Inventory Item (masukkan Item ID)", "item"),
                            ]),
                    )
                    .option(StringBuilder::new("item", "ID Equipment / ID Pet / Card ID / Item ID").required(true))
                    .option(IntegerBuilder::new("price", "Harga jual (Coins)").required(true).min_value(10).max_value(10_000_000)),
            )
            .option(
                SubCommandBuilder::new("buy", "Beli listing Marketplace berdasarkan ID")
                    .option(IntegerBuilder::new("listing_id", "ID Listing").required(true).min_value(1)),
            )
            .option(SubCommandBuilder::new("listings", "Lihat daftar listing milikmu"))
            .option(SubCommandBuilder::new("history", "Lihat riwayat transaksi Marketplace"))
            .build(),

        CommandBuilder::new("quest", "Daily & Weekly Quests terintegrasi", CommandType::ChatInput)
            .option(SubCommandBuilder::new("daily", "Lihat & kelola Daily Quests"))
            .option(SubCommandBuilder::new("weekly", "Lihat Weekly Quests"))
            .option(SubCommandBuilder::new("progress", "Lihat seluruh progres Quest aktif"))
            .option(SubCommandBuilder::new("claim", "Klaim semua Quest yang sudah selesai"))
            .build(),

        CommandBuilder::new("event", "Seasonal Events, Event Boss Raid & Event Shop", CommandType::ChatInput)
            .option(SubCommandBuilder::new("info", "Info Event Musiman aktif & hitung mundur"))
            .option(SubCommandBuilder::new("missions", "Serang Event Boss & kumpulkan Token"))
            .option(SubCommandBuilder::new("shop", "Buka Event Shop eksklusif"))
            .option(SubCommandBuilder::new("leaderboard", "Papan peringkat Event saat ini"))
            .build(),

        CommandBuilder::new("achievement", "Daftar Achievement & Klaim Hadiah", CommandType::ChatInput)
            .option(SubCommandBuilder::new("list", "Lihat seluruh Achievement Badges & progres"))
            .option(SubCommandBuilder::new("claim", "Klaim semua hadiah Achievement terbuka"))
            .build(),

        CommandBuilder::new("prestige", "Sistem Prestige & Leaderboard Prestisius", CommandType::ChatInput)
            .option(SubCommandBuilder::new("profile", "Lihat status Prestige, Title & Bonus Permanen"))
            .option(SubCommandBuilder::new("leaderboard", "Papan peringkat Prestige tertinggi"))
            .build(),

        CommandBuilder::new(
            "premium",
            "Premium membership: Basic $2, Pro $5, Elite $10 Permanent (QRIS/PayPal) + top.gg vote",
            CommandType::ChatInput,
        )
            .option(SubCommandBuilder::new("status", "Lihat status Premium, rank aktif & masa berlaku"))
            .option(SubCommandBuilder::new("tiers", "Lihat daftar rank Premium & harga"))
            .option(
                SubCommandBuilder::new("buy", "Pesan Premium via QRIS Indonesia atau PayPal")
                    .option(
                        StringBuilder::new("tier", "Pilih rank Premium")
                            .required(true)
                            .choices([
                                ("Basic — $2 / Rp 30rb (30 hari)", "basic"),
                                ("Pro — $5 / Rp 75rb (30 hari)", "pro"),
                                ("Elite — $10 / Rp 150rb (Permanent)", "elite"),
                            ]),
                    )
                    .option(
                        StringBuilder::new("method", "Metode pembayaran (default: QRIS Indonesia)")
                            .choices([
                                ("QRIS Indonesia (Rupiah)", "qris"),
                                ("PayPal (USD)", "paypal"),
                            ]),
                    )
                    .option(StringBuilder::new("server_id", "ID Server Discord target (default: server ini)")),
            )
            .option(SubCommandBuilder::new("invoices", "Lihat invoice Premium milik server ini"))
            .option(
                SubCommandBuilder::new("grant", "[Admin] Aktifkan rank Premium langsung ke Server Discord")
                    .option(
                        StringBuilder::new("tier", "Pilih rank Premium")
                            .required(true)
                            .choices([
                                ("Basic — $2 / Rp 32rb (30 hari)", "basic"),
                                ("Pro — $5 / Rp 80rb (30 hari)", "pro"),
                                ("Elite — $10 / Rp 160rb (Permanent)", "elite"),
                            ]),
                    )
                    .option(StringBuilder::new("server_id", "ID Server Discord target (default: server ini)"))
                    .option(
                        IntegerBuilder::new("days", "Durasi hari (opsional; Elite otomatis Permanent jika kosong)")
                            .min_value(1)
                            .max_value(36500),
                    ),
            )
            .option(
                SubCommandBuilder::new("approve", "[Admin] Setujui invoice QRIS & aktifkan Premium")
                    .option(IntegerBuilder::new("invoice_id", "Nomor ID invoice").required(true).min_value(1)),
            )
            .option(
                SubCommandBuilder::new("reject", "[Admin] Tolak invoice QRIS")
                    .option(IntegerBuilder::new("invoice_id", "Nomor ID invoice").required(true).min_value(1))
                    .option(StringBuilder::new("note", "Catatan alasan penolakan (opsional)")),
            )
            .option(SubCommandBuilder::new("pending", "[Admin] Lihat daftar invoice QRIS yang menunggu review"))
            .build(),

        CommandBuilder::new(
            "vote",
            "Vote for VEXORA on top.gg and claim 1 hour of free Basic Premium",
            CommandType::ChatInput,
        )
            .build(),
    ]
}

fn subcommand_parts<'a>(data: &'a CommandData) -> (&'a str, &'a [CommandDataOption]) {
    if let Some(opt) = data.options.first() {
        if let CommandOptionValue::SubCommand(inner) = &opt.value {
            return (opt.name.as_str(), inner.as_slice());
        }
    }
    ("", &[])
}

fn sub_str<'a>(opts: &'a [CommandDataOption], name: &str) -> Option<&'a str> {
    opts.iter().find(|o| o.name == name).and_then(|o| {
        if let CommandOptionValue::String(s) = &o.value {
            Some(s.as_str())
        } else {
            None
        }
    })
}

fn sub_int(opts: &[CommandDataOption], name: &str) -> Option<i64> {
    opts.iter().find(|o| o.name == name).and_then(|o| {
        if let CommandOptionValue::Integer(i) = &o.value {
            Some(*i)
        } else {
            None
        }
    })
}

fn sub_bool(opts: &[CommandDataOption], name: &str) -> Option<bool> {
    opts.iter().find(|o| o.name == name).and_then(|o| {
        if let CommandOptionValue::Boolean(b) = &o.value {
            Some(*b)
        } else {
            None
        }
    })
}

fn sub_user_id(opts: &[CommandDataOption], name: &str) -> Option<String> {
    opts.iter().find(|o| o.name == name).and_then(|o| {
        if let CommandOptionValue::User(uid) = &o.value {
            Some(uid.to_string())
        } else {
            None
        }
    })
}

pub async fn handle_ecosystem_command(
    ctx: &BotContext,
    interaction: &Interaction,
    data: &CommandData,
    actor_id: &str,
    player: &Player,
    lang: Lang,
) -> VexoraResult<Option<InteractionResponse>> {
    let db = &ctx.db;
    let rpg_mgr = &ctx.rpg_battles;
    let (sub, opts) = subcommand_parts(data);
    let current_guild_id = interaction.guild_id.map(|g| g.get().to_string());

    let resp = match data.name.as_str() {
        "rpg" => match sub {
            "create" => {
                let name = sub_str(opts, "name").unwrap_or("Adventurer");
                let class = sub_str(opts, "class")
                    .and_then(RpgClass::from_str)
                    .unwrap_or(RpgClass::Warrior);
                let ch = RpgService::create_character(db, actor_id, name, class).await?;
                let stats = RpgService::computed_stats(db, &ch).await?;
                let msg = match lang {
                    Lang::En => format!("✨ Character **{}** (`{}`) created!", ch.name, class.title()),
                    Lang::Id => format!("✨ Karakter **{}** (`{}`) berhasil dibuat!", ch.name, class.title()),
                };
                v2_response(ecosystem_views::render_rpg_profile_v2(&ch, &stats, Some(&msg), lang))
            }
            "profile" => {
                let ch = RpgService::require_character(db, actor_id).await?;
                let stats = RpgService::computed_stats(db, &ch).await?;
                v2_response(ecosystem_views::render_rpg_profile_v2(&ch, &stats, None, lang))
            }
            "adventure" => {
                let zone = sub_str(opts, "zone")
                    .map(RpgZone::from_str)
                    .unwrap_or(RpgZone::World);
                let battle = RpgService::start_battle(db, rpg_mgr, actor_id, zone, false, false).await?;
                v2_response(ecosystem_views::render_rpg_battle_v2(&battle, lang))
            }
            "dungeon" => {
                let battle =
                    RpgService::start_battle(db, rpg_mgr, actor_id, RpgZone::Dungeon, false, false).await?;
                v2_response(ecosystem_views::render_rpg_battle_v2(&battle, lang))
            }
            "battle" => {
                let boss = sub_bool(opts, "boss").unwrap_or(false);
                let ch = RpgService::require_character(db, actor_id).await?;
                let zone = RpgZone::from_str(&ch.current_zone);
                let battle = RpgService::start_battle(db, rpg_mgr, actor_id, zone, boss, false).await?;
                v2_response(ecosystem_views::render_rpg_battle_v2(&battle, lang))
            }
            "inventory" | "equipment" => {
                let ch = RpgService::require_character(db, actor_id).await?;
                let eq = RpgService::get_equipment(db, actor_id).await?;
                let inv = RpgService::get_inventory(db, actor_id).await?;
                v2_response(ecosystem_views::render_rpg_equipment_v2(&ch, &eq, &inv, None, lang))
            }
            "skill" => {
                let mut notice = None;
                if let Some(stat) = sub_str(opts, "stat") {
                    RpgService::allocate_skill_point(db, actor_id, stat).await?;
                    notice = Some(match lang {
                        Lang::En => format!("⚡ Skill Point allocated to **{stat}**!"),
                        Lang::Id => format!("⚡ Skill Point dialokasikan ke **{stat}**!"),
                    });
                }
                let ch = RpgService::require_character(db, actor_id).await?;
                v2_response(ecosystem_views::render_rpg_skills_v2(&ch, notice.as_deref(), lang))
            }
            _ => return Err(VexoraError::Validation(tr(lang, "Invalid RPG subcommand.", "Subcommand RPG tidak valid.").into())),
        },

        "pet" => match sub {
            "catch" => {
                let caught = PetService::catch_pet(db, actor_id).await?;
                let pets = PetService::list_pets(db, actor_id).await?;
                let msg = match lang {
                    Lang::En => format!("🎉 You caught **{}** (`{}`)!", caught.nickname, caught.rarity),
                    Lang::Id => format!("🎉 Kamu menangkap **{}** (`{}`)!", caught.nickname, caught.rarity),
                };
                v2_response(ecosystem_views::render_pet_profile_v2(Some(&caught), &pets, Some(&msg), lang))
            }
            "collection" | "profile" => {
                let pets = PetService::list_pets(db, actor_id).await?;
                let active = pets.first();
                v2_response(ecosystem_views::render_pet_profile_v2(active, &pets, None, lang))
            }
            "train" => {
                let (pet, lvl) = PetService::train_pet(db, actor_id, None).await?;
                let pets = PetService::list_pets(db, actor_id).await?;
                let msg = match (lang, lvl) {
                    (Lang::En, true) => format!("🏋️ **{}** trained hard & **LEVELED UP TO {}**!", pet.nickname, pet.level),
                    (Lang::En, false) => format!("🏋️ **{}** trained (+75 EXP)!", pet.nickname),
                    (Lang::Id, true) => format!("🏋️ **{}** berlatih keras & **NAIK KE LEVEL {}**!", pet.nickname, pet.level),
                    (Lang::Id, false) => format!("🏋️ **{}** berlatih (+75 EXP)!", pet.nickname),
                };
                v2_response(ecosystem_views::render_pet_profile_v2(Some(&pet), &pets, Some(&msg), lang))
            }
            "feed" => {
                let pet = PetService::feed_pet(db, actor_id, None).await?;
                let _ = QuestService::advance(db, actor_id, "d_feed_1", 1).await;
                let pets = PetService::list_pets(db, actor_id).await?;
                let msg = match lang {
                    Lang::En => format!("🍖 **{}** is full & happy (+30 EXP)!", pet.nickname),
                    Lang::Id => format!("🍖 **{}** kenyang & bahagia (+30 EXP)!", pet.nickname),
                };
                v2_response(ecosystem_views::render_pet_profile_v2(Some(&pet), &pets, Some(&msg), lang))
            }
            "evolve" => {
                let pet = PetService::evolve_pet(db, actor_id, None).await?;
                let pets = PetService::list_pets(db, actor_id).await?;
                let msg = match lang {
                    Lang::En => format!("✨ **EVOLUTION SUCCESS!** **{}** is now Stage {}!", pet.nickname, pet.evolution_stage),
                    Lang::Id => format!("✨ **EVOLUSI BERHASIL!** Kini **{}** berada di Stage {}!", pet.nickname, pet.evolution_stage),
                };
                v2_response(ecosystem_views::render_pet_profile_v2(Some(&pet), &pets, Some(&msg), lang))
            }
            "battle" => {
                let mode = sub_str(opts, "mode").unwrap_or("pve");
                let opp = sub_user_id(opts, "opponent");
                let (won, log, coins, exp) =
                    PetService::battle(db, actor_id, mode, opp.as_deref()).await?;
                let pets = PetService::list_pets(db, actor_id).await?;
                let active = pets.first();
                let res = if won {
                    tr(lang, "🏆 **VICTORY!**", "🏆 **MENANG!**")
                } else {
                    tr(lang, "💨 **DEFEAT!**", "💨 **KALAH!**")
                };
                v2_response(ecosystem_views::render_pet_profile_v2(
                    active,
                    &pets,
                    Some(&format!("{res} (+{coins}🪙, +{exp} Pet EXP)\n{log}")),
                    lang,
                ))
            }
            _ => return Err(VexoraError::Validation(tr(lang, "Invalid Pet subcommand.", "Subcommand Pet tidak valid.").into())),
        },

        "tournament" => match sub {
            "create" => {
                let name = sub_str(opts, "name").unwrap_or("VEXORA Open Cup");
                let game = sub_str(opts, "game")
                    .and_then(GameId::from_str)
                    .unwrap_or(GameId::TicTacToe);
                let fmt = sub_str(opts, "format").unwrap_or("single_elim");
                let max_p = sub_int(opts, "max_players").unwrap_or(8);
                let fee = sub_int(opts, "entry_fee").unwrap_or(0);
                let pool = sub_int(opts, "reward_pool").unwrap_or(1000);
                let t = TournamentService::create_tournament(
                    db, actor_id, name, game, fmt, max_p, fee, pool, "Standard VEXORA Rules",
                )
                .await?;
                let players = TournamentService::list_players(db, t.id).await?;
                let matches = TournamentService::list_matches(db, t.id).await?;
                v2_response(ecosystem_views::render_tournament_v2(
                    &t,
                    &players,
                    &matches,
                    Some(tr(
                        lang,
                        "🎉 Tournament created! Share this tournament ID so players can join.",
                        "🎉 Turnamen berhasil dibuat! Bagikan ID turnamen ini agar pemain dapat bergabung.",
                    )),
                    lang,
                ))
            }
            "join" => {
                let tid = sub_int(opts, "id").unwrap_or(0);
                let t = TournamentService::join_tournament(db, tid, actor_id).await?;
                let _ = QuestService::advance(db, actor_id, "w_tourney_3", 1).await;
                let players = TournamentService::list_players(db, t.id).await?;
                let matches = TournamentService::list_matches(db, t.id).await?;
                v2_response(ecosystem_views::render_tournament_v2(
                    &t,
                    &players,
                    &matches,
                    Some(tr(lang, "🎟️ Successfully registered for the tournament!", "🎟️ Berhasil mendaftar di turnamen!")),
                    lang,
                ))
            }
            "leave" => {
                let tid = sub_int(opts, "id").unwrap_or(0);
                TournamentService::leave_tournament(db, tid, actor_id).await?;
                let t = TournamentService::get_tournament(db, tid).await?;
                let players = TournamentService::list_players(db, tid).await?;
                let matches = TournamentService::list_matches(db, tid).await?;
                v2_response(ecosystem_views::render_tournament_v2(
                    &t,
                    &players,
                    &matches,
                    Some(tr(
                        lang,
                        "🚪 You left the tournament (entry fee refunded if applicable).",
                        "🚪 Kamu keluar dari turnamen (biaya masuk dikembalikan jika ada).",
                    )),
                    lang,
                ))
            }
            "bracket" => {
                let tid = match sub_int(opts, "id") {
                    Some(id) => id,
                    None => {
                        let list = TournamentService::list_tournaments(db).await?;
                        list.first()
                            .map(|t| t.id)
                            .ok_or_else(|| VexoraError::NotFound(tr(
                                lang,
                                "No tournaments created yet. Create one with `/tournament create`!",
                                "Belum ada turnamen yang dibuat. Buat dengan `/tournament create`!",
                            ).into()))?
                    }
                };
                let t = TournamentService::get_tournament(db, tid).await?;
                let players = TournamentService::list_players(db, tid).await?;
                let matches = TournamentService::list_matches(db, tid).await?;
                v2_response(ecosystem_views::render_tournament_v2(&t, &players, &matches, None, lang))
            }
            "report" => {
                let mid = sub_int(opts, "match").unwrap_or(0);
                let winner = sub_user_id(opts, "winner").unwrap_or_default();
                let score = sub_str(opts, "score").unwrap_or("");
                let m = TournamentService::submit_match_report(db, mid, actor_id, &winner, score).await?;
                let t = TournamentService::get_tournament(db, m.tournament_id).await?;
                let players = TournamentService::list_players(db, t.id).await?;
                let matches = TournamentService::list_matches(db, t.id).await?;
                let msg = match lang {
                    Lang::En => format!(
                        "📝 Report for match **#{}** submitted. Waiting for the opponent to confirm.",
                        mid
                    ),
                    Lang::Id => format!(
                        "📝 Laporan match **#{}** dikirim. Menunggu konfirmasi lawan.",
                        mid
                    ),
                };
                v2_response(ecosystem_views::render_tournament_v2(&t, &players, &matches, Some(&msg), lang))
            }
            "confirm" => {
                let mid = sub_int(opts, "match").unwrap_or(0);
                let t = TournamentService::confirm_match_report(db, mid, actor_id).await?;
                let players = TournamentService::list_players(db, t.id).await?;
                let matches = TournamentService::list_matches(db, t.id).await?;
                let msg = match lang {
                    Lang::En => format!("✅ Match **#{mid}** confirmed and advanced."),
                    Lang::Id => format!("✅ Match **#{mid}** dikonfirmasi dan bracket diperbarui."),
                };
                v2_response(ecosystem_views::render_tournament_v2(&t, &players, &matches, Some(&msg), lang))
            }
            "dispute" => {
                let mid = sub_int(opts, "match").unwrap_or(0);
                let m = TournamentService::dispute_match_report(db, mid, actor_id).await?;
                let t = TournamentService::get_tournament(db, m.tournament_id).await?;
                let players = TournamentService::list_players(db, t.id).await?;
                let matches = TournamentService::list_matches(db, t.id).await?;
                let msg = match lang {
                    Lang::En => format!(
                        "⚠️ Match **#{mid}** disputed. The tournament creator can resolve it."
                    ),
                    Lang::Id => format!(
                        "⚠️ Match **#{mid}** disanggah. Kreator turnamen dapat menyelesaikannya."
                    ),
                };
                v2_response(ecosystem_views::render_tournament_v2(&t, &players, &matches, Some(&msg), lang))
            }
            "resolve" => {
                let mid = sub_int(opts, "match").unwrap_or(0);
                let winner = sub_user_id(opts, "winner").unwrap_or_default();
                let t = TournamentService::resolve_dispute(db, mid, actor_id, &winner).await?;
                let players = TournamentService::list_players(db, t.id).await?;
                let matches = TournamentService::list_matches(db, t.id).await?;
                let msg = match lang {
                    Lang::En => format!("⚖️ Match **#{mid}** resolved by the tournament creator."),
                    Lang::Id => format!("⚖️ Match **#{mid}** diselesaikan oleh kreator turnamen."),
                };
                v2_response(ecosystem_views::render_tournament_v2(&t, &players, &matches, Some(&msg), lang))
            }
            "leaderboard" => {
                let lb = TournamentService::leaderboard(db).await?;
                v2_response(ecosystem_views::render_tournament_lb_v2(&lb, lang))
            }
            _ => return Err(VexoraError::Validation(tr(lang, "Invalid Tournament subcommand.", "Subcommand Tournament tidak valid.").into())),
        },

        "guild" => match sub {
            "create" => {
                let name = sub_str(opts, "name").unwrap_or("VEXORA Squad");
                let tag = sub_str(opts, "tag").unwrap_or("VXR");
                let g = GuildService::create_guild(db, actor_id, name, tag).await?;
                let g_info = GuildService::get_user_guild(db, actor_id).await?;
                let mems = GuildService::list_members(db, g.id).await?;
                let msg = match lang {
                    Lang::En => format!("🎉 Guild **[{}] {}** created!", g.tag, g.name),
                    Lang::Id => format!("🎉 Guild **[{}] {}** berhasil didirikan!", g.tag, g.name),
                };
                v2_response(ecosystem_views::render_guild_v2(g_info.as_ref(), &mems, &[], Some(&msg), lang))
            }
            "join" => {
                let q = sub_str(opts, "query").unwrap_or("");
                let g = GuildService::join_guild(db, actor_id, q).await?;
                let g_info = GuildService::get_user_guild(db, actor_id).await?;
                let mems = GuildService::list_members(db, g.id).await?;
                let wars = GuildService::list_wars(db, Some(g.id)).await?;
                let msg = match lang {
                    Lang::En => format!("✅ Welcome to Guild **{}**!", g.name),
                    Lang::Id => format!("✅ Selamat datang di Guild **{}**!", g.name),
                };
                v2_response(ecosystem_views::render_guild_v2(g_info.as_ref(), &mems, &wars, Some(&msg), lang))
            }
            "invite" => {
                let target = sub_user_id(opts, "user").unwrap_or_default();
                let (g, mem) = GuildService::require_user_guild(db, actor_id).await?;
                if GuildRole::from_str(&mem.role) < GuildRole::Officer {
                    return Err(VexoraError::UnauthorizedAction);
                }
                v2_response(vec![v2_container(
                    COLOR_PURPLE,
                    vec![v2_text(match lang {
                        Lang::En => format!(
                            "📨 <@{target}> has been invited to Guild **[{}] {}**!\nUse `/guild join query:{}` to join.",
                            g.tag, g.name, g.tag
                        ),
                        Lang::Id => format!(
                            "📨 <@{target}> diundang bergabung ke Guild **[{}] {}**!\nGunakan `/guild join query:{}` untuk bergabung.",
                            g.tag, g.name, g.tag
                        ),
                    })],
                )])
            }
            "profile" | "members" => {
                let g_info = GuildService::get_user_guild(db, actor_id).await?;
                let (mems, wars) = if let Some((g, _)) = &g_info {
                    (
                        GuildService::list_members(db, g.id).await?,
                        GuildService::list_wars(db, Some(g.id)).await?,
                    )
                } else {
                    (vec![], vec![])
                };
                v2_response(ecosystem_views::render_guild_v2(g_info.as_ref(), &mems, &wars, None, lang))
            }
            "kick" => {
                let target = sub_user_id(opts, "user").unwrap_or_default();
                GuildService::kick_member(db, actor_id, &target).await?;
                let msg = match lang {
                    Lang::En => format!("👢 <@{target}> has been removed from the Guild."),
                    Lang::Id => format!("👢 <@{target}> telah dikeluarkan dari Guild."),
                };
                let g_info = GuildService::get_user_guild(db, actor_id).await?;
                let (mems, wars) = if let Some((g, _)) = &g_info {
                    (
                        GuildService::list_members(db, g.id).await?,
                        GuildService::list_wars(db, Some(g.id)).await?,
                    )
                } else {
                    (vec![], vec![])
                };
                v2_response(ecosystem_views::render_guild_v2(g_info.as_ref(), &mems, &wars, Some(&msg), lang))
            }
            "role" => {
                let target = sub_user_id(opts, "user").unwrap_or_default();
                let role = GuildRole::from_str(sub_str(opts, "role").unwrap_or("member"));
                GuildService::set_member_role(db, actor_id, &target, role).await?;
                let msg = match lang {
                    Lang::En => format!("🛡️ <@{target}> is now **{}**.", role.label()),
                    Lang::Id => format!("🛡️ <@{target}> sekarang menjadi **{}**.", role.label()),
                };
                let g_info = GuildService::get_user_guild(db, actor_id).await?;
                let (mems, wars) = if let Some((g, _)) = &g_info {
                    (
                        GuildService::list_members(db, g.id).await?,
                        GuildService::list_wars(db, Some(g.id)).await?,
                    )
                } else {
                    (vec![], vec![])
                };
                v2_response(ecosystem_views::render_guild_v2(g_info.as_ref(), &mems, &wars, Some(&msg), lang))
            }
            "announce" => {
                let text = sub_str(opts, "text").unwrap_or("").trim();
                if text.is_empty() {
                    return Err(VexoraError::Validation(
                        tr(lang, "Announcement cannot be empty.", "Pengumuman tidak boleh kosong.").into(),
                    ));
                }
                let g = GuildService::set_announcement(db, actor_id, text).await?;
                let msg = match lang {
                    Lang::En => format!("📢 Guild announcement updated: **{}**", g.announcement.unwrap_or_default()),
                    Lang::Id => format!("📢 Pengumuman Guild diperbarui: **{}**", g.announcement.unwrap_or_default()),
                };
                let g_info = GuildService::get_user_guild(db, actor_id).await?;
                let (mems, wars) = if let Some((g, _)) = &g_info {
                    (
                        GuildService::list_members(db, g.id).await?,
                        GuildService::list_wars(db, Some(g.id)).await?,
                    )
                } else {
                    (vec![], vec![])
                };
                v2_response(ecosystem_views::render_guild_v2(g_info.as_ref(), &mems, &wars, Some(&msg), lang))
            }
            "upgrade" => {
                let (g, cost) = GuildService::upgrade_guild(db, actor_id).await?;
                let g_info = GuildService::get_user_guild(db, actor_id).await?;
                let mems = GuildService::list_members(db, g.id).await?;
                let wars = GuildService::list_wars(db, Some(g.id)).await?;
                let msg = match lang {
                    Lang::En => format!("⬆️ Guild upgraded to **Level {}** (Cost {}🪙 Treasury)!", g.level, format_coins(cost)),
                    Lang::Id => format!("⬆️ Guild naik ke **Level {}** (Biaya {}🪙 Treasury)!", g.level, format_coins(cost)),
                };
                v2_response(ecosystem_views::render_guild_v2(g_info.as_ref(), &mems, &wars, Some(&msg), lang))
            }
            "war" => {
                let target = sub_str(opts, "target").unwrap_or("");
                let wager = sub_int(opts, "wager").unwrap_or(0);
                let war = GuildService::challenge_guild_war(db, actor_id, target, wager).await?;
                let _ = QuestService::advance(db, actor_id, "w_gw_1", 1).await;
                let g_info = GuildService::get_user_guild(db, actor_id).await?;
                let mems = if let Some((g, _)) = &g_info {
                    GuildService::list_members(db, g.id).await?
                } else {
                    vec![]
                };
                let wars = GuildService::list_wars(db, g_info.as_ref().map(|(g, _)| g.id)).await?;
                let msg = match lang {
                    Lang::En => format!("⚔️ **Guild War #{}** challenge sent! Waiting for opponent Co-Leader/Master approval.", war.id),
                    Lang::Id => format!("⚔️ Tantangan **Guild War #{}** terkirim! Menunggu persetujuan Co-Leader/Master lawan.", war.id),
                };
                v2_response(ecosystem_views::render_guild_v2(g_info.as_ref(), &mems, &wars, Some(&msg), lang))
            }
            _ => return Err(VexoraError::Validation(tr(lang, "Invalid Guild subcommand.", "Subcommand Guild tidak valid.").into())),
        },

        "card" => match sub {
            "collection" | "album" => {
                let cards = CardService::list_cards(db, actor_id).await?;
                let album = CardService::album_stats(db, actor_id).await?;
                v2_response(ecosystem_views::render_cards_v2(&cards, &album, None, None, lang))
            }
            "pack" => {
                let pulled = CardService::open_card_pack(db, actor_id).await?;
                let _ = QuestService::advance(db, actor_id, "w_card_5", pulled.len() as i64).await;
                let cards = CardService::list_cards(db, actor_id).await?;
                let album = CardService::album_stats(db, actor_id).await?;
                v2_response(ecosystem_views::render_cards_v2(
                    &cards,
                    &album,
                    Some(&pulled),
                    Some(tr(lang, "📦 Card Pack opened (3 Cards)!", "📦 Card Pack dibuka (3 Kartu)!")),
                    lang,
                ))
            }
            "gacha" => {
                let banner = sub_str(opts, "banner").unwrap_or("standard");
                let count = if sub_bool(opts, "multi").unwrap_or(false) { 10 } else { 1 };
                let (pulled, cost, pity) =
                    CardService::pull_gacha(db, actor_id, banner, count).await?;
                let _ = QuestService::advance(db, actor_id, "w_card_5", pulled.len() as i64).await;
                let cards = CardService::list_cards(db, actor_id).await?;
                let album = CardService::album_stats(db, actor_id).await?;
                let msg = match lang {
                    Lang::En => format!("✨ Gacha **{count}x** (`{banner}`) complete (-{}🪙) • Current Pity: **{pity}/50**", format_coins(cost)),
                    Lang::Id => format!("✨ Gacha **{count}x** (`{banner}`) selesai (-{}🪙) • Pity saat ini: **{pity}/50**", format_coins(cost)),
                };
                v2_response(ecosystem_views::render_cards_v2(&cards, &album, Some(&pulled), Some(&msg), lang))
            }
            "upgrade" => {
                let cid = sub_str(opts, "card_id").unwrap_or("");
                let upgraded = CardService::upgrade_card(db, actor_id, cid).await?;
                let cards = CardService::list_cards(db, actor_id).await?;
                let album = CardService::album_stats(db, actor_id).await?;
                let msg = match lang {
                    Lang::En => format!("⬆️ **{}** upgraded to **Level {}** (ATK {} / DEF {})!", upgraded.name, upgraded.level, upgraded.attack, upgraded.defense),
                    Lang::Id => format!("⬆️ **{}** naik ke **Level {}** (ATK {} / DEF {})!", upgraded.name, upgraded.level, upgraded.attack, upgraded.defense),
                };
                v2_response(ecosystem_views::render_cards_v2(&cards, &album, None, Some(&msg), lang))
            }
            "trade" => {
                let to_uid = sub_user_id(opts, "user").unwrap_or_default();
                let cid = sub_str(opts, "card_id").unwrap_or("");
                db.ensure_player(&to_uid, &to_uid, &to_uid, None).await?;
                let cname = CardService::trade_card(db, actor_id, &to_uid, cid).await?;
                let cards = CardService::list_cards(db, actor_id).await?;
                let album = CardService::album_stats(db, actor_id).await?;
                let msg = match lang {
                    Lang::En => format!("🤝 Sent 1 copy of **{cname}** to <@{to_uid}>!"),
                    Lang::Id => format!("🤝 Berhasil mengirim 1 salinan **{cname}** ke <@{to_uid}>!"),
                };
                v2_response(ecosystem_views::render_cards_v2(&cards, &album, None, Some(&msg), lang))
            }
            "duel" => {
                let opp = sub_user_id(opts, "user").unwrap_or_default();
                let cid = sub_str(opts, "card_id").unwrap_or("");
                db.ensure_player(&opp, &opp, &opp, None).await?;
                let duel = CardService::create_duel(db, actor_id, &opp, cid).await?;
                let cards = CardService::list_cards(db, actor_id).await?;
                let album = CardService::album_stats(db, actor_id).await?;
                let msg = match lang {
                    Lang::En => format!(
                        "⚔️ Card duel **#{}** sent to <@{opp}>! They must accept it within 10 minutes.",
                        duel.id
                    ),
                    Lang::Id => format!(
                        "⚔️ Duel kartu **#{}** dikirim ke <@{opp}>! Tantangan berlaku 10 menit.",
                        duel.id
                    ),
                };
                v2_response(ecosystem_views::render_cards_v2(&cards, &album, None, Some(&msg), lang))
            }
            "duels" => {
                let duels = CardService::list_duels_for(db, actor_id).await?;
                let body = if duels.is_empty() {
                    tr(lang, "No card duels recorded yet.", "Belum ada duel kartu.").to_string()
                } else {
                    duels
                        .iter()
                        .map(|d| {
                            format!(
                                "`#{}` <@{}> vs <@{}> — `{}`{}",
                                d.id,
                                d.challenger_id,
                                d.opponent_id,
                                d.status,
                                d.winner_id
                                    .as_deref()
                                    .map(|w| format!(" • 🏆 <@{w}>"))
                                    .unwrap_or_default()
                            )
                        })
                        .collect::<Vec<_>>()
                        .join("\n")
                };
                v2_response(ecosystem_views::render_card_duels_v2(&duels, Some(&body), lang))
            }
            _ => return Err(VexoraError::Validation(tr(lang, "Invalid Card subcommand.", "Subcommand Card tidak valid.").into())),
        },

        "battlepass" => match sub {
            "missions" | "rewards" => {
                let bp = BattlePassService::get_or_create(db, actor_id).await?;
                v2_response(ecosystem_views::render_battlepass_v2(&bp, None, lang))
            }
            "claim" => {
                let (cnt, coins, extras) = BattlePassService::claim_all_rewards(db, actor_id).await?;
                let bp = BattlePassService::get_or_create(db, actor_id).await?;
                let extra_txt = if extras.is_empty() {
                    String::new()
                } else {
                    format!(" + {}", extras.join(", "))
                };
                let msg = match lang {
                    Lang::En => format!("🎁 Claimed **{cnt} tier(s)** → **+{} Coins**{extra_txt}!", format_coins(coins)),
                    Lang::Id => format!("🎁 Mengklaim **{cnt} tier** → **+{} Coins**{extra_txt}!", format_coins(coins)),
                };
                v2_response(ecosystem_views::render_battlepass_v2(&bp, Some(&msg), lang))
            }
            _ => return Err(VexoraError::Validation(tr(lang, "Invalid Battle Pass subcommand.", "Subcommand Battle Pass tidak valid.").into())),
        },

        "market" => match sub {
            "browse" => {
                let cat = sub_str(opts, "category");
                let search = sub_str(opts, "search");
                let listings = MarketplaceService::browse(db, cat, search).await?;
                let hist = MarketplaceService::market_history(db, None).await?;
                v2_response(ecosystem_views::render_marketplace_v2(&listings, &hist, player, None, lang))
            }
            "sell" => {
                let cat = sub_str(opts, "category").unwrap_or("item");
                let item = sub_str(opts, "item").unwrap_or("");
                let price = sub_int(opts, "price").unwrap_or(100);
                let l = MarketplaceService::create_listing(db, actor_id, cat, item, price).await?;
                let listings = MarketplaceService::browse(db, None, None).await?;
                let hist = MarketplaceService::market_history(db, None).await?;
                let msg = match lang {
                    Lang::En => format!("🏷️ Listed **#{} {}** for **{}🪙**!", l.id, l.title, format_coins(l.price)),
                    Lang::Id => format!("🏷️ Listing **#{} {}** seharga **{}🪙** berhasil dipasang!", l.id, l.title, format_coins(l.price)),
                };
                v2_response(ecosystem_views::render_marketplace_v2(&listings, &hist, player, Some(&msg), lang))
            }
            "buy" => {
                let lid = sub_int(opts, "listing_id").unwrap_or(0);
                let mtx = MarketplaceService::buy_listing(db, actor_id, lid).await?;
                let updated = db.get_player(actor_id).await?;
                let listings = MarketplaceService::browse(db, None, None).await?;
                let hist = MarketplaceService::market_history(db, None).await?;
                let msg = match lang {
                    Lang::En => format!("🛒 Purchase complete! Bought `{}` for **{}🪙**.", mtx.item_key, format_coins(mtx.price)),
                    Lang::Id => format!("🛒 Pembelian sukses! `{}` dibeli seharga **{}🪙**.", mtx.item_key, format_coins(mtx.price)),
                };
                v2_response(ecosystem_views::render_marketplace_v2(&listings, &hist, &updated, Some(&msg), lang))
            }
            "listings" => {
                let listings = MarketplaceService::user_listings(db, actor_id).await?;
                let hist = MarketplaceService::market_history(db, Some(actor_id)).await?;
                v2_response(ecosystem_views::render_marketplace_v2(
                    &listings,
                    &hist,
                    player,
                    Some(tr(lang, "📦 Showing your active listings:", "📦 Menampilkan daftar listing milikmu:")),
                    lang,
                ))
            }
            "history" => {
                let listings = MarketplaceService::browse(db, None, None).await?;
                let hist = MarketplaceService::market_history(db, Some(actor_id)).await?;
                v2_response(ecosystem_views::render_marketplace_v2(&listings, &hist, player, None, lang))
            }
            _ => return Err(VexoraError::Validation(tr(lang, "Invalid Market subcommand.", "Subcommand Market tidak valid.").into())),
        },

        "quest" => match sub {
            "daily" | "weekly" | "progress" => {
                let filter = match sub {
                    "daily" => "daily",
                    "weekly" => "weekly",
                    _ => "all",
                };
                let qs = QuestService::ensure_user_quests(db, actor_id).await?;
                v2_response(ecosystem_views::render_quests_v2(&qs, filter, None, lang))
            }
            "claim" => {
                let (cnt, coins, xp, bp) = QuestService::claim_all_completed(db, actor_id).await?;
                let qs = QuestService::ensure_user_quests(db, actor_id).await?;
                let msg = match lang {
                    Lang::En => format!("🎁 Claimed **{cnt} Quest(s)** → **+{}🪙**, **+{xp} XP**, **+{bp} BP EXP**!", format_coins(coins)),
                    Lang::Id => format!("🎁 Berhasil klaim **{cnt} Quest** → **+{}🪙**, **+{xp} XP**, **+{bp} BP EXP**!", format_coins(coins)),
                };
                v2_response(ecosystem_views::render_quests_v2(&qs, "all", Some(&msg), lang))
            }
            _ => return Err(VexoraError::Validation(tr(lang, "Invalid Quest subcommand.", "Subcommand Quest tidak valid.").into())),
        },

        "event" => match sub {
            "info" | "shop" | "leaderboard" => {
                let ev = EventService::get_active_event(db).await?;
                let (part, lb) = if let Some(e) = &ev {
                    (
                        Some(EventService::get_or_join_participant(db, e.id, actor_id).await?),
                        EventService::leaderboard(db, e.id).await?,
                    )
                } else {
                    (None, vec![])
                };
                v2_response(ecosystem_views::render_event_v2(ev.as_ref(), part.as_ref(), &lb, None, lang))
            }
            "missions" => {
                let (ev, dmg, tokens, coins) = EventService::attack_event_boss(db, actor_id).await?;
                let part = EventService::get_or_join_participant(db, ev.id, actor_id).await?;
                let lb = EventService::leaderboard(db, ev.id).await?;
                let msg = match lang {
                    Lang::En => format!("⚔️ Attacked **{}** for **{} DMG**! (+{tokens} {}, +{coins}🪙)", ev.boss_name, dmg, ev.currency_name),
                    Lang::Id => format!("⚔️ Serangan ke **{}** menghasilkan **{} DMG**! (+{tokens} {}, +{coins}🪙)", ev.boss_name, dmg, ev.currency_name),
                };
                v2_response(ecosystem_views::render_event_v2(Some(&ev), Some(&part), &lb, Some(&msg), lang))
            }
            _ => return Err(VexoraError::Validation(tr(lang, "Invalid Event subcommand.", "Subcommand Event tidak valid.").into())),
        },

        "achievement" => match sub {
            "list" => {
                let _ = LevelingService::evaluate_achievements(db, actor_id).await?;
                let st = LevelingService::get_achievement_statuses(db, actor_id).await?;
                v2_response(views::render_achievements_v2(&st, 0, None, lang))
            }
            "claim" => {
                let (cnt, coins, xp, lvl) = LevelingService::claim_all_achievements(db, actor_id).await?;
                let st = LevelingService::get_achievement_statuses(db, actor_id).await?;
                let banner = if cnt > 0 {
                    crate::commands::format_claim_banner(cnt, coins, xp, lvl, lang)
                } else {
                    tr(lang, "No achievement rewards ready to claim yet.", "Belum ada hadiah achievement yang siap diklaim.").into()
                };
                v2_response(views::render_achievements_v2(&st, 0, Some(&banner), lang))
            }
            _ => return Err(VexoraError::Validation(tr(lang, "Invalid Achievement subcommand.", "Subcommand Achievement tidak valid.").into())),
        },

        "prestige" => match sub {
            "profile" | "leaderboard" => {
                let hist: Vec<crate::models::PrestigeHistory> = sqlx::query_as(
                    "SELECT * FROM prestige_history WHERE user_id = ? ORDER BY prestige_level DESC",
                )
                .bind(actor_id)
                .fetch_all(&db.pool)
                .await?;
                let lb = PrestigeService::leaderboard(db).await?;
                v2_response(ecosystem_views::render_prestige_v2(player, &hist, &lb, None, lang))
            }
            _ => return Err(VexoraError::Validation(tr(lang, "Invalid Prestige subcommand.", "Subcommand Prestige tidak valid.").into())),
        },

        "premium" => match sub {
            "tiers" => {
                let active = PremiumService::active_tier_for(
                    db,
                    current_guild_id.as_deref(),
                    Some(actor_id),
                )
                .await;
                v2_response(ecosystem_views::render_premium_tiers_v2(active.as_ref(), lang))
            }
            "status" => {
                let active = PremiumService::active_tier_for(
                    db,
                    current_guild_id.as_deref(),
                    Some(actor_id),
                )
                .await;
                let ent = PremiumService::active_entitlement_for(
                    db,
                    current_guild_id.as_deref(),
                    Some(actor_id),
                )
                .await?;
                let purchases = if let Some(gid) = current_guild_id.as_deref() {
                    PremiumService::list_server_purchases(db, gid, 5).await?
                } else {
                    PremiumService::list_user_purchases(db, actor_id, 5).await?
                };
                v2_response(ecosystem_views::render_premium_status_v2(
                    active.as_ref(),
                    ent.as_ref(),
                    &purchases,
                    lang,
                ))
            }
            "invoices" => {
                let purchases = if let Some(gid) = current_guild_id.as_deref() {
                    PremiumService::list_server_purchases(db, gid, 10).await?
                } else {
                    PremiumService::list_user_purchases(db, actor_id, 10).await?
                };
                let active = PremiumService::active_tier_for(
                    db,
                    current_guild_id.as_deref(),
                    Some(actor_id),
                )
                .await;
                let ent = PremiumService::active_entitlement_for(
                    db,
                    current_guild_id.as_deref(),
                    Some(actor_id),
                )
                .await?;
                v2_response(ecosystem_views::render_premium_status_v2(
                    active.as_ref(),
                    ent.as_ref(),
                    &purchases,
                    lang,
                ))
            }
            "buy" => {
                let target_guild = sub_str(opts, "server_id")
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(ToString::to_string)
                    .or_else(|| current_guild_id.clone())
                    .ok_or_else(|| {
                        VexoraError::Validation(
                            tr(
                                lang,
                                "Run `/premium buy` inside a Discord server or provide `server_id`.",
                                "Jalankan `/premium buy` di dalam server Discord atau isi `server_id` target.",
                            )
                            .into(),
                        )
                    })?;
                if !target_guild.chars().all(|c| c.is_ascii_digit()) {
                    return Err(VexoraError::Validation(
                        tr(lang, "Invalid Discord Server ID.", "ID Server Discord tidak valid.").into(),
                    ));
                }
                let tier_raw = sub_str(opts, "tier").unwrap_or("");
                let tier = PremiumTier::from_str(tier_raw)
                    .ok_or_else(|| VexoraError::Validation(tr(lang, "Invalid premium rank.", "Rank premium tidak valid.").into()))?;
                let method = sub_str(opts, "method").unwrap_or("qris");
                let purchase = PremiumService::create_purchase_for_server(
                    db,
                    actor_id,
                    Some(&target_guild),
                    tier,
                    method,
                )
                .await?;
                let http_notify = Arc::clone(&ctx.http);
                let purchase_notify = purchase.clone();
                tokio::spawn(async move {
                    crate::notifications::notify_premium_qris_channel(http_notify, purchase_notify, None)
                        .await;
                });
                let ch_url =
                    crate::premium::proof_channel_url(ctx.proof_channel_guild_id.as_deref());
                let purchases = PremiumService::list_server_purchases(db, &target_guild, 5).await?;
                let ent = PremiumService::active_entitlement_for(db, Some(&target_guild), None).await?;
                let active = PremiumService::active_tier_for(db, Some(&target_guild), None).await;
                let mut comps = ecosystem_views::render_premium_status_v2(
                    active.as_ref(),
                    ent.as_ref(),
                    &purchases,
                    lang,
                );
                comps.extend(ecosystem_views::render_premium_buy_v2(
                    &purchase,
                    tier.label(),
                    &ch_url,
                    lang,
                ));
                let att = if purchase.payment_method.eq_ignore_ascii_case("paypal") {
                    views::support_paypal_attachment()
                } else {
                    views::support_qris_attachment()
                };
                v2_response_with_attachments(comps, vec![att])
            }
            "grant" => {
                if !ctx.is_admin(actor_id) {
                    return Err(VexoraError::Validation(
                        tr(
                            lang,
                            "Only bot admins (`ADMIN_USER_IDS`) can grant Server Premium.",
                            "Hanya admin bot (`ADMIN_USER_IDS`) yang dapat menambahkan rank Server Premium.",
                        )
                        .into(),
                    ));
                }
                let target_guild = sub_str(opts, "server_id")
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(ToString::to_string)
                    .or_else(|| current_guild_id.clone())
                    .ok_or_else(|| {
                        VexoraError::Validation(
                            tr(
                                lang,
                                "Run `/premium grant` inside a Discord server or provide `server_id`.",
                                "Jalankan `/premium grant` di dalam server Discord atau isi `server_id` target.",
                            )
                            .into(),
                        )
                    })?;
                if !target_guild.chars().all(|c| c.is_ascii_digit()) {
                    return Err(VexoraError::Validation(
                        tr(lang, "Invalid Discord Server ID.", "ID Server Discord tidak valid.").into(),
                    ));
                }
                let tier_raw = sub_str(opts, "tier").unwrap_or("");
                let tier = PremiumTier::from_str(tier_raw).ok_or_else(|| {
                    VexoraError::Validation(tr(lang, "Invalid premium rank.", "Rank premium tidak valid.").into())
                })?;
                let custom_days = sub_int(opts, "days").map(|d| d.clamp(1, 36500));
                let (duration_secs, dur_en, dur_id) = match custom_days {
                    Some(d) => (d * 86_400, format!("{d} days"), format!("{d} hari")),
                    None if tier.is_permanent() => (
                        crate::premium::PREMIUM_PERMANENT_SECS,
                        "Permanent".into(),
                        "Permanent".into(),
                    ),
                    None => (
                        crate::premium::PREMIUM_PERIOD_SECS,
                        "30 days".into(),
                        "30 hari".into(),
                    ),
                };
                let ent = PremiumService::grant_tier_for_server(
                    db,
                    actor_id,
                    Some(&target_guild),
                    tier,
                    "admin_grant",
                    duration_secs,
                )
                .await?;
                let _ = db
                    .record_audit(
                        actor_id,
                        "admin:premium",
                        "grant_server_tier",
                        Some(&format!(
                            "guild={target_guild} tier={} secs={duration_secs}",
                            tier.as_str()
                        )),
                    )
                    .await;
                let msg = match lang {
                    Lang::En => format!(
                        "👑 **Server Premium Granted!**\n• **Server ID:** `{target_guild}` (active for **all members** in this server)\n• **Tier:** **{}**\n• **Duration:** **{dur_en}**{}",
                        tier.label(),
                        if crate::premium::is_permanent_entitlement(&ent) {
                            String::new()
                        } else {
                            format!("\n• **Expires:** <t:{}:R>", ent.expires_at)
                        }
                    ),
                    Lang::Id => format!(
                        "👑 **Rank Premium Server Berhasil Diaktifkan!**\n• **Server ID:** `{target_guild}` (berlaku untuk **seluruh member** di server ini)\n• **Paket:** **{}**\n• **Durasi:** **{dur_id}**{}",
                        tier.label(),
                        if crate::premium::is_permanent_entitlement(&ent) {
                            String::new()
                        } else {
                            format!("\n• **Berlaku sampai:** <t:{}:R>", ent.expires_at)
                        }
                    ),
                };
                v2_response(vec![v2_container(COLOR_SUCCESS, vec![v2_text(msg)])])
            }
            "approve" => {
                if !ctx.is_admin(actor_id) {
                    return Err(VexoraError::Validation(
                        tr(
                            lang,
                            "Only bot admins (`ADMIN_USER_IDS`) can approve Premium invoices.",
                            "Hanya admin bot (`ADMIN_USER_IDS`) yang dapat menyetujui invoice Premium.",
                        )
                        .into(),
                    ));
                }
                let invoice_id = sub_int(opts, "invoice_id").ok_or_else(|| {
                    VexoraError::Validation(tr(lang, "Invoice ID is required.", "Nomor invoice wajib diisi.").into())
                })?;
                let purchase = PremiumService::approve_purchase(db, invoice_id, actor_id).await?;
                let _ = db
                    .record_audit(
                        actor_id,
                        "admin:premium",
                        "approve_purchase",
                        Some(&format!("id={invoice_id} tier={}", purchase.tier)),
                    )
                    .await;
                let http_dm = Arc::clone(&ctx.http);
                let p_dm = purchase.clone();
                tokio::spawn(async move {
                    crate::notifications::notify_premium_decision(http_dm, p_dm).await;
                });
                let is_perm = PremiumTier::from_str(&purchase.tier).is_some_and(|t| t.is_permanent());
                let dur_en = if is_perm { "Permanent" } else { "30 days" };
                let dur_id = if is_perm { "Permanent" } else { "30 hari" };
                let msg = match lang {
                    Lang::En => format!(
                        "✅ **Invoice #{} approved!** <@{}> now has **{}** Premium (**{dur_en}**).",
                        purchase.id, purchase.user_id, purchase.tier
                    ),
                    Lang::Id => format!(
                        "✅ **Invoice #{} disetujui!** <@{}> sekarang aktif **{}** Premium (**{dur_id}**).",
                        purchase.id, purchase.user_id, purchase.tier
                    ),
                };
                v2_response(vec![v2_container(COLOR_SUCCESS, vec![v2_text(msg)])])
            }
            "reject" => {
                if !ctx.is_admin(actor_id) {
                    return Err(VexoraError::Validation(
                        tr(
                            lang,
                            "Only bot admins (`ADMIN_USER_IDS`) can reject Premium invoices.",
                            "Hanya admin bot (`ADMIN_USER_IDS`) yang dapat menolak invoice Premium.",
                        )
                        .into(),
                    ));
                }
                let invoice_id = sub_int(opts, "invoice_id").ok_or_else(|| {
                    VexoraError::Validation(tr(lang, "Invoice ID is required.", "Nomor invoice wajib diisi.").into())
                })?;
                let note = sub_str(opts, "note");
                let purchase = PremiumService::reject_purchase(db, invoice_id, actor_id, note).await?;
                let _ = db
                    .record_audit(
                        actor_id,
                        "admin:premium",
                        "reject_purchase",
                        Some(&format!("id={invoice_id}")),
                    )
                    .await;
                let http_dm = Arc::clone(&ctx.http);
                let p_dm = purchase.clone();
                tokio::spawn(async move {
                    crate::notifications::notify_premium_decision(http_dm, p_dm).await;
                });
                let msg = match lang {
                    Lang::En => format!("❌ **Invoice #{} rejected.**", purchase.id),
                    Lang::Id => format!("❌ **Invoice #{} ditolak.**", purchase.id),
                };
                v2_response(vec![v2_container(COLOR_PURPLE, vec![v2_text(msg)])])
            }
            "pending" => {
                if !ctx.is_admin(actor_id) {
                    return Err(VexoraError::Validation(
                        tr(
                            lang,
                            "Only bot admins (`ADMIN_USER_IDS`) can view pending invoices.",
                            "Hanya admin bot (`ADMIN_USER_IDS`) yang dapat melihat antrean invoice QRIS.",
                        )
                        .into(),
                    ));
                }
                let pending = PremiumService::list_pending_purchases(db).await?;
                v2_response(ecosystem_views::render_premium_pending_v2(&pending, lang))
            }
            _ => {
                let active = PremiumService::active_tier(db, actor_id).await;
                v2_response(ecosystem_views::render_premium_tiers_v2(active.as_ref(), lang))
            }
        },

        "vote" => {
            let active = PremiumService::active_tier(db, actor_id).await;
            let ent = PremiumService::active_entitlement(db, actor_id).await?;
            let notice = ent.as_ref().map(|e| {
                let secs = (e.expires_at - crate::utils::now_unix()).max(0);
                let dur = crate::utils::format_duration_lang(secs, lang);
                match lang {
                    Lang::En => format!("⏳ Active for another **{dur}** (`{}`)", e.source),
                    Lang::Id => format!("⏳ Aktif selama **{dur}** lagi (`{}`)", e.source),
                }
            });
            v2_response(ecosystem_views::render_vote_v2(
                active.as_ref(),
                notice.as_deref(),
                lang,
            ))
        },

        _ => return Ok(None),
    };

    Ok(Some(resp))
}
