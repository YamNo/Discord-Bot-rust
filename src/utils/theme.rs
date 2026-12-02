use crate::models::{GameId, GameOutcome, GameRewardSummary};
use crate::utils::format_coins;
use twilight_model::{
    channel::message::{
        EmojiReactionType, Embed, MessageFlags,
        component::{
            Button, ButtonStyle, Component, MediaGallery, MediaGalleryItem, SelectMenuOption,
            SelectMenuType, SeparatorSpacingSize, TextInput, TextInputStyle, UnfurledMediaItem,
        },
    },
    http::{attachment::Attachment, interaction::InteractionResponse},
};
use twilight_util::builder::{
    embed::{EmbedBuilder, EmbedFooterBuilder},
    interaction_response::{ChannelMessageBuilder, ModalBuilder, UpdateMessageBuilder},
    message::{
        ActionRowBuilder, ButtonBuilder, ContainerBuilder, LabelBuilder, SectionBuilder,
        SelectMenuBuilder, SelectMenuOptionBuilder, SeparatorBuilder, TextDisplayBuilder,
        ThumbnailBuilder,
    },
};

/// Vexora Dark-Mode Color Palette (Blue & Purple primary accents).
pub const COLOR_BLUE: u32 = 0x5865F2;
pub const COLOR_PURPLE: u32 = 0x8B5CF6;
pub const COLOR_CYAN: u32 = 0x06B6D4;
pub const COLOR_SUCCESS: u32 = 0x22C55E;
pub const COLOR_DANGER: u32 = 0xEF4444;
pub const COLOR_GOLD: u32 = 0xF59E0B;

pub fn unicode_emoji(emoji: &str) -> EmojiReactionType {
    EmojiReactionType::Unicode {
        name: emoji.to_string(),
    }
}

pub fn v2_text(content: impl Into<String>) -> Component {
    Component::TextDisplay(TextDisplayBuilder::new(content).build())
}

pub fn v2_divider() -> Component {
    Component::Separator(
        SeparatorBuilder::new()
            .divider(true)
            .spacing(SeparatorSpacingSize::Small)
            .build(),
    )
}

pub fn v2_spacer() -> Component {
    Component::Separator(
        SeparatorBuilder::new()
            .divider(false)
            .spacing(SeparatorSpacingSize::Small)
            .build(),
    )
}

pub fn v2_btn(
    custom_id: impl Into<String>,
    label: impl Into<String>,
    style: ButtonStyle,
    disabled: bool,
) -> Component {
    Component::Button(
        ButtonBuilder::new(style)
            .custom_id(custom_id)
            .label(label)
            .disabled(disabled)
            .build(),
    )
}

pub fn v2_link_btn(
    url: impl Into<String>,
    label: impl Into<String>,
    emoji: Option<&str>,
) -> Component {
    let mut b = ButtonBuilder::new(ButtonStyle::Link)
        .url(url)
        .label(label);
    if let Some(e) = emoji {
        b = b.emoji(unicode_emoji(e));
    }
    Component::Button(b.build())
}

pub fn v2_media_gallery(items: Vec<(&str, Option<&str>)>) -> Component {
    Component::MediaGallery(MediaGallery {
        id: None,
        items: items
            .into_iter()
            .map(|(url, desc)| MediaGalleryItem {
                description: desc.map(ToString::to_string),
                media: UnfurledMediaItem {
                    content_type: None,
                    height: None,
                    proxy_url: None,
                    url: url.to_string(),
                    width: None,
                },
                spoiler: Some(false),
            })
            .collect(),
    })
}

pub fn v2_btn_emoji(
    custom_id: impl Into<String>,
    label: Option<&str>,
    emoji: &str,
    style: ButtonStyle,
    disabled: bool,
) -> Component {
    let mut b = ButtonBuilder::new(style)
        .custom_id(custom_id)
        .emoji(unicode_emoji(emoji))
        .disabled(disabled);
    if let Some(l) = label {
        b = b.label(l);
    }
    Component::Button(b.build())
}

pub fn v2_raw_btn(
    custom_id: impl Into<String>,
    label: Option<&str>,
    emoji: Option<&str>,
    style: ButtonStyle,
    disabled: bool,
) -> Button {
    let mut b = ButtonBuilder::new(style)
        .custom_id(custom_id)
        .disabled(disabled);
    if let Some(l) = label {
        b = b.label(l);
    }
    if let Some(e) = emoji {
        b = b.emoji(unicode_emoji(e));
    }
    b.build()
}

