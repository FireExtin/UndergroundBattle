import type { Action, Catalog, SavedSession, Session, View } from './types';
import type { DeckDraft } from './deckLibrary';
import { playerStorage } from './playerStorage';

const STORAGE_KEY = 'hegemony.session.v1';
const PENDING_KEY = 'hegemony.pending.v1';
const PENDING_PREFIX = 'hegemony.pending.v2.';
const LEGACY_CONFIRMED_PREFIX = 'hegemony.pending.legacyConfirmed.v2.';
const ENTRY_KEY = 'hegemony.entry.v1';
const SEATS_KEY = 'hegemony.seats.v1';
const SCREEN_KEY = 'hegemony.screen.v1';
export function newCommandId(): string {
  if (typeof crypto.randomUUID === 'function') return crypto.randomUUID();
  // getRandomValues also works on HTTP development hosts without randomUUID support.
  return Array.from(crypto.getRandomValues(new Uint8Array(16)), byte => byte.toString(16).padStart(2, '0')).join('');
}
export type PendingCommand = { roomId: string; seat?: number; commandId: string; expectedVersion: number; action: Action };
function decodePending(raw: string | null): PendingCommand | null {
  const value = JSON.parse(raw || 'null');
  if (!value || typeof value.roomId !== 'string' || typeof value.commandId !== 'string'
    || !Number.isSafeInteger(value.expectedVersion) || value.expectedVersion < 0 || typeof value.action?.kind !== 'string') return null;
  // A mutable saved session is never evidence of an older command's original actor.
  return { roomId: value.roomId, commandId: value.commandId, expectedVersion: value.expectedVersion, action: value.action,
    seat: Number.isInteger(value.seat) && value.seat >= 0 && value.seat < 4 ? value.seat : undefined };
}
const pendingKey = (command: PendingCommand) => `${PENDING_PREFIX}${JSON.stringify([command.roomId, command.seat ?? null, command.commandId])}`;
const samePending = (a: PendingCommand | null, b: PendingCommand) => !!a && a.roomId === b.roomId && a.seat === b.seat
  && a.commandId === b.commandId && a.expectedVersion === b.expectedVersion && JSON.stringify(a.action) === JSON.stringify(b.action);
