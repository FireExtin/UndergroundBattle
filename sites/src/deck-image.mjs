import { HttpError } from './service.mjs';

const MAX_IMAGE = 6 * 1024 * 1024;
const MAX_REPLY = 256 * 1024;
const TIMEOUT = 40_000;

async function readBytes(message, limit, tooLarge, signal) {
  if (Number(message.headers.get('content-length')) > limit) throw tooLarge;
  if (!message.body) return new Uint8Array();
  const reader = message.body.getReader();
  const abort = () => { void reader.cancel().catch(() => {}); };
  signal.addEventListener('abort', abort, { once: true });
  try {
    const chunks = [];
    let size = 0;
    for (;;) {
      signal.throwIfAborted();
      const { value, done } = await reader.read();
      signal.throwIfAborted();
      if (done) break;
      size += value.length;
      if (size > limit) {
        abort();
        throw tooLarge;
      }
      chunks.push(value);
    }
    const bytes = new Uint8Array(size);
    let offset = 0;
    for (const chunk of chunks) {
      bytes.set(chunk, offset);
      offset += chunk.length;
    }
    return bytes;
  } finally {
    signal.removeEventListener('abort', abort);
    reader.releaseLock();
  }
}

function imageUrl(bytes) {
  const starts = (signature, offset = 0) => signature.every((byte, index) => bytes[offset + index] === byte);
  const mime = starts([255, 216, 255]) ? 'jpeg'
    : starts([137, 80, 78, 71, 13, 10, 26, 10]) ? 'png'
    : starts([82, 73, 70, 70]) && starts([87, 69, 66, 80], 8) ? 'webp' : null;
  if (!mime) throw new HttpError(415, '请上传 JPEG、PNG 或 WebP 图片。');
  let base64 = '';
  for (let offset = 0; offset < bytes.length; offset += 24_576) {
    base64 += btoa(String.fromCharCode(...bytes.subarray(offset, offset + 24_576)));
  }
  return `data:image/${mime};base64,${base64}`;
}

export function createDeckImageImporter(kernel, now, upstream = fetch) {
  // shortcut: limits apply per Worker isolate; use a managed rate-limit binding for a zone-wide quota.
  let active = 0;
  let started = now();
  let requests = 0;
  return async (request, env) => {
    const { VISION_API_URL: url, VISION_API_KEY: key, VISION_MODEL: model } = env;
    if (!URL.canParse(url) || new URL(url).protocol !== 'https:' || !key?.trim() || !model?.trim()) {
      throw new HttpError(503, '识图导入尚未配置。');
    }
    const rateError = () => new HttpError(429, '识图请求过多，请稍后重试。');
    if (active >= 2) throw rateError();
    active++;
    try {
      const upload = AbortSignal.timeout(TIMEOUT);
      const bytes = await readBytes(request, MAX_IMAGE, new HttpError(413, '图片不能超过 6 MB。'), upload)
        .catch(error => {
          if (error instanceof HttpError) throw error;
          throw upload.aborted ? new HttpError(408, '上传超时，请重试。') : new HttpError(400, '无法读取图片，请重新上传。');
        });
      const image = imageUrl(bytes);
      const time = now();
      if (time - started >= 60_000) { started = time; requests = 0; }
      if (requests >= 30) throw rateError();
      requests++;
      const signal = AbortSignal.timeout(TIMEOUT);
      const unavailable = new HttpError(502, '识图服务暂不可用，请稍后重试。');
      let content;
      try {
        const response = await upstream(url, {
          method: 'POST', redirect: 'error', signal,
          headers: { 'Content-Type': 'application/json', Authorization: `Bearer ${key}` },
          body: JSON.stringify({ model, max_tokens: 1024, temperature: 0.1, messages: [{ role: 'user', content: [
            { type: 'image_url', image_url: { url: image } },
            { type: 'text', text: kernel.deckImagePrompt() },
          ] }] }),
        });
        if (!response.ok) throw unavailable;
        const reply = await readBytes(response, MAX_REPLY, unavailable, signal);
        content = JSON.parse(new TextDecoder().decode(reply)).choices?.[0]?.message?.content;
      } catch {
        throw signal.aborted ? new HttpError(504, '识图超时，请重试或裁剪截图。') : unavailable;
      }
      const result = typeof content === 'string' && kernel.matchDeckImage(content);
      if (!result) throw new HttpError(502, '识图结果无法读取，请裁剪至牌组区域后重试。');
      return JSON.parse(result);
    } finally {
      active--;
    }
  };
}
