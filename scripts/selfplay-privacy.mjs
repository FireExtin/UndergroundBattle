// The observer alone reads D1. Clients receive one authenticated HTTP view each.
import { readFileSync, readdirSync } from 'node:fs';
import { isDeepStrictEqual } from 'node:util';
import catalog from '../rust-game/data/cards.json' with { type: 'json' };

const effects = new URL('../rust-game/data/effects/', import.meta.url);
const plans = new Map(readdirSync(effects).filter(name => name.endsWith('.json'))
  .flatMap(name => JSON.parse(readFileSync(new URL(name, effects), 'utf8'))).map(p => [p.id, p]));
const secretPlans = new Set(catalog.cards.filter(c => c.keywords?.some(k => k.includes('秘密计划'))).map(c => c.id));
const playerFields = new Set('id seat name team deckId deckName ready eliminated handCount deckCount score honor stepResources destructionMarkers graveBarrier'.split(' '));
const viewFields = new Set(('roomId inviteCode version mode status you players firstTeam activeTeam priorityTeam turn phase step winScore teamWinScores ' +
  'winnerTeam regions societyZones coreZones headquarters attachments sealedCards hand revealedHands privateDeckTop privateInspections ' +
  'assets graveyard scoreCards stack pendingChoice choiceContext waitingChoice legalActions log versions yourDeck worldDeckCount ' +
  'serverNowMs responseWindow pause canPause passHistory chronicle').split(' '));

const printed = ['cardId','definition','costAppearance','icons','defense','effectiveCost',
  'currentSubtypes','currentDomains','currentPrintedDefense','namedCharacter','chosenNumber','chosenSubtype'];