function sameLegacyPending(raw: string | null, command: PendingCommand): boolean {
  try { return command.seat !== undefined && samePending(decodePending(raw), command); } catch { return false; }
}
export function readPendings(capturedStorage?: ReturnType<typeof playerStorage>): PendingCommand[] {
  try {
    const storage = capturedStorage || playerStorage();
    // Each command is its own atomic storage item. No shared index can overwrite a peer's receipt.
    const keys = storage.keys();
    const originals: PendingCommand[] = [];
    for (const key of keys.filter(key => key.startsWith(PENDING_PREFIX)).sort()) {
      try {
        const command = decodePending(storage.getItem(key));
        if (command && key === pendingKey(command)) {
          originals.push(command);
        }
      } catch { /* One malformed record cannot hide other recoverable commands. */ }
    }
    const legacy = storage.getItem(PENDING_KEY);
    let command: PendingCommand | null = null;
    try { command = decodePending(legacy); } catch { /* Malformed legacy data cannot hide valid independent records. */ }
    if (command && command.seat === undefined) {
      // Unreleased e082443 could copy this ID under a guessed seat. Those copies do not prove ownership either.
      return [command, ...originals.filter(item => item.roomId !== command.roomId || item.commandId !== command.commandId)];
    }
    if (originals.some(command => sameLegacyPending(legacy, command))) return originals;
    for (const key of keys.filter(key => key.startsWith(LEGACY_CONFIRMED_PREFIX))) {
      try {
        const command = decodePending(storage.getItem(key));
        if (command && key === `${LEGACY_CONFIRMED_PREFIX}${pendingKey(command).slice(PENDING_PREFIX.length)}` && sameLegacyPending(legacy, command)) return originals;
      }
      catch { /* A malformed legacy marker cannot suppress a different command. */ }
    }
    return command ? [...originals, command] : originals;
  } catch { /* Browser storage is optional. */ }
  return [];
}
export function readPending(session?: SavedSession | null, capturedStorage?: ReturnType<typeof playerStorage>): PendingCommand | null {
  return readPendings(capturedStorage).find(command => command.seat === undefined || !session
    || command.roomId === session.roomId && command.seat === session.seat) || null;
}
export function savePending(command: PendingCommand, capturedStorage?: ReturnType<typeof playerStorage>) {
  try {
    const storage = capturedStorage || playerStorage();
    const normalized = decodePending(JSON.stringify(command));
    if (!normalized || normalized.seat === undefined) return false;
    const key = pendingKey(normalized);
    const existing = decodePending(storage.getItem(key));
    if (samePending(existing, normalized)) return true;
    if (existing) return false;
    storage.setItem(key, JSON.stringify(normalized));
    return samePending(decodePending(storage.getItem(key)), normalized);
  } catch { /* Preserve the in-memory command while this tab is open. */ }
  return false;
}
export function clearPending(command: PendingCommand, capturedStorage?: ReturnType<typeof playerStorage>) {
  if (command.seat === undefined) return false;
  try {
    const storage = capturedStorage || playerStorage();
    const key = pendingKey(command);
    // Never delete the shared legacy slot: an old page can replace it between comparison and removal.
    if (sameLegacyPending(storage.getItem(PENDING_KEY), command)) {
      storage.setItem(`${LEGACY_CONFIRMED_PREFIX}${key.slice(PENDING_PREFIX.length)}`, JSON.stringify(command));
    }
    if (samePending(decodePending(storage.getItem(key)), command)) storage.removeItem(key);
    return true;
  } catch { /* A retained receipt can safely be confirmed again with its original identity. */ }
  return false;
}
export function retireSeatPendings(session: SavedSession, capturedStorage?: ReturnType<typeof playerStorage>) {
  let storage: ReturnType<typeof playerStorage>;
  try { storage = capturedStorage || playerStorage(); }
  catch { return { attempted: [], remaining: [], persisted: false }; }
  const records = readPendings(storage).filter(command => command.roomId === session.roomId && command.seat === session.seat);
  let persisted = true;
  records.forEach(command => { if (!clearPending(command, storage)) persisted = false; });
  const remaining = readPendings(storage).filter(command => command.roomId === session.roomId && command.seat === session.seat);
  return { attempted: records, remaining, persisted: persisted && remaining.length === 0 };
}

export class ApiError extends Error {
  status: number;
  view?: View;
  code?: string;
  constructor(status: number, message: string, view?: View, code?: string) {
    super(message); this.status = status; this.view = view; this.code = code;
  }
}

export function readSession(capturedStorage?: ReturnType<typeof playerStorage>): SavedSession | null {
  try {
    const value = JSON.parse((capturedStorage || playerStorage()).getItem(STORAGE_KEY) || 'null');
    if (value && typeof value.roomId === 'string' && typeof value.token === 'string'
      && typeof value.inviteCode === 'string' && Number.isInteger(value.seat)) return value;
  } catch { /* A corrupted or unavailable storage must not block the lobby. */ }
  return null;
}
export function readSavedSeats(capturedStorage?: ReturnType<typeof playerStorage>): SavedSession[] {
  let seats: SavedSession[] = [];
  try {
    const values = JSON.parse((capturedStorage || playerStorage()).getItem(SEATS_KEY) || '[]');
    if (Array.isArray(values)) seats = values.filter(value => value && typeof value.roomId === 'string'
      && typeof value.token === 'string' && typeof value.inviteCode === 'string' && Number.isInteger(value.seat));
  } catch { /* A damaged history must not hide the legacy saved seat. */ }
  const current = readSession(capturedStorage);
  if (current && !seats.some(seat => seat.roomId === current.roomId && seat.seat === current.seat)) seats.push(current);
  return seats;
}
export function returnToLobby() {
  try { playerStorage().setItem(SCREEN_KEY, 'lobby'); } catch { /* This tab can still return. */ }
}
export function readActiveSession(): SavedSession | null {
  // Invitation links always start at the specified room's join screen. Do not
  // discard any saved identity or pending command; explicit join can resume it.
  if (new URL(location.href).searchParams.has('invite')) return null;
  try { if (playerStorage().getItem(SCREEN_KEY) === 'lobby') return null; } catch { /* Restore a saved seat when possible. */ }
  return readSession();
}
export function forgetSavedSeat(session: SavedSession) {
  const keep = readSavedSeats().filter(seat => seat.roomId !== session.roomId || seat.seat !== session.seat);
  try {
    playerStorage().setItem(SEATS_KEY, JSON.stringify(keep));
    const current = readSession();
    if (current?.roomId === session.roomId && current.seat === session.seat) playerStorage().removeItem(STORAGE_KEY);
  } catch { /* The UI also removes the invalid seat from its own state. */ }
}
const sameSavedSession = (a: SavedSession | null | undefined, b: SavedSession) => !!a
  && a.roomId === b.roomId && a.inviteCode === b.inviteCode && a.token === b.token && a.seat === b.seat;