pub fn v2_action_row(components: Vec<Component>) -> Component {
    let mut row = ActionRowBuilder::new();
    for c in components.into_iter().take(5) {
        row = row.component(c);
    }
    Component::ActionRow(row.build())
}

pub fn v2_select_option(
    label: impl Into<String>,
    value: impl Into<String>,
    description: Option<&str>,
    emoji: Option<&str>,
    default: bool,
) -> SelectMenuOption {
    let mut opt = SelectMenuOptionBuilder::new(label, value).default(default);
    if let Some(desc) = description {
        opt = opt.description(desc);
    }
    if let Some(e) = emoji {
        opt = opt.emoji(unicode_emoji(e));
    }
    opt.build()
}

pub fn v2_select_text(
    custom_id: impl Into<String>,
    placeholder: impl Into<String>,
    options: Vec<SelectMenuOption>,
    disabled: bool,
) -> Component {
    let mut menu = SelectMenuBuilder::new(custom_id, SelectMenuType::Text)
        .placeholder(placeholder)
        .disabled(disabled);
    for opt in options.into_iter().take(25) {
        menu = menu.option(opt);
    }
    Component::SelectMenu(menu.build())
}

pub fn v2_select_user(
    custom_id: impl Into<String>,
    placeholder: impl Into<String>,
    disabled: bool,
) -> Component {
    let menu = SelectMenuBuilder::new(custom_id, SelectMenuType::User)
        .placeholder(placeholder)
        .disabled(disabled)
        .build();
    Component::SelectMenu(menu)
}

pub fn v2_section_btn(texts: Vec<String>, button: Button) -> Component {
    let mut sec = SectionBuilder::new(Component::Button(button));
    for t in texts.into_iter().take(3) {
        sec = sec.component(v2_text(t));
    }
    Component::Section(sec.build())
}

pub fn v2_section_thumb(texts: Vec<String>, image_url: impl Into<String>) -> Component {
    let thumb = ThumbnailBuilder::new(UnfurledMediaItem {
        content_type: None,
        height: None,
        proxy_url: None,
        url: image_url.into(),
        width: None,
    })
    .build();
    let mut sec = SectionBuilder::new(Component::Thumbnail(thumb));
    for t in texts.into_iter().take(3) {
        sec = sec.component(v2_text(t));
    }
    Component::Section(sec.build())
}

pub fn v2_container(accent: u32, children: Vec<Component>) -> Component {
    let mut c = ContainerBuilder::new().accent_color(Some(accent));
    for child in children {
        c = c.component(child);
    }
    Component::Container(c.build())
}

/// Builds a Components V2 interaction response (`ChannelMessageWithSource`).
pub fn v2_response(components: Vec<Component>) -> InteractionResponse {
    ChannelMessageBuilder::new()
        .flags(MessageFlags::IS_COMPONENTS_V2)
        .components(components)
        .build()
}

/// Builds an ephemeral Components V2 interaction response.
pub fn v2_ephemeral(components: Vec<Component>) -> InteractionResponse {
    ChannelMessageBuilder::new()
        .flags(MessageFlags::IS_COMPONENTS_V2 | MessageFlags::EPHEMERAL)
        .components(components)
        .build()
}

/// Builds a Components V2 interaction response with file attachments (`attachment://...`).
pub fn v2_response_with_attachments(
    components: Vec<Component>,
    attachments: Vec<Attachment>,
) -> InteractionResponse {
    ChannelMessageBuilder::new()
        .flags(MessageFlags::IS_COMPONENTS_V2)
        .components(components)
        .attachments(attachments)
        .build()
}

/// Builds a Components V2 `UpdateMessage` response.
pub fn v2_update(components: Vec<Component>) -> InteractionResponse {
    UpdateMessageBuilder::new()
        .flags(MessageFlags::IS_COMPONENTS_V2)
        .components(components)
        .build()
}

/// Builds a Components V2 `UpdateMessage` response with file attachments.
pub fn v2_update_with_attachments(
    components: Vec<Component>,
    attachments: Vec<Attachment>,
) -> InteractionResponse {
    UpdateMessageBuilder::new()
        .flags(MessageFlags::IS_COMPONENTS_V2)
        .components(components)
        .attachments(attachments)
        .build()
}

/// Builds a standard Embed `UpdateMessage` response clearing action rows.
pub fn embed_update(embeds: Vec<Embed>) -> InteractionResponse {
    UpdateMessageBuilder::new()
        .embeds(embeds)
        .components(Vec::<Component>::new())
        .build()
}

/// Builds an ephemeral error card using Components V2.
pub fn v2_error_ephemeral(title: &str, message: &str) -> InteractionResponse {
    v2_ephemeral(vec![v2_container(
        COLOR_DANGER,
        vec![
            v2_text(format!("### ⛔ {title}")),
            v2_text(message.to_string()),
        ],
    )])
}

