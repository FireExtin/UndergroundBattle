import { StackCardLabel } from './PressToRead';
import { useDialogFocus } from './useDialogFocus';
import { ActionButtons, ObjectActionButtons, actionLabel, costsOf, costHint } from './ActionButtons';
import { TableHeader, teamName } from './TableHeader';
import { PlayerMat } from './PlayerMat';
import { RegionTile, regionLeader, regionAwake } from './RegionTile';
export { RoomLobby } from './RoomLobby';
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import type { CSSProperties, ReactNode } from 'react';
import { instanceTag, CardContent, CardTile, sameNameTags, visibleCard } from './CardTile';
import { ChoicePanel, mulliganSummary } from './ChoicePanel';
import { createChoiceDraftStore, reconcileChoiceDraft } from './choiceDraftStorage';
import { AutoPass } from './AutoPass';
import { ReadModal } from './ReadModal';
import { ResponseWindow, StackCues, StackTargets } from './ResponseWindow';
import { LatestPass } from './PassHistory';
import { TargetArrows } from './TargetArrows';
import { ReplayActions, ReplayPlayer, type Replay } from './Replay';
import { ChronicleExport } from './Chronicle';
import { cityCue, cue, unlockSound } from './sound';
import { RecentLog } from './ActionTicker';
import { phaseLabel, regionLabel } from './phaseLabel';
export { phaseLabel } from './phaseLabel';
import { actionSource, groupObjectActions } from './objectActions';
import { actionHints } from './actionHints';
import { cardScanUrl } from './cardScans';
import type { ObjectActionGroup } from './objectActions';
import './table.css';
import { Globe, MiniCity } from './Theatre';
import { useCardMotion } from './cardMotion';
import { isCity } from './cityPaint';
import { CityAir, lookAround } from './CityScene';
import { useHandDrag, BattleForecast, Matchup, FloatingCard } from './HandDrag';
import './veil.css';
import './world.css';
import { AstralBoard } from './AstralBoard';
import './astral.css';
import './midnight.css';
import { emblemState, isEmblem } from './SeatResources';
import { PracticeHistory } from './PracticeHistory';
import { PlayBar } from './PlayBar';
import './play.css';
import { tablecloth } from './tablecloth';
import { ArchivePresentation } from './ArchivePresentation';
import type { Action, Attachment, SealedCard, Card, CardDefinition, Catalog, LegalAction, Player, View } from './types';

export type Surface = 'midnight'|'astral'|'classic';
type TableProps = { token?: string; spectatorTeam?: number; preview?: {surface:Surface; snow?:boolean; setSurface:(s:Surface)=>void}; onRematch?: () => void; recoveryNotices?: ReactNode; view: View; catalog: Catalog | null; busy: boolean; uncertain?: boolean; connection?: 'connecting' | 'online' | 'offline'; modalPaused?: boolean; onAction: (action: Action) => void; autoPassEnabled?: boolean; onAutoPassEnabledChange?: (enabled: boolean) => void; onAutoPassActivityChange?: (active: boolean) => void };

export function Table(props: TableProps) {
  const [replay, setReplay] = useState<Replay>();
  if (replay && props.view.status !== 'finished') setReplay(undefined);
  if (replay) return <ReplayTable replay={replay} catalog={props.catalog} close={() => setReplay(undefined)} />;
  // Even equal versions/instance IDs in another room or seat start a new local interaction.
  return <ArchivePresentation.Provider value><TableSurface openReplay={setReplay} key={JSON.stringify([props.view.roomId, props.view.you])} {...props} /></ArchivePresentation.Provider>;
}

export function ReplayTable({ replay, catalog, close }: { replay: Replay; catalog: Catalog | null; close: () => void }) {
  return <ArchivePresentation.Provider value><ReplayPlayer replay={replay} close={close}>{view =>
    <TableSurface key={view.you} view={view} catalog={catalog} spectatorTeam={view.players.find(p => p.id === view.you)?.team ?? 0}
      connection="online" busy={false} onAction={() => {}} />}
  </ReplayPlayer></ArchivePresentation.Provider>;
}