/** Entry receipts can be retired only after all recovery records can be read back. */
export function isSessionSaved(session: SavedSession, capturedStorage?: ReturnType<typeof playerStorage>): boolean {
  try {
    const storage = capturedStorage || playerStorage();
    const seats = JSON.parse(storage.getItem(SEATS_KEY) || '[]');
    return sameSavedSession(readSession(storage), session) && storage.getItem(SCREEN_KEY) === 'table'
      && Array.isArray(seats) && seats.some(seat => sameSavedSession(seat, session));
  } catch { return false; }
}
function rememberSeat(session: SavedSession, storage: ReturnType<typeof playerStorage>) {
  const saved = { roomId: session.roomId, inviteCode: session.inviteCode, token: session.token, seat: session.seat };
  const seats = readSavedSeats(storage).filter(seat => seat.roomId !== saved.roomId || seat.seat !== saved.seat);
  storage.setItem(SEATS_KEY, JSON.stringify([...seats, saved]));
  return saved;
}
export function saveSession(session: SavedSession | null, capturedStorage?: ReturnType<typeof playerStorage>): boolean {
  try {
    const storage = capturedStorage || playerStorage();
    if (session) {
      let persisted = isSessionSaved(session, storage);
      if (!persisted) {
        const saved = rememberSeat(session, storage);
        storage.setItem(STORAGE_KEY, JSON.stringify(saved));
        storage.setItem(SCREEN_KEY, 'table');
        persisted = isSessionSaved(saved, storage);
      }
      const acknowledged = acknowledgedEntries.get(storage.scope);
      if (persisted && acknowledged && sameSavedSession(acknowledged.session, session)) clearEntry(acknowledged.receipt, storage);
      return persisted;
    }
    storage.removeItem(STORAGE_KEY);
    return storage.getItem(STORAGE_KEY) === null;
  } catch { /* The current session remains usable if browser storage is disabled. */ }
  return false;
}