/// Builds a modern modal using Twilight's Label + TextInput V2 modal components.
#[allow(deprecated)]
pub fn v2_modal(
    custom_id: impl Into<String>,
    title: impl Into<String>,
    fields: Vec<(&str, &str, Option<&str>, bool, usize, usize, TextInputStyle)>,
) -> InteractionResponse {
    let mut modal_components = Vec::with_capacity(fields.len());
    for (field_id, label, placeholder, required, min_len, max_len, style) in fields {
        let input = Component::TextInput(TextInput {
            custom_id: field_id.to_string(),
            id: None,
            label: None,
            max_length: Some(max_len as u16),
            min_length: Some(min_len as u16),
            placeholder: placeholder.map(ToString::to_string),
            required: Some(required),
            style,
            value: None,
        });
        let label_comp = LabelBuilder::new(label, input).build();
        modal_components.push(Component::Label(label_comp));
    }
    ModalBuilder::new(custom_id, title, modal_components).build()
}

/// Builds a sleek Dark-Mode Modern Embed.
pub fn vexora_embed(title: impl Into<String>, description: impl Into<String>, color: u32) -> Embed {
    EmbedBuilder::new()
        .title(title)
        .description(description)
        .color(color)
        .footer(EmbedFooterBuilder::new("Vexora Gaming OS • Dark Cyber Suite").build())
        .build()
}

/// Builds a Modern Embed response with optional ActionRow components.
pub fn embed_response(
    embeds: Vec<Embed>,
    components: Vec<Component>,
    ephemeral: bool,
) -> InteractionResponse {
    let mut b = ChannelMessageBuilder::new().embeds(embeds);
    if !components.is_empty() {
        b = b.components(components);
    }
    if ephemeral {
        b = b.flags(MessageFlags::EPHEMERAL);
    }
    b.build()
}

/// Renders a unified, polished Components V2 Game Result Screen block appended or wrapped in game views.
pub fn format_reward_block(summary: &GameRewardSummary) -> String {
    format_reward_block_lang(summary, crate::utils::Lang::En)
}

pub fn format_reward_block_lang(summary: &GameRewardSummary, lang: crate::utils::Lang) -> String {
    let mut lines = Vec::new();
    let coin_str = if summary.coins_delta >= 0 {
        format!("+{} Coins 🪙", format_coins(summary.coins_delta))
    } else {
        format!("{} Coins 🪙", format_coins(summary.coins_delta))
    };
    lines.push(format!(
        "💎 **Reward:** {coin_str}  •  ⚡ **+{xp} XP**",
        xp = format_coins(summary.xp_gained)
    ));
    if let Some(lvl) = summary.leveled_up_to {
        lines.push(match lang {
            crate::utils::Lang::En => format!(
                "🎊 **LEVEL UP!** You reached **Level {lvl}**! (+{} Bonus Coins)",
                format_coins(summary.level_up_bonus)
            ),
            crate::utils::Lang::Id => format!(
                "🎊 **LEVEL UP!** Kamu naik ke **Level {lvl}**! (+{} Bonus Coins)",
                format_coins(summary.level_up_bonus)
            ),
        });
    }
    if !summary.newly_unlocked_achievements.is_empty() {
        let label = crate::utils::tr(lang, "Achievements Unlocked", "Achievement Terbuka");
        lines.push(format!(
            "🏆 **{label}:** {}",
            summary.newly_unlocked_achievements.join(", ")
        ));
    }
    lines.join("\n")
}

/// Builds a full standalone Game Result Screen container (used by solo/multiplayer finishers).
pub fn game_result_container(
    game: GameId,
    headline: &str,
    details: &str,
    summary: Option<&GameRewardSummary>,
    outcome: GameOutcome,
    extra_buttons: Vec<Component>,
) -> Component {
    let accent = match outcome {
        GameOutcome::Win => COLOR_SUCCESS,
        GameOutcome::Loss => COLOR_DANGER,
        GameOutcome::Draw => COLOR_PURPLE,
    };
    let mut children = vec![
        v2_text(format!(
            "## {} {} — {headline}",
            game.emoji(),
            game.display_name()
        )),
        v2_divider(),
        v2_text(details.to_string()),
    ];
    if let Some(sum) = summary {
        children.push(v2_divider());
        children.push(v2_text(format_reward_block(sum)));
    }
    if !extra_buttons.is_empty() {
        children.push(v2_action_row(extra_buttons));
    }
    v2_container(accent, children)
}
