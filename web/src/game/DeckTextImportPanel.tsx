import { useId, useMemo, useState } from 'react';
import { createDeckDraft } from './deckLibrary';
import type { DeckCatalog, DeckDraft } from './deckLibrary';
import { previewDeckTextImport } from './deckTextImport';
import './uw-deck-import.css';

export function DeckTextImportPanel({ catalog, disabled, dirty, onImport }: {
  catalog: DeckCatalog; disabled: boolean; dirty: boolean; onImport: (draft: DeckDraft) => void;
}) {
  const id = useId();
  const [text, setText] = useState('');
  const [checkedText, setCheckedText] = useState<string | null>(null);
  const preview = useMemo(() => checkedText === null ? null : previewDeckTextImport(checkedText, catalog), [checkedText, catalog]);

  return <details className="hg-deck-import">
    <summary>粘贴卡表文本导入</summary>
    <label className="hg-field" htmlFor={id}>卡表文本</label>
    <textarea id={id} value={text} rows={5} spellCheck={false} disabled={disabled} placeholder="例：JC001 ×2"
      onChange={event => { setText(event.target.value); setCheckedText(null); }} />
    <div className="hg-deck-import-actions">
      <button type="button" className="hg-button hg-button-quiet" disabled={disabled || !text.trim()}
        onClick={() => setCheckedText(text)}>预览卡表</button>
    </div>
    {preview && <section aria-label="卡表文本导入预览">
      <h3>{preview.draft.name}</h3>
      <p role="status">已匹配 {preview.matchedCount} 张（{preview.draft.cards.length} 种）。</p>
      {preview.warnings.length > 0 && <ul aria-label="卡表导入提示">{preview.warnings.map((warning, index) => <li key={index}>
        {warning.line !== undefined && <strong>第 {warning.line} 行「{warning.text}」 </strong>}{warning.message}
      </li>)}</ul>}
      {dirty && <p role="status">请先保存当前草稿，再载入卡表。</p>}
      <button type="button" className="hg-button hg-button-primary" disabled={disabled || dirty || !preview.matchedCount}
        onClick={() => onImport({ ...createDeckDraft(catalog), ...preview.draft })}>将卡表载入新草稿</button>
    </section>}
  </details>;
}