export async function request<T>(path: string, init?: RequestInit, timeoutMs = 12_000): Promise<T> {
  let response: Response;
  try { response = await fetch(path, { ...init, signal: timedSignal(init?.signal, timeoutMs) }); }
  catch { throw new ApiError(0, '暂时无法连接牌桌服务，请检查连接后重试。'); }
  const body = await response.json().catch(() => ({}));
  if (!response.ok) throw new ApiError(response.status, body.message || body.error || '操作未完成，请重试。', body.view, typeof body.error === 'string' ? body.error : undefined);
  return body as T;
}
function timedSignal(signal?: AbortSignal | null, timeoutMs = 12_000): AbortSignal {
  const timeout = AbortSignal.timeout(timeoutMs);
  return signal ? AbortSignal.any([signal, timeout]) : timeout;
}
const headers = (session: SavedSession) => ({ Authorization: `Bearer ${session.token}` });
type Viewer = SavedSession | Pick<SavedSession, 'roomId' | 'inviteCode'>;
const roomPath = (session: Viewer) => `/api/rooms/${encodeURIComponent(session.roomId)}`;
/** A successful table response must belong to this seat and contain a usable table. */
export function isRoomView(value: unknown, session: Viewer): value is View {
  if (!value || typeof value !== 'object' || Array.isArray(value)) return false;
  const view = value as Partial<View>;
  const records = (items: unknown) => Array.isArray(items)
    && items.every(item => !!item && typeof item === 'object' && !Array.isArray(item));
  return view.roomId === session.roomId && view.you === ('seat' in session ? `p${session.seat}` : 'spectator')
    && typeof view.version === 'number' && Number.isSafeInteger(view.version) && view.version >= 0
    && typeof view.inviteCode === 'string' && (view.mode === 'duel' || view.mode === 'teams')
    && (view.status === 'lobby' || view.status === 'playing' || view.status === 'finished')
    && [view.firstTeam, view.activeTeam, view.priorityTeam, view.turn, view.winScore].every(Number.isSafeInteger)
    && typeof view.phase === 'string' && typeof view.step === 'string'
    && [view.players, view.regions, view.hand, view.assets, view.graveyard, view.scoreCards,
      view.stack, view.legalActions, view.log].every(records)
    && view.regions!.every(region => records(region.characters) && Array.isArray(region.influence)
      && region.influence.every(Number.isFinite))
    && (view.pendingChoice === null || !!view.pendingChoice && typeof view.pendingChoice === 'object'
      && records(view.pendingChoice.options))
    && (view.practice === undefined || !!view.practice && Number.isSafeInteger(view.practice.branch)
      && records(view.practice.steps) && view.practice.steps.every(step =>
        Number.isSafeInteger(step.version) && Number.isSafeInteger(step.turn) && typeof step.label === 'string'
        && (step.passed === undefined || typeof step.passed === 'boolean')))
    && (view.responseWindow === undefined || view.responseWindow === null
      || typeof view.responseWindow === 'object' && records(view.responseWindow.members)
        && (view.responseWindow.previewSources === undefined || records(view.responseWindow.previewSources)
          && view.responseWindow.previewSources.every(hint => typeof hint.kind === 'string' && hint.kind.length > 0
            && (hint.cardId === undefined || typeof hint.cardId === 'string' && hint.cardId.length > 0)
            && (hint.abilityId === undefined || typeof hint.abilityId === 'string' && hint.abilityId.length > 0)
            && Object.keys(hint).every(key => ['kind', 'cardId', 'abilityId'].includes(key)))))
    && !!view.versions && typeof view.versions.rules === 'string'
    && typeof view.versions.cardPool === 'string' && typeof view.versions.engine === 'string';
}
let supportsEntryReceipts = false;
export const getCatalog = async (signal?: AbortSignal, session?: SavedSession | null) => {
  const catalog = await request<Catalog & { entryIdempotency?: boolean; transport?: string }>(session ? `${roomPath(session)}/catalog` : '/api/catalog', {
    signal, ...(session ? { headers: headers(session) } : {}),
  });
  supportsEntryReceipts = catalog.entryIdempotency === true;
  return catalog;
};
export const getState = async (session: SavedSession, signal?: AbortSignal) => {
  const view = await request<unknown>(`${roomPath(session)}/state`, { headers: headers(session), signal });
  if (!isRoomView(view, session)) throw new ApiError(0, '同步返回格式不正确，请登录后重新同步。');
  return view;
};
type EntryReceipt = { intent: string; requestId: string };
const entryMemory = new Map<string, EntryReceipt>();
const acknowledgedEntries = new Map<string, { receipt: EntryReceipt; session: SavedSession }>();
const sameEntry = (a: EntryReceipt | null | undefined, b: EntryReceipt) => !!a
  && a.intent === b.intent && a.requestId === b.requestId;