export function checkPrivacy(g, seat, view) {
  const me = g.players[seat], who = `p${seat}`;
  const fail = (field, card) => { throw Error(`privacy p${seat} ${field}${card ? ' '+card : ''}`); };
  if (view.you !== who) fail('you');
  // The chronicle is the whole public log, the same for every seat, and only once the game is over.
  if (view.chronicle && (view.status !== 'finished' || !isDeepStrictEqual(view.chronicle, g.chronicle))) fail('chronicle');
  for (const key of Object.keys(view)) if (!viewFields.has(key)) fail(key);
  for (const p of view.players) for (const key of Object.keys(p)) if (!playerFields.has(key)) fail('players.'+key);
  if (view.hand.length !== me.hand.length || view.hand.some((c,i) => c.instanceId !== me.hand[i].id || c.cardId !== me.hand[i].definition)) fail('hand');
  if (me.deck_snapshot && JSON.stringify(view.yourDeck) !== JSON.stringify(me.deck_snapshot)) fail('yourDeck');
  if (view.pendingChoice && (g.pending?.seat !== seat || view.pendingChoice.playerId !== who)) fail('pendingChoice');
  if (view.waitingChoice && Object.keys(view.waitingChoice).some(k => !['playerId','kind','title'].includes(k))) fail('waitingChoice');
  const member = view.responseWindow?.members.find(m => m.playerId === who);
  if (view.responseWindow?.myIntentId && member?.status !== 'composing') fail('responseWindow.myIntentId');
  for (const c of view.assets)
    if (c.name !== '资产' || c.text != null || c.cost != null || printed.some(k=>c[k]!=null)) fail('assets',c.instanceId);
  const privateIds = new Map();
  for (const p of g.players) {
    for (const c of p.deck) privateIds.set(c.id, c.definition);
    if (p.seat !== seat) for (const c of p.hand) privateIds.set(c.id, c.definition);
  }
  for (const c of g.world) privateIds.set(c.id, c.definition);
  const masked = new Map();
  const inPlay = [...g.regions.flatMap(r=>r.cards), ...g.attachments.map(a=>a.card)];
  for (const c of [...inPlay, ...(g.sealed_cards??[]).map(s=>s.card)])
    if (c.face_down && c.controller !== seat) masked.set(c.id,c.definition);
  if (view.choiceContext) {
    const { kind, instanceId, abilityId } = view.choiceContext;
    // An action declaration echoes the chooser's own pending action back to that seat only.
    const declaration = kind === 'actionDeclaration';
    const fields = declaration ? ['kind', 'action'] : kind === 'move' ? ['kind', 'instanceId'] : ['kind', 'instanceId', 'abilityId'];
    const publicTrigger = kind === 'trigger' && !masked.has(instanceId) && typeof abilityId === 'string';
    if (!view.pendingChoice || !(declaration || inPlay.some(c => c.id === instanceId)) || !(declaration || kind === 'move' || publicTrigger) ||
        Object.keys(view.choiceContext).some(k => !fields.includes(k))) fail('choiceContext');
  }

  const frameChoice = g.pending?.resolution.Frame?.choice;
  const ownChoice = new Set(), inspectChoice = new Set();
  if (g.pending?.seat === seat) {
    const ownDeck = new Set(me.deck.map(c=>c.id));
    for (const o of g.pending.choice.options) if (ownDeck.has(o.id)) ownChoice.add(o.id);
    const detail = Object.values(frameChoice??{})[0];
    for (const c of [detail?.inspected??[]].flat()) { ownChoice.add(c.id); inspectChoice.add(c.id); }
    for (const id of detail?.inspected_ids??[]) ownChoice.add(id);
  }
  const phase = Object.values(g.mystic_contest?.phase??{})[0];
  const reveals = frameChoice?.RevealedHandDiscard;
  const outcome = g.pending?.resolution.ShownSeal?.outcome ?? phase?.outcome;
  const weighing = frameChoice?.ShownWeights?.committed.map(([,id]) => id);
  const publicIds = new Set(weighing ?? (reveals?.revealed ?? outcome?.shown.map(s=>s.card) ?? []).map(c=>c.id));
  for (const h of view.revealedHands??[]) for (const c of h.cards)
    if (!publicIds.has(c.instanceId)) fail('revealedHands',c.cardId);

  const peek = view.privateDeckTop;
  if (peek && !(g.status==='playing' && !me.eliminated && peek.instanceId===me.deck[0]?.id &&
      g.regions.some(r=>r.cards.some(c=>c.controller===seat && !c.face_down && c.definition==='LC01')))) fail('privateDeckTop',peek.cardId);
  const inspected = new Set();
  for (const group of view.privateInspections??[]) {
    const r = g.regions[group.region], source = r?.cards.find(c => c.id === group.sourceInstanceId);
    if (g.status !== 'playing' || me.eliminated || !source || r.vacant || source.face_down || source.text_was_blank ||
        g.turn_attribute_modifiers.some(m => m.target_instance === source.id && m.blank_text && m.expires_turn === g.turn) ||
        g.attachments.some(a => a.hostId === source.id && !a.card.face_down &&
          plans.get(a.card.definition)?.continuous?.some(m => m.forbid === 'hostPrintedText'))) fail('privateInspections');
    const team = s => g.mode === 'teams' ? Math.floor(s / 2) : s;
    const enemyGrant = team(source.controller) !== team(seat) &&
      plans.get(source.definition)?.grants?.some(grant => grant.op === 'enemyInspection');
    for (const c of group.cards) {
      const target = inPlay.find(b => b.id === c.instanceId);
      if (!target?.face_down || target.definition !== c.cardId) fail('privateInspections', c.cardId);
      const local = r.cards.includes(target);
      const receipt = local && source.controller === seat && !source.exhausted && g.inspection_receipts?.some(i =>
        i.inspector === seat && i.hidden === target.id && i.source === source.id && i.region_instance === r.card.id);
      if (!receipt && !(enemyGrant && (secretPlans.has(target.definition) ? target.controller === source.controller : local)))
        fail('privateInspections', c.cardId);
      inspected.add(c.instanceId);
    }
  }
  function scan(node, field, allowed, fronts) {
    if (typeof node==='string') {
      for (const id of node.match(/\bi[0-9]+\b/g)??[]) {
        if (privateIds.has(id) && !allowed?.has(id) && !publicIds.has(id)) fail(field,privateIds.get(id));
      }
    } else if (node && typeof node==='object') {
      const id=node.instanceId;
      if (masked.has(id) && !fronts?.has(id) && !publicIds.has(id)) {
        if (node.color!=null || node.magic!=null || printed.some(k=>node[k]!=null) || node.faceDown===false || node.name && !['暗藏者','秘密计划'].includes(node.name) ||
            node.text && node.text!=='背面封印') fail(field,masked.get(id));
      }
      for (const [k,v] of Object.entries(node)) {
        if (privateIds.has(k) && !allowed?.has(k) && !publicIds.has(k)) fail(field,privateIds.get(k));
        if (node === view.pendingChoice && k === 'previewCards' && frameChoice === 'Inspection') {
          if (g.pending.resolution.Frame.frame.actor !== seat || !isDeepStrictEqual(v, g.pending.choice.previewCards)) fail(field);
        } else scan(v,field,allowed,fronts);
      }
    }
  }
  for (const [field,value] of Object.entries(view)) {
    const allowed = field==='pendingChoice' ? ownChoice : field==='privateInspections' ? inspected :
      field==='privateDeckTop' && peek ? new Set([peek.instanceId]) : null;
    scan(value,field,allowed,field==='pendingChoice'?inspectChoice:field==='privateInspections'?inspected:null);
  }
}
