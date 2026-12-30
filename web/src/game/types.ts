export type Icons = { investigation: number; combat: number; influence: number };
export type CardDefinition = {
  subtitle?: string;
  id: string; name: string; kind: string; additionalKinds?: string[]; type?: string; cost: number; costAppearance?: 'dash' | 'absent';
  loyalty?: string[]; loyaltyText?: string; subtypes?: string[]; color?: string; magic?: string; text: string;
  icons?: { permanent: Icons; temporary: Icons };
  permanentIcons?: Icons; temporaryIcons?: Icons; defense?: number;
  threshold?: number; points?: number; keywords?: string[]; supported?: boolean;
  deckCopyLimit?: number | null; requiredSociety?: string; unlimitedCopiesWith?: string; society?: string;
  ruleTraits?: { spirit?: boolean };
  abilities?: { key: string; label: string; timing: 'standard' | 'fast' | 'actionFast'; triggered: boolean; costs?: unknown[] }[];
};
export type SocietyDefinition = CardDefinition & {
  kind: 'society';
  subtitle?: string;
  printedCost?: null;
  startingHand: number;
  deckConstraints: ({ kind: 'oneColorNeutral' } | { kind: 'purpleNeutralSpiritDream' } | { kind: 'purpleOnly' } | { kind: 'grayNeutralOrNoMagic' }
    | { kind: 'yellowNeutral'; domain?: string; exceptions?: string[] }
    | { kind: 'colorNeutral'; color: string; domain?: string | null }
    | { kind: 'offColorMaximum'; color: string; count: number }
    | { kind: 'minimumSubtitle'; subtitle: string; count: number } | { kind: 'colorOrSubtype'; color: string; subtype: string }
    | { kind: 'minimumColor'; color: string; count: number } | { kind: 'greenNeutralOrPrintedHumanCombat' } | {kind:'shoggoth'} | {kind:'blueNeutralOrPrintedVampireSlave'|'blueYellowNeutralOrPrintedVampireSpecter'} | {kind:'notStartingSociety' | 'coldMountainOffColorMaximum' | 'clockmakersOffColorMaximum' | 'redNeutralOrPrintedDisasterTimeFate' | 'grayYellowNeutralOrPrintedAgentMediaInternet' | 'blackWhiteNeutralCorpse' | 'blackNeutralOrDeath' | 'redPurpleNeutral' | 'blueGreenNeutral'})[];
  unresolvedAbilities: Record<string, string>;
};
export type Card = {
  chosenNumber?: number;
  namedCharacter?: string;
  chosenSubtype?: string;
  permanentDefenseMarkers?: number;
  currentEnemySpellProtection?: boolean;
  currentDomains?: { magic: string; count: number }[];
  currentKill?: number;
  currentGuard?: number;
  currentWound?: number;
  currentRetreat?: boolean;
  convertedTemporaryIcons?: Icons;
  currentSpiritProtection?: boolean;
  currentDamagePrevention?: boolean;
  currentPrintedDefense?: number;
  currentRenown?: boolean;
  currentLeader?: boolean;
  currentCombatGlory?: boolean;
  currentMobility?: boolean;
  currentPublic?: boolean;
  currentMobilitySource?: string;
  currentBarrier?: boolean;
  currentSubtypes?: string[];
  instanceId: string; cardId?: string; name: string; owner: string; controller: string;
  kind: string; region?: number; exhausted: boolean; faceDown: boolean;
  cost?: number; costAppearance?: 'dash' | 'absent'; effectiveCost?: number; text?: string; icons?: Icons; defense?: number; damage?: number;
  shield?: number; wounds?: number; timeMarkers?: number; color?: string; magic?: string;
  teamInfluence?: [number, number];
  lockMarkers?: number; chargeMarkers?: number; meditationMarkers?: number;
  permanentCombatMarkers?: number;
  permanentInvestigationMarkers?: number;
  usedOncePerGame?: string[];
};
export type Attachment = Card & { hostId: string };
export type SealedCard = Card & { hostId: string };
export type Action = {
  seat?: number; occupied?: boolean;
  amount?: number;
  kind: string; cardId?: string; targetId?: string; region?: number; option?: string;
  abilityId?: string; costSelected?: string[];
  choiceId?: string; selected?: string[]; top?: string[]; bottom?: string[];
  allocations?: Record<string, number>;
  deckDraft?: import('./deckLibrary').DeckDraft;
  windowId?: string; intentId?: string; action?: Action; step?: number;
};
export type LegalAction = Action & { amountRange?: { min: number; max: number }; id: string; label: string; description?: string; sourceZoneId?: string };
export type Choice = {
  id: string; kind: string; title: string; description: string; playerId: string;
  options: { id: string; label: string; card?: Card }[];
  previewCards?: Card[];
  min?: number; max?: number; amount?: number; allowDecline?: boolean;
};
export type Player = {
  isBot?: boolean;
  botDifficulty?: 'standard' | 'master';
  honor?: number;
  id: string; seat: number; name: string; team: number; deckId: string;
  deckName?: string;
  ready: boolean; eliminated: boolean; handCount: number; deckCount: number; score: number;
  destructionMarkers?: number;
  stepResources?: number;
  assetUsed?: boolean;
};
export type Region = {
  currentSubtypes?: string[];
  id: string; index: number; cardId: string; name: string; threshold: number;
  points: number; influence: number[]; characters: Card[];
  iconsByTeam?: [Icons, Icons];
  skipConfrontation?: boolean;
  destroyed?: boolean;
};
export type StackEffect = {
  id: string; label: string; controller: string; cardId?: string; targetId?: string;
  abilityId?: string; targets?: string[]; region?: number;
  resolutionState?: 'awaitingResponses' | 'resolving';
  targetSummaries?: {
    instanceId: string; label: string; kind: string; owner?: string; controller?: string; region?: number;
    valid: boolean; status: 'valid' | 'missing' | 'changed' | 'guardAccepted'; invalidReason?: string;
  }[];
};
export type ResponseIntentWindow = {
  id: string; stackTopId: string; holderTeam: number;
  members: { playerId: string; status: 'undecided' | 'composing' | 'passed'; deadlineMs?: number }[];
  canBegin: boolean; myIntentId?: string;
  /** Display-only source summaries; absent on retained kernels. */
  previewSources?: Pick<LegalAction, 'kind' | 'cardId' | 'abilityId'>[];
};
export type PassRecord = {
  id: string; version: number; playerId: string; playerName: string; turn: number;
  phase: string; step: string; region: { index: number; instanceId: string; name: string } | null;
  responseWindowId?: string; reason: 'pass' | 'response' | 'cancelResponse' | 'timeout';
};
export type View = {
  headquarters?: { id: string; playerId: string; name: string; cards: Card[] }[];
  coreZones?: { playerId: string; definition: string; card: Card | null; rest: number }[];
  revealedHands?: { playerId: string; cards: Card[] }[];
  roomId: string; inviteCode: string; version: number; mode: 'duel' | 'teams';
  status: 'lobby' | 'playing' | 'finished'; you: string; players: Player[];
  firstTeam: number; activeTeam: number; priorityTeam: number; turn: number;
  phase: string; step: string; winScore: number; teamWinScores?: [number, number]; winnerTeam?: number;
  regions: Region[]; hand: Card[]; assets: Card[]; graveyard: Card[]; scoreCards: Card[];
  privateDeckTop?: Card;
  privateInspections?: { sourceInstanceId: string; region: number; cards: Card[] }[];
  attachments?: Attachment[];
  sealedCards?: SealedCard[];
  societyZones?: { sideStory?: string; extraSideStory?: string; id: string; playerId: string; card: Card | null; exposure?: number; secrecy?: number; handLimit?: number }[];
  stack: StackEffect[];
  pendingChoice: Choice | null;
  choiceContext?: { kind: 'actionDeclaration'; action: Action } | { kind: 'move'; instanceId: string } | { kind: 'trigger'; instanceId: string; abilityId: string };
  waitingChoice?: { playerId: string; title: string; kind: string } | null;
  legalActions: LegalAction[]; log: { version: number; text: string }[];
  chronicle?: { turn: number; version: number; text: string }[];
  passHistory?: PassRecord[];
  practice?: { branch: number; steps: { version: number; turn: number; label: string; passed?: boolean }[] };
  versions: { rules: string; cardPool: string; engine: string };
  worldDeckCount?: number;
  yourDeck?: import('./deckLibrary').DeckDraft | null;
  serverNowMs?: number;
  responseWindow?: ResponseIntentWindow | null;
  pause?: { pausedAtMs: number; pausedBy: number };
  canPause?: boolean;
};
export type Deck = { id: string; name: string; description: string; cardCount: number; cards: { cardId: string; count: number }[] };
export type Catalog = { rulesVersion: string; cardPoolVersion: string; engineVersion: string; decks: Deck[]; cards: CardDefinition[];
  societies?: SocietyDefinition[];
  deckBuildRules?: { minimumCards: number; serviceCardCapacity: number; societySupported: boolean } };
export type Session = { roomId: string; inviteCode: string; token: string; seat: number; view: View };
export type SavedSession = Omit<Session, 'view'>;
