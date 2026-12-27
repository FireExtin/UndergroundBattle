//! Design references: SuezKrish/Underworld and RETORETO/UnderWorldPro.
//! Printed programs. Entity instances, controllers and original regions belong
//! to the existing resolution frame. Only reusable rule parameters live here.
use crate::rules::{Definition, EntityKind, Relation, Timing, Zone};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PlanIcons {
    investigation: u32,
    combat: u32,
    influence: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Form {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub character: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtypes: Option<Vec<String>>,
    pub permanent: PlanIcons,
    pub temporary: PlanIcons,
    pub guard: u32,
    pub wound: u32,
    pub defense: u32,
    pub retreat: bool,
    pub mobility: bool,
}

impl From<PlanIcons> for crate::model::Icons {
    fn from(i: PlanIcons) -> Self {
        Self { investigation: i.investigation, combat: i.combat, influence: i.influence }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CardPlan {
    pub id: String,
    #[serde(default)]
    pub vanilla: bool,
    pub encounter_priority: Option<EncounterPriority>,
    pub attach_to: Option<AttachmentHost>,
    pub host_subtype: Option<String>,
    #[serde(default)]
    pub host_subtypes: Vec<String>,
    pub host_leaves: Option<crate::rules::HostLeaveDestination>,
    #[serde(default)]
    pub host_defense: u32,
    #[serde(default)]
    pub advance_response: crate::rules::ResponsePolicy,
    #[serde(default)]
    pub secret_without_secrecy: bool,
    #[serde(default)]
    pub grants: Vec<Grant>,
    pub insert_at: Option<usize>,
    #[serde(default)]
    pub traits: Vec<Keyword>,
    #[serde(default)]
    pub continuous: Vec<Prohibition>,
    #[serde(default)]
    pub capture_region: bool,
    #[serde(default)]
    pub grave_play_only: bool,
    #[serde(default)]
    pub capture_host: bool,
    pub fragment: Option<NativeFragment>,
    #[serde(default)]
    pub reveal_region: bool,
    pub character_input_error: Option<String>,
    #[serde(default)]
    pub abilities: Vec<AbilityPlan>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum EncounterPriority { Last, LastCity }
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Keyword {
    Public,
    Retreat,
    Renown,
    Immobile,
    Chaos,
    Slow,
    Reincarnation,
    Guard(u32),
    Kill(u32),
    Time(u32),
    Shield(u32),
    Wound(u32),
    NonAsset,
    UnlimitedCopies,
    Eternal,
    Spirit,
    Rumor,
    SecrecyBarrier,
    Barrier,
    CannotBeEquipped,
    MysticBonus(u32),
    SecretPlan,
    Stealth,
}

#[derive(Clone, Debug, serde::Serialize, Deserialize)]
#[serde(tag = "forbid", rename_all = "camelCase", deny_unknown_fields)]
pub enum Prohibition {
    Investigation {
        #[serde(default, rename = "sourceReady", skip_serializing_if = "crate::model::is_false")]
        source_ready: bool,
    },
    LocalCharacterAbilities { #[serde(rename = "sourceReady")] source_ready: bool },
    LockPlacement {},
    HostDeathDomainTarget {},
    AttachmentHost { #[serde(default, skip_serializing_if = "Vec::is_empty")] except: Vec<String> },
    NonCombatDamage {},
    SearchOwnDeck {},
    Graveyard {},
    FlipLocked {},
    InfluenceIconsLocked {},
    TerminatePlay {},
    TerminateControlledStack {},
    Domains { affected: DomainScope, #[serde(default, rename = "sourceReady")] source_ready: bool },
    HostAbilities {},
    HostMovement {},
    HostContests {},
    HostActions {},
    HostPrintedText {},
    SpellTarget {},
    Target {},
    Combat { subtype: String, condition: PlanCondition },
    EnemyDiscard {},
    DrawOutsideDrawStep {},
    MysticBoxes {},
    SealedInvestigation {},
    SealedEnemyStepReady {},
    LocalStepReady {},
    LocalEnemyHiddenInfluence {},
    PaidReveal { affected: Affected, #[serde(skip_serializing_if = "Option::is_none")] unless: Option<Exception> },
}

#[derive(Clone, Copy, Debug, serde::Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DomainScope {
    Host,
    SealedEnemy,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AttachmentHost {
    Attachment,
    OnEnterCharacter,
    OwnCharacterOrOwnSociety,
    CharacterOrOwnSociety,
    OwnCharacter,
    OwnCharacterOrIndustry,
    EnemyCharacter,
    OwnHidden,
    Character,
    NonCoreCharacter,
    Region,
    OwnSociety,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
pub enum Grant {
    InvestigationPerAdvancement {},
    PerSecrecy { permanent: PlanIcons, defense: u32 },
    InvestigationPerSeal {},
    WhiteInvestigationPerSecrecy {},
    ConvertWhiteInvestigation { filter: PlanFilter },
    HostAttachmentInvestigation {},
    IndustryRegionIcons { permanent: PlanIcons },
    PerLocalControlled { filter: PlanFilter, permanent: PlanIcons, defense: u32 },
    ShownBonus { filter: PlanFilter, amount: u32 },
    SacrificePlayDiscount { name: String, amount: u32 },
    DefenseAndShownPerOther { filter: PlanFilter },
    DiscountIfHost { subtype: String, amount: u32 },
    DiscountIfControlled { filter: PlanFilter, amount: u32 },
    RevealHandDiscount { filter: PlanFilter },
    DiscountPlay { filter: Option<PlanFilter>, amount: u32, #[serde(rename = "firstAtLeast")] first_at_least: Option<u32>, #[serde(rename = "firstSubtype")] first_subtype: Option<String>, #[serde(rename = "firstSubtitle")] first_subtitle: Option<String>, condition: Option<PlanCondition> },
    DiscountPlayOrReveal { filter: PlanFilter, amount: u32 },
    DiscountChosenDomain { filter: PlanFilter, amount: u32 },
    ShownModifier { amount: i32, #[serde(rename = "selfWhen")] self_when: Option<PlanCondition>, color: Option<String>, #[serde(default, rename="onSociety")] on_society: bool, society: Option<String>, #[serde(default, rename = "initiativeOnly")] initiative_only: bool },
    EnemyInspection {},
    GraveSeal { #[serde(rename = "hostSubtype")] host_subtype: String, #[serde(rename = "assetColor")] asset_color: String },
    SealShownWin {},
    SealShownOnSociety { condition: PlanCondition },
    ShownPerSeal { name: String },
    ShownPerControlledSeal { name: String },
    InfluenceWithCharacter { name: String },
    RandomCoreToken { token: crate::generated::GeneratedKind },
    ScoredShownBonus { amount: u32 },
    ScoredCoreStats { permanent: PlanIcons, defense: u32, #[serde(rename = "combatPerLoss")] combat_per_loss: u32 },
    ScoredCorePlay { discount: u32 },
    ShownPrintedCombat { filter: PlanFilter },
    DoubleSealCount { name: String },
    DiscountPerSecrecy {},
    DefensePerSeal {},
    Defense { condition: PlanCondition, amount: u32 },
    PerControlled { filter: PlanFilter, permanent: PlanIcons, defense: u32 },
    PerExposure { combat: u32, defense: u32 },
    ExtraSideStory {},
    ContestCombatIcons { condition: PlanCondition },
    PerCharacterAttachment { #[serde(rename = "onSelf")] on_self: Option<PlanFilter>, permanent: PlanIcons, defense: u32 },
    HostDeath { benefit: DeathBenefit },
    Domain { value: String, condition: PlanCondition },
    LocalDefense { filter: PlanFilter, amount: u32 },
    ControlledCharacters { filter: Option<PlanFilter>, defense: u32,
        #[serde(default, rename = "denyEnemyTargets")] deny_enemy_targets: bool,
        #[serde(default, rename = "loseCombat")] lose_combat: bool },
    DefenseFromInfluence {},
    FastPlay { filter: PlanFilter },
    PlayFromAssets { condition: PlanCondition },
    FreePlayWithSeal { name: String, filter: PlanFilter },
    CombatDamageable {},
    RedirectDamage { from: DamageSubject },
    BottomDraw {},
    IgnorePurpleLoyalty {},
    CombatPerSeal {},
    ExtraInfluenceContest {},
    HostInfluenceWinDraw {},
    ExtraRenown {},
    PlaySealed { cards: SealedPermission },
    DiscountPerSocietySeal {},
    UnlimitedCopiesWith { society: String },
    RequiresSociety { faction: String },
    DiscountPerEnemy { filter: PlanFilter },
    UniqueLoyalty { colors: Vec<String> },
    ConcealWithSocietyMarks {},
    Icons { to: IconRecipients, condition: Option<PlanCondition>, permanent: Option<PlanIcons>, temporary: Option<PlanIcons> },
    HostSubtypes { values: Vec<String> },
    ScoredAttachment { subtypes: Vec<String> },
    Keyword { keyword: GrantedKeyword, to: Recipients, #[serde(default)] lose: bool },
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DamageSubject { Host, Local(PlanFilter) }

#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GrantedKeyword { Shield(u32), Time(u32), Kill(u32), Public, Glory, Cunning, Guard(u32), Stealth, Barrier, Rumor, Spirit, Renown, Leader, Slow, NonAsset, Wound, Retreat, Mobility, PreventWound }
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum IconRecipients { Controlled(PlanFilter), Region(PlanFilter), SelfWhen(PlanCondition), SelfWithSocietySeals(usize), OtherControlledSpirits, Host(PlanFilter) }
#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SealedPermission { OwnedCharacter, SelfCard, SelfAnyHost }

#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Recipients { AllCharacters, Local(PlanFilter), Host, HostWhen(PlanCondition), SelfWhen(PlanCondition), LocalHidden, SelfWithExposure, SelfWithSecrecy, RegionCharacters, OwnedSubtypes(Vec<String>), ControlledAttachmentsAndAssets }

#[derive(Clone, Copy, Debug, serde::Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Affected {
    Source,
    EnemyHidden,
}

#[derive(Clone, Copy, Debug, serde::Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Exception {
    EnemyActionStep,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NativeFragment {
    pub key: String,
    pub activation: Option<Activation>,
    #[serde(default)]
    pub at: usize,
    pub op: Option<PlanOp>,
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AbilityPlan {
    pub key: String,
    pub label: String,
    pub activation: Activation,
    pub timing: Timing,
    #[serde(default)]
    pub response_policy: crate::rules::ResponsePolicy,
    pub condition: Option<PlanCondition>,
    #[serde(default)]
    pub mandatory: bool,
    pub per_turn_limit: Option<u32>,
    #[serde(default)]
    pub shared_by_name: bool,
    #[serde(default)]
    pub costs: Vec<PlanCost>,
    pub costs_from: Option<String>,
    #[serde(default)]
    pub targets: Vec<PlanTarget>,
    pub input: Option<InputShape>,
    #[serde(default)]
    pub ops: Vec<PlanOp>,
    #[serde(default)]
    pub modes: Vec<PlanMode>,
    pub maximum_modes: Option<usize>,
    pub maximum_targets: Option<usize>,
    #[serde(default)]
    pub independent_targets: bool,
}
impl AbilityPlan {
    pub(crate) fn moves_departed_markers(&self, source: MarkerSource) -> bool {
        self.ops.iter().any(|op| matches!(op, PlanOp::Apply { effects, .. }
            if effects.iter().any(|e| matches!(e, Effect::MoveMarkers { from, .. } if *from == source))))
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlanMode {
    pub key: String,
    pub label: String,
    #[serde(default)]
    pub targets: Vec<PlanTarget>,
    pub ops: Vec<PlanOp>,
}
#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Activation {
    GameStart,
    CoreInZoneEnter,
    TaskWon,
    CoreInvoked,
    SelectedCore,
    ScoredCoreInvoked,
    ScoredMysticWin,
    Play,
    Activate,
    PublicAction,
    Terror,
    RegionCharacterAction,
    HostAction,
    GraveAction,
    HostLeave,
    HostDeath,
    CombatWin,
    AfterBattle,
    BeforeBattleDamage,
    TimedDeath,
    HostCombatWin,
    HostBlink,
    PlanReached(u32),
    SecretAffected,
    GraveMysticWin,
    Hand,
    DiscardedToGrave,
    EndStep,
    InvestigationWin,
    ConditionMet,
    RaidKill,
    HiddenThreat,
    HiddenAffected,
    OwnInvestigationWin,
    EnemyInvestigationWin,
    RegionWon,
    MysticWin,
    AnyMysticWin,
    Sealed,
    HostSealed(usize),
    Prepare,
    EnemyDiscardedSelf,
    OwnDraw,
    ReceiveDamage,
    BeforeDraw,
    HostMarker,
    LocalRegionWon,
    MarkedDeath,
    HostSpellTarget,
    HostEnemyTargeted,
    ArrivedInGrave,
    RivalEntered,
    DiscardObserved,
    Death,
    Observed(Vec<Observation>),
    Action,
    Enter,
    EnterRegion,
    EnemyRumor,
    EnemyDraw,
    EnemyReady,
    FirstMysticEnd,
    MysticEnd,
    ShownAfter,
    Leave,
    Reveal,
}
#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Observation {
    pub event: ObservedEvent,
    pub subject: PlanFilter,
    #[serde(default, rename = "whileHidden")]
    pub while_hidden: bool,
    #[serde(default)]
    pub local: bool,
    pub host: Option<PlanFilter>,
    #[serde(default, rename = "ownSocietyHost")]
    pub own_society_host: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ObservedEvent {
    GloryPlaced,
    RenownPlaced,
    LockPlaced,
    TerrorMove,
    Exhaust,
    WouldReveal,
    EnterRegion,
    Move,
    RegionWon,
    SideStoryCompleted,
    Play,
    PlayFromHand,
    Death,
    Enter,
    Sealed,
}
#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
pub enum InputShape {
    Printed {},
    NoDeclaredTarget { error: String },
    SingleTarget { error: String },
}
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
pub enum PlanCost {
    Assets { count: u32 },
    Secrecy {},
    AssetsX {},
    Honor { count: u32 },
    Influence { count: usize },
    ScoreSource { remove: crate::batch4_markers::MarkerKind, minimum: u32 },
    ExhaustSource {},
    DiscardSource {},
    RevealSource {},
    DiscardHand { filter: Option<PlanFilter> },
    RemoveTime { #[serde(default)] source: bool, count: Option<usize> },
    RemoveRevival {},
    BottomSeals { count: usize, #[serde(rename="shuffleNamed")] shuffle_named: Option<String> },
    BottomGrave { filter: PlanFilter },
    SealCards { from: CostZone, count: usize, subtype: Option<String>, #[serde(default, rename = "onSource")] on_source: bool },
    ExhaustAttachment { name: Option<String> },
    ExhaustCharacter { seats: CostSeats, count: Option<usize>, #[serde(default)] renown: bool, #[serde(default)] local: bool, name: Option<String>, subtype: Option<String>, #[serde(default, rename = "discountEach")] discount_each: bool, #[serde(default)] optional: bool },
    SacrificeSource {},
    SacrificeAsset {},
    SacrificeCharacters { filter: PlanFilter, count: Option<usize>, #[serde(default, rename="captureRegion")] capture_region: bool },
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CostZone { Hand, Graveyard }
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CostSeats { Actor }

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PlanTarget {
    pub host_of: Option<usize>,
    #[serde(default, rename = "costEqualsX")]
    pub cost_equals_x: bool,
    pub minimum_advancement: Option<u32>,
    pub optional_unless: Option<PlanCondition>,
    pub range: Option<crate::rules::Range>,
    pub zone: Zone,
    pub kind: EntityKind,
    pub relation: Relation,
    pub subtype: Option<String>,
    pub filter: Option<PlanFilter>,
    #[serde(default)]
    pub exclude_source: bool,
    #[serde(default)]
    pub requires_magic: bool,
}
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
pub enum PlanFilter {
    All { items: Vec<PlanFilter> },
    Any { items: Vec<PlanFilter> },
    Not { item: Box<PlanFilter> },
    Kind { value: PrintedKind },
    Subtype { value: String, #[serde(default)] current: bool },
    Name { value: String },
    Subtitle { value: String },
    Society { value: String },
    Id { value: String },
    Domain { value: Domain, #[serde(default, skip_serializing_if = "crate::model::is_false")] current: bool },
    DefenseAtLeast { value: u32 },
    CostAtLeast { value: u32 },
    CostAtMost { value: u32 },
    CostWithinSecrecy { extra: u32 },
    CostEquals { value: u32 },
    CostMoreThanControllerAssets {},
    IconsAtMost { value: u32 },
    NoMagic {},
    Unique {},
    Color { value: String },
    Hidden {},
    SecretPlan {},
    ActorAsset {},
    Wounded {},
    Exhausted {},
    Marked { markers: Vec<crate::batch4_markers::MarkerKind> },
    Owned {},
    Enemy {},
    Renown {},
    Glory {},
    CombatIcon { #[serde(default, rename = "blackOrWhite")] black_or_white: bool },
    InvestigationIcon {},
    FitsSourceHost {},
    FewerPermanentCombat {},
    CombatAtMostSource {},
    Controlled {},
    #[serde(rename = "self")]
    This {},
    OwnCore { #[serde(default, rename = "inTask")] in_task: bool },
    Other {},
    Spirit {},
}
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum PrintedKind {
    Task,
    Attachment,
    Character,
    Spell,
}
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Domain {
    Holy,
    Stars,
    Death,
}
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
pub enum PlanCondition {
    Any { conditions: Vec<PlanCondition> },
    RegionDestroyed {},
    RegionSubtype { value: String },
    LocalSubtype { value: String },
    RegionAttachment { subtype: String },
    LocalEnemy { filter: PlanFilter },
    LocalControlled { filter: PlanFilter },
    LossControl {},
    CharacterLeftOwnGrave {},
    OwnSocietyHost {},
    CharacterHost {},
    GraveAtLeast { count: usize },
    WonMysticThisTurn {},
    SocietySealedThisTurn {},
    AssetColor { value: String, minimum: Option<usize> },
    AssetDomain { value: crate::rules::MagicIcon, minimum: usize },
    AttachedSubtype { value: Option<String> },
    ResourcesAtLeast { count: u32 },
    SourceReady {},
    SourceSubtype { value: String },
    RegionHasInfluence { region: Region, minimum: u32 },
    EnemiesOutnumberActor {},
    PrepareStep {},
    SecrecyAtLeast { count: u32 },
    MoreHandThanEnemies {},
    NamedSeal { name: String, #[serde(default, rename = "onSociety")] on_society: bool },
    HandAtLeast { count: usize },
    ControlsIndustry {},
    OwnSociety { id: String, #[serde(default, skip_serializing_if = "crate::model::is_false")] unless: bool },
    EnemyHandAtMost { count: usize },
    ControlAtLeast { count: usize, filter: PlanFilter },
    SourceAlive {},
    SourceInPlay {},
    SourceSeals { minimum: usize },
    HigherSecrecy {},
    All { conditions: Vec<PlanCondition> },
    Initiative {},
    Secrecy {},
    NoExposure {},
    Exposure {},
    MoreCombatIcons {},
    NoCharacters {},
    BehindInScore {},
}
#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
pub enum PlanQuantity {
    OwnCharacters { subtype: String },
    EventAmount {},
    RemovedEnemyInfluence {},
    Const { value: u32 },
    RegionInfluence { region: Region },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RegionCharacterEffect { Exhaust, Damage(u32), Destroy, ShuffleIntoOwnerDeck, SuppressBarrier }
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WoundAmount { InvestigationPlusOne }

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SeatAction { EvenTopAsset, WoundCharacter, WoundLocalCharacter, ReturnOtherCharacter, HideCharacter, SealPermanent, SacrificeAttachment, SacrificeAsset, SacrificeCharacter, SacrificeHidden, RemoveInfluence(usize), SacrificeDraw, SacrificeForSecrecy, CharacterAsset, InfluenceRecover }

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum InspectZone { Hand, Hidden, DeckTop, CrisisHandTop }

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Region {
    Original,
    CurrentSource,
    Chosen,
}
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
pub enum Entity {
    Host {},
    Observed {},
    Source {},
    Target { slot: usize },
}

#[derive(Debug, Deserialize)]
#[serde(
    tag = "op",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum PlanOp {
    InvokeCore {},
    OptionalDraw {},
    BottomGraveOrSacrifice {},
    DestroyTargetRegionOnMysticWin { slot: usize },
    MoveCore { target: Option<usize>, #[serde(default)] ready: bool },
    DeployCore { region: usize },
    DeployCoreHere {},
    CoreToHand {},
    DrinkBlood { #[serde(default)] targets: bool },
    RemoveCoreRest {},
    SacrificeForSecrecy {},
    HideControlled { maximum: usize, minimum_advancement: u32 },
    PlaceTopCharacterUntilEnd { target: usize },
    TakeSecrecyUnlessPaid { target: usize, assets: u32 },
    OutsideToGrave { card: String, count: usize },
    EnterTransformed { target: usize, face: String },
    ShieldCore {},
    ReplaceCore {},
    PayHonorDraw { honor: u32 },
    ExhaustForTokens { subtype: String, target: usize, token: crate::generated::GeneratedKind },
    RegionBattle { target: usize },
    WaiveBattleDamage {},
    ShooterDamage { target: usize },
    ChooseMarker { target: usize, markers: Vec<crate::batch4_markers::MarkerKind> },
    GuessCost {},
    GuessKind {},
    SplitRevealedTop { target: usize },
    TopToAsset {},
    FacilityUpkeep {},
    ChooseRivalSubtypes {},
    AdjustExposure { target: usize },
    RemoveSecrecy { target: usize, maximum: u32 },
    NextInvestigationWin {},
    GainResource {},
    GainHonor { amount: u32, #[serde(default)] society: Option<String> },
    PlayerGraveBarrier {},
    ReduceWinScore { amount: u32 },
    ReduceThreat {},
    AddSecrecy { each_player: bool },
    ExhaustForInfluence { subtype: String },
    ReplaceDraw {},
    RepeatHostMarker {},
    NextShownBonus { amount: Option<u32> },
    CopySpell {},
    ChooseDomain {},
    PayToReady { assets: u32 },
    CollectOnSociety {},
    KeywordUntilEnd { slot: usize, keyword: TurnKeyword },
    RevealLockPayment {},
    Form(Form),
    ShuffleSeals { owners: SealOwners },
    MysticContest { #[serde(default, rename = "divinationBonus")] divination_bonus: bool, shown_bonus: Option<ShownBonus>, #[serde(default)] optional: bool,
        #[serde(default)] enemy_penalty: u32, #[serde(default)] paid_time_bonus: bool },
    Draw { condition: Option<PlanCondition>, until_hand: Option<usize>, #[serde(default, rename = "sourceBlades")] source_blades: bool, #[serde(default, rename = "observedCount")] observed_count: bool, #[serde(default)] each_player: bool, count: Option<usize>, minimum_advancement: Option<u32> },
    Discard { player: Option<usize>, count: usize, #[serde(default)] each_player: bool },
    Repress { player: Option<usize>, count: Option<usize>, local_characters: Option<PlanFilter> },
    DiscountNext { society: Option<String>, equipment_host_subtitle: Option<String>, amount: u32 },
    ProhibitDraw {},
    EachPlayer { choices: Vec<SeatAction>, player: Option<usize>, #[serde(default, rename = "observedPlayer")] observed_player: bool, #[serde(default)] choose_one: bool },
    DiscardRedraw {},
    RedrawHand {},
    SkipNextExtraDraw {},
    SealRevealedTop {},
    ExhaustAndBarHidden {},
    MoveToSourceRegion { target: usize },
    Inspect { from: InspectZone },
    Shuffle { #[serde(default)] graveyard_and_self: bool },
    WinRegion {},
    Forecast { count: Option<usize>, condition: Option<PlanCondition>, #[serde(default)] divination: bool, #[serde(default)] add_investigation: bool, #[serde(default)] divination_draw: bool, #[serde(default, rename = "actorOnly")] actor_only: bool },
    ReturnOnDeath { target: usize },
    ReturnRegionDeaths { target: usize },
    PlaceCharacter { from: PlaceFrom, filter: Option<PlanFilter>, #[serde(default)] optional: bool, condition: Option<PlanCondition>, region: Option<PlaceRegion>, subtype: Option<String> },
    DestroyLowest {},
    PlayOneSealed {},
    Seal { from: SealFrom, #[serde(default, rename = "requiredForNext")] required_for_next: bool, #[serde(default)] all: bool, #[serde(default)] optional: bool, host: SealHost, filter: Option<PlanFilter>, condition: Option<PlanCondition>, control_until_turn_end_if_subtype: Option<String>, wound_host_if_subtype: Option<String>, #[serde(default)] each_player: bool },
    ChooseHostReadiness { #[serde(default)] draw_on_exhaust: bool, condition: Option<PlanCondition> },
    FreePlayByRevival {},
    ExchangeDyingSeal { assets: u32 },
    ChooseRegion { choice_meta: ChoiceMeta, #[serde(default)] adjacent: bool, move_target: Option<usize>, #[serde(default)] with_source: bool, #[serde(default)] move_and_hide: bool },
    Apply { effects: Vec<Effect>, minimum_advancement: Option<u32>, #[serde(default)] if_exhausted_cost: bool, optional_assets: Option<u32>, #[serde(default)] optional_exhaust_source: bool, draw_instead_if: Option<PlanCondition>, continue_if_destroyed: Option<PlanFilter>, revival_if_exhausted: Option<PlanFilter> },
    Search { spec: SearchSpec },
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RegionContestRule { SkipCombat, ReverseInvestigation }

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TurnKeyword { Spirit, Renown }

#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
pub enum Effect {
    AttachSource { target: usize },
    RegionUntilTurnEnd { rule: RegionContestRule },
    UntilTurnEnd {
        entity: TurnRecipients,
        #[serde(default, rename = "blackCombat")] black_combat: u32,
        #[serde(default, rename = "whiteCombat")] white_combat: u32,
        #[serde(default, rename = "whiteInvestigation")] white_investigation: u32,
        #[serde(default, rename = "blackInvestigation")] black_investigation: u32,
        #[serde(default, rename = "protectIfAttached")] protect_if_attached: bool,
        #[serde(default, rename = "preventDestruction")] prevent_destruction: bool,
        death: Option<DeathBenefit>,
        #[serde(default, rename = "blankText")] blank_text: bool,
        #[serde(default, rename = "loseIcons")] lose_icons: bool,
        #[serde(default)] spirit: bool,
        #[serde(default)]
        mobility: bool,
        #[serde(default, rename = "influenceToCombat")] influence_to_combat: bool,
        #[serde(default)] renown: bool,
        #[serde(default)] barrier: bool,
        #[serde(default, rename="preventDamage")] prevent_damage: bool,
        #[serde(default)] defense: i32,
        icons: Option<PlanIcons>,
    },
    CopyCharacter { target: usize },
    Transform { face: String, #[serde(default)] society: bool },
    WoundMatching { filter: PlanFilter, #[serde(default, rename = "allRegions")] all_regions: bool, amount: Option<WoundAmount> },
    Wound { entity: Entity, #[serde(default, rename = "onKill")] on_kill: bool, #[serde(default, rename = "eventAmount")] event_amount: bool, #[serde(rename = "sealsOnLocalAttachments")] seals_on_local_attachments: Option<String> },
    Sacrifice { entity: Entity },
    MarkEnemiesInRegions { subtype: String, marker: crate::batch4_markers::MarkerKind },
    AddMarker { entity: Entity, count: Option<u32>, marker: crate::batch4_markers::MarkerKind, #[serde(default, rename = "paidX")] paid_x: bool },
    TransferInfluenceIcons { entity: Entity },
    MoveMarkers { from: MarkerSource, to: Entity, marker: Option<crate::batch4_markers::MarkerKind> },
    AddExposure { target: Option<usize> },
    AddDivination {},
    AddRevival {},
    GiveControl { player: Option<usize> },
    Draw { count: usize },
    ClearSocietyMarks {},
    RemoveLossControl {},
    MarkSurvivingTarget { slot: usize, marker: crate::batch4_markers::MarkerKind, count: u32 },
    ClearInfluence { target: usize },
    RemoveWound { entity: Entity },
    ClearRegionMarkers {},
    Terminate { slot: usize, #[serde(default, rename="targetsControlledCharacter")] targets_controlled_character: bool,
        #[serde(default, rename = "withinDiscardedCost")] within_discarded_cost: bool },
    Blink { entity: Entity },
    RevealSelf {},
    RevealUntilEnd { entity: Entity },
    HideUntilPrepare { entity: Entity },
    Hide { entity: Entity },
    ControlLockedHost {},
    Destroy { entity: Entity },
    DestroyRegion { region: Region },
    Exhaust { entity: Entity, #[serde(default)] ready: bool, #[serde(default, rename = "destroySeals")] destroy_seals: bool },
    RegionCharacters { region: Option<usize>, #[serde(rename="minimumTime")] minimum_time: Option<u32>, #[serde(default, rename = "currentSource")] current_source: bool, exhausted: Option<bool>, filter: Option<PlanFilter>, effect: RegionCharacterEffect },
    Damage { entity: Entity, amount: u32, #[serde(default)] unpreventable: bool },
    SealDying { host: Entity },
    HostDefenseUntilTurnEnd { amount: i32 },
    Generate {
        token: crate::generated::GeneratedKind,
        region: EffectRegion,
        #[serde(default, rename = "unlessOwnCharacter")] unless_own_character: bool,
    },
    BottomToHand { count: Option<usize> },
    If {
        condition: PlanCondition,
        then: Vec<Effect>,
    },
    DestroyMatching {
        attachments: Option<AttachmentGroup>,
        #[serde(default, rename = "regionCharacters")]
        region_characters: bool,
        filter: Option<PlanFilter>,
        region: Option<Region>,
    },
    PlaceInfluence {
        #[serde(default, rename="ifEmpty")] if_empty: bool,
        #[serde(default, rename = "onSource")] on_source: bool,
        region: EffectRegion,
        amount: PlanQuantity,
    },
    Move {
        entity: MoveEntities,
        #[serde(rename = "afterMove")] after_move: Option<AfterMove>,
        to: Option<MoveDestination>,
        region: Option<usize>,
        journal: Option<String>,
    },
}
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum MarkerSource { Dead, Sacrificed, Source }

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum EffectRegion { Context(Region), Target { target: usize } }

#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
pub enum MoveDestination {
    OwnerDeck { end: crate::rules::DeckEnd, #[serde(default)] shuffle: bool },
    FirstRegion {},
    Attached { host: Entity },
    ActorScore {},
    ActorDeckTop {},
    OwnerHand {},
    ActorHand {},
    ActorAsset { exhausted: bool },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DeathBenefit { Draw(usize), Mill(usize) }

#[derive(Debug, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum TurnRecipients { One(Entity), Controlled { controlled: PlanFilter } }

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AfterMove { pub filter: PlanFilter, pub effects: Vec<Effect> }

#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum MoveEntities { One(Entity), Group(MoveGroup) }
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AttachmentGroup { All, Societies, DestroyedRegions, EnemyOnTarget(usize), WithinPaidCost }

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MoveGroup { TurnDeaths { filter: PlanFilter }, Graveyard { filter: PlanFilter }, OtherRegionCharacters, ChosenRegionOccupants }

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShownBonus {
    pub filter: Option<PlanFilter>,
    pub amount: u32,
}
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
pub enum SealHost { TargetOwnerSociety { slot: usize }, Source {}, Target { slot: usize }, OwnSociety {} }
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SealFrom { MatchingCharacters, Resolving, PlayedSpell, Target, ObservedRumor, Shown, SourceSeal, DeckTop, Source, Graveyard, GraveSource, Hand, HandFaceDown }
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PlaceFrom { EachHand, Hand, HandHidden, FirstDeckCharacter, DeadHost, MarkedGrave, SocietySeals, GraveSource, GraveTarget { slot: usize }, LocalHiddenGraveTarget { slot: usize } }

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PlaceRegion { PaidAttachment, Target }

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SealOwners { All, Enemy }

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChoiceMeta {
    pub kind: String,
    pub title: String,
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SearchSpec {
    #[serde(default)]
    pub or_graveyard: bool,
    pub condition: Option<PlanCondition>,
    #[serde(default)]
    pub each_player: bool,
    pub filter: PlanFilter,
    pub min: usize,
    pub max: usize,
    pub bounds_if: Option<SearchBounds>,
    #[serde(default)]
    pub extra_on_mystic_win: usize,
    #[serde(default)]
    pub advancement_as_top_and_cost: bool,
    pub remainder: Option<SearchRemainder>,
    #[serde(default)]
    pub fixed_max: bool,
    pub count_with_secrecy: Option<usize>,
    #[serde(default)]
    pub cost_by_society_seals: bool,
    #[serde(default)]
    pub cost_by_sacrifices: bool,
    #[serde(default)]
    pub cost_equals_x: bool,
    pub top: Option<usize>,
    pub top_if_higher_secrecy: Option<usize>,
    #[serde(default)]
    pub skip_empty_deck: bool,
    #[serde(default)]
    pub allow_decline: bool,
    pub no_match_journal: Option<String>,
    pub empty_description: Option<String>,
    pub choice_input_error: Option<String>,
    pub destination: SearchDestination,
    pub choice_meta: ChoiceMeta,
    pub description: Option<String>,
    pub completion_journal: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(
    tag = "op",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum SearchDestination {
    TaskRegion {},
    MostEnemies {},
    DeckTop { reveal: String, #[serde(default, rename="afterShuffle")] after_shuffle: bool },
    OwnSociety {},
    ChoosePlacement { host: Option<usize> },
    OwnerGrave {},
    Attach { target: Option<usize> },
    ActorHand {
        reveal: String,
        #[serde(default)]
        preserve_state: bool,
    },
    OriginalRegion {
        #[serde(default)]
        target: Option<usize>,
        hidden: bool,
        #[serde(default)]
        slow: bool,
        reveal: bool,
        missing: MissingRegion,
    },
    Sealed {
        host: Entity,
        missing: MissingHost,
    },
}
#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
pub enum MissingRegion {
    Cancel {},
    KeepInDeck {},
    KeepUnrevealed {},
    Skip { journal: String, error: String },
    SkipAndShuffle { journal: String },
}
#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
pub enum MissingHost {
    Cancel {},
    SkipAndShuffle { journal: String },
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SearchBounds {
    pub condition: PlanCondition,
    pub min: usize,
    pub max: usize,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SearchRemainder { Graveyard, RandomBottom }

impl PlanOp {
    fn fits(&self, slots: usize) -> bool {
        match self {
            PlanOp::KeywordUntilEnd { slot, .. } | PlanOp::DestroyTargetRegionOnMysticWin { slot } => *slot < slots,
            PlanOp::OptionalDraw {} | PlanOp::BottomGraveOrSacrifice {} => true,
            PlanOp::DiscountNext { society, equipment_host_subtitle, .. } => society.is_some() != equipment_host_subtitle.is_some(),
            PlanOp::ChooseRegion { move_target, .. } => move_target.is_none_or(|i| i < slots),
            PlanOp::Apply { effects, revival_if_exhausted, continue_if_destroyed, draw_instead_if, .. } => {
                (slots > 0 || (revival_if_exhausted.is_none() && continue_if_destroyed.is_none() && draw_instead_if.is_none())) && !effects.is_empty() && effects.iter().all(|e| e.fits(slots))
            }
            PlanOp::Search { spec, .. } => {
                spec.min <= spec.max
                    && match spec.destination {
                        SearchDestination::MostEnemies {} | SearchDestination::TaskRegion {} => true,
                        SearchDestination::Sealed { host, .. } => host.fits(slots),
                        SearchDestination::Attach { target } => target.is_none_or(|slot| slot < slots),
                        SearchDestination::ChoosePlacement { host } => host.is_none_or(|i| i < slots),
                        SearchDestination::OriginalRegion { target, .. } => {
                            target.is_none_or(|slot| slot < slots)
                        }
                        SearchDestination::DeckTop { .. } | SearchDestination::OwnSociety {} | SearchDestination::OwnerGrave {}
                        | SearchDestination::ActorHand { .. } => true,
                    }
            }
            PlanOp::Seal { from, host, .. } => (!matches!(from, SealFrom::SourceSeal | SealFrom::Target) || slots > 0) && !matches!(host, SealHost::Target { slot } | SealHost::TargetOwnerSociety { slot } if *slot >= slots),
            PlanOp::SplitRevealedTop { target } => *target < slots,
            PlanOp::MoveCore { target, .. } => target.is_none_or(|i| i < slots),
            PlanOp::ExhaustForTokens { target, .. } => *target < slots,
            PlanOp::DrinkBlood { .. } | PlanOp::RemoveCoreRest {} | PlanOp::SacrificeForSecrecy {} | PlanOp::HideControlled { .. } | PlanOp::OutsideToGrave { .. } | PlanOp::DeployCoreHere {} | PlanOp::CoreToHand {} | PlanOp::InvokeCore {} | PlanOp::ReplaceCore {} | PlanOp::DeployCore { .. } | PlanOp::ShieldCore {} | PlanOp::PayHonorDraw { .. } => true,
            PlanOp::EnterTransformed { target, .. } | PlanOp::PlaceTopCharacterUntilEnd { target } | PlanOp::TakeSecrecyUnlessPaid { target, .. } => *target < slots,
            PlanOp::ChooseMarker { target, markers } => *target < slots && !markers.is_empty(),
            PlanOp::Discard { player, .. } => player.is_none_or(|i| i < slots),
            PlanOp::Repress { player, count, local_characters } => player.is_none_or(|i| i < slots) && [player.is_some(), count.is_some(), local_characters.is_some()].into_iter().filter(|used| *used).count() <= 1,
            PlanOp::Inspect { from: InspectZone::CrisisHandTop } => true,
            PlanOp::Shuffle { .. } | PlanOp::Inspect { .. } => slots >= 1,
            PlanOp::EachPlayer { choices, player, .. } => !choices.is_empty() && player.is_none_or(|i| i < slots),
            PlanOp::Forecast { count, divination_draw, divination, .. } => usize::from(count.is_some()) + usize::from(*divination_draw) + usize::from(*divination) == 1,
            PlanOp::WaiveBattleDamage {} | PlanOp::NextInvestigationWin {} | PlanOp::PlayerGraveBarrier {} | PlanOp::GainHonor { .. } | PlanOp::ReduceWinScore { .. } | PlanOp::ReduceThreat {} | PlanOp::ExhaustForInfluence { .. } | PlanOp::GuessCost {} | PlanOp::GainResource { .. } | PlanOp::AddSecrecy { .. } | PlanOp::ShuffleSeals { .. } => true,
            PlanOp::ShooterDamage { target } | PlanOp::RegionBattle { target } | PlanOp::RemoveSecrecy { target, .. } | PlanOp::AdjustExposure { target } | PlanOp::ReturnOnDeath { target } | PlanOp::ReturnRegionDeaths { target } => *target < slots,
            PlanOp::PlaceCharacter { from: PlaceFrom::GraveTarget { slot } | PlaceFrom::LocalHiddenGraveTarget { slot }, .. }
            | PlanOp::MoveToSourceRegion { target: slot } => *slot < slots,
            PlanOp::PlaceCharacter { region: Some(PlaceRegion::Target), .. } => slots > 0,
            PlanOp::ReplaceDraw {} | PlanOp::RepeatHostMarker {} | PlanOp::NextShownBonus { .. } | PlanOp::CopySpell {} | PlanOp::ChooseDomain {} | PlanOp::PayToReady { .. } | PlanOp::CollectOnSociety {} | PlanOp::RevealLockPayment {} | PlanOp::Form(_) | PlanOp::ProhibitDraw {} | PlanOp::WinRegion {} | PlanOp::DiscardRedraw {} | PlanOp::Draw { .. } | PlanOp::PlaceCharacter { .. } | PlanOp::DestroyLowest {} | PlanOp::PlayOneSealed {} | PlanOp::ExchangeDyingSeal { .. } | PlanOp::FreePlayByRevival {} | PlanOp::ChooseHostReadiness { .. } | PlanOp::MysticContest { .. }
            | PlanOp::RedrawHand {} | PlanOp::SkipNextExtraDraw {} | PlanOp::SealRevealedTop {} | PlanOp::ExhaustAndBarHidden {}
            | PlanOp::GuessKind {} | PlanOp::TopToAsset {} | PlanOp::FacilityUpkeep {} | PlanOp::ChooseRivalSubtypes {} => true,
        }
    }

    pub(crate) fn as_search(&self) -> Option<&SearchSpec> {
        match self {
            Self::Search { spec } => Some(spec),
            _ => None,
        }
    }
}

impl Entity {
    fn fits(self, slots: usize) -> bool {
        match self {
            Self::Host {} | Self::Observed {} | Self::Source {} => true,
            Self::Target { slot } => slot < slots,
        }
    }
}
impl Effect {
    fn fits(&self, slots: usize) -> bool {
        match self {
            Self::RegionCharacters { region, .. } => region.is_none_or(|i| i < slots),
            Self::DestroyMatching { attachments, filter, .. } => attachments.is_some() != filter.is_some()
                && !matches!(attachments, Some(AttachmentGroup::EnemyOnTarget(i)) if *i >= slots),
            Self::GiveControl { player } => player.is_none_or(|i| i < slots),
            Self::ClearInfluence { target: player } => *player < slots,
            Self::RevealUntilEnd { entity } | Self::HideUntilPrepare { entity } | Self::Hide { entity } | Self::Sacrifice { entity } | Self::Destroy { entity } | Self::Blink { entity } | Self::AddMarker { entity, .. } | Self::TransferInfluenceIcons { entity } | Self::Wound { entity, .. } | Self::RemoveWound { entity } | Self::SealDying { host: entity } | Self::Damage { entity, .. } | Self::Exhaust { entity, .. } => entity.fits(slots),
            Self::ControlLockedHost {} => true,
            Self::Generate { region, .. } | Self::PlaceInfluence { region, .. } => !matches!(region, EffectRegion::Target { target } if *target >= slots),
            Self::MoveMarkers { to, .. } => to.fits(slots),
            Self::UntilTurnEnd { entity, .. } => match entity {
                TurnRecipients::One(e) => e.fits(slots),
                TurnRecipients::Controlled { .. } => true,
            },
            Self::Move { entity: MoveEntities::One(entity), to, region, after_move, .. } =>
                entity.fits(slots) && after_move.as_ref().is_none_or(|a| region.is_some() && a.effects.iter().all(|e| e.fits(slots))) && to.is_some() != region.is_some() && region.is_none_or(|slot| slot < slots)
                    && !matches!(to, Some(MoveDestination::Attached { host }) if !host.fits(slots)),
            Self::AddExposure { target } => target.is_none_or(|i| i < slots),
            Self::CopyCharacter { target } | Self::AttachSource { target } => *target < slots,
            Self::Terminate { slot, .. } => *slot < slots,
            Self::Move { entity: MoveEntities::Group(group), to, region, journal, after_move } =>
                after_move.is_none() && region.is_none() && journal.is_none() && match group {
                    MoveGroup::Graveyard { .. } => matches!(to, Some(MoveDestination::ActorHand {})),
                    _ => matches!(to, Some(MoveDestination::OwnerHand {})),
                },
            Self::MarkSurvivingTarget { slot, .. } => *slot < slots,
            Self::RemoveLossControl {} => true,
            Self::If { then, .. } => then.iter().all(|effect| effect.fits(slots)),
            Self::MarkEnemiesInRegions { .. } | Self::DestroyRegion { .. } | Self::Draw { .. } | Self::RevealSelf {} | Self::AddDivination {} | Self::Transform { .. } | Self::WoundMatching { .. } | Self::AddRevival {} | Self::RegionUntilTurnEnd { .. } | Self::ClearSocietyMarks {} | Self::ClearRegionMarkers {} | Self::HostDefenseUntilTurnEnd { .. } | Self::BottomToHand { .. } => true,
        }
    }
}

fn load(
    shards: &[&str],
    printed: &BTreeSet<&str>,
    handwritten: &BTreeMap<String, Definition>,
) -> Result<BTreeMap<String, CardPlan>, String> {
    let mut plans = BTreeMap::new();
    let mut shared_costs = Vec::new();
    for shard in shards {
        let list: Vec<CardPlan> = serde_json::from_str(shard).map_err(|e| e.to_string())?;
        for plan in list {
            let id = plan.id.as_str();
            if !printed.contains(id) {
                return Err(format!("unknown printed card {id}"));
            }
            let base = handwritten.get(id);
            let positioned = match (base, plan.insert_at) {
                (None, None) => plan.fragment.is_none(),
                (Some(d), None) => plan.fragment.as_ref().is_some_and(|part| {
                    plan.abilities.is_empty() && d.abilities.iter().any(|a| a.key == part.key
                        && match (&part.activation, &part.op) {
                            (Some(Activation::Observed(_)), None) => true,
                            (None, Some(op)) => part.at <= a.ops.len() && op.fits(a.targets.len()),
                            _ => false,
                        })
                }),
                (Some(d), Some(i)) => {
                    plan.fragment.is_none() && i <= d.abilities.len()
                        && !plan.abilities.is_empty()
                        && !plan
                            .abilities
                            .iter()
                            .any(|a| d.abilities.iter().any(|b| b.key == a.key))
                }
                _ => false,
            };
            if !positioned || plans.contains_key(id) {
                return Err(format!("duplicate rule provider for {id}"));
            }
            if plan.vanilla != (plan.abilities.is_empty() && plan.traits.is_empty() && plan.continuous.is_empty() && plan.grants.is_empty() && plan.attach_to.is_none() && plan.fragment.is_none()) {
                return Err(format!(
                    "{id}: empty rules require an explicit vanilla marker"
                ));
            }
            let mut keys = BTreeSet::new();
            for (index, a) in plan.abilities.iter().enumerate() {
                if let Some(provider) = &a.costs_from {
                    if !a.costs.is_empty() {
                        return Err(format!("{id}/{}: duplicate cost providers", a.key));
                    }
                    shared_costs.push((id.to_owned(), index, provider.clone()));
                }
                if !keys.insert(&a.key) || a.maximum_modes.is_some_and(|max| max == 0 || max > a.modes.len() || !a.targets.is_empty() || a.modes.iter().any(|m| !m.targets.is_empty())) || (!a.ops.is_empty() && !a.modes.is_empty() || a.ops.is_empty() && a.modes.is_empty() && a.activation != Activation::Play) {
                    return Err(format!("{id}: duplicate or empty ability {}", a.key));
                }
                if a.targets.iter().enumerate().any(|(i, t)| t.host_of.is_some_and(|slot| slot >= i)) {
                    return Err(format!("{id}/{}: invalid attachment slot", a.key));
                }
                if a.maximum_targets.is_some_and(|max| max == 0 || a.targets.len() != 1 || a.targets[0].zone != Zone::Board) {
                    return Err(format!("{id}/{}: invalid board target count", a.key));
                }
                for (op, slots) in a.ops.iter().map(|op| (op, a.targets.len())).chain(
                    a.modes.iter().flat_map(|m| m.ops.iter().map(|op| (op, m.targets.len())))) {
                    if !op.fits(slots) {
                        return Err(format!(
                            "{id}/{}: invalid slot, effect or quantity bounds",
                            a.key
                        ));
                    }
                }
            }
            plans.insert(plan.id.clone(), plan);
        }
    }
    for (id, index, provider) in shared_costs {
        let key = &plans[&id].abilities[index].key;
        let costs = plans.get(&provider)
            .and_then(|p| p.abilities.iter().find(|a| &a.key == key && a.costs_from.is_none()))
            .ok_or_else(|| format!("{id}/{key}: unknown cost provider {provider}"))?.costs.clone();
        plans.get_mut(&id).unwrap().abilities[index].costs = costs;
    }
    Ok(plans)
}

// catalog() itself asks for rule summaries. Read the shared printed JSON before
// projecting those summaries so registry initialization cannot recurse.
static PLANS: OnceLock<BTreeMap<String, CardPlan>> = OnceLock::new();

pub(crate) fn plans() -> &'static BTreeMap<String, CardPlan> {
    // from_persisted may deserialize a program before the first catalog() call.
    crate::rules::definitions();
    PLANS.get().unwrap()
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlanRef {
    pub card: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ability: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mode: Option<usize>,
    pub slot: usize,
}

impl PlanRef {
    pub(crate) fn op(&self) -> &'static PlanOp {
        let plan = &plans()[&self.card];
        match self.ability {
            Some(i) => &self.mode.map_or(&plan.abilities[i].ops, |m| &plan.abilities[i].modes[m].ops)[self.slot],
            None => plan.fragment.as_ref().unwrap().op.as_ref().unwrap(),
        }
    }
    pub(crate) fn cost(&self) -> &'static PlanCost {
        &plans()[&self.card].abilities[self.ability.unwrap()].costs[self.slot]
    }
    pub(crate) fn effects(&self) -> &'static [Effect] {
        let PlanOp::Apply { effects, .. } = self.op() else { unreachable!() };
        effects
    }
    pub(crate) fn search(&self) -> &'static SearchSpec {
        self.op().as_search().unwrap()
    }
    pub(crate) fn filter(&self) -> &'static PlanFilter {
        let ability = &plans()[&self.card].abilities[self.ability.unwrap()];
        self.mode.map_or(&ability.targets, |m| &ability.modes[m].targets)[self.slot].filter.as_ref().unwrap()
    }
}

pub(crate) fn register_plans(
    handwritten: &BTreeMap<String, Definition>,
) -> &'static BTreeMap<String, CardPlan> {
    PLANS.get_or_init(|| {
        let catalog = crate::catalog::printed_json();
        let printed = catalog["cards"].as_array().unwrap().iter().chain(catalog["societies"].as_array().unwrap())
            .map(|v| v["id"].as_str().unwrap())
            .collect();
        load(
            include!(concat!(env!("OUT_DIR"), "/effect_shards.rs")),
            &printed,
            handwritten,
        )
        .unwrap()
    })
}

#[cfg(test)]
#[path = "effect_plan_tests.rs"]
mod tests;