function clearEntry(receipt: EntryReceipt, storage: ReturnType<typeof playerStorage>) {
  if (sameEntry(entryMemory.get(storage.scope), receipt)) entryMemory.delete(storage.scope);
  if (sameEntry(acknowledgedEntries.get(storage.scope)?.receipt, receipt)) acknowledgedEntries.delete(storage.scope);
  try {
    // This guards a newer local request; the legacy single slot is not a cross-tab atomic queue.
    if (sameEntry(JSON.parse(storage.getItem(ENTRY_KEY) || 'null'), receipt)) storage.removeItem(ENTRY_KEY);
  } catch { /* A retained entry can safely be recovered with its original identity. */ }
}
function currentEntry(receipt: EntryReceipt, storage: ReturnType<typeof playerStorage>) {
  if (!sameEntry(entryMemory.get(storage.scope), receipt)) return false;
  try {
    const stored = JSON.parse(storage.getItem(ENTRY_KEY) || 'null');
    return !stored || sameEntry(stored, receipt);
  } catch { return true; } // Keep the current tab usable when storage is unavailable.
}
export function isEntrySession(value: unknown): value is Session {
  if (!value || typeof value !== 'object' || Array.isArray(value)) return false;
  const session = value as Session;
  return [session.roomId, session.inviteCode, session.token].every(item => typeof item === 'string' && item.length > 0)
    && Number.isInteger(session.seat) && session.seat >= 0 && session.seat < 4
    && isRoomView(session.view, session) && session.view.inviteCode === session.inviteCode;
}
async function enterRoom(path: string, values: Record<string, unknown>): Promise<Session> {
  const intent = JSON.stringify([path, values]);
  // Capture the namespace before awaiting; a late acknowledgement cannot clear another scope's receipt.
  const storage = playerStorage();
  let receipt = entryMemory.get(storage.scope);
  try { receipt = JSON.parse(storage.getItem(ENTRY_KEY) || 'null') || receipt; } catch { /* Keep an in-memory recovery key. */ }
  if (!receipt || receipt.intent !== intent || typeof receipt.requestId !== 'string' || !receipt.requestId) receipt = { intent, requestId: newCommandId() };
  entryMemory.set(storage.scope, receipt);
  try { storage.setItem(ENTRY_KEY, JSON.stringify(receipt)); } catch { /* Storage may be disabled. */ }
  const init = { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ ...values, requestId: receipt.requestId }) };
  const attempt = async () => {
    const session = await request<unknown>(path, init);
    if (!isEntrySession(session)) throw new ApiError(0, '入桌回执格式不正确，结果尚未确认，请重试原请求。');
    return session;
  };
  try {
    let session: Session;
    try { session = await attempt(); }
    catch (error) {
      if (!supportsEntryReceipts || !(error instanceof ApiError) || (error.status !== 0 && error.status < 500)) throw error;
      session = await attempt();
    }
    if (currentEntry(receipt, storage)) {
      // A usable response is not yet durable recovery: keep its ID if any seat write fails.
      const { roomId, inviteCode, token, seat } = session;
      acknowledgedEntries.set(storage.scope, { receipt, session: { roomId, inviteCode, token, seat } });
      saveSession(session, storage);
    } else {
      // A newer entry owns the active seat. Preserve this late seat without replacing that identity.
      try { rememberSeat(session, storage); } catch { /* The returned seat remains usable in this tab. */ }
    }
    return session;
  } catch (error) {
    if (error instanceof ApiError && error.code === 'unsupported_room_version') {
      // This key identifies an obsolete room. A later explicit new-game request
      // needs a fresh key; never silently resend the rejected request.
      clearEntry(receipt, storage);
    }
    throw error; // Other failures retain the exact original key for recovery.
  }
}
export const createRoom = (name: string, mode: 'duel' | 'teams', deckId: string) => enterRoom('/api/rooms', { name, mode, deckId });
export const joinRoom = (inviteCode: string, name: string, deckId: string) => enterRoom('/api/rooms/join', { inviteCode, name, deckId });
export const createRoomWithDeck = (name: string, mode: 'duel' | 'teams', deckDraft: DeckDraft) => enterRoom('/api/rooms', { name, mode, deckDraft });
export const joinRoomWithDeck = (inviteCode: string, name: string, deckDraft: DeckDraft) => enterRoom('/api/rooms/join', { inviteCode, name, deckDraft });

export async function pollState(session: Viewer, version: number | undefined, signal: AbortSignal): Promise<View | null> {
  const query = new URLSearchParams();
  if (!('token' in session)) query.set('invite', session.inviteCode);
  if (version !== undefined) query.set('afterVersion', String(version));
  const path = `${roomPath(session)}/${'token' in session ? 'state' : 'spectate'}?${query}`;
  let response: Response;
  try { response = await fetch(path, { headers: 'token' in session ? headers(session) : undefined, signal: timedSignal(signal), cache: 'no-store' }); }
  catch { throw new ApiError(0, '暂时无法连接牌桌服务，请检查连接后重试。'); }
  if (response.status === 204) return null;
  const body = await response.json().catch(() => ({}));
  if (!response.ok) throw new ApiError(response.status, body.message || '同步暂不可用。', body.view, typeof body.error === 'string' ? body.error : undefined);
  if (!isRoomView(body, session)) throw new ApiError(0, '同步返回格式不正确。');
  return body;
}

