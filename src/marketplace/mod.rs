use crate::database::Database;
use crate::models::{MarketListing, MarketTransaction, VexoraError, VexoraResult};
use crate::utils::now_unix;

pub struct MarketplaceService;

impl MarketplaceService {
    pub const DEFAULT_TAX_BPS: i64 = 500; // 5% market tax
    pub const LISTING_TTL_SECS: i64 = 7 * 86_400;

    /// Browses active non-expired marketplace listings with optional category & query filters.
    pub async fn browse(
        db: &Database,
        category: Option<&str>,
        query: Option<&str>,
    ) -> VexoraResult<Vec<MarketListing>> {
        let now = now_unix();
        // Expire stale listings safely
        let _ = sqlx::query(
            "UPDATE marketplace_listings SET status = 'expired' WHERE status = 'active' AND expires_at <= ?",
        )
        .bind(now)
        .execute(&db.pool)
        .await;

        let rows = sqlx::query_as::<_, MarketListing>(
            "SELECT * FROM marketplace_listings WHERE status = 'active' AND expires_at > ? ORDER BY created_at DESC LIMIT 50",
        )
        .bind(now)
        .fetch_all(&db.pool)
        .await?;

        let filtered = rows
            .into_iter()
            .filter(|l| {
                category
                    .filter(|c| *c != "all" && !c.is_empty())
                    .is_none_or(|c| l.item_category.eq_ignore_ascii_case(c))
            })
            .filter(|l| {
                query
                    .filter(|q| !q.trim().is_empty())
                    .is_none_or(|q| {
                        l.title
                            .to_ascii_lowercase()
                            .contains(&q.trim().to_ascii_lowercase())
                    })
            })
            .collect();
        Ok(filtered)
    }

    pub async fn user_listings(db: &Database, user_id: &str) -> VexoraResult<Vec<MarketListing>> {
        let rows = sqlx::query_as::<_, MarketListing>(
            "SELECT * FROM marketplace_listings WHERE seller_id = ? ORDER BY created_at DESC LIMIT 25",
        )
        .bind(user_id)
        .fetch_all(&db.pool)
        .await?;
        Ok(rows)
    }

    pub async fn market_history(db: &Database, user_id: Option<&str>) -> VexoraResult<Vec<MarketTransaction>> {
        let rows = if let Some(uid) = user_id {
            sqlx::query_as::<_, MarketTransaction>(
                "SELECT * FROM marketplace_transactions WHERE seller_id = ? OR buyer_id = ? ORDER BY created_at DESC LIMIT 25",
            )
            .bind(uid)
            .bind(uid)
            .fetch_all(&db.pool)
            .await?
        } else {
            sqlx::query_as::<_, MarketTransaction>(
                "SELECT * FROM marketplace_transactions ORDER BY created_at DESC LIMIT 25",
            )
            .fetch_all(&db.pool)
            .await?
        };
        Ok(rows)
    }

