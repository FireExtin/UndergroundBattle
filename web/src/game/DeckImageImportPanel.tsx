import { useRef, useState } from 'react';
import { request } from './api';
import type { DeckDraft } from './deckLibrary';

type ImportResult = Pick<DeckDraft, 'cards' | 'societyId'> & { warnings: string[] };

export async function prepareDeckImage(file: File): Promise<Blob> {
  const url = URL.createObjectURL(file);
  try {
    const img = new Image();
    img.src = url;
    await img.decode();
    const canvas = document.createElement('canvas');
    const scale = Math.min(1, 1600 / Math.max(img.naturalHeight, img.naturalWidth));
    canvas.width = Math.max(1, Math.round(img.naturalWidth * scale));
    canvas.height = Math.max(1, Math.round(img.naturalHeight * scale));
    const context = canvas.getContext('2d', { alpha: false })!;
    context.fillStyle = '#fff';
    context.fillRect(0, 0, canvas.width, canvas.height);
    context.drawImage(img, 0, 0, canvas.width, canvas.height);
    return await new Promise((resolve, reject) => canvas.toBlob(
      blob => blob ? resolve(blob) : reject(new Error('无法转换图片，请选择 PNG 或 JPEG 截图。')),
      'image/jpeg', 0.9,
    ));
  } finally {
    URL.revokeObjectURL(url);
  }
}

export function DeckImageImportPanel({ disabled, draftId, onApply, nameOf }: {
  disabled: boolean; draftId: string; onApply: (result: ImportResult) => void; nameOf: (id: string) => string;
}) {
  const input = useRef<HTMLInputElement>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState('');
  const [result, setResult] = useState<{ draftId: string; value: ImportResult }>();
  const preview = result?.draftId === draftId ? result.value : undefined;
  async function upload(file: File) {
    setResult(undefined);
    setError('');
    setLoading(true);
    try {
      if (!file.type.startsWith('image/') && !/\.(jpe?g|png|webp|heic|heif|avif)$/i.test(file.name)) throw new Error('请选择图片文件。');
      const body = await prepareDeckImage(file).catch(() => { throw new Error('无法读取此图片，请选择 PNG 或 JPEG 截图。'); });
      const value = await request<ImportResult>('/api/deck/import-image',
        { method: 'POST', headers: { 'Content-Type': body.type }, body }, 90_000);
      setResult({ draftId, value });
    } catch (error) {
      setError(error instanceof Error ? error.message : '识图失败，请重试。');
    } finally {
      setLoading(false);
    }
  }
  return <section className="hg-deck-image-import" aria-label="图片导入牌组">
    <button type="button" className="hg-button hg-button-quiet" disabled={disabled || loading} onClick={() => input.current?.click()}>识图导入卡组</button>
    <input ref={input} hidden type="file" accept="image/*" aria-label="上传牌组截图" onChange={event => {
      const file = event.target.files?.[0];
      event.target.value = '';
      if (file) void upload(file);
    }} />
    {loading && <p role="status">正在识别牌组截图…</p>}
    {error && <p role="alert">{error}</p>}
    {preview && <div aria-label="识图导入预览">
      <p role="status">已匹配 {preview.cards.reduce((total, entry) => total + entry.count, 0)} 张（{preview.cards.length} 种）。</p>
      {preview.societyId && <p>秘社 · {nameOf(preview.societyId)}</p>}
      {!!preview.cards.length && <details open><summary>匹配的卡牌</summary><ul>{preview.cards.map(entry =>
        <li key={entry.cardId}>{nameOf(entry.cardId)}（{entry.cardId}） ×{entry.count}</li>)}</ul></details>}
      {!!preview.warnings.length && <ul aria-label="待核对条目">{preview.warnings.map((warning, index) => <li key={index}>{warning}</li>)}</ul>}
      <button type="button" className="hg-button hg-button-primary" disabled={disabled || !preview.cards.length} onClick={() => {
        onApply(preview);
        setResult(undefined);
      }}>用识图结果替换当前草稿卡牌</button>
    </div>}
  </section>;
}