function TableSurface({ openReplay, token, spectatorTeam, preview, onRematch, recoveryNotices, view, catalog, busy, uncertain = false, connection = 'connecting', modalPaused = false, onAction: submitAction, autoPassEnabled: autoPassPreference = false, onAutoPassEnabledChange = () => {}, onAutoPassActivityChange }: TableProps & { openReplay?: (r: Replay) => void }) {
  const watching = spectatorTeam !== undefined;
  const branch = view.practice?.branch;
  const [seenBranch, setSeenBranch] = useState(branch);
  const [history, setHistory] = useState<{ step?: number }>();
  const historyOpen = !!history;
  const [readingRecords, setReadingRecords] = useState(false);
  const canRewind = view.status === 'playing' && !!view.practice?.steps.length && !view.pause && !busy && !uncertain && connection === 'online';
  const openHistory = (step?: number) => {
    setManualEpoch(i => i + 1);
    setHistory({ step });
  };
  // A restored decision must stay put, even after a reload. Keep preferences for other rooms.
  const [manualAfterRewind, setManualAfterRewind] = useState(!!view.practice?.branch);
  const autoPassEnabled = autoPassPreference && !manualAfterRewind;
  const [manualEpoch, setManualEpoch] = useState(0);
  const [passFrame, setPassFrame] = useState<string>();
  const livePassFrame = JSON.stringify([view.roomId, view.you, branch, view.version]);
  const passDialog = useRef<HTMLElement>(null);
  const actionRound = view.status === 'playing' && view.phase === 'action' && view.step.startsWith('team:') && !view.stack.length && !view.responseWindow;
  const confirmedPass = passFrame === livePassFrame && actionRound && !view.pause && !modalPaused && !busy && !uncertain
    && connection === 'online' && view.legalActions.find(action => action.kind === 'pass');
  useDialogFocus(passDialog, !!confirmedPass, () => setPassFrame(undefined));
  const dispatch = (action: Action) => {
    setManualEpoch(value => value + 1);
    if (preview || (nearby && action.kind !== 'beginResponse')) closeInspector();
    submitAction(action);
  };
  const onAction = (action: Action) => {
    if (action.kind === 'pass' && actionRound) {
      setManualEpoch(value => value + 1);
      setPassFrame(livePassFrame);
    } else dispatch(action);
  };
  const choiceDraftStore = useMemo(() => watching ? undefined : createChoiceDraftStore(view.roomId, view.you, view.practice?.branch), [watching, view.roomId, view.you, view.practice?.branch]);
  useEffect(() => { reconcileChoiceDraft(choiceDraftStore, view.pendingChoice); }, [choiceDraftStore, view.pendingChoice]);
  const [selectedCard, setSelectedCard] = useState<string | null>(null);
  const declaration = view.pendingChoice && ['actionDeclaration', 'target', 'mulligan'].includes(view.pendingChoice.kind) ? view.pendingChoice : null;
  const boardPick = useRef<{ choose: (id: string) => void; submit: (decline?: boolean) => void; clear: () => void }>(null);
  const [{ ids: choiceSelected, valid: choiceValid }, setChoiceSelected] = useState<{ ids: string[]; valid: boolean }>({ ids: [], valid: false });
  const [selectedTarget, setSelectedTarget] = useState<string | null>(null);
  const [selectedRegion, setSelectedRegion] = useState<number | null>(null);
  const [previewRegion, setPreviewRegion] = useState<number | null>(null);
  const [hoveredCard, setHoveredCard] = useState<string | null>(null);
  const [reading, setReading] = useState<{ instanceId: string; roomId: string; viewerId: string; privateDeckTop?: boolean; privateJz46Choice?: string; privateJc057Choice?: string; privateInspection?: { sourceInstanceId: string; region: number } } | null>(null);
  const [draft, setDraft] = useState<{ key: string; actionFrame: string | null; responseFrame: string | null; regionId?: string } | null>(null);
  const [targetNotice, setTargetNotice] = useState('');
  const submittedDraft = useRef(false);
  const tableRoot = useRef<HTMLElement>(null);
  const [dismissedSpot, setDismissedSpot] = useState<string | null>(null);
  const [foldedPanel, setFoldedPanel] = useState<string | null>(() => window.innerWidth < 900 || preview?.snow ? 'actions' : null);
  const [docked, setDocked] = useState<string | null>(null);
  const [small, setSmall] = useState(() => window.innerWidth < 900 || window.innerHeight <= 540);
  useEffect(() => {
    const query = window.matchMedia?.('(max-width:899px), (max-height:540px)');
    const resize = () => setSmall(query.matches);
    query?.addEventListener('change', resize);
    return () => query?.removeEventListener('change', resize);
  }, []);
  const nextFocus = useRef<'targets' | 'actions' | 'confirm' | null>(null);
  const definitions = useMemo(() => new Map<string, CardDefinition>([...(catalog?.cards || []), ...(catalog?.societies || [])].map(card => [card.id, card])), [catalog]);
  const activeRegions = view.regions.filter(region => region.cardId !== '');
  const attachments = view.attachments || [];
  const sealedCards = view.sealedCards || [];
  const societyCards = view.players.flatMap(player => {
    const card = view.societyZones?.find(zone => zone.playerId === player.id)?.card;
    return card ? [card] : [];
  });
  const coreCards = (view.coreZones || []).flatMap(zone => zone.card ? [zone.card] : []);
  const headquartersCards = (view.headquarters || []).flatMap(zone => zone.cards);
  const allCards = [...headquartersCards, ...view.hand, ...view.assets, ...view.graveyard, ...view.scoreCards, ...(view.revealedHands || []).flatMap(hand => hand.cards), ...view.regions.flatMap(region => region.characters), ...attachments, ...sealedCards, ...societyCards, ...coreCards].map(item => visibleCard(item, view.you));
  const presentedIds = new Set([...allCards.map(card => card.instanceId), ...view.players.map(player => player.id), ...activeRegions.map(region => region.id), ...(view.societyZones || []).map(zone => zone.id), ...view.stack.map(effect => effect.id)]);
  // Same-name tags cover table pieces only; revealed hands remain text readers.
  const sameNames = sameNameTags([...headquartersCards, ...view.hand, ...view.assets, ...view.graveyard, ...view.scoreCards, ...view.regions.flatMap(region => region.characters), ...attachments, ...societyCards]);
  const tagFor = (item: Card) => sameNames.get(item.instanceId);
  const zoneOf = (item: Card) => {
    const within = (cards: Card[]) => cards.some(candidate => candidate.instanceId === item.instanceId);
    const home = view.regions.find(candidate => within(candidate.characters));
    const mounted = attachments.find(candidate => candidate.instanceId === item.instanceId);
    return home ? regionLabel(home.index, view.regions) : mounted ? `附属${mounted.region !== undefined ? ` · ${regionLabel(mounted.region, view.regions)}` : ''}`
      : within(headquartersCards) ? '集团总部' : within(view.hand) ? '你的手牌' : within(view.assets) ? '资产区' : within(view.graveyard) ? '墓地' : within(view.scoreCards) ? '计分区' : within(societyCards) ? '秘社区' : within(coreCards) ? '核心区' : undefined;
  };
  const playerName = (id: string) => view.players.find(player => player.id === id)?.name || (id === 'world' ? '世界牌库' : id === 'independent' ? '独立' : '玩家');
  // Shown only when it adds a distinction the tile cannot: differing control or a same-name instance.
  const objectContext = (item: Card) => {
    const tag = tagFor(item);
    if (item.controller === item.owner && !tag) return undefined;
    return [`${playerName(item.owner)} 拥有${item.controller !== item.owner ? ` · ${playerName(item.controller)} 操控` : ''}`, zoneOf(item), tag && `同名对象 #${tag}`].filter(Boolean).join(' · ');
  };
  const unavailable = (action: Action) => !!action.targetId && !presentedIds.has(action.targetId)
    || action.region !== undefined && !activeRegions.some(region => region.index === action.region);
  const card = allCards.find(item => item.instanceId === selectedCard);
  const hover = allCards.find(item => item.instanceId === hoveredCard);
  const readCard = (item: Card) => setReading({ instanceId: item.instanceId, roomId: view.roomId, viewerId: view.you,
    privateJz46Choice: view.pendingChoice?.kind === 'jz46-hidden-inspect' && !item.faceDown
      && view.pendingChoice.previewCards?.some(front => front.instanceId === item.instanceId && front.cardId === item.cardId)
      ? view.pendingChoice.id : undefined,
    privateJc057Choice: view.pendingChoice?.kind === 'jc057-hand-inspect' && !item.faceDown
      && view.pendingChoice.previewCards?.some(front => front.instanceId === item.instanceId && front.cardId === item.cardId)
      ? view.pendingChoice.id : undefined });
  const stackCard = (effect: View['stack'][number]): Card | undefined => {
    const def = effect.cardId && definitions.get(effect.cardId);
    if (!effect.cardId) return;
    return { instanceId: effect.id, cardId: effect.cardId, name: def ? def.name : effect.label,
      kind: def ? def.kind : 'spell', owner: effect.controller, controller: effect.controller,
      exhausted: false, faceDown: false };
  };
  const readStack = (effect: View['stack'][number]) => effect.cardId ? () => setReading({
    instanceId: effect.id, roomId: view.roomId, viewerId: view.you,
  }) : undefined;
  const readingEffect = view.stack.find(effect => effect.id === reading?.instanceId);
  const readingRegion = activeRegions.find(item => item.id === reading?.instanceId);
  const regionCard: Card | undefined = readingRegion ? { instanceId: readingRegion.id, cardId: readingRegion.cardId, name: readingRegion.name, kind: 'region', owner: view.you, controller: view.you, exhausted: false, faceDown: false } : undefined;
  // An open reader resolves only against the latest authorized projection, never an old face payload.
  const readingCard = reading?.roomId === view.roomId && reading.viewerId === view.you
    ? reading.privateJc057Choice
      ? view.pendingChoice?.kind === 'jc057-hand-inspect' && view.pendingChoice.id === reading.privateJc057Choice
        ? view.pendingChoice.previewCards?.map(item => visibleCard(item, view.you)).find(item => item.instanceId === reading.instanceId) : undefined
      : reading.privateInspection
      ? view.privateInspections?.find(group => group.sourceInstanceId === reading.privateInspection?.sourceInstanceId && group.region === reading.privateInspection.region)
        ?.cards.map(item => visibleCard(item, view.you)).find(item => item.instanceId === reading.instanceId)
      : reading.privateJz46Choice
      ? view.pendingChoice?.kind === 'jz46-hidden-inspect' && view.pendingChoice.id === reading.privateJz46Choice
        ? view.pendingChoice.previewCards?.map(item => visibleCard(item, view.you)).find(item => item.instanceId === reading.instanceId) : undefined
      : reading.privateDeckTop
      ? view.privateDeckTop?.instanceId === reading.instanceId ? visibleCard(view.privateDeckTop, view.you) : undefined
      : allCards.find(item => item.instanceId === reading.instanceId)
      || view.pendingChoice?.options.map(option => option.card && visibleCard(option.card, view.you)).find(item => item?.instanceId === reading.instanceId)
      || view.pendingChoice?.previewCards?.map(item => visibleCard(item, view.you)).find(item => item.instanceId === reading.instanceId)
      || regionCard || (readingEffect && stackCard(readingEffect)) : undefined;
  const selectedSociety = view.societyZones?.find(zone => zone.card?.instanceId === card?.instanceId);
  const attachedCards = card ? attachments.filter(item => item.hostId === (selectedSociety?.id || card.instanceId)) : [];
  const attachmentContext = (item: Attachment, includeInstance = true) => {
    const host = allCards.find(candidate => candidate.instanceId === item.hostId);
    const hostRegion = activeRegions.find(candidate => candidate.id === item.hostId);
    const hostSociety = view.societyZones?.find(zone => zone.id === item.hostId);
    return `${playerName(item.owner)} 拥有${item.controller !== item.owner ? ` · ${playerName(item.controller)} 操控` : ''} · 附着于 ${hostSociety ? `${playerName(hostSociety.playerId)} 的秘社` : hostRegion ? `地区${hostRegion.name}` : host ? `${playerName(host.owner)} 的${host.name}` : '宿主'}${item.region !== undefined ? ` · ${regionLabel(item.region, view.regions)}` : ''}${includeInstance && tagFor(item) ? ` · 同名对象 #${tagFor(item)}` : ''}`;
  };
  const selectedAttachment = attachments.find(item => item.instanceId === selectedCard);
  const readingAttachment = attachments.find(item => item.instanceId === readingCard?.instanceId);
  const readingSealed = sealedCards.find(item => item.instanceId === readingCard?.instanceId);
  const sealedContext = (item: SealedCard) => {
    const host = view.regions.flatMap(region => region.characters).find(candidate => candidate.instanceId === item.hostId);
    return `${playerName(item.owner)} 拥有 · 场外封印牌 · ${host ? `载体 ${host.name} · ${playerName(host.controller)} 操控` : '原载体当前未显示'}`;
  };
  const societyContext = (item: Card) => {
    const zone = view.societyZones?.find(zone => zone.card?.instanceId === item.instanceId);
    return zone ? `${view.players.find(player => player.id === zone.playerId)?.name || '玩家'}的秘社区 · 不属于地区` : undefined;
  };
  const region = activeRegions.find(item => item.index === selectedRegion);
  const you = view.players.find(player => player.id === view.you);
  const yourTeam = spectatorTeam ?? you?.team ?? 0;
  const teammates = view.players.filter(player => player.team === yourTeam).sort((a, b) => a.seat - b.seat);
  const opponents = view.players.filter(player => player.team !== yourTeam).sort((a, b) => a.seat - b.seat);
  useEffect(() => { if (selectedCard && !card) { setSelectedCard(null); setSelectedTarget(null); } }, [selectedCard, card]);
  useEffect(() => { if (selectedRegion !== null && !region) setSelectedRegion(null); }, [selectedRegion, region]);
  useEffect(() => { if (reading && !readingCard) setReading(null); }, [reading, readingCard]);
  useEffect(() => { setPreviewRegion(null); }, [view.version, selectedCard]);
  const sourceActions = view.legalActions.filter(action => action.kind !== 'choose' && selectedCard && actionSource(action) === selectedCard);
  const groups = groupObjectActions(sourceActions);
  const sourceDefinition = card?.cardId ? definitions.get(card.cardId) : undefined;
  const badge = card && !card.faceDown && isEmblem(card.currentSubtypes ?? sourceDefinition?.subtypes);
  const ownSociety = view.societyZones?.find(zone => zone.playerId === view.you)?.id;
  const responseWindow = view.responseWindow;
  const stackTop = view.stack.at(-1);
  const responseDecision = responseWindow?.members.find(member => member.playerId === view.you);
  const previewDeadlineKey = responseWindow && responseDecision?.status === 'undecided'
    && typeof responseDecision.deadlineMs === 'number' && typeof view.serverNowMs === 'number'
    && Number.isFinite(responseDecision.deadlineMs) && Number.isFinite(view.serverNowMs)
    ? JSON.stringify([responseWindow.id, responseWindow.stackTopId, responseDecision.deadlineMs]) : null;
  // Opening details can remount the quick controls without a new clock sample.
  const responseSampledAt = useMemo(() => performance.now(), [previewDeadlineKey, view.serverNowMs]);
  const [expiredPreviewDeadline, setExpiredPreviewDeadline] = useState<string | null>(null);
  useEffect(() => {
    if (!previewDeadlineKey || view.pause) return;
    // Same trusted server deadline used by the response controls. This only
    // removes a display hint; it never posts a command or starts an intent.
    const timer = window.setTimeout(() => setExpiredPreviewDeadline(previewDeadlineKey),
      Math.max(0, responseDecision!.deadlineMs! - view.serverNowMs!));
    return () => window.clearTimeout(timer);
  }, [previewDeadlineKey, responseDecision?.deadlineMs, view.serverNowMs, !!view.pause]);
  const previewDeadlineExpired = !!previewDeadlineKey && (expiredPreviewDeadline === previewDeadlineKey
    || responseDecision!.deadlineMs! <= view.serverNowMs!);
  // Peer decisions advance the revision without ending this player's composing intent.
  const responseFrame = view.status === 'playing' && responseWindow?.myIntentId
    && responseWindow.stackTopId === stackTop?.id && stackTop?.resolutionState !== 'resolving'
    && responseWindow.members.some(member => member.playerId === view.you && member.status === 'composing')
    ? JSON.stringify([responseWindow.id, responseWindow.stackTopId, responseWindow.holderTeam, responseWindow.myIntentId]) : null;
  // Teammates can act in the same window. Keep the draft only while its window,
  // source, ability/mode/cost group and selected destination remain authoritative.
  const actionFrame = view.status === 'playing' && !responseWindow
    ? JSON.stringify([view.turn, view.phase, view.step, view.activeTeam, view.priorityTeam,
      view.stack.map(effect => [effect.id, effect.resolutionState])]) : null;
  const sameDraftFrame = draft && (draft.responseFrame ? draft.responseFrame === responseFrame
    : !!draft.actionFrame && draft.actionFrame === actionFrame);
  const activeGroup = draft && sameDraftFrame && card && !view.pendingChoice && !view.waitingChoice
    ? groups.find(group => group.key === draft.key) : undefined;
  const destinations = activeGroup?.actions || (groups.length === 1 ? sourceActions : []);
  const selectedIds = new Set(declaration ? choiceSelected : [selectedCard, selectedTarget].filter((id): id is string => id !== null));
  const targetIds = new Set(declaration ? declaration.options.map(o => o.id) : destinations.filter(action => action.cardId === selectedCard && action.targetId && (selectedRegion === null || action.region === selectedRegion)).map(action => action.targetId!));
  const regionIds = new Set(destinations.filter(action => action.cardId === selectedCard && action.region !== undefined && (!selectedTarget || action.targetId === selectedTarget)).map(action => action.region!));
  const actionBusy = busy || uncertain || !!view.pendingChoice || !!view.waitingChoice;
  const hints = actionHints(view, allCards, definitions, actionBusy || connection !== 'online' || !!activeGroup || previewDeadlineExpired);
  if(preview)for(const unit of allCards){
    if(hints.cards.has(unit.instanceId))hints.cards.set(unit.instanceId,
      unit.region===undefined?'派遣':unit.faceDown?'翻开':'收回');
  }
  const validSelection = (!selectedTarget && selectedRegion === null) || !!activeGroup?.actions.some(action => !unavailable(action)
    && (!selectedTarget || action.targetId === selectedTarget)
    && (selectedRegion === null || action.region === selectedRegion && draft?.regionId === region?.id));
  useEffect(() => {
    if (draft && !activeGroup) {
      setDraft(null); setSelectedTarget(null); setSelectedRegion(null);
      setTargetNotice('牌桌已更新，请重新选择动作与目标。');
    } else if (activeGroup && !validSelection) {
      setSelectedTarget(null); setSelectedRegion(null);
      setTargetNotice('所选目标已失效，请重新选择目标。');
    }
  }, [draft, activeGroup, validSelection]);
  const beginTargeting = (group: ObjectActionGroup) => {
    if (actionBusy) return;
    setDocked(null);
    submittedDraft.current = false;
    const [action] = group.actions;
    const host = badge && group.actions.length === 1 && action.abilityId === 'attach' && action.targetId === ownSociety ? ownSociety : null;
    nextFocus.current = host || (!action.targetId && action.region === undefined) ? 'confirm' : 'targets';
    setDraft({ key: group.key, actionFrame, responseFrame });
    setSelectedTarget(host ?? null); setSelectedRegion(null); setTargetNotice(''); setHoveredCard(null);
  };
  const cancelTargeting = () => { setFoldedPanel(null); nextFocus.current = 'actions'; setDraft(null); setSelectedTarget(null); setSelectedRegion(null); setTargetNotice(needsTarget || needsRegion ? '已取消选目标，可选择其他动作。' : '已取消，可选择其他动作。'); };
  const selectCard = (id: string, stackGroup?: ObjectActionGroup) => {
    setDocked(null);
    setFoldedPanel(null);
    setManualEpoch(value => value + 1);
    if (declaration && targetIds.has(id)) {
      if (!busy && !uncertain && !view.pause) boardPick.current?.choose(id);
      return;
    }
    if (stackGroup || (selectedCard && targetIds.has(id) && presentedIds.has(id))) {
      const matching = stackGroup || activeGroup || (groups.length === 1 ? groups[0] : undefined);
      if (matching && !actionBusy) {
        if (!activeGroup) beginTargeting(matching);
        nextFocus.current = 'confirm';
        setSelectedTarget(id); setHoveredCard(null); return;
      }
    }
    if (activeGroup) { setTargetNotice('此对象不是当前动作的合法目标，请点选高亮对象或取消。'); return; }
    setSelectedCard(id); setSelectedTarget(null); setSelectedRegion(null); setDraft(null); setTargetNotice('');
  };
  const selectRegion = (index: number) => {
    if (declaration && targetIds.has(`region:${index}`)) { selectCard(`region:${index}`); return; }
    setDocked(null);
    setFoldedPanel(null);
    if (!activeRegions.some(item => item.index === index)) return;
    setManualEpoch(value => value + 1);
    if (activeGroup) {
      if (!actionBusy && regionIds.has(index)) {
        nextFocus.current = 'confirm';
        setDraft(current => current && { ...current, regionId: activeRegions.find(item => item.index === index)?.id });
        setSelectedRegion(index); setTargetNotice('');
      }
      else setTargetNotice('此地区不是当前动作的合法目标，请点选高亮对象或取消。');
      return;
    }
    setSelectedCard(null); setDraft(null);
    setSelectedRegion(index); setSelectedTarget(null);
    cityCue(activeRegions.find(item => item.index === index)!.name);
  };
  const clearSelection = () => { setSelectedCard(null); setSelectedTarget(null); setSelectedRegion(null); setDraft(null); setTargetNotice(''); };
  // A card picked last turn is not what you are looking at now.
  useEffect(() => { setSelectedCard(null); setSelectedTarget(null); setSelectedRegion(null); setDraft(null); }, [view.turn]);
  const globalActions = view.legalActions.filter(action => !['choose', 'deck', 'ready', 'start', 'restart'].includes(action.kind)
    && (actionSource(action) ? !allCards.some(card => card.instanceId === actionSource(action)) && !activeRegions.some(region => region.id === actionSource(action))
      : !activeRegions.some(region => region.index === action.region)));
  const cardActions = sourceActions;
  // A card picked only to read closes itself once the table moves on, so it never parks over a region.
  const readOnlyPick = !!card && !cardActions.length && !activeGroup;
  const wasReadOnlyPick = useRef(false);
  useEffect(() => { if (wasReadOnlyPick.current && readOnlyPick) clearSelection(); }, [view.version]);
  useEffect(() => { wasReadOnlyPick.current = readOnlyPick; });
  const lastHandCharacterToAsset = card?.kind === 'character' && view.hand.some(item => item.instanceId === selectedCard) && view.hand.filter(item => item.kind === 'character').length === 1 && cardActions.some(action => action.kind === 'asset' && action.cardId === selectedCard);
  const regionActions = region ? view.legalActions.filter(action => action.kind !== 'choose' && (actionSource(action) === region.id || (!actionSource(action) && action.region === selectedRegion))) : [];
  const playerOptions = activeGroup || groups.length === 1 ? view.players.filter(player =>
    targetIds.has(player.id) && destinations.some(action => action.targetId === player.id && !unavailable(action))
  ) : [];
  const noSacrifice = card?.cardId === 'JZ54' && !!selectedTarget
    && !view.regions.some(r => r.characters.some(c => c.controller === selectedTarget && !c.faceDown));
  const playerPicker = playerOptions.length > 0 && !declaration && <div className="st-player-picker" role="group" aria-label="选择目标玩家">
    {card?.cardId === 'JZ54' && <>
      <small>结算时，由该玩家从自己操控的正面角色中选一个牺牲。</small>
      {noSacrifice && <small className="world-warning" role="status">该玩家目前没有正面角色。若结算时仍没有，仪式将不会牺牲角色。</small>}
    </>}
    {playerOptions.map(player => <button key={player.id} type="button" className="hg-button" disabled={actionBusy} aria-pressed={player.id===selectedTarget}
      data-opponent={player.team!==yourTeam} onClick={()=>selectCard(player.id)}>
      {player.id===view.you?'自己':player.team===yourTeam?'队友':'对方'} · {player.name}
    </button>)}
  </div>;
  const stackGroups = declaration ? [undefined] : activeGroup ? [activeGroup] : groups;
  const stackOptions = [...view.stack].reverse().flatMap(effect => stackGroups.filter(group =>
    group ? group.actions.some(action => action.targetId === effect.id && !unavailable(action)
      && (selectedRegion === null || action.region === selectedRegion)) : targetIds.has(effect.id)
  ).map(group => ({ effect, group })));
  const stackPicker = stackOptions.length > 0 && <div className="st-player-picker st-stack-picker" role="group" aria-label="选择堆叠中的目标">
    <small>选择堆叠中的卡牌 / 效果：</small>
    {stackOptions.map(({ effect, group }) => <button key={JSON.stringify([group?.key, effect.id])} type="button" className="hg-button hg-stack-target-pick"
      disabled={declaration ? busy || uncertain || !!view.pause : actionBusy} aria-pressed={selectedIds.has(effect.id)}
      onClick={() => selectCard(effect.id, group)}>
      {!activeGroup && groups.length > 1 && group && group.label + ' → '}堆叠 · {effect.label}（{playerName(effect.controller)}）
    </button>)}
  </div>;
  const hasTargetPicker = playerPicker || stackPicker;
  const needsTarget = !!activeGroup?.actions.some(action => action.targetId);
  const needsRegion = !!activeGroup?.actions.some(action => action.region !== undefined);
  const missingDestinations = !!activeGroup?.actions.some(unavailable);
  const matchingActions = validSelection ? activeGroup?.actions.filter(action => !unavailable(action) && (!needsTarget || action.targetId === selectedTarget) && (!needsRegion || action.region === selectedRegion)) || [] : [];
  const deployDefinition = matchingActions[0]?.kind === 'deploy' && card?.cardId ? definitions.get(card.cardId) : undefined;
  const printed = deployDefinition?.icons?.permanent ?? deployDefinition?.permanentIcons;
  const current = region?.iconsByTeam?.[yourTeam];
  const chosenTarget = allCards.find(item => item.instanceId === selectedTarget);
  const chosenTag = chosenTarget && tagFor(chosenTarget);
  const chosenZone = chosenTarget && chosenTag ? zoneOf(chosenTarget) : undefined;
  const chosenStack = view.stack.find(effect => effect.id === selectedTarget);
  const targetLabel = chosenTarget ? `${view.players.find(player => player.id === chosenTarget.owner)?.name || '玩家'}的${chosenTarget.name}${chosenTag ? ` #${chosenTag}${chosenZone ? ` · ${chosenZone}` : ''}` : ''}`
    : chosenStack ? `堆叠 · ${chosenStack.label}`
    : view.players.find(player => player.id === selectedTarget)?.name || ((view.societyZones || []).some(zone => zone.id === selectedTarget) ? `${playerName(view.societyZones!.find(zone => zone.id === selectedTarget)!.playerId)}的秘社` : selectedTarget ? '所选目标' : '尚未选择');
  const confirmTarget = (action: Action) => {
    if (!activeGroup || actionBusy || submittedDraft.current || unavailable(action)) return;
    const legal = matchingActions.find(candidate => candidate.id === (action as LegalAction).id);
    if (!legal) return;
    const range = legal.amountRange;
    if (range && (action.amount === undefined || !Number.isSafeInteger(action.amount) || action.amount < range.min || action.amount > range.max)) return;
    submittedDraft.current = true;
    setDraft(null); setSelectedTarget(null); setSelectedRegion(null);
    onAction(range ? { ...legal, amount: action.amount } : legal);
  };
  const focusTarget = () => {
    if (window.innerWidth < 900) setFoldedPanel(panelKey);
    const target = tableRoot.current?.querySelector<HTMLElement>('[data-card-targeted="true"], [data-player-target], [data-region-available="true"] .hg-region-center');
    target?.focus(); target?.scrollIntoView?.({ block: 'start', inline: 'nearest' });
  };
  useLayoutEffect(() => {
    const focus = nextFocus.current;
    nextFocus.current = null;
    if (!focus || readingCard || view.pendingChoice || modalPaused) return;
    const bar = tableRoot.current?.querySelector<HTMLElement>('.play-bar');
    if (bar) {
      const button = focus === 'targets'
        ? tableRoot.current?.querySelector<HTMLElement>('.hg-arena :is([data-card-targeted=true],[data-player-target],[data-region-targeted=true] .hg-region-center)')
        : bar.querySelector<HTMLButtonElement>('.hg-button-action');
      button?.focus({ preventScroll: true });
      if (focus === 'targets') button?.scrollIntoView?.({ block: 'nearest', inline: 'nearest' });
      return;
    }
    if (focus === 'actions') tableRoot.current?.querySelector<HTMLButtonElement>('[data-object-action]')?.focus();
    else if (focus === 'confirm' && matchingActions.length) tableRoot.current?.querySelector<HTMLButtonElement>('[aria-label="确认目标行动"] button')?.focus();
    else if (focus === 'targets' && playerPicker) tableRoot.current?.querySelector<HTMLButtonElement>('.st-player-picker button')?.focus();
    else focusTarget();
  });
  useEffect(() => {
    if (readingCard || modalPaused || historyOpen || view.pendingChoice || (!activeGroup && !selectedCard && selectedRegion === null)) return;
    const escape = (event: KeyboardEvent) => {
      if (event.key !== 'Escape' || event.defaultPrevented) return;
      event.preventDefault();
      if (activeGroup) cancelTargeting();
      else closeInspector();
    };
    document.addEventListener('keydown', escape);
    return () => document.removeEventListener('keydown', escape);
  });
  const choiceAction = view.legalActions.find(action => action.kind === 'choose' && (!action.choiceId || action.choiceId === view.pendingChoice?.id));
  const choicePlayer = view.pendingChoice?.playerId || view.waitingChoice?.playerId;
  const choiceName = view.players.find(player => player.id === choicePlayer)?.name;
  const status = view.status === 'finished' ? '对局已结束' : view.pendingChoice ? '请你完成选择' : view.waitingChoice ? `等待 ${choiceName || '另一位玩家'}：${view.waitingChoice.title}` : view.legalActions.length ? `轮到你参与行动${you ? `（${yourTeam === view.firstTeam ? '先手' : '后手'}）` : ''}` : `等待 ${teamName(view.priorityTeam, view)} 行动`;
  const myTurn = view.status === 'playing' && !view.pause && (!!view.pendingChoice || (!view.waitingChoice && view.legalActions.some(action => action.kind !== 'inspect-hidden')));
  const cloth = useMemo(() => tablecloth(view, definitions, yourTeam), [view, definitions, yourTeam]);
  const waitKey = view.status === 'playing' && !myTurn ? status : '';
  const [waitSince, setWaitSince] = useState(() => Date.now());
  const [clock, setClock] = useState(() => Date.now());
  useEffect(() => { setWaitSince(Date.now()); }, [waitKey]);
  const supportsStage=typeof ResizeObserver!=='undefined' && typeof CanvasRenderingContext2D!=='undefined';
  const [closeup,setCloseup]=useState<number|null>(()=>preview?.snow?view.regions.find(r=>r.name==='京都')!.index:null);
  const [boardFailed,setBoardFailed]=useState(false);
  const [liveSurface,setLiveSurface]=useState<Surface>(()=>{
    const saved=localStorage.getItem('hegemony.board');
    return saved==='classic'||saved==='astral'?saved:'midnight';
  });
  const surface=supportsStage && !boardFailed ? preview?.surface ?? liveSurface : 'classic';
  const midnight=surface==='midnight', astral=surface!=='classic';
  const taskDistrict=midnight&&region?.cardId&&definitions.get(region.cardId)?.additionalKinds?.includes('task');
  function changeSurface(next:Surface) {
    setBoardFailed(false);
    setCloseup(null);
    if(preview)preview.setSurface(next);
    else {
      localStorage.setItem('hegemony.board',next);
      setLiveSurface(next);
    }
  }
  useLayoutEffect(()=>{
    if(view.pendingChoice || (activeGroup && !selectedTarget && selectedRegion===null))setCloseup(null);
  },[view.pendingChoice,activeGroup?.key,selectedTarget,selectedRegion]);
  const focused=astral && activeRegions.some(r=>r.index===closeup) ? closeup : null;
  const stageRegions=focused===null ? view.regions : activeRegions.filter(r=>r.index===focused);
  const [world, setWorld] = useState(() => localStorage.getItem('hegemony.world') !== 'flat');
  const [quality, setQuality] = useState<'auto' | 'low' | 'high'>('auto');
  const moods = { normal: '标准', fast: '快速', off: '关闭' };
  const [motion, setMotion] = useState<keyof typeof moods>(() => {
    if (preview?.snow) return 'normal';
    const saved = localStorage.getItem('hegemony.motion');
    return saved === 'fast' || saved === 'off' ? saved : 'normal';
  });
  const controls = <span className="world-controls">
    {supportsStage && <label className="table-finish">
      <select aria-label="牌桌风格" value={surface} onChange={e=>changeSurface(e.target.value as Surface)}>
        <option value="midnight">午夜牌桌</option>
        <option value="astral">星盘 3D</option>
        <option value="classic">经典</option>
      </select>
    </label>}
    {astral && <label className="table-finish">
      <select aria-label="牌桌画质" value={quality} onChange={e => setQuality(e.target.value as typeof quality)}>
        <option value="auto">自动</option>
        <option value="low">流畅</option>
        <option value="high">高清</option>
      </select>
    </label>}
    {!astral && <button type="button" aria-pressed={world} aria-label="立体城市" onClick={() => {
      localStorage.setItem('hegemony.world', world ? 'flat' : '3d'); setWorld(!world);
    }}>{world ? '3D' : '全景'}</button>}
    <button type="button" title={midnight?'切换动效速度与城市天气':'切换动效速度'} onClick={() => {
      const next = motion === 'normal' ? 'fast' : motion === 'fast' ? 'off' : 'normal';
      if (!preview?.snow) localStorage.setItem('hegemony.motion', next);
      setMotion(next);
    }}>{midnight && motion==='off' ? '▷ 动效已关' : '动效·'+moods[motion]}</button>
  </span>;
  useEffect(unlockSound, []);
  const scoreTotal = view.players.reduce((sum, player) => sum + player.score, 0);
  const lastScore = useRef(scoreTotal);
  useEffect(() => { if (scoreTotal > lastScore.current) cue('score'); lastScore.current = scoreTotal; }, [scoreTotal]);
  const myActionTurn = view.status === 'playing' && view.phase === 'action' && view.activeTeam === you?.team ? view.turn : 0;
  const lastActionTurn = useRef(myActionTurn);
  useEffect(() => { if (myActionTurn && myActionTurn !== lastActionTurn.current) cue('turn'); lastActionTurn.current = myActionTurn; }, [myActionTurn]);
  useCardMotion(tableRoot, view, headquartersCards, astral, motion);
  useLayoutEffect(() => {
    nextFocus.current = null;
    submittedDraft.current = false;
  }, [branch]);
  const [idleHints, setIdleHints] = useState(() => localStorage.getItem('hegemony.idleHints') !== 'off');
  const saveIdleHints = (on: boolean) => { localStorage.setItem('hegemony.idleHints', on ? 'on' : 'off'); setIdleHints(on); };
  // Idle on your own turn with nothing selected: after 15 s glow the playable cards, after 30 s spell out the steps.
  const idleKey = !preview && idleHints && myTurn && !view.pendingChoice && !activeGroup && selectedCard === null && selectedRegion === null ? String(view.version) : '';
  const [idleSince, setIdleSince] = useState(() => Date.now());
  useEffect(() => { setIdleSince(Date.now()); }, [idleKey]);
  useEffect(() => {
    if (!idleKey) return;
    const root = tableRoot.current!, poke = () => setIdleSince(Date.now());
    root.addEventListener('pointerdown', poke); root.addEventListener('keydown', poke);
    return () => { root.removeEventListener('pointerdown', poke); root.removeEventListener('keydown', poke); };
  }, [idleKey]);
  const ticking = !!(waitKey || idleKey);
  useEffect(() => { if (!ticking) return; const timer = setInterval(() => setClock(Date.now()), 1000); return () => clearInterval(timer); }, [ticking]);
  const waited = Math.max(0, Math.floor((clock - waitSince) / 1000));
  const idle = idleKey ? Math.floor((clock - idleSince) / 1000) : 0;
  const idleStage = idle >= 30 ? 2 : idle >= 15 ? 1 : 0;
  const [sealCount, setSealCount] = useState(0);
  const wasMyTurn = useRef('');
  // Stamp the seal once when your team's action step begins, not after every action inside it.
  const myStep = !(preview && midnight) && myActionTurn ? `${view.turn}:${view.step}` : '';
  useEffect(() => { if (myStep && myStep !== wasMyTurn.current) setSealCount(count => count + 1); wasMyTurn.current = myStep; }, [myStep]);
  const handResources = you ? view.assets.filter(card => card.controller === you.id && !card.exhausted).length + (you.stepResources ?? 0) : 0;
  const blockedReason = (card: Card) => hints.cards.has(card.instanceId) || view.status !== 'playing' ? undefined
    : !myTurn ? '未轮到你行动'
    : (card.effectiveCost ?? card.cost ?? 0) > handResources ? `费用不足（需 ${card.effectiveCost ?? card.cost}，可用 ${handResources}）`
    : '当前时机不能打出';
  const handIds = new Set(view.hand.map(item => item.instanceId));
  const selectedCost = card?.effectiveCost ?? card?.cost ?? sourceDefinition?.cost;
  const handSelection = card && handIds.has(card.instanceId);
  const printCost = card?.cost ?? sourceDefinition?.cost;
  const badgeInHand = badge && handSelection;
  const badgeBudget = badgeInHand && <p>打出 {selectedCost} 费 · 可用 {handResources}{!!sourceDefinition?.loyalty?.length && ' · 忠诚 ' + sourceDefinition.loyalty.join(' ')}</p>;
  const costChange = handSelection && !card.costAppearance && printCost !== undefined && selectedCost !== undefined
    && selectedCost !== printCost && <p>正面费用 {printCost} → {selectedCost} · 可用 {handResources}</p>;
  const showShortfall = !badgeInHand && !costChange && !preview && myTurn && !view.pendingChoice && !activeGroup && card && handIds.has(card.instanceId)
    && !card.costAppearance && selectedCost !== undefined && selectedCost > handResources && sourceActions.every(action => action.kind === 'asset');
  const idleOptions = allCards.filter(item => hints.cards.has(item.instanceId)).sort((a, b) => Number(handIds.has(b.instanceId)) - Number(handIds.has(a.instanceId)))
    .slice(0, 3).map(item => `${visibleCard(item, view.you).name}（${hints.cards.get(item.instanceId)!.replace('候选·', '')}）`);
  const canPass = view.legalActions.some(action => action.kind === 'pass');
  const onlyPass = canPass && !idleOptions.length && !hints.types.length;
  const browsingOnly = view.status !== 'playing' || !view.legalActions.some(action => action.kind !== 'choose') || !!view.waitingChoice;
  const handGuide = myTurn && view.phase === 'action' && !view.pendingChoice && !activeGroup && handResources === 0 && view.legalActions.some(a => a.kind === 'asset')
    ? '本回合尚未建资产：点手牌选「建立资产」获 +1 费用'
    : myTurn && view.phase === 'action' && !view.pendingChoice && !activeGroup && view.hand.some(c => isEmblem(c.currentSubtypes ?? definitions.get(c.cardId || '')?.subtypes) && view.legalActions.some(a => a.kind === 'play' && a.cardId === c.instanceId))
      ? '手中有徽记可挂秘社，每回合可免费横置减费'
    : '';
  const nextStep = view.status === 'finished' ? '本局已结束，可回顾牌桌' : view.pendingChoice ? `下一步：${view.pendingChoice.title}` : view.waitingChoice ? `等待 ${choiceName || '另一位玩家'} 完成选择，可浏览牌桌` : activeGroup ? matchingActions.length ? '下一步：确认所选目标，或取消' : `下一步：点选高亮${needsTarget && !selectedTarget ? '目标' : '地区'}，或取消` : previewDeadlineExpired ? '等待服务器确认响应窗口' : responseWindow?.canBegin ? '下一步：选择连锁以查看并确认响应，或让过' : !view.legalActions.length ? `等待 ${teamName(view.priorityTeam, view)} 行动，可浏览牌桌` : view.legalActions.length === 1 && globalActions[0]?.kind === 'pass' ? '下一步：让过，推进当前窗口' : card && groups.length ? '选择这张牌的用法' : handGuide ? `建议：${handGuide}` : societyCards.length ? '下一步：点选手牌、角色、附属、秘社或地区查看动作' : '下一步：点选手牌、角色、附属或地区查看动作';
  const candidateStatus = view.pause ? '牌桌已暂停'
    : busy || uncertain || connection !== 'online' ? '正在同步，候选提示暂时收起'
    : view.pendingChoice || view.waitingChoice ? '先完成当前选择，暂不提示卡牌行动'
    : activeGroup ? '正在选目标；虚线框标出当前动作的合法目标'
    : previewDeadlineExpired ? '响应决定时间已到，等待服务器确认'
    : hints.types.length ? `${hints.preview ? '响应候选' : '当前候选'}：${hints.types.join('、')}${hints.preview ? '；先选择“连锁”再提交' : ''}`
    : responseWindow?.canBegin ? '先选择“连锁”，再查看响应候选'
    : '当前没有卡牌候选行动，可查看下方窗口操作';
  const inspectionActions = view.legalActions.filter(action => action.kind === 'inspect-hidden');
  const privateInspectionControls = <>{!!inspectionActions.length && <section className="hg-private-inspection" aria-label="监控员检视动作"><strong>监控员 · 检视暗藏者</strong><p>可以随时检视，不消耗行动权。</p><ActionButtons actions={inspectionActions} busy={busy || uncertain || connection !== 'online' || !!view.pause} onAction={onAction} /></section>}{(view.privateInspections || []).map(group => <section key={`${group.sourceInstanceId}:${group.region}`} className="hg-private-inspection" aria-label="监控员私密检视">
    <strong>监控员 · 地区 {group.region + 1} · 仅你可见</strong><p>检视不会令暗藏者现身。</p>
    <div className="hg-private-inspection-buttons">{group.cards.map(front => <button key={front.instanceId} type="button" className="hg-small-read"
      aria-label={`查看已检视暗藏者 ${instanceTag(front.instanceId)}，监控员 ${instanceTag(group.sourceInstanceId)}`}
      onClick={() => setReading({ instanceId: front.instanceId, roomId: view.roomId, viewerId: view.you, privateInspection: { sourceInstanceId: group.sourceInstanceId, region: group.region } })}>
      查看已检视正面 #{instanceTag(front.instanceId)}
    </button>)}</div>
  </section>)}</>;
  const renderMat = (player: Player) => <PlayerMat ownTeam={yourTeam} key={player.id} player={player} view={view} catalog={catalog} definitions={definitions} candidateHints={hints.cards} responsePreview={hints.preview} selectedIds={selectedIds} targetIds={highlightedTargets} picking={!!activeGroup || !!declaration} tagFor={tagFor} onCard={selectCard} onPreview={setHoveredCard} onReadDeckTop={() => { if (view.privateDeckTop) setReading({ instanceId: view.privateDeckTop.instanceId, roomId: view.roomId, viewerId: view.you, privateDeckTop: true }); }} />;
  const panelKey = view.pendingChoice?.id || view.responseWindow?.id || (view.status === 'finished' ? 'finished' : 'actions');
  useEffect(() => {
    if (!midnight || panelKey !== 'actions' || view.stack.length || card || region || activeGroup) return;
    const compact = window.matchMedia?.('(max-width:899px), (max-height:540px)');
    const fold = () => { if (compact.matches) setFoldedPanel('actions'); };
    compact?.addEventListener('change', fold);
    return () => compact?.removeEventListener('change', fold);
  }, [midnight, panelKey, view.stack.length, card, region, activeGroup]);
  function closeInspector() {
    clearSelection();
    if ((preview || midnight) && window.innerWidth < 900 && !view.stack.length) setFoldedPanel('actions');
  }
  const { drag, handlers } = useHandDrag(view, actionBusy || !!activeGroup || !!view.pause || connection !== 'online' || modalPaused, (source, drop) => {
    setManualEpoch(value => value + 1);
    setDocked(null);
    setFoldedPanel(null);
    clearSelection();
    setSelectedCard(source.instanceId);
    setHoveredCard(null);
    if (drop.kind === 'asset') {
      setTargetNotice('确认建立资产后，此牌将离开手牌。');
      return;
    }
    const options = groupObjectActions(view.legalActions.filter(a => a.cardId === source.instanceId && (drop.targetId ? a.kind === 'activate' || a.kind === 'play' : a.kind === drop.kind) && a.targetId === drop.targetId && !unavailable(a)))
      .filter(group => group.actions.some(a => a.region === drop.region));
    if (options.length !== 1) { setTargetNotice('请选择要使用的行动与费用。'); return; }
    submittedDraft.current = false;
    nextFocus.current = 'confirm';
    setDraft({ key: options[0].key, actionFrame, responseFrame, regionId: activeRegions.find(item => item.index === drop.region)?.id });
    if (drop.targetId) setSelectedTarget(drop.targetId);
    else setSelectedRegion(drop.region!);
  }, readCard);
  const highlightedTargets = drag ? new Set(drag.actions.flatMap(a => a.targetId ? [a.targetId] : [])) : targetIds;
  const draggedDefinition = drag && definitions.get(drag.card.cardId || '');
  const commandBody = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => { commandBody.current!.scrollTop = 0; }, [panelKey, selectedCard, selectedRegion]);
  const atWindow = !!stackTop && responseWindow?.stackTopId === stackTop.id
    && (responseDecision?.status === 'undecided' || !!responseFrame);
  // Only move a staged decision out of the drawer when every option is on the table.
  const localChoice = declaration && choiceAction && declaration.options.length > 0 && declaration.options.every(({ id }) =>
    view.stack.some(effect => effect.id === id) || view.players.some(p => p.id === id) || view.hand.some(c => c.instanceId === id)
    || view.societyZones?.some(zone => zone.id === id) || attachments.some(a => a.instanceId === id && !a.faceDown
      && isEmblem(a.currentSubtypes ?? definitions.get(a.cardId || '')?.subtypes) && view.societyZones?.some(zone => zone.id === a.hostId))
    || stageRegions.some(r => id === `region:${r.index}` || r.characters.some(c => c.instanceId === id))) ? declaration : null;
  const eligible = !watching && !preview && typeof ResizeObserver !== 'undefined' && view.status === 'playing'
    && !view.pause && (!!localChoice || (!view.pendingChoice && !view.waitingChoice));
  const hasSource = !!(groups.length || regionActions.length);
  const inspectHere = readOnlyPick && !!card && ((badge && !!selectedAttachment) || handIds.has(card.instanceId));
  const nearby = eligible && docked !== panelKey && (hasSource || inspectHere || atWindow || !!localChoice);
  const expanded = foldedPanel !== panelKey && !(nearby && small);
  const showDetails = () => { setDocked(panelKey); setFoldedPanel(null); };
  const quickBusy = actionBusy || connection !== 'online' || modalPaused;
  const mulligan = localChoice?.kind === 'mulligan';
  const choiceAnchor = choiceSelected.at(-1) || localChoice?.options[0].id;
  const place = mulligan ? {} : localChoice && choiceAnchor
    ? choiceAnchor.startsWith('region:') ? { district: Number(choiceAnchor.slice(7)) } : { id: choiceAnchor }
    : selectedRegion !== null && !selectedTarget
    ? { district: selectedRegion }
    : { id: selectedTarget || selectedCard || undefined, stack: atWindow };
  const destination = [selectedTarget && targetLabel, region?.name].filter(Boolean).join(' · ');
  const single = matchingActions.length === 1 && !matchingActions[0].amountRange ? matchingActions[0] : null;
  const sacrifice = single && costsOf(single, sourceDefinition).includes('SacrificeSource');
  const attach = badge && single?.abilityId === 'attach';
  const barTitle = mulligan ? '起手换牌 · 点选要换掉的手牌' : localChoice ? localChoice.title : activeGroup
    ? attach ? `${card?.name} → ${destination}` : destination ? `${activeGroup.label} → ${destination}` : activeGroup.label
    : hasSource || inspectHere || selectedCard && hints.preview && hints.cards.has(selectedCard)
      ? card?.name || region?.name || '' : stackTop?.label || '';
  const choosingResponse = atWindow && selectedCard && hints.preview && hints.cards.has(selectedCard);
  const showRule = card && !card.faceDown && groups.some(group =>
    group.actions[0].abilityId && /(?:^|：)(?:快速|标准)行动$/.test(group.label));
  const mulliganHint = mulligan && localChoice ? mulliganSummary(localChoice.options, choiceSelected, definitions) : null;
  const quickBar = nearby && !drag && !readingCard && !modalPaused && <PlayBar anchor={place}
    title={barTitle} onDetails={showDetails} onClose={!activeGroup && !localChoice && (card || region) ? closeInspector : undefined}>
    {stackPicker}
    {localChoice ? <>{mulliganHint && <p className="hg-mulligan-hint" data-tone={mulliganHint.tone} role="status">{mulliganHint.text}</p>}<div className="bar-row">
      <span role="status">已选 {choiceSelected.length} / {localChoice.max ?? localChoice.options.length}</span>
      {choiceSelected.length > 0 ? <button type="button" className="hg-button hg-button-quiet" disabled={busy || uncertain} onClick={() => boardPick.current?.clear()}>取消选择</button>
        : !mulligan && localChoice.allowDecline && <button type="button" className="hg-button hg-button-quiet" disabled={busy || uncertain || connection !== 'online'} onClick={() => boardPick.current?.submit(true)}>跳过</button>}
      <button type="button" className="hg-button hg-button-action" disabled={busy || uncertain || !choiceValid || connection !== 'online'}
        onClick={() => boardPick.current?.submit(mulligan && !choiceSelected.length)}>
        {mulligan ? choiceSelected.length ? `换掉 ${choiceSelected.length} 张` : '保留全部手牌' : '确认选择'}
      </button>
    </div></> : activeGroup ? <>
      {noSacrifice && <p>该玩家目前没有正面角色可牺牲。</p>}
      {sacrifice && <p role="status">{card?.name} · {costHint(single, sourceDefinition)}</p>}
      {attach && <p>支付 {selectedCost} 费 · 结算后点席位旁的徽记发动</p>}
      {targetNotice && <p role="status">{targetNotice}</p>}
      <div className="bar-row">
        {!selectedTarget && playerPicker}
        {single ? <button type="button" className="hg-button hg-button-action" data-action-id={single.id}
          aria-label={`确认 · ${actionLabel(single, activeRegions)}`} title={single.description}
          disabled={quickBusy} onClick={() => confirmTarget(single)}>确认{sacrifice ? '牺牲' : attach ? '打出' : single.kind === 'deploy' ? '派遣' : single.kind === 'conceal' ? '秘密派遣' : ''}</button>
          : matchingActions.length ? <ActionButtons confirm actions={matchingActions} busy={quickBusy} onAction={confirmTarget} regions={activeRegions}/>
          : !hasTargetPicker || selectedTarget ? <span role="status">点选高亮{needsTarget && !selectedTarget ? '目标' : '地区'}</span> : null}
        <button type="button" className="hg-button hg-button-quiet" onClick={cancelTargeting}>取消</button>
      </div>
    </> : hasSource ? <>
      {showRule && card.text && <p className="bar-rule">{card.text}</p>}
      {badgeBudget || costChange}
      {badgeInHand && sourceActions.every(action => action.kind === 'asset') && <p>现在只能建立资产，想留作徽记请保留这张手牌。</p>}
      {lastHandCharacterToAsset && <p>转为资产后，手中将没有角色。</p>}
      {showShortfall && <p>正面费用 {selectedCost} · 当前可用 {handResources}</p>}
      {card ? <ObjectActionButtons groups={groups} source={sourceDefinition} busy={quickBusy} onSelect={beginTargeting}
        onAction={onAction} regions={activeRegions} unavailable={unavailable}/>
        : <ActionButtons actions={regionActions} busy={quickBusy} onAction={onAction} regions={activeRegions} unavailable={unavailable}/>}
    </> : <>
      {inspectHere && card && <>
        {badge && selectedAttachment ? <p>{playerName(card.controller)} · {emblemState(card)}
          {card.controller === view.you && !card.exhausted && card.text !== '' && !choosingResponse && ' · 此刻没有可发动的能力'}</p>
          : !atWindow && <>{badgeBudget || costChange}<p>{blockedReason(card)}</p></>}
        {card.text && !choosingResponse && <p className="bar-rule">{card.text}</p>}
        {atWindow && <p>响应「{stackTop.label}」{choosingResponse && ' · 点连锁后选择行动'}</p>}
      </>}
      {atWindow && <ResponseWindow compact sampledAt={responseSampledAt} view={view} definitions={definitions} yourTeam={yourTeam} busy={busy} uncertain={uncertain} connection={connection}
        onAction={onAction} onReadStack={readStack(stackTop)} onSelectCard={selectCard}/>}
    </>}
  </PlayBar>;
  const stackDetails = useRef<HTMLDetailsElement>(null);
  const showStack = () => {
    showDetails();
    stackDetails.current!.open = true;
    requestAnimationFrame(() => stackDetails.current?.querySelector('summary')?.focus());
  };
  const panelTitle = view.pendingChoice ? '待完成的选择' : view.responseWindow || astral && view.stack.length ? '响应窗口' : view.status === 'finished' ? '对局结果' : '行动栏';
  const dockTitle = midnight && panelTitle === '响应窗口' && view.stack.length > 1 ? `响应 · ${view.stack.length} 层` : panelTitle;
  const passOnly = view.legalActions.length === 1 && !autoPassEnabled;
  const quickPass = astral && !expanded && !view.responseWindow && !view.pause && view.status === 'playing'
    && !view.pendingChoice && !view.waitingChoice && connection === 'online'
    && (passOnly || small && !preview && !card && !region && !drag && !view.stack.length && view.legalActions.length > 1)
    ? globalActions.find(a => a.kind === 'pass') : undefined;
  const spotTop = view.stack.at(-1);
  const [traceId, setTraceId] = useState<string>();
  const traced = view.stack.find(effect => effect.id === traceId) ?? spotTop;
  const stackRoles = useMemo(() => {
    const roles = new Map<string, 'threat' | 'ally'>();
    if (view.status !== 'playing' || view.pendingChoice || !traced) return roles;
    const actorTeam = view.players.find(player => player.id === traced.controller)?.team;
    const role: 'threat' | 'ally' = actorTeam !== undefined && actorTeam !== yourTeam ? 'threat' : 'ally';
    const ids = traced.targetSummaries?.length
      ? traced.targetSummaries.filter(target => target.valid).map(target => target.instanceId)
      : traced.targets || [];
    for (const id of ids) roles.set(id, role);
    return roles;
  }, [view.status, view.pendingChoice, view.players, traced, yourTeam]);
  const routeTarget = selectedTarget ?? (selectedRegion !== null ? `region:${selectedRegion}` : null);
  const route = activeGroup && selectedCard && routeTarget && selectedCard !== routeTarget
    ? { from: selectedCard, to: routeTarget } : undefined;
  const spotlight = !watching && !astral && !!spotTop && view.status === 'playing' && !view.pendingChoice && view.players.find(player => player.id === spotTop.controller)?.team !== yourTeam && dismissedSpot !== spotTop.id && !selectedCard && !selectedRegion;
  const responseLayer = <div className={`hg-response-layer ${view.stack.length ? 'hg-response-layer-active' : ''}${spotlight ? ' hg-spotlight' : ''}`} data-spotlight={spotlight || undefined}>{stackPicker}{spotlight && spotTop && <>
    <header className="hg-spotlight-heading"><span>对手打出</span><button type="button" className="hg-link-button" onClick={() => setDismissedSpot(spotTop.id)}>收起到右下 ›</button></header>
    {spotTop.cardId && cardScanUrl(spotTop.cardId) && <figure className="hg-spotlight-card"><img src={cardScanUrl(spotTop.cardId)} alt={spotTop.label} /></figure>}</>}<ResponseWindow showActions={!watching && (!quickBar || hasSource || !!activeGroup)} sampledAt={responseSampledAt} view={view} definitions={definitions} yourTeam={yourTeam} busy={busy} uncertain={uncertain} connection={connection} targetIds={highlightedTargets} selectedIds={selectedIds} onPickTarget={selectCard} onReadStack={spotTop && readStack(spotTop)} onAction={onAction} onSelectCard={id => { setFoldedPanel(null); setManualEpoch(value => value + 1); clearSelection(); setSelectedCard(id); }} />{view.stack.length > 1 && <details ref={stackDetails} open={view.stack.slice(0, -1).some(effect => highlightedTargets.has(effect.id)) || undefined} className="hg-stack"><summary>{midnight?'堆顶之后，依次结算':'其余待结算效果'} · {view.stack.length - 1}</summary><ol start={midnight?2:1}>{[...view.stack].reverse().slice(1).map(effect => <li key={effect.id} tabIndex={0} data-stack-targetable={highlightedTargets.has(effect.id) || undefined} onMouseEnter={() => setTraceId(effect.id)} onMouseLeave={() => setTraceId(undefined)} onFocus={() => setTraceId(effect.id)} onBlur={() => setTraceId(undefined)}><StackCardLabel label={effect.label} onRead={readStack(effect)} /><small>{view.players.find(player => player.id === effect.controller)?.name}</small>{highlightedTargets.has(effect.id) && <button type="button" className="hg-button hg-stack-target-pick" aria-pressed={selectedIds.has(effect.id)} onClick={() => selectCard(effect.id)}>{selectedIds.has(effect.id) ? '已选此堆叠目标' : '点此选择'}</button>}<StackCues effect={effect} view={view} definitions={definitions} yourTeam={yourTeam} /><StackTargets effect={effect} view={view} /></li>)}</ol></details>}</div>;
  // Reset interaction state before rendering a restored branch. Keep the GPU scene alive:
  // re-creating it here can consume most of the decision clock on a slow device.
  if (seenBranch !== branch) {
    setSeenBranch(branch);
    setReadingRecords(false);
    setHistory(undefined);
    setManualAfterRewind(!!branch);
    clearSelection();
    setReading(null);
    setHoveredCard(null);
    setPreviewRegion(null);
    setTraceId(undefined);
    setCloseup(null);
    setDocked(null);
    setFoldedPanel(small ? 'actions' : null);
    setDismissedSpot(null);
    setChoiceSelected({ ids: [], valid: false });
  }
  return <main ref={tableRoot} data-surface={surface} data-trial={!!preview} data-astral={astral} data-closeup={focused!==null} data-world={world} data-motion={motion} data-winner={view.status === 'finished' ? view.winnerTeam : undefined} data-dragging={!!drag} className={`hg-table veil hg-table-${view.mode}`} data-panel-open={expanded} data-my-turn={myTurn} data-idle={idleStage || undefined} style={{ '--mine-a': `var(--cloth-${cloth.mine[0]})`, '--mine-b': `var(--cloth-${cloth.mine[1]})`, '--mine-tint': `var(--tint-${cloth.mine[0]})`, '--mine-tint-b': `var(--tint-${cloth.mine[1]})`, '--theirs-a': `var(--cloth-${cloth.theirs[0]})`, '--theirs-b': `var(--cloth-${cloth.theirs[1]})`, '--theirs-tint': `var(--tint-${cloth.theirs[0]})`, '--theirs-tint-b': `var(--tint-${cloth.theirs[1]})` } as CSSProperties} data-cloth={`${cloth.mine.join('-')}/${cloth.theirs.join('-')}`}>{sealCount > 0 && <div key={sealCount} className="hg-turn-seal" aria-hidden="true"><span>轮到你（{yourTeam === view.firstTeam ? '先手' : '后手'}）</span></div>}
    <TableHeader view={view} yourTeam={yourTeam} selfName={you?.name} actionTurn={myActionTurn} status={status} waited={waitKey ? waited : undefined}
      trialMidnight={!!preview && midnight} compact={small && !preview} readCard={readCard}
      onReview={canRewind ? openHistory : undefined} onReading={setReadingRecords}>{controls}</TableHeader>
    <div className="hg-arena">
    {boardFailed && <p role="status" className="astral-unavailable">立体场景无法显示，已切回经典牌桌。</p>}
    {astral && <AstralBoard key={surface} midnight={midnight} onStack={showStack} onFocus={setCloseup} onFailure={()=>setBoardFailed(true)}
      frame={{view,team:yourTeam,definitions,focus:focused,motion,quality,onSlow:()=>setQuality('low'),selected:selectedIds,targets:highlightedTargets,
        hovered:hoveredCard,region:selectedRegion,drag,effect:view.status==='playing'&&!view.pendingChoice&&!route?traced:undefined}}/>}
    <div className="hg-play-area"><div className="st-deck">{!astral && world && <Globe still={motion==='off'} kind={drag?.drop?.kind==='conceal'?'秘密':view.stack.length?'响应':drag?'派遣':undefined}/>}</div>
      <section className="hg-team-edge hg-opponent-edge" aria-label="对方玩家区" data-side="opponent">{opponents.map(renderMat)}</section>
      <section className="hg-battlefield" aria-label={midnight?'中央世界与争夺区，地区较多时左右滑动，聚焦后可旋转镜头':astral?'中央世界与争夺区，拖动桌面旋转镜头':'中央世界与争夺区，可上下滚动查看双方角色'} tabIndex={0}><div tabIndex={0} className={`hg-board hg-board-${view.mode}`} style={astral ? {'--lanes':stageRegions.length} as CSSProperties : undefined}>{stageRegions.map(item => <RegionTile yourTeam={yourTeam} midnight={midnight} zoom={astral?setCloseup:undefined} world={world} still={motion==='off'} drag={drag} key={item.id} region={item} view={view} definitions={definitions} candidateHints={hints.cards} selected={declaration ? selectedIds.has(`region:${item.index}`) : selectedRegion === item.index} targeted={declaration ? targetIds.has(`region:${item.index}`) : previewRegion === item.index || (!!activeGroup && regionIds.has(item.index))} selectedIds={selectedIds} targetIds={highlightedTargets} stackRoles={stackRoles} available={activeGroup ? regionIds.has(item.index) : view.legalActions.some(action => action.region === item.index && (!selectedCard || action.cardId === selectedCard))} onRead={readCard} onRegion={() => selectRegion(item.index)} onCard={selectCard} onPreview={setHoveredCard} tagFor={tagFor} />)}</div></section>
      <section data-asset-target={drag?.actions.some(a => a.kind === 'asset')} data-hot={drag?.drop?.kind === 'asset'} className="hg-team-edge hg-mine-edge" aria-label="我方玩家区" data-side="mine">{teammates.map(renderMat)}</section>
    </div>
    {!astral && drag && <FloatingCard drag={drag} color={drag.card.color || draggedDefinition?.color} />}
    {!openReplay ? <section className="hg-hand-dock hg-replay-hands" aria-label="回放手牌">
      <div className="hg-hand">{view.revealedHands?.map(h => <div key={h.playerId}>
        <strong>{playerName(h.playerId)} · {h.cards.length} 张</strong>
        {h.cards.map(c => <button key={c.instanceId} onClick={() => readCard(c)}>{c.name}</button>)}
      </div>)}</div>
    </section> : watching ? <section className="hg-hand-dock hg-spectator-hands" aria-label="下方手牌数量">
      <div className="hg-hand">{teammates.map(player => <div key={player.id}>
        <strong>{player.name} · {player.handCount} 张</strong>
        <span aria-hidden="true">{Array.from({ length: player.handCount }, (_, i) => <i key={i}>◇</i>)}</span>
      </div>)}</div>
    </section> : <section className="hg-hand-dock" aria-label="固定手牌与下一步行动">
      <section className="hg-hand-section" aria-label="你的手牌">{drag && <BattleForecast drag={drag} view={view} team={yourTeam} definition={draggedDefinition} resources={handResources}/>}<span className="hg-hand-label">你的手牌 <b>{view.hand.length}</b><small>{mulligan ? nearby ? '点选要换的牌，再点取消' : '点手牌阅读' : drag ? '松开后确认 · 拖回取消' : '点手牌选行动，也可拖放'}</small><span>可用费用 <b>{handResources}</b></span></span><div className="hg-hand" data-swapping={mulligan} {...handlers}>{view.hand.map((item, i) => <CardTile astral={midnight?'midnight':astral} fan={(i - (view.hand.length - 1) / 2) / Math.max(1, (view.hand.length - 1) / 2)} onRead={() => readCard(item)} key={item.instanceId} card={item} definition={definitions.get(item.cardId || '')} viewerId={view.you} compact sameNameTag={tagFor(item)} actionable={hints.cards.has(item.instanceId)} actionHint={hints.cards.get(item.instanceId)} blockedReason={blockedReason(item)} selected={selectedIds.has(item.instanceId)} targeted={targetIds.has(item.instanceId) && (!mulligan || nearby)} onSelect={() => view.pendingChoice && (!targetIds.has(item.instanceId) || (mulligan && !nearby)) ? readCard(item) : selectCard(item.instanceId)} onPreview={() => setHoveredCard(item.instanceId)} onPreviewEnd={() => setHoveredCard(null)} />)}{!view.hand.length && <p className="hg-empty">目前没有手牌。</p>}</div></section>
    </section>}
    </div>
    {quickBar}
    {history && view.practice && <PracticeHistory view={view} disabled={!canRewind} initialStep={history.step}
      onClose={() => setHistory(undefined)} onRewind={step => { setHistory(undefined); onAction({ kind: 'rewindPractice', step }); }} />}
    <section className="hg-command-dock" aria-label="行动与响应">
      <button type="button" className="hg-drawer-toggle" aria-label={`${expanded ? '收起' : '展开'}${panelTitle}`} aria-controls="hg-command-body" aria-expanded={expanded} onClick={() => { if (expanded) { setFoldedPanel(panelKey); setDocked(null); } else showDetails(); }}>
        <strong>{!expanded && activeGroup ? activeGroup.label : dockTitle}</strong><span>{expanded ? '收起' : '展开'} {expanded ? '−' : '+'}</span>
      </button>
      {quickPass && <button type="button" className="astral-pass" disabled={actionBusy || modalPaused}
        onClick={()=>onAction(quickPass)}>{passOnly ? quickPass.label : '本次让过'}</button>}
      <div ref={commandBody} className="hg-command-body" id="hg-command-body" hidden={!expanded}>
        {!view.pendingChoice && !view.stack.length && !card && !region && !hover && view.status === 'playing' && <>
          {!watching && astral && (preview || view.log.length<3) && <section className="astral-guide" aria-label="牌桌操作">
            <h2>{midnight?'午夜手记':'星盘手记'}</h2>
            {midnight?<p><b>点击地区牌</b><span>唤醒城景</span></p>:<p><b>拖动桌面</b><span>旋转与俯仰</span></p>}
            <p><b>点击城名旁的 ⛶</b><span>近看战局</span></p>
            <p><b>双击牌或长按手牌</b><span>阅读牌面</span></p>
            <div><span>我方</span><span>对方</span><small>◈ 调查　⚔ 战斗　⚑ 势力</small></div>
          </section>}
          <RecentLog log={view.log} />
        </>}
        {view.status === 'finished' && <section className="hg-victory" role="status"><span aria-hidden="true">✧</span><div><small>对局结束</small><h1>{view.winnerTeam === you?.team ? '你的秘社取得了霸权' : `${view.winnerTeam === undefined ? '本局' : teamName(view.winnerTeam, view)}赢得了霸权`}</h1><p>胜利目标 {view.teamWinScores?.[view.winnerTeam ?? yourTeam] ?? view.winScore} 分 · 可以回顾牌桌，或由房主发起新一局。</p></div>{onRematch && <button type="button" className="hg-button hg-button-primary" disabled={busy} onClick={onRematch}>再来一局</button>}<ActionButtons actions={view.legalActions.filter(action => action.kind === 'restart')} busy={busy} onAction={onAction} />{openReplay && <ReplayActions view={view} token={token} open={openReplay} />}{view.chronicle && <ChronicleExport view={view} entries={view.chronicle} />}</section>}
        {view.pendingChoice && !view.pause && <div className="hg-table-choice-layer">{quickBar && <RecentLog log={view.log} />}
          <ChoicePanel boardOnly={!!quickBar} key={branch} boardPick={declaration ? boardPick : undefined} onBoardSelection={declaration ? setChoiceSelected : undefined} recoveryNotices={recoveryNotices} privateInspectionControls={privateInspectionControls} docked modalActive={!quickBar && expanded && !historyOpen && !readingCard && !modalPaused} draftStore={choiceDraftStore} choice={view.pendingChoice} action={choiceAction} definitions={definitions} busy={busy} onSubmit={onAction} onPauseRoom={view.canPause ? () => onAction({ kind: 'pauseRoom' }) : undefined} onReadCard={readCard} viewerId={view.you} playerLabels={Object.fromEntries(view.players.map(player => [player.id, player.name]))} /></div>}
        <TargetArrows root={tableRoot} route={expanded ? route : undefined} effect={!astral && expanded && view.status === 'playing' && !view.pendingChoice ? traced : undefined} side={traced !== spotTop ? 'stack' : view.players.find(p => p.id === traced?.controller)?.team === yourTeam ? 'mine' : 'theirs'} spotlight={spotlight && traced === spotTop} version={view.version} />{responseLayer}
        {hover && !reading && !activeGroup && !card && !region && <aside className="hg-card-hover" aria-label={`悬停阅读${hover.name}`} data-hover-card={hover.instanceId}><CardContent card={hover} definition={definitions.get(hover.cardId || '')} viewerId={view.you} /></aside>}

        {(card || region) && <aside key={selectedCard || region?.id} className="hg-inspector hg-inspector-active" aria-label="选牌行动"><div className="hg-section-title"><span className="hg-eyebrow">{quickBar ? '卡牌详情' : browsingOnly ? '浏览牌桌 · 暂不可行动' : '当前可用行动'}</span><button className="hg-inspector-close" onClick={closeInspector} aria-label="关闭卡牌详情">×</button></div>
          {card ? <>
            {!quickBar && <>{lastHandCharacterToAsset && <p className="hg-strategy-note">转为资产后，手中将暂时没有角色。资产提供费用与忠诚，但不能参与对抗。</p>}<ObjectActionButtons groups={activeGroup ? [] : groups} source={badge ? sourceDefinition : undefined} busy={actionBusy} onSelect={beginTargeting} onAction={onAction} regions={activeRegions} unavailable={unavailable} />
            {badgeBudget || costChange}
            {showShortfall && <p className="midnight-budget">正面费用 {selectedCost} · 当前可用 {handResources}</p>}
            {!activeGroup && playerPicker}</>}
            <div className="hg-inspected-card" role="button" tabIndex={0} aria-label={`放大阅读${card.name}`} onClick={() => readCard(card)} onKeyDown={event => { if (event.key === 'Enter' || event.key === ' ') { event.preventDefault(); readCard(card); } }}><CardContent card={card} definition={definitions.get(card.cardId || '')} viewerId={view.you} /></div><button type="button" className="hg-small-read" onClick={() => readCard(card)}>放大文字与图标 ↗</button>{selectedAttachment ? <p className="hg-attachment-context">{attachmentContext(selectedAttachment)}</p> : objectContext(card) && <p className="hg-object-context">{objectContext(card)}</p>}{attachedCards.length > 0 && <section className="hg-attached-cards" aria-label="此角色的附属"><h3>附属 · {attachedCards.length} 张</h3>{attachedCards.map(item => <button key={item.instanceId} type="button" className="hg-attachment-link" data-attachment-instance={item.instanceId} data-attachment-host={item.hostId} onClick={() => readCard(item)} aria-label={`放大阅读附属${visibleCard(item, view.you).name}`}><span><strong>{visibleCard(item, view.you).name}</strong><small>{attachmentContext(item, false)}</small>{tagFor(item) && <small>同名对象 #{tagFor(item)}</small>}</span><span>阅读 ↗</span></button>)}{attachedCards.map(item => <button key={`action-${item.instanceId}`} type="button" className="hg-small-read" onClick={() => selectCard(item.instanceId)} aria-label={`查看附属动作${visibleCard(item, view.you).name}`}>查看{visibleCard(item, view.you).name}的动作</button>)}</section>}{!cardActions.length && <p className="hg-wait-note">当前时点此牌没有可执行行动，可继续浏览牌桌。</p>}</> : region && <><h2>{regionLabel(region.index, view.regions)}</h2>{!quickBar && <ActionButtons actions={regionActions} busy={actionBusy} onAction={onAction} regions={activeRegions} onRegionPreview={setPreviewRegion} unavailable={unavailable} />}<div className="city-window city-inspect" data-task={taskDistrict} data-leader={regionLeader(region, yourTeam)} onPointerMove={lookAround} style={{ '--order': region.index, '--region-art': `url("${cardScanUrl(region.cardId)}")` } as CSSProperties}>
            {!midnight && <CityAir name={region.name} awakened={regionAwake(region, view, drag)} />}
            {!astral && world && isCity(region.name) && <MiniCity still={motion==="off"} key={region.id} name={region.name} leader={regionLeader(region,yourTeam)} kind={regionAwake(region,view,drag)?'响应':undefined}/>}
            <strong>{region.name}</strong>
            <span className="city-tally">势力标志　我方 {region.influence[yourTeam]} · 对方 {region.influence[1-yourTeam]}</span>
          </div><p>控制阈值 {region.threshold} · {taskDistrict?'任务地区，赢取效果见牌文':`赢得后 ${region.points} 分`}</p>{region.skipConfrontation && <p className="hg-skip-explanation">本回合略过对抗比较。</p>}<p className="hg-rule-text">{definitions.get(region.cardId)?.text}</p><button type="button" className="hg-small-read" onClick={() => readCard({ instanceId: region.id, cardId: region.cardId, name: region.name, kind: 'region', owner: view.you, controller: view.you, exhausted: false, faceDown: false })}>放大地区文字 ↗</button><section className="hg-attached-cards" aria-label="此地区的附属">{attachments.filter(item => item.hostId === region.id).map(item => <button type="button" key={item.instanceId} className="hg-attachment-link" onClick={() => selectCard(item.instanceId)} aria-label={`查看地区附属动作${visibleCard(item, view.you).name}`}><strong>{visibleCard(item, view.you).name}</strong><small>{attachmentContext(item, false)}</small>{tagFor(item) && <small>同名对象 #{tagFor(item)}</small>}</button>)}</section>{!regionActions.length && <p className="hg-wait-note">选择手牌可查看向此地区派遣的行动。</p>}</>}
          {!quickBar && targetNotice && <p role="status" className="hg-target-notice">{targetNotice}</p>}
          {activeGroup && <section className="hg-object-targeting" aria-label="点选合法目标" data-targeting-action={activeGroup.key}>
            <strong>{activeGroup.label}</strong><p role="status">{needsTarget && `目标：${targetLabel}`}{needsRegion && ` ${selectedRegion === null ? '尚未选择地区' : regionLabel(selectedRegion, view.regions)}`}</p>
            {!quickBar && playerPicker}
            {printed && current && <div className="veil-forecast" aria-label="派遣预览">
              <strong>对抗预览 · 左为我方</strong>
              <Matchup totals={region?.iconsByTeam} team={yourTeam} bonus={printed}/>
              <small>仅计入牌面常驻图标，其他效果以结算为准。</small>
            </div>}
            {chosenTarget && <button type="button" className="hg-small-read" onClick={() => readCard(chosenTarget)}>放大阅读所选目标</button>}
            {!quickBar && <>{!hasTargetPicker && (needsTarget || needsRegion) && !matchingActions.length && <p>点选高亮对象后确认。未高亮的对象不会改变目标。</p>}
            {sacrifice && <p role="status">{card?.name} · {costHint(single, sourceDefinition)}</p>}
            <div className="hg-target-navigation">{(needsTarget || needsRegion) && <button type="button" className="hg-button hg-button-quiet" onClick={focusTarget}>前往高亮对象</button>}<button type="button" className="hg-button hg-button-quiet" onClick={cancelTargeting}>{needsTarget || needsRegion ? '取消选目标' : '取消'}</button></div>
            {missingDestinations && <p role="status">部分目标当前未显示，无法选择这些目标。请等待牌桌更新，或取消后重新选择动作。</p>}
            {matchingActions.length ? <div aria-label="确认目标行动"><ActionButtons confirm actions={matchingActions} busy={actionBusy} onAction={confirmTarget} regions={activeRegions} onRegionPreview={setPreviewRegion} /></div> : <button type="button" className="hg-button hg-button-primary" disabled>点选高亮对象后确认</button>}</>}
          </section>}
        </aside>}
          {!watching && <div className="hg-dock-action" data-deciding={responseWindow?.canBegin && !responseWindow.myIntentId} data-targeting={!!activeGroup} data-next-step={view.status === 'finished' ? 'finished' : view.pendingChoice ? 'choose' : browsingOnly ? 'wait' : view.legalActions.length === 1 && globalActions[0]?.kind === 'pass' ? 'pass' : 'act'}>{preview ? view.stack.length?<div className="astral-how">
              <strong>三层响应示例</strong>
              <span>最后打出的效果先结算。点击桌边的层数，查看后续顺序。</span>
              <small>点顶部的「返回」继续摆牌。</small>
            </div>:<div className="astral-how">
              <strong>自由摆牌 · 不计胜负</strong>
              <span>手牌拖到城市，左侧明置，右侧暗置。松开后确认。</span>
              <span>点场上己方牌可翻开或收回。</span>
              <small>只比较牌面图标，不扣费用、不结算技能。</small>
            </div> : <div>{idleStage > 0 && <section className="hg-idle-hint" role="status" aria-label="空闲提示">
            <strong>{onlyPass ? '你没有其他可用动作，可以让过' : `可以：${[...idleOptions, ...(idleOptions.length ? [] : hints.types), ...(canPass ? ['让过'] : [])].join(' · ')}`}</strong>
            {idleStage > 1 && <p>{onlyPass ? '点下方「让过」交出优先权，牌局继续。' : '① 点发光的牌或地区 ② 在牌旁选择动作 ③ 按提示点高亮的地区或目标，再确认'}</p>}
            <button type="button" className="hg-link-button" onClick={() => saveIdleHints(false)}>不再提示</button>
          </section>}{view.status === 'playing' && <section className="hg-action-availability" aria-label="当前窗口与候选行动">
            <strong>窗口：{responseWindow ? '响应窗口' : phaseLabel(view.step)}</strong><span>{candidateStatus}</span>
            <small>◇ 候选仍需确认目标、费用与后续选择。{view.legalActions.some(action => action.kind === 'pass') && '可直接让过，让过即交出优先权。'}</small>
          </section>}<strong>{nextStep}</strong></div>}{!preview && <><AutoPass key={branch} definitions={definitions} view={view} busy={busy} uncertain={uncertain} connection={connection} onAction={submitAction} enabled={autoPassEnabled} onEnabledChange={enabled => { setManualAfterRewind(false); onAutoPassEnabledChange(enabled); }} inspecting={!!card || !!region || !!drag} interacting={!!confirmedPass || historyOpen || readingRecords || !!drag || modalPaused || !!activeGroup || !!readingCard} manualEpoch={manualEpoch} onActivityChange={onAutoPassActivityChange} /><label className="hg-idle-toggle"><input type="checkbox" checked={idleHints} onChange={event => saveIdleHints(event.target.checked)} />空闲 15 秒时提示可用动作</label></>}
            {(!view.pendingChoice || view.pause) && privateInspectionControls}
            {view.pendingChoice || preview || quickPass ? null : globalActions.length ? <ActionButtons actions={globalActions} busy={actionBusy} onAction={onAction} unavailable={unavailable} /> : <button className="hg-button hg-button-primary" disabled={browsingOnly || busy} onClick={() => document.querySelector<HTMLButtonElement>('.hg-card[data-card-actionable="true"]')?.focus()}>{browsingOnly ? '等待玩家 · 可浏览' : '选择卡牌行动'}</button>}
          </div>}
        {openReplay && (view.revealedHands || []).map(hand => <section key={hand.playerId} className="hg-revealed-hand" aria-label="公开展示的手牌"><strong>公开展示的手牌 · {view.players.find(player => player.id === hand.playerId)?.name || '玩家'}</strong><div className="hg-hand">{hand.cards.map(item => <button key={item.instanceId} type="button" className="hg-small-read" onClick={() => readCard(item)} aria-label={`放大阅读展示的${item.name}`}><CardContent card={item} definition={definitions.get(item.cardId || '')} viewerId={view.you} /></button>)}</div></section>)}
        <LatestPass history={view.passHistory} />
      </div>
    </section>
    {confirmedPass && <div className="hg-modal-backdrop" onClick={() => setPassFrame(undefined)}>
      <section ref={passDialog} className="hg-modal hg-pass-confirm" tabIndex={-1} role="dialog" aria-modal="true"
        aria-label="确认让过行动轮" onClick={event => event.stopPropagation()}>
        <h2 className={!you?.assetUsed ? 'hg-pass-warning' : undefined}>{you?.assetUsed ? '确认让过行动轮？' : '本回合尚未下费，确认让过行动轮？'}</h2>
        <div className="hg-actions">
          <button type="button" className="hg-button hg-button-quiet" onClick={() => setPassFrame(undefined)}>继续行动</button>
          <button type="button" className="hg-button hg-button-primary" onClick={() => {
            setPassFrame(undefined);
            dispatch(confirmedPass);
          }}>确认让过</button>
        </div>
      </section>
    </div>}
    {readingCard && <ReadModal key={readingCard.instanceId} card={readingCard} first={view.players.some(player => player.id === readingCard.controller && player.team === view.firstTeam)} definition={definitions.get(readingCard.cardId || '')} viewerId={view.you} context={readingEffect ? "堆叠区 · 待结算效果" : reading?.privateInspection ? "监控员检视 · 仅你可见 · 该牌仍为暗藏者" : reading?.privateJc057Choice ? "检视的手牌 · 仅你可见" : reading?.privateJz46Choice ? "检视的暗藏者 · 仅你可见" : reading?.privateDeckTop ? "你的牌库顶牌 · 仅你可见" : readingSealed ? sealedContext(readingSealed) : readingAttachment ? attachmentContext(readingAttachment) : societyContext(readingCard) ?? objectContext(readingCard)} onClose={() => setReading(null)} />}
  </main>;
}