    /// Creates a listing atomically, locking/deducting the item so it cannot be double-listed or sold twice.
    pub async fn create_listing(
        db: &Database,
        seller_id: &str,
        category: &str, // "equipment" | "pet" | "card" | "item"
        ref_or_key: &str,
        price: i64,
    ) -> VexoraResult<MarketListing> {
        if price < 10 || price > 10_000_000 {
            return Err(VexoraError::Validation(
                "Harga listing harus antara 10 hingga 10,000,000 Coins.".into(),
            ));
        }

        let now = now_unix();
        let mut tx = db.pool.begin().await?;

        let (item_category, ref_id, item_key, title, rarity) = match category {
            "weapon" | "armor" | "accessory" | "equipment" => {
                let eq_id: i64 = ref_or_key
                    .trim()
                    .parse()
                    .map_err(|_| VexoraError::Validation("Masukkan ID equipment yang valid.".into()))?;
                let eq = sqlx::query_as::<_, crate::models::RpgEquipment>(
                    "SELECT * FROM rpg_equipment WHERE id = ? AND user_id = ? AND listed_market = 0",
                )
                .bind(eq_id)
                .bind(seller_id)
                .fetch_optional(&mut *tx)
                .await?
                .ok_or_else(|| VexoraError::NotFound("Equipment tidak ditemukan atau sudah terdaftar.".into()))?;

                sqlx::query("UPDATE rpg_equipment SET listed_market = 1, equipped = 0 WHERE id = ?")
                    .bind(eq.id)
                    .execute(&mut *tx)
                    .await?;
                (eq.slot, Some(eq.id), eq.item_key, eq.name, eq.rarity)
            }
            "pet" => {
                let pet_id: i64 = ref_or_key
                    .trim()
                    .parse()
                    .map_err(|_| VexoraError::Validation("Masukkan ID Pet yang valid.".into()))?;
                let pet = sqlx::query_as::<_, crate::models::UserPet>(
                    "SELECT * FROM user_pets WHERE id = ? AND user_id = ? AND listed_market = 0",
                )
                .bind(pet_id)
                .bind(seller_id)
                .fetch_optional(&mut *tx)
                .await?
                .ok_or_else(|| VexoraError::NotFound("Pet tidak ditemukan atau sudah di Marketplace.".into()))?;

                sqlx::query("UPDATE user_pets SET listed_market = 1, is_active = 0 WHERE id = ?")
                    .bind(pet.id)
                    .execute(&mut *tx)
                    .await?;
                (
                    "pet".to_string(),
                    Some(pet.id),
                    pet.species_id,
                    format!("{} (Lv.{})", pet.nickname, pet.level),
                    pet.rarity,
                )
            }
            "card" => {
                let card = sqlx::query_as::<_, crate::models::UserCard>(
                    "SELECT * FROM user_cards WHERE user_id = ? AND card_id = ? AND copies >= 1",
                )
                .bind(seller_id)
                .bind(ref_or_key.trim())
                .fetch_optional(&mut *tx)
                .await?
                .ok_or_else(|| VexoraError::NotFound("Kartu tidak ditemukan di koleksimu.".into()))?;

                sqlx::query(
                    "UPDATE user_cards SET copies = copies - 1 WHERE id = ? AND copies >= 1",
                )
                .bind(card.id)
                .execute(&mut *tx)
                .await?;
                (
                    "card".to_string(),
                    Some(card.id),
                    card.card_id,
                    card.name,
                    card.rarity,
                )
            }
            _ => {
                let shop_item = crate::models::find_shop_item(ref_or_key.trim())
                    .ok_or_else(|| VexoraError::NotFound("Item shop tidak ditemukan.".into()))?;
                let res = sqlx::query(
                    "UPDATE inventory SET quantity = quantity - 1 WHERE user_id = ? AND item_id = ? AND quantity >= 1",
                )
                .bind(seller_id)
                .bind(shop_item.id)
                .execute(&mut *tx)
                .await?;
                if res.rows_affected() == 0 {
                    return Err(VexoraError::Validation("Kamu tidak memiliki item ini di Inventory.".into()));
                }
                (
                    "cosmetic".to_string(),
                    None,
                    shop_item.id.to_string(),
                    shop_item.name.to_string(),
                    "Rare".to_string(),
                )
            }
        };

        let res = sqlx::query(
            r#"
            INSERT INTO marketplace_listings (
                seller_id, item_category, ref_id, item_key, title, rarity, quantity, price, tax_bps, status, expires_at, created_at
            ) VALUES (?, ?, ?, ?, ?, ?, 1, ?, ?, 'active', ?, ?)
            "#,
        )
        .bind(seller_id)
        .bind(item_category)
        .bind(ref_id)
        .bind(item_key)
        .bind(title)
        .bind(rarity)
        .bind(price)
        .bind(Self::DEFAULT_TAX_BPS)
        .bind(now + Self::LISTING_TTL_SECS)
        .bind(now)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        let listing = sqlx::query_as::<_, MarketListing>(
            "SELECT * FROM marketplace_listings WHERE id = ?",
        )
        .bind(res.last_insert_rowid())
        .fetch_one(&db.pool)
        .await?;
        Ok(listing)
    }

