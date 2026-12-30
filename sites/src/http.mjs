import { HttpError, RoomService } from './service.mjs';
import { enqueue, matchStatus, cancelMatch } from './match.mjs';
import { createDeckImageImporter } from './deck-image.mjs';
import { storageFailure } from './storage-errors.mjs';

const json = (body, status = 200) => new Response(JSON.stringify(body), {
  status, headers: { 'Content-Type': 'application/json; charset=utf-8', 'Cache-Control': 'no-store' },
});
async function body(request) {
  if (Number(request.headers.get('content-length')) > 65536) throw new HttpError(413, '请求过大');
  const text = await request.text();
  if (new TextEncoder().encode(text).length > 65536) throw new HttpError(413, '请求过大');
  try {
    const value = JSON.parse(text);
    if (!value || typeof value !== 'object' || Array.isArray(value)) throw new Error();
    return value;
  } catch { throw new HttpError(400, '请求格式不正确'); }
}
export function createWorker(kernel, now = Date.now, upstream = fetch) {
  const importImage = createDeckImageImporter(kernel, now, upstream);
  return {
  async fetch(request, env) {
    const url = new URL(request.url);
    if (!url.pathname.startsWith('/api/')) return env.ASSETS.fetch(request);
    let service;
    try {
      if (request.method === 'GET' && url.pathname === '/api/health') return json({ ok: true, service: 'hegemony-worker', engineVersion: JSON.parse(kernel.catalog()).engineVersion, transport: 'polling' });
      if (request.method === 'GET' && url.pathname === '/api/catalog') return json({ ...JSON.parse(kernel.catalog()), transport: 'polling', entryIdempotency: true });
      if (request.method === 'POST' && url.pathname === '/api/deck/import-image') return json(await importImage(request, env));
      // Ordinary DB binding queries go to the primary; no read-replica Sessions are used.
      service = new RoomService(env.DB, kernel, now);
      if (request.method === 'POST' && url.pathname === '/api/match') return json(await enqueue(service, await body(request)));
      const ticketPath = url.pathname.match(/^\/api\/match\/([^/]+)(\/fill)?$/);
      if (ticketPath) {
        const [, ticket, fill] = ticketPath;
        if (request.method === (fill ? 'POST' : 'GET')) return json(await matchStatus(service, ticket, Boolean(fill)));
        if (!fill && request.method === 'DELETE') return json(await cancelMatch(service, ticket));
        throw new HttpError(405, '请求方法不支持');
      }
      const entry = async result => ({ ...result, view: await service.publicView(result.view) });
      if (request.method === 'POST' && url.pathname === '/api/rooms') return json(await entry(await service.create(await body(request))));
      if (request.method === 'POST' && url.pathname === '/api/rooms/join') return json(await entry(await service.join(await body(request))));
      const match = url.pathname.match(/^\/api\/rooms\/([a-f0-9]{24})\/(state|spectate|replay|bot-traces|commands|events|catalog|quote|bots)$/);
      if (!match) throw new HttpError(404, '接口不存在');
      const [, id, operation] = match;
      if (operation === 'replay' && request.method === 'GET') {
        return new Response(await service.replay(id, request.headers.get('authorization'), url.searchParams.get('invite')),
          { headers: { 'Content-Type': 'application/json; charset=utf-8', 'Cache-Control': 'no-store' } });
      }
      if (operation === 'bot-traces' && request.method === 'GET') {
        return json(await service.botTraces(id, request.headers.get('authorization'), url.searchParams.get('invite')));
      }
      if (operation === 'catalog' && request.method === 'GET') return json({ ...await service.catalog(id, request.headers.get('authorization')), transport: 'polling', entryIdempotency: true });
      if ((operation === 'state' || operation === 'spectate') && request.method === 'GET') {
        const after = url.searchParams.get('afterVersion');
        const view = operation === 'spectate'
          ? await service.spectate(id, url.searchParams.get('invite'), after)
          : await service.state(id, request.headers.get('authorization'), after);
        return view ? json(await service.publicView(view)) : new Response(null, { status: 204, headers: { 'Cache-Control': 'no-store' } });
      }
      if (operation === 'bots' && request.method === 'POST') {
        const { commandId, expectedVersion, ...seat } = await body(request);
        return json(await service.publicView(await service.command(id, request.headers.get('authorization'),
          { commandId, expectedVersion, action: { ...seat, kind: 'setBot' } })));
      }
      if (operation === 'commands' && request.method === 'POST') return json(await service.publicView(await service.command(id, request.headers.get('authorization'), await body(request))));
      if (operation === 'quote' && request.method === 'POST') return json(await service.quote(id, request.headers.get('authorization'), await body(request)));
      if (operation === 'events') throw new HttpError(410, '本服务按版本轮询同步，请刷新客户端。');
      throw new HttpError(405, '请求方法不支持');
    } catch (error) {
      if (error === 'unsupported_room_version') return json({ error, message: '旧牌桌使用的规则已停止支持，请返回大厅新建牌桌。' }, 410);
      if (error instanceof HttpError) {
        try {
          return json({ error: error.code || (error.status === 401 ? 'invalid_seat_token' : 'request_failed'), message: error.message,
            ...(error.view ? { view: await service.publicView(error.view) } : {}) }, error.status);
        } catch { return json({ error: 'storage_error', message: '牌桌记录暂不可用，请使用原请求重试。' }, 503); }
      }
      // No room state, command body, token, invite, or database error details are logged.
      console.error('hegemony persistence operation failed', storageFailure(error));
      return json({ error: 'storage_error', message: '牌桌服务暂不可用，未确认此操作。请使用原请求重试。' }, 503);
    }
  },
}; }