export function actionPayload(action: Action | (Action & { id: string; label: string; description?: string })): Action {
  if (action.kind === 'rewindPractice') return { kind: action.kind, step: action.step };
  if (action.kind === 'setBot') return { kind: action.kind, seat: action.seat, occupied: action.occupied };
  const { kind, amount, cardId, targetId, region, option, abilityId, costSelected, choiceId, selected, top, bottom, allocations, deckDraft, windowId, intentId } = action;
  return { kind, amount, cardId, targetId, region, option, abilityId, costSelected, choiceId, selected, top, bottom, allocations, deckDraft, windowId, intentId,
    ...(action.action ? { action: actionPayload(action.action) } : {}) };
}
const sessionKinds = new Set(['rewindPractice', 'setBot', 'game', 'beginResponse', 'passResponse', 'cancelAndPass', 'submitResponse', 'pauseRoom', 'resumeRoom', 'concede']);
/** Only the new room envelope wraps actions; pinned older rooms keep their exact request contract. */
export function actionForRoom(view: View, action: Action): Action {
  const payload = actionPayload(action);
  if (view.serverNowMs === undefined || sessionKinds.has(payload.kind)) return payload;
  const window = view.responseWindow;
  if (!window || view.pendingChoice || view.waitingChoice || payload.kind === 'inspect-hidden') return { kind: 'game', action: payload };
  const member = window.members.find(item => item.playerId === view.you);
  if (payload.kind === 'pass') {
    if (member?.status === 'undecided') return { kind: 'passResponse', windowId: window.id };
    if (member?.status === 'composing' && window.myIntentId) return { kind: 'cancelAndPass', windowId: window.id, intentId: window.myIntentId };
  } else if (member?.status === 'composing' && window.myIntentId) {
    return { kind: 'submitResponse', windowId: window.id, intentId: window.myIntentId, action: payload };
  }
  throw new Error('请先选择连锁；已让过的窗口须等待牌桌继续。');
}
export async function sendCommand(session: SavedSession, version: number, action: Action, commandId: string = newCommandId()) {
  const botSeat = action.kind === 'setBot';
  const view = await request<unknown>(`${roomPath(session)}/${botSeat ? 'bots' : 'commands'}`, {
    method: 'POST', headers: { ...headers(session), 'Content-Type': 'application/json' },
    body: JSON.stringify({ commandId, expectedVersion: version, ...(botSeat ? { seat: action.seat, occupied: action.occupied } : { action: actionPayload(action) }) }),
  });
  // A deadline tick may share the command revision; replay still binds the original version.
  if (!isRoomView(view, session) || view.version < version) throw new ApiError(0, '行动回执格式不正确，结果尚未确认。');
  return view;
}

/** SSE over authenticated fetch keeps the seat credential out of URLs and browser history. */
export async function streamEvents(session: SavedSession, signal: AbortSignal, onVersion: (version: number) => void) {
  const response = await fetch(`${roomPath(session)}/events`, { headers: { ...headers(session), Accept: 'text/event-stream' }, signal });
  if (!response.ok || !response.body || !response.headers.get('content-type')?.startsWith('text/event-stream')) return;
  const reader = response.body.getReader();
  const decoder = new TextDecoder();
  let buffer = '';
  try {
    while (!signal.aborted) {
      const { done, value } = await reader.read();
      if (done) break;
      buffer = (buffer + decoder.decode(value, { stream: true })).replace(/\r\n/g, '\n');
      let boundary: number;
      while ((boundary = buffer.indexOf('\n\n')) >= 0) {
        const event = buffer.slice(0, boundary); buffer = buffer.slice(boundary + 2);
        const lines = event.split('\n');
        const data = lines.find(line => line.startsWith('data:'));
        if (lines.includes('event: version') && data) onVersion(JSON.parse(data.slice(5)).version);
      }
    }
  } finally { reader.releaseLock(); }
}