    /// Atomically purchases a listing, preventing concurrent double-purchase and double-spending!
    pub async fn buy_listing(
        db: &Database,
        buyer_id: &str,
        listing_id: i64,
    ) -> VexoraResult<MarketTransaction> {
        let now = now_unix();
        let mut tx = db.pool.begin().await?;

        let listing = sqlx::query_as::<_, MarketListing>(
            "SELECT * FROM marketplace_listings WHERE id = ?",
        )
        .bind(listing_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| VexoraError::NotFound(format!("Listing #{listing_id} tidak ditemukan.")))?;

        if listing.status != "active" || listing.expires_at <= now {
            return Err(VexoraError::Validation(
                "Listing ini sudah terjual, dibatalkan, atau kedaluwarsa.".into(),
            ));
        }
        if listing.seller_id == buyer_id {
            return Err(VexoraError::Validation(
                "Tidak bisa membeli listing milikmu sendiri! Gunakan Cancel jika ingin menarik item.".into(),
            ));
        }

        // Atomic status lock (`WHERE status = 'active'`) stops two concurrent buyers!
        let lock_res = sqlx::query(
            "UPDATE marketplace_listings SET status = 'sold', buyer_id = ?, sold_at = ? WHERE id = ? AND status = 'active'",
        )
        .bind(buyer_id)
        .bind(now)
        .bind(listing_id)
        .execute(&mut *tx)
        .await?;
        if lock_res.rows_affected() == 0 {
            return Err(VexoraError::Validation(
                "Item baru saja dibeli oleh pemain lain!".into(),
            ));
        }

        // Atomic buyer wallet deduction
        let pay_res = sqlx::query(
            "UPDATE players SET wallet = wallet - ?, updated_at = ? WHERE user_id = ? AND wallet >= ?",
        )
        .bind(listing.price)
        .bind(now)
        .bind(buyer_id)
        .bind(listing.price)
        .execute(&mut *tx)
        .await?;
        if pay_res.rows_affected() == 0 {
            let buyer = sqlx::query_as::<_, crate::models::Player>(
                "SELECT * FROM players WHERE user_id = ?",
            )
            .bind(buyer_id)
            .fetch_one(&mut *tx)
            .await?;
            return Err(VexoraError::InsufficientFunds {
                needed: listing.price,
                available: buyer.wallet,
            });
        }

        let tax_paid = (listing.price * listing.tax_bps) / 10_000;
        let seller_net = (listing.price - tax_paid).max(0);

        sqlx::query(
            "UPDATE players SET wallet = wallet + ?, total_earned = total_earned + ?, updated_at = ? WHERE user_id = ?",
        )
        .bind(seller_net)
        .bind(seller_net)
        .bind(now)
        .bind(&listing.seller_id)
        .execute(&mut *tx)
        .await?;

        // Transfer asset ownership to buyer
        match listing.item_category.as_str() {
            "pet" => {
                if let Some(pid) = listing.ref_id {
                    sqlx::query(
                        "UPDATE user_pets SET user_id = ?, listed_market = 0, is_active = 0 WHERE id = ?",
                    )
                    .bind(buyer_id)
                    .bind(pid)
                    .execute(&mut *tx)
                    .await?;
                }
            }
            "card" => {
                if let Some(def) = crate::cards::CARD_CATALOG
                    .iter()
                    .find(|c| c.id == listing.item_key)
                {
                    sqlx::query(
                        r#"
                        INSERT INTO user_cards (
                            user_id, card_id, series, name, rarity, attack, defense, ability, level, copies, acquired_at
                        ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, 1, 1, ?)
                        ON CONFLICT(user_id, card_id) DO UPDATE SET copies = user_cards.copies + 1
                        "#,
                    )
                    .bind(buyer_id)
                    .bind(def.id)
                    .bind(def.series)
                    .bind(def.name)
                    .bind(def.rarity.as_str())
                    .bind(def.attack)
                    .bind(def.defense)
                    .bind(def.ability)
                    .bind(now)
                    .execute(&mut *tx)
                    .await?;
                }
            }
            "weapon" | "armor" | "helmet" | "boots" | "accessory" | "equipment" => {
                if let Some(eq_id) = listing.ref_id {
                    sqlx::query(
                        "UPDATE rpg_equipment SET user_id = ?, listed_market = 0, equipped = 0 WHERE id = ?",
                    )
                    .bind(buyer_id)
                    .bind(eq_id)
                    .execute(&mut *tx)
                    .await?;
                }
            }
            _ => {
                sqlx::query(
                    "INSERT INTO inventory (user_id, item_id, quantity, acquired_at) VALUES (?, ?, 1, ?) ON CONFLICT(user_id, item_id) DO UPDATE SET quantity = quantity + 1",
                )
                .bind(buyer_id)
                .bind(&listing.item_key)
                .bind(now)
                .execute(&mut *tx)
                .await?;
            }
        }

        let tx_res = sqlx::query(
            "INSERT INTO marketplace_transactions (listing_id, seller_id, buyer_id, item_key, item_category, price, tax_paid, created_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(listing.id)
        .bind(&listing.seller_id)
        .bind(buyer_id)
        .bind(&listing.item_key)
        .bind(&listing.item_category)
        .bind(listing.price)
        .bind(tax_paid)
        .bind(now)
        .execute(&mut *tx)
        .await?;

        Database::log_tx(&mut *tx, buyer_id, "market_buy", -listing.price, Some(&listing.title)).await?;
        Database::log_tx(&mut *tx, &listing.seller_id, "market_sell", seller_net, Some(&listing.title)).await?;
        tx.commit().await?;

        let mtx = sqlx::query_as::<_, MarketTransaction>(
            "SELECT * FROM marketplace_transactions WHERE id = ?",
        )
        .bind(tx_res.last_insert_rowid())
        .fetch_one(&db.pool)
        .await?;
        Ok(mtx)
    }

    pub async fn cancel_listing(
        db: &Database,
        seller_id: &str,
        listing_id: i64,
    ) -> VexoraResult<()> {
        let now = now_unix();
        let mut tx = db.pool.begin().await?;
        let listing = sqlx::query_as::<_, MarketListing>(
            "SELECT * FROM marketplace_listings WHERE id = ? AND seller_id = ?",
        )
        .bind(listing_id)
        .bind(seller_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| VexoraError::NotFound("Listing tidak ditemukan.".into()))?;

        let res = sqlx::query(
            "UPDATE marketplace_listings SET status = 'cancelled' WHERE id = ? AND status = 'active'",
        )
        .bind(listing_id)
        .execute(&mut *tx)
        .await?;
        if res.rows_affected() == 0 {
            return Err(VexoraError::Validation("Listing tidak aktif.".into()));
        }

        match listing.item_category.as_str() {
            "pet" => {
                if let Some(pid) = listing.ref_id {
                    sqlx::query("UPDATE user_pets SET listed_market = 0 WHERE id = ?")
                        .bind(pid)
                        .execute(&mut *tx)
                        .await?;
                }
            }
            "card" => {
                sqlx::query("UPDATE user_cards SET copies = copies + 1 WHERE user_id = ? AND card_id = ?")
                    .bind(seller_id)
                    .bind(&listing.item_key)
                    .execute(&mut *tx)
                    .await?;
            }
            "weapon" | "armor" | "helmet" | "boots" | "accessory" | "equipment" => {
                if let Some(eq_id) = listing.ref_id {
                    sqlx::query("UPDATE rpg_equipment SET listed_market = 0 WHERE id = ?")
                        .bind(eq_id)
                        .execute(&mut *tx)
                        .await?;
                }
            }
            _ => {
                sqlx::query(
                    "INSERT INTO inventory (user_id, item_id, quantity, acquired_at) VALUES (?, ?, 1, ?) ON CONFLICT(user_id, item_id) DO UPDATE SET quantity = quantity + 1",
                )
                .bind(seller_id)
                .bind(&listing.item_key)
                .bind(now)
                .execute(&mut *tx)
                .await?;
            }
        }
        tx.commit().await?;
        Ok(())
    }
}
