pub use crate::bq030::AttachmentEvent;
pub use crate::jc054::{ConcealObservation, EndStepObservation};
use crate::society::{SocietyZone, SocietyZoneView};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Icons {
    pub investigation: u32,
    pub combat: u32,
    pub influence: u32,
}
impl Icons {
    pub fn add(self, rhs: Self) -> Self {
        Self {
            investigation: self.investigation + rhs.investigation,
            combat: self.combat + rhs.combat,
            influence: self.influence + rhs.influence,
        }
    }
    pub fn at(self, contest: usize) -> u32 {
        match contest {
            0 => self.investigation,
            1 => self.combat,
            _ => self.influence,
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Action {
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub amount: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub card_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub region: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub option: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub choice_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub selected: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bottom: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub allocations: Option<BTreeMap<String, u32>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ability_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cost_selected: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deck_draft: Option<crate::deck::DeckDraft>,
}
impl Action {
    pub(crate) fn is_response(&self) -> bool {
        matches!(self.kind.as_str(), "play" | "activate" | "reveal" | "privilege")
    }

    pub fn new(kind: &str) -> Self {
        Self {
            kind: kind.into(),
            ..Self::default()
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LegalAction {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amount_range: Option<AmountRange>,
    #[serde(flatten)]
    pub action: Action,
    pub id: String,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_zone_id: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CardView {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub team_influence: Option<[u32; 2]>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub spell_copy: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chosen_domain: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chosen_number: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub charge_markers: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub meditation_markers: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub advancement_markers: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_enemy_spell_protection: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub named_character: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chosen_subtype: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permanent_combat_markers: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permanent_investigation_markers: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permanent_defense_markers: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub philosopher_stones: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub permanent_influence_markers: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_public: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_domains: Option<Vec<MagicDomainCount>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time_markers: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_combat_glory: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_mobility: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_mobility_source: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_kill: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_guard: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_wound: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_retreat: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub converted_temporary_icons: Option<Icons>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_spirit_protection: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_printed_defense: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_damage_prevention: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_barrier: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_renown: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_leader: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_subtypes: Option<Vec<String>>,
    pub instance_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub card_id: Option<String>,
    pub name: String,
    pub owner: String,
    pub controller: String,
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub region: Option<usize>,
    pub exhausted: bool,
    pub face_down: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cost: Option<u32>,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub cost_appearance: Option<crate::catalog::CostAppearance>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub effective_cost: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icons: Option<Icons>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub defense: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub damage: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shield: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wounds: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lock_markers: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub magic: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub used_once_per_game: Option<Vec<String>>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MagicDomainCount {
    pub magic: String,
    pub count: u32,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachmentView {
    #[serde(flatten)]
    pub card: CardView,
    pub host_id: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SealedCardView {
    #[serde(flatten)]
    pub card: CardView,
    pub host_id: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChoiceOption {
    pub id: String,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub card: Option<CardView>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Choice {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub description: String,
    pub player_id: String,
    pub options: Vec<ChoiceOption>,
    // Only the chooser sees the inspected cards projected from the frame.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub preview_cards: Vec<CardView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub amount: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub allow_decline: Option<bool>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerView {
    #[serde(default, skip_serializing_if = "is_false")]
    pub is_bot: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bot_difficulty: Option<crate::bot::Difficulty>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub grave_barrier: bool,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub honor: u32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub step_resources: u32,
    #[serde(default, skip_serializing_if = "is_false")]
    pub asset_used: bool,
    pub id: String,
    pub seat: usize,
    pub name: String,
    pub team: usize,
    pub deck_id: String,
    #[serde(default)]
    pub deck_name: String,
    pub ready: bool,
    pub eliminated: bool,
    pub hand_count: usize,
    pub deck_count: usize,
    pub score: u32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub destruction_markers: u32,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegionView {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub current_subtypes: Vec<String>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub time_markers: u32,
    pub id: String,
    pub index: usize,
    pub card_id: String,
    pub name: String,
    pub threshold: u32,
    pub points: u32,
    #[serde(default, skip_serializing_if = "is_false")]
    pub destroyed: bool,
    pub influence: [u32; 2],
    #[serde(default)]
    pub icons_by_team: [Icons; 2],
    #[serde(default)]
    pub skip_confrontation: bool,
    pub characters: Vec<CardView>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StackView {
    pub id: String,
    pub label: String,
    pub controller: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub region: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub card_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ability_id: Option<String>,
    pub targets: Vec<String>,
    pub target_summaries: Vec<TargetSummary>,
    pub resolution_state: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetSummary {
    pub instance_id: String,
    pub label: String,
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub controller: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub region: Option<usize>,
    pub valid: bool,
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub invalid_reason: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LogEntry {
    pub version: u64,
    pub text: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ChronicleEntry {
    pub turn: u32,
    pub version: u64,
    pub text: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Versions {
    pub rules: String,
    pub card_pool: String,
    pub engine: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WaitingChoice {
    pub player_id: String,
    pub kind: String,
    pub title: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum ChoiceContext {
    ActionDeclaration { action: Action },
    Move { instance_id: String },
    Trigger { instance_id: String, ability_id: String },
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choice_context: Option<ChoiceContext>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub headquarters: Vec<crate::bq095::HeadquartersView>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub core_zones: Vec<crate::core_zone::CoreZoneView>,
    pub room_id: String,
    #[serde(default)]
    pub invite_code: String,
    pub version: u64,
    pub mode: String,
    pub status: String,
    pub you: String,
    pub players: Vec<PlayerView>,
    pub first_team: usize,
    pub active_team: usize,
    pub priority_team: usize,
    pub turn: u32,
    pub phase: String,
    pub step: String,
    pub win_score: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub team_win_scores: Option<[u32; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub winner_team: Option<usize>,
    pub regions: Vec<RegionView>,
    #[serde(default)]
    pub society_zones: Vec<SocietyZoneView>,
    #[serde(default)]
    pub attachments: Vec<AttachmentView>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sealed_cards: Vec<SealedCardView>,
    pub hand: Vec<CardView>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub revealed_hands: Vec<RevealedHandView>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub private_deck_top: Option<CardView>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub private_inspections: Vec<PrivateInspectionView>,
    pub assets: Vec<CardView>,
    pub graveyard: Vec<CardView>,
    pub score_cards: Vec<CardView>,
    pub stack: Vec<StackView>,
    pub pending_choice: Option<Choice>,
    pub legal_actions: Vec<LegalAction>,
    pub log: Vec<LogEntry>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chronicle: Option<Vec<ChronicleEntry>>,
    pub versions: Versions,
    pub waiting_choice: Option<WaitingChoice>,
    #[serde(default)]
    pub your_deck: Option<crate::deck::DeckDraft>,
    #[serde(default)]
    pub world_deck_count: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RevealedHandView {
    pub player_id: String,
    pub cards: Vec<CardView>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrivateInspectionView {
    pub source_instance_id: String,
    pub region: usize,
    pub cards: Vec<CardView>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Card {
    #[serde(default, skip_serializing_if = "is_false")]
    pub chosen_core: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copy_original: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub added_subtype: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub return_exhausted_turn: Option<u32>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub reveal_at_prepare: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub hide_at_end: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub spell_copy: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chosen_domain: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub form: Option<crate::effect_plan::Form>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub text_was_blank: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blood_origin: Option<crate::jc028::BloodOrigin>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generated: Option<crate::generated::GeneratedOrigin>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chosen_number: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team_influence: Option<[u32; 2]>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub charge_markers: u32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub meditation_markers: u32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub advancement_markers: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub named_character: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chosen_subtype: Option<crate::batch4_night::UndeadKind>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rival_subtypes: Vec<String>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub permanent_combat_markers: u32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub permanent_investigation_markers: u32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub permanent_defense_markers: u32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub philosopher_stones: u32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub permanent_influence_markers: u32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub time_markers: u32,
    pub id: String,
    pub definition: String,
    pub owner: usize,
    pub controller: usize,
    pub exhausted: bool,
    pub face_down: bool,
    pub damage: u32,
    pub wounds: u32,
    pub shield: u32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub lock_markers: u32,
}
impl Card {
    pub(crate) fn is_character(&self) -> bool {
        self.form.as_ref().is_some_and(|f| f.character.is_some()) || matches!(crate::catalog::card(&self.definition).kind.as_str(), "character" | "encounter")
    }

    pub(crate) fn name(&self) -> &'static String {
        &crate::catalog::card(self.copy_original.as_deref().unwrap_or(&self.definition)).name
    }

    pub fn is_generated(&self) -> bool {
        self.generated.is_some() || self.spell_copy
    }

    pub(crate) fn revealed_face(&self) -> std::borrow::Cow<'_, Self> {
        if self.face_down {
            std::borrow::Cow::Owned(Self { face_down: false, ..self.clone() })
        } else {
            std::borrow::Cow::Borrowed(self)
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Attachment {
    pub card: Card,
    pub host_id: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Player {
    #[serde(default, skip_serializing_if = "crate::matchmaking::SeatKind::human")]
    pub seat_kind: crate::matchmaking::SeatKind,
    #[serde(default, skip_serializing_if = "crate::bot::Difficulty::standard")]
    pub bot_difficulty: crate::bot::Difficulty,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub investigation_rewards: Vec<Declaration>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub grave_barrier: bool,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub next_shown_bonus: u32,
    #[serde(default, skip_serializing_if = "is_false")]
    pub cannot_draw: bool,
    /// Hegemony printed hand marker; independent from region victory points.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub honor: u32,
    pub seat: usize,
    pub name: String,
    pub deck_id: String,
    #[serde(default)]
    pub deck_snapshot: Option<crate::deck::DeckDraft>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side_story: Option<String>,
    #[serde(default)]
    pub society_zone: SocietyZone,
    pub ready: bool,
    pub eliminated: bool,
    pub hand: Vec<Card>,
    pub deck: Vec<Card>,
    pub assets: Vec<Card>,
    pub graveyard: Vec<Card>,
    pub score_cards: Vec<Card>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub destruction_markers: u32,
    pub asset_used: bool,
    pub conceal_used: bool,
}
impl Player {
    pub fn new(seat: usize, name: String, deck_id: String) -> Self {
        Self {
            seat_kind: Default::default(),
            bot_difficulty: Default::default(),
            investigation_rewards: vec![],
            next_shown_bonus: 0,
            grave_barrier: false,
            cannot_draw: false,
            seat,
            name,
            deck_id,
            deck_snapshot: None,
            side_story: None,
            society_zone: SocietyZone::default(),
            ready: false,
            eliminated: false,
            hand: vec![],
            deck: vec![],
            assets: vec![],
            graveyard: vec![],
            honor: 0,
            score_cards: vec![],
            destruction_markers: 0,
            asset_used: false,
            conceal_used: false,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Region {
    /// A fixed slot whose region has left play. `card` is retired metadata for
    /// persistence compatibility, never an in-play card or attachment host.
    #[serde(default, skip_serializing_if = "is_false")]
    pub vacant: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub destroyed: bool,
    pub card: Card,
    pub influence: [u32; 2],
    pub cards: Vec<Card>,
    pub skip: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RegionReturnBatch {
    pub region: usize,
    pub hand: Vec<String>,
    pub bottom: Vec<Vec<String>>,
    pub orders: Vec<Option<Vec<String>>>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Window {
    Prepare,
    Draw,
    Action(usize),
    Mobility,
    Before(usize, usize),
    After(usize, usize),
    Win(usize, usize),
    End,
}
/// A captured region temporarily interrupts a step, including another win.
/// Its physical instance keeps nested wins bound to their original regions.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WinContext {
    pub region: usize,
    pub seat: usize,
    pub region_instance: String,
    pub resume_window: Window,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ExtraBattle {
    pub source: SourceSnapshot,
    pub region: usize,
    pub region_instance: String,
    pub resume: Window,
    pub participants: Vec<String>,
    pub lower_stack: Vec<String>,
    pub later: VecDeque<Effect>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Effect {
    BattleDamage { id: String, offers: VecDeque<Declaration>, reward: Box<Effect>, lower_stack: Vec<String> },
    ReturnCharacter { dead: crate::plan_seal::GraveReturn, exhausted: bool },
    PlaceMarker { target: String, kind: crate::batch4_markers::MarkerKind },
    StartReady { actor: usize, target: String },
    CQ10AfterDraw { frame: Box<ResolutionFrame> },
    BQ044CoreOpponent { frame: Box<ResolutionFrame>, state: crate::bq044_core::State },
    MSWM03AfterDraw { frame: Box<ResolutionFrame> },
    FinishDraw { attempt: String, seat: usize, count: usize, bottom: bool },
    FinishReady { attempt: String, actor: usize, target: String, allowed: bool },
    BeginPreparation,
    RevealAtPrepare { instance: String },
    ResumeHidden { id: String, lower_stack: Vec<String>, action: Box<crate::batch3_trap::HiddenResume>, pending: Option<Box<Pending>> },
    NextPlayerStep { frame: Box<ResolutionFrame>, lower_stack: Vec<String> },
    RemoveTeamInfluence { region: usize, seat: usize, count: u32 },
    Reincarnate { owner: usize, instance: String, sealed: bool },
    ReleaseHostSeals { host: String },
    FinishRumor { instance: String, card: Option<Card>, transfer: Option<Box<crate::rumor::GraveyardTransfer>> },
    GraveSeal { card: Card },
    MSJZ04Opening {seat:usize},
    MSWM03Opening {seat:usize},
    MSBQ01Opening {seat:usize},
    BQ044CoreResume {frame:Box<ResolutionFrame>,state:crate::bq044_core::State<crate::bq044_core::AfterSacrifice>},
    CoreReturn {departure:Box<crate::core_zone::Departure>},
    DeathFinish { death_instance: String },
    DeathCaller { caller: Box<crate::death_continuation::DeathCaller> },
    // A transient append fence used only while executing one command/effect.
    // It is never a persisted operation and cannot be supplied by a client.
    #[serde(skip)]
    MysticQueueFence { depth: usize },
    MysticContinue { contest_id: String },
    MysticFinish { contest_id: String },
    AdvanceEmptyContest,
    JZ57AfterMill { frame: Box<ResolutionFrame> },
    RegionConfrontationsEnded {
        region: usize,
        region_instance: String,
    },
    Declare {
        declaration: Declaration,
    },
    Frame {
        frame: Box<ResolutionFrame>,
    },
    Draw {
        seat: usize,
        count: usize,
    },
    Mulligan {
        seat: usize,
    },
    Discard {
        seat: usize,
        amount: usize,
        redraw: bool,
        optional: bool,
    },
    Forecast {
        seat: usize,
        amount: usize,
        draw: bool,
    },
    Damage {
        seat: usize,
        region: usize,
        amount: u32,
        wound_sources: Vec<String>,
    },
    Recipient {
        team: usize,
        region: usize,
        contest: usize,
        amount: u32,
        seats: Vec<usize>,
        wound_sources: Vec<String>,
    },
    Award {
        seat: usize,
        region: usize,
        region_instance: String,
    },
    Bottom {
        seat: usize,
        region: usize,
    },
    PrepareRegionReturn {
        region: usize,
    },
    CommitRegionReturn {
        region: usize,
    },
    Score {
        seat: usize,
        region: usize,
    },
    Cleanup,
    FinishCleanup,
    FinishPlayedSpell { card: Card },
    Bury {
        card: Card,
    },
    NextTurn,
    Unique {
        seat: usize,
    },
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StackItem {
    pub id: String,
    pub label: String,
    pub controller: usize,
    pub card: Option<Card>,
    pub deploy_region: Option<usize>,
    pub reveal: bool,
    pub target: Option<String>,
    pub frame: Option<ResolutionFrame>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SourceSnapshot {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event_amount: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dead_host: Option<crate::plan_seal::GraveReturn>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub combat_icons_at_death: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observed_marker: Option<crate::batch4_markers::MarkerKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observed_spell: Option<Box<ResolutionFrame>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observed_instance: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub search_event: Option<Box<SearchEvent>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub death_echo: Option<Box<crate::batch4_statue::EchoProof>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observed_exposure: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observed_mobility_grant: Option<ObservedMobilityGrant>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observed_death: Option<ObservedCharacterDeath>,
    pub card: Card,
    pub region: Option<usize>,
    // Admitted finite local programs bind the original region independently of source.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_region_instance: Option<String>,
    // Non-targeted host effect keeps the declaration's exact host identity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attachment_host_instance: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub play_source: Option<PlaySource>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum SearchEvent {
    Prepare(String),
    Discard(crate::batch20_observers::DiscardObservation),
}

/// Captured before any member of a death batch leaves, including subtype grants.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ObservedCharacterDeath {
    pub card: Card,
    pub vampire: bool,
}
/// Captured once at confrontation start; retained after either grant witness leaves.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObservedMobilityGrant {
    pub turn: u32,
    pub vampire: bool,
    pub knight: Card,
    pub knight_region: usize,
    pub blood: Attachment,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum PlaySource {
    FreeSealed,
    Sealed { grant: Option<String> },
    CoreZone { rest: u32 },
    AssetByXG18(Box<crate::batch4_omega::OmegaAssetPlay>),
    Hand,
    Graveyard,
    GraveyardByJZ52(Box<Card>),
    HeadquartersByJZ52 { zone:String, grant:Box<Card> },
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BoundTarget {
    /// Region attachments and the admitted MSJC11 region grant capture the instance.
    /// The index remains the UI target; replacement must not reuse that target.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub region_instance: Option<String>,
    pub id: String,
    pub spec: crate::rules::TargetSlotSpec,
    pub public: TargetSummary,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum PaidCost {
    SacrificedCharacters(Vec<String>),
    SacrificedAt { region: usize, instance: String },
    SacrificedAsset { instance: String, printed_cost: u32 },
    RevealedSource,
    RemovedRevival,
    RemovedSecrecy,
    ScoredSource { instance: String, removed: u32 },
    SealedCards(Vec<String>),
    BottomGrave(String),
    BottomSeals(Vec<String>),
    RemovedTimeCount(u32),
    RemovedInfluence(Vec<String>),
    CQ14Grave(Box<crate::cq14::GravePayment>),
    CQ12Sacrifice(Box<crate::cq12::SacrificePayment>),
    JZ42Time(Box<crate::jz42::Payment>),
    JC028Sacrificed(crate::death_observers::CharacterDeathReceipt),
    CQ27Sacrificed(Vec<SourceSnapshot>),
    MSJC16Sealed(Vec<Card>),
    CoreRestHonor { before:u32, rest:u32 },
    MSBQ02Honor { before:u32 },
    BQ045Exhausted(Box<SourceSnapshot>),
    TK008Sacrificed(Vec<crate::cq11::Victim>),
    BQ052Sacrificed(Vec<SourceSnapshot>),
    MSWM01Specter(crate::msjc12::ExhaustedCharacter),
    MSJC12Trio(Vec<crate::msjc12::ExhaustedCharacter>),
    MSWM03Payment(Box<crate::mswm03::Payment>),
    WM063Discard { card: Card, secrecy: u32 },
    MSWM02Discard { card: Card, subtypes: Vec<String> },
    BQ067Honor { before: u32 },
    BQ046Honor { before: u32 },
    BQ033Anchor(Box<crate::next20_blue_vampires::AnchorPayment>),
    CQ15Returned(Box<crate::import20_swords::SwordPayment>),
    WM057Borrowed(crate::wm057_borrow::BorrowPermission),
    Honor { before: u32, amount: u32 },
    CQ19ChargeRemoved(Box<crate::import20_sentinel::ChargePayment>),
    #[serde(skip)]
    CapturedResources { receipt: Box<PaidCost>, credits: Vec<crate::step_resources::StepCredit> },
    IndustryExhausted(Box<SourceSnapshot>),
    CQ24ExtraAssets(Vec<String>),
    BQ036Attachment(Box<crate::batch4_vampire_contest::AttachmentPayment>),
    XQ35Sealed(crate::xq35::Payment),
    JZ51Corpses(crate::batch4_wendigo::CorpsePayment),
    JZ36Sacrificed(Vec<SourceSnapshot>),
    JZ39Demon(Box<crate::batch4_tattoo::DemonPayment>),
    BQ029ExtraAssets(Vec<String>),
    Batch3RemovedTime(TimeMarkerPayment),
    JC055Time(Vec<TimeMarkerPayment>),
    SacrificedSubtype { card: Card, subtypes: Vec<String> },
    SourceRemovedTime(TimeMarkerPayment),
    RemovedTime(TimeMarkerPayment),
    Discarded {
        old_instance: String,
        holder: usize,
        owner: usize,
        printed_cost: u32,
    },
    Assets(Vec<String>),
    Exhausted(String),
    ExhaustedCharacters(Vec<String>),
    Sacrificed {
        old_instance: String,
        controller: usize,
        owner: usize,
    },
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TimeMarkerPayment {
    pub carrier: Card,
    pub region: Option<usize>,
    pub attachment_host: Option<String>,
    pub remaining: u32,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum GuardState {
    Unchecked,
    Accepted,
    Cancelled,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Step {
    pub context: usize,
    pub op: crate::rules::Op,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ResolutionFrame {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub resource_payments: Vec<crate::step_resources::ResourcePayment>,
    pub frame_id: String,
    pub ability_key: String,
    pub actor: usize,
    pub source: SourceSnapshot,
    pub targets: Vec<BoundTarget>,
    pub already_paid: Vec<PaidCost>,
    pub guard: GuardState,
    pub cursor: usize,
    pub steps: Vec<Step>,
    pub chosen_region: Option<usize>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Declaration {
    pub actor: usize,
    pub source: SourceSnapshot,
    pub ability: crate::rules::AbilitySpec,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum DeclareChoice {
    MultipleTargets,
    RaidTargets { chosen: Vec<BoundTarget>, limit: usize },
    BQ086Host { corpse: Box<BoundTarget> },
    AttachmentOrder,
    Accept,
    Mode,
    Target,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum FrameChoice {
    PayToContinue,
    HideControlled,
    PlaceTopCharacterUntilEnd { region: usize },
    TakeSecrecyUnlessPaid { assets: u32 },
    XG12Host,
    ExhaustSource { reference: crate::effect_plan::PlanRef },
    PlaceHidden,
    PlaceHand,
    ExhaustForInfluence,
    MoveCore { region: usize },
    DeployCore { region: usize },
    CoreToHand,
    ReplaceCore,
    PayHonorDraw { honor: u32 },
    ExhaustForTokens { region: usize, token: crate::generated::GeneratedKind },
    ChooseMarker { target: usize },
    SealResolving { host: String },
    Domain,
    DrawSeal { attempt: String },
    ReadyPayment { attempt: String, assets: u32 },
    CopyTarget { slot: usize, changed: bool },
    AddRevival,
    SearchPlacement { card: String, host: Option<String> },
    HandPermanent,
    HandDestination { card: String },
    SeatModes { choices: Vec<crate::effect_plan::SeatAction> },
    SeatGraveTarget { modes: Vec<crate::effect_plan::SeatAction> },
    SeatSelection { action: crate::effect_plan::SeatAction, grave_target: Option<String> },
    Inspection,
    InspectCrisis,
    MostEnemies { card: String },
    OptionalContest,
    OptionalDraw,
    BottomGraveOrSacrifice,
    PlaceSeal,
    DestroyLowest,
    SealFaceDown { host: String },
    FreeSealedPlay,
    FreeRevivalPlay,
    RecoverOtherSeal,
    ExhaustDraw { host: String },
    SpiritUntilEnd { target: String },
    RenownUntilEnd { target: String },
    ReturnDeadHost,
    RevealLocks { item: String, count: u32 },
    PlanPayment { assets: u32, reference: crate::effect_plan::PlanRef },
    PlanGraveSeal { host: String, control_subtype: Option<String> },
    HostReadiness,
    BQ047Assets {chosen:Vec<Vec<String>>},
    WM031Victims(crate::wm031::Victims),
    MSJZ04Pay,
    JC053Draw,
    BQ065Shield {card_id:String},
    MSJZ04Release,
    BQ045Core(crate::bq045::CoreChoice),
    BQ058Destination,
    BQ056Opponent,
    BQ056Repress {seat:usize,regions:Vec<(usize,String,u32)>},
    BQ049Sacrifice,
    BQ062Investigation,
    BQ061Recover,
    BQ063Opponent,
    MSBQ03 { search: bool },
    BQ063Repress {seat:usize,regions:Vec<(usize,String,u32)>},
    BQ044Core(crate::bq044_core::State),
    BQ044Enemy,
    BQ044Sacrifice { seat: usize },
    BQ086Sacrifice,
    BQ088 { repeat:bool },
    CQ27Bottom,
    CQ10Discard,
    BQ084Anchor,
    SealHand { host: String },
    SearchWeight { reference: crate::effect_plan::PlanRef, base: usize },
    ShownWeights { committed: Vec<(usize,String)>, reads: Vec<(usize,String)>, bonus: Vec<u32> },
    Next20Wraith(crate::next20_black_wraiths::WraithChoice),
    Next20Blue(crate::next20_blue_vampires::BlueChoice),
    CQ15Search { search: crate::import20_swords::SwordSearch },
    XG20Number,
    GuessCost,
    GuessKind,
    SplitTopHand { target: usize, shown: usize },
    SplitTopSeal { target: usize, shown: usize },
    PlaceFacility { index: usize },
    RivalSubtype { next: Option<usize> },
    SealRevealedTop,
    AdjustExposure { seat: usize },
    RemoveSecrecy { seat: usize },
    PetePay,
    PeteDraw,
    BQ081GraveCharacter,
    WM057Opponent,
    WM057InspectMay,
    WM057Inspection { inspected: Card },
    JZ56Undead,
    WM037Contest,
    WM037TimeTarget,
    BQ027ShownTarget,
    MysticCommit { contest_id: String },
    MysticReward { contest_id: String },
    XQ21Marker { kinds: Vec<crate::batch4_markers::MarkerKind> },
    JZ51EntryRegion { regions: Vec<(usize, String)> },
    WM058Payment,
    BQ041Payment,
    WM063Player,
    WM063Repress { seat: usize, regions: Vec<(usize,String,u32)> },
    WM060Repress { regions: Vec<(usize,String,u32)> },
    JZ39EnemySacrifice,
    VampireBlood,
    BloodFeed { state: crate::batch3_blood::BloodFeedCursor },
    BQ037Reveal,
    XQ26Name,
    JC064Upkeep,
    BQ079Upkeep,
    XQ22Orientation,
    WM043ShownTarget,
    WM027Player,
    WM027Card { seat: usize },
    WM044Inspection { inspected: Card },
    JC062Inspection { inspected: Vec<Card> },
    WM033GraveSpell,
    BQ085Upkeep,
    JC051Badge,
    JC051Host { badge: Card },
    JZ32Hourglass,
    JZ34Sacrifice,
    WM040Repress { seat: usize, removed: Vec<(usize, u32)>, regions: Vec<(usize, String, u32)> },
    JC065Sacrifice { seat: usize, region: usize, region_instance: String },
    Batch20Repress { seat: usize, regions: Vec<(usize, String, u32)> },
    Batch20OptionalDraw,
    JC068Upkeep,
    WM062AdjacentMove {
        before: Card,
        hidden: Card,
        baseline: Option<ControlBaseline>,
        region: usize,
        region_instance: String,
        destinations: Vec<(usize, String)>,
    },
    WM023HandEntry,
    WM056InfluenceOrigin { regions: Vec<(usize, String)> },
    XQ18TimeCarrier { target_instance: String },
    BQ028InspectAttachments { seat: usize, inspected: Vec<Card> },
    JZ46InspectHidden { inspected: Card },
    JC057InspectHand { seat: usize, inspected: Vec<Card> },
    BQ078CorpseReturn,
    LC16Search,
    XG21RenownSearch,
    HandSeal { seat: usize, host_id: String },
    JZ24Sacrifice { remaining_players: Vec<usize> },
    RepressPlayer { count: usize },
    RepressOne {
        seat: usize,
        regions: Vec<(usize, String)>,
    },
    RevealedHandDiscard {
        seat: usize,
        revealed: Vec<Card>,
    },
    OptionalShuffle {
        seat: usize,
    },
    Forecast {
        seat: usize,
    },
    Discard {
        seat: usize,
        redraw: bool,
    },
    Search {
        seat: usize,
        to_top: bool,
        #[serde(default)]
        visibility: crate::rules::SearchVisibility,
    },
    Sacrifice {
        seat: usize,
    },
    FreeReveal {
        seat: usize,
        require_loyalty: bool,
    },
    SacrificeDraw {
        seat: usize,
    },
    Region,
    MoveSource,
    MoveAndHide,
    MoveTarget { slot: usize, #[serde(default, skip_serializing_if = "is_false")] with_source: bool },
    GraveyardEntry {
        seat: usize,
        region: usize,
    },
    SimultaneousSearch {
        filter: crate::rules::CardFilter,
        participants: Vec<usize>,
        committed: Vec<(usize, Option<String>)>,
    },
    SearchZone { reference: crate::effect_plan::PlanRef },
    PlanSearch {
        #[serde(default, skip_serializing_if = "is_false")]
        graveyard: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cost_limit: Option<usize>,
        #[serde(flatten)]
        reference: crate::effect_plan::PlanRef,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        inspected_ids: Vec<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        event: Option<Box<SearchEvent>>,
    },
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CostModifier {
    pub actor: usize,
    pub filter: crate::rules::CardFilter,
    pub amount: u32,
    pub expires_turn: u32,
    pub uses: u32,
    #[serde(default, skip_serializing_if = "is_false")]
    pub paid_reveal: bool,
}
/// A resolved bonus belongs to this exact in-play instance, not its owner,
/// controller, printed definition, or the spell's later graveyard instance.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurnAttributeModifier {
    pub target_instance: String,
    pub defense_bonus: i32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub kill_bonus: u32,
    #[serde(default, skip_serializing_if = "is_false")]
    pub grants_retreat: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub printed_defense_override: Option<u32>,
    pub ordinary_icons: Icons,
    #[serde(default, skip_serializing_if = "is_false")]
    pub grants_renown: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub loses_renown: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub region_rule: Option<crate::effect_plan::RegionContestRule>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub blank_text: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub lose_icons: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub grants_spirit: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub loses_spirit: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub influence_to_combat: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub grants_barrier: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub loses_barrier: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub grants_mobility: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub lose_influence: bool,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub black_influence: u32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub black_combat: u32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub white_combat: u32,
    #[serde(default, skip_serializing_if = "crate::model::is_zero")]
    pub white_investigation: u32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub black_investigation: u32,
    #[serde(default, skip_serializing_if = "is_false")]
    pub prevents_destruction: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub death_benefit: Option<crate::effect_plan::DeathBenefit>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub white_influence: u32,
    #[serde(default, skip_serializing_if = "is_false")]
    pub prevents_damage: bool,
    pub expires_turn: u32,
}
pub(crate) fn is_false(value: &bool) -> bool {
    !value
}
pub(crate) fn is_zero(value: &u32) -> bool {
    *value == 0
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurnAbilityUsage {
    pub source_instance: String,
    pub ability_key: String,
    pub turn: u32,
    pub uses: u32,
}
// Finite project interpretation: last still-valid resolved control wins.
// This ordering is a project ruling, not a claim about the old FAQ.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ControlLifetime {
    CQ24Attachment { source_instance: String, event_id: String, turn: u32 },
    TurnEnd { turn: u32 },
    Attached { source_instance: String },
    AttachmentLeaves { source_instance: String },
    SourceLeaves { source_instance: String },
}
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SubtypeChange {
    #[default]
    None,
    HumanToVampire,
    AddSlave,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ControlEffect {
    pub target_instance: String,
    pub recipient: usize,
    pub lifetime: ControlLifetime,
    pub subtype_change: SubtypeChange,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ControlBaseline {
    pub target_instance: String,
    pub controller: usize,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum RemovalCause {
    EnemyDestroy,
    Combat,
    Sacrifice,
    Destroy,
    Lethal,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum ChoiceResolution {
    InfluenceCarriers { region: usize },
    RedirectDamage { batch: crate::combat_wounds::DamageBatch, original: String },
    DeathGraveSeal { dead: String },
    GraveSeal { card: Card },
    PaidRumor { card: Card },
    ShownSeal { outcome: Box<crate::mystic_contest::ContestOutcome>, index: usize, shuffled: BTreeSet<usize> },
    #[serde(rename = "PlanTimeCost")]
    PlanCostSelection { action: Action },
    DeploySealWeight { action: Action, grant: Option<String> },
    SealedGrant { action: Action },
    CQ14Draft {draft:Box<crate::cq14::Draft>},
    CQ12Payment {draft:Box<crate::cq12::CostDraft>},
    JZ42Payment {draft:Box<crate::jz42::Draft>},
    CoreEntryRegion {frame_id:String,regions:Vec<(usize,String)>},
    MSJZ04Opening {seat:usize},
    MSWM03Opening {seat:usize},
    MSBQ01Opening {seat:usize},
    MSJC16Payment { draft: Box<crate::msjc16::PaymentDraft> },
    CoreReturn {departure:Box<crate::core_zone::Departure>},
    ActionDeclaration { draft: Box<crate::action_declaration::ActionDeclaration>, field: crate::action_declaration::ActionField },
    CQ28Draft { draft:Box<crate::import20_gate::GateDraft> },
    CQ24Reattach { draft: Box<crate::import20_carmen::CarmenDraft> },
    JZ51Payment { draft: Box<crate::batch4_wendigo::GraveDraft> },
    JZ36Payment { draft: Box<crate::batch4_blood::BloodDraft> },
    JZ38EchoTarget { declaration: Box<Declaration> },
    Batch3EntryOrder { entry_instance:String },
    JC055TimePayment { source: SourceSnapshot },
    JC055PreparationTarget { declaration: Declaration, remaining: Vec<Declaration> },
    Rumor { batch: crate::rumor::GraveyardTransfer },
    JC035PreparationOrder {
        declarations: Vec<Declaration>,
    },
    JC054TriggerOrder {
        declarations: Vec<Declaration>,
    },
    Declare {
        declaration: Declaration,
        stage: DeclareChoice,
    },
    Frame {
        frame: Box<ResolutionFrame>,
        choice: FrameChoice,
    },
    Mulligan,
    Discard {
        redraw: bool,
    },
    Forecast {
        draw: bool,
    },
    Damage {
        region: usize,
        wound_sources: Vec<String>,
    },
    Recipient {
        region: usize,
        contest: usize,
        amount: u32,
        wound_sources: Vec<String>,
    },
    Bottom {
        region: usize,
    },
    Unique,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Pending {
    pub choice: Choice,
    pub seat: usize,
    pub resolution: ChoiceResolution,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Game {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub highest_played_cost: Option<[u32; 4]>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub played_subtypes: BTreeMap<String, [bool; 4]>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub played_subtitles: BTreeMap<String, [bool; 4]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub region_deaths: Option<Vec<(usize, crate::plan_seal::GraveReturn)>>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub all_character_deaths: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub return_regions: Vec<(usize, String)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub society_sealed_this_turn: Option<BTreeSet<usize>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team_win_scores: Option<[u32; 2]>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bq095_headquarters: Vec<crate::bq095::Headquarters>,
    #[serde(default, skip_serializing_if="Vec::is_empty")]
    pub wm026_pending: Vec<SourceSnapshot>,
    #[serde(default,skip_serializing_if="Vec::is_empty")]
    pub wm031_observations: Vec<crate::wm031::Observation>,
    #[serde(default)]
    pub(crate) character_left_grave: [bool; 4],
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub first_marker_placements: Vec<crate::marker_placement::MarkerPlacement>,
    #[serde(default,skip_serializing_if="Vec::is_empty")]
    pub mswm01_grants: Vec<ResolutionFrame>,
    #[serde(default,skip_serializing_if="Vec::is_empty")]
    pub msjz03_zero_scores: Vec<crate::msjz03::ZeroScore>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bq049_grants: Vec<crate::bq049::Grant>,
    #[serde(default,skip_serializing_if="Vec::is_empty")]
    pub bq067_grants: Vec<crate::bq067::Grant>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub core_zones: Vec<crate::core_zone::CoreZone>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bq088_continuations: Vec<crate::bq088::Continuation>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cq10_continuations: Vec<crate::cq10::Continuation>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub influence_removals: Vec<crate::jc053::InfluenceRemoval>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub death_replacements: Vec<crate::death_continuation::PendingDeath>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) departed_markers: BTreeMap<String, Vec<(crate::batch4_markers::MarkerKind, u32)>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub step_resources: Vec<crate::step_resources::StepCredit>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub industry_bonuses: Vec<crate::import20_industry::IndustryBonus>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mystic_contest: Option<crate::mystic_contest::MysticContest>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mystic_history: Vec<crate::mystic_contest::ContestOutcome>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attachment_declines: Vec<crate::bq030::DeclinedObserver>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub entry_order_groups: Vec<crate::batch3_entry_order::EntryOrderGroup>,
    pub state_schema: u32,
    pub room_id: String,
    pub invite_code: String,
    pub mode: String,
    pub version: u64,
    pub status: String,
    pub players: Vec<Player>,
    pub seed: u64,
    pub random: u64,
    pub sequence: u64,
    pub first_team: usize,
    pub active_team: usize,
    pub priority_team: usize,
    pub turn: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jc054_end_step_turn: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jc035_preparation: Option<crate::jc035::PreparationObservation>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub influence_contests: Vec<crate::extra_influence::InfluenceProgress>,
    pub winner_team: Option<usize>,
    pub regions: Vec<Region>,
    #[serde(default)]
    pub attachments: Vec<Attachment>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inspection_receipts: Vec<crate::batch3_trap::InspectionReceipt>,
    // Public, blank, out-of-play cards. They are deliberately absent from board().
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sealed_cards: Vec<SealedCard>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub crisis_hand: Vec<Card>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub campaign_threat: Option<u32>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub awaiting_collection: BTreeSet<String>,
    #[serde(default)]
    pub region_return: Option<RegionReturnBatch>,
    pub world: Vec<Card>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub encounters: bool,
    pub stack: Vec<StackItem>,
    pub pending: Option<Pending>,
    pub effects: VecDeque<Effect>,
    pub window: Option<Window>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub win_contexts: Vec<WinContext>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extra_battles: Vec<ExtraBattle>,
    pub passed: BTreeSet<usize>,
    pub team_passed: [bool; 2],
    pub privilege_used: bool,
    pub log: Vec<LogEntry>,
    pub chronicle: Vec<ChronicleEntry>,
    pub versions: Versions,
    pub modifiers: Vec<CostModifier>,
    #[serde(default)]
    pub turn_attribute_modifiers: Vec<TurnAttributeModifier>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub skip_extra_draws: u32,
    #[serde(default, skip_serializing_if = "is_false")]
    pub hidden_reveal_barred: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cq28_defense_reductions: Vec<crate::import20_gate::GateDefense>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub politician_auras: Vec<crate::batch4_politician::PoliticianAura>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wm058_receipts: Vec<crate::batch4_chance::TaxReceipt>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub turn_ability_usage: Vec<TurnAbilityUsage>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bq065_cancelled: Vec<ResolutionFrame>,
    #[serde(default)]
    pub control_effects: Vec<ControlEffect>,
    #[serde(default)]
    pub control_baselines: Vec<ControlBaseline>,
}
pub fn player_id(seat: usize) -> String {
    format!("p{seat}")
}
impl Game {
    pub fn from_persisted(state: &str) -> Result<Self, String> {
        serde_json::from_str(state).map_err(|_| "v2持久状态字段无效".into())
    }

    pub(crate) fn region_live(&self, region: usize) -> bool {
        self.regions.get(region).is_some_and(|r| !r.vacant)
    }
    pub(crate) fn regions_adjacent(&self, a: usize, b: usize) -> bool {
        a < self.regions.len() && b < self.regions.len() && a != b
            && (self.mode == "duel" || self.regions[a.min(b) + 1..a.max(b)].iter().all(|r|
                r.vacant && crate::catalog::has_kind(crate::catalog::card(&r.card.definition), "task")))
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SealedCard {
    pub card: Card,
    pub host_id: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AmountRange { pub min: u32, pub max: u32 }
