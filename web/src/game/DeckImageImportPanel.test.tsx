import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import { DeckImageImportPanel } from './DeckImageImportPanel';
import { DeckLibrary } from './DeckLibraryPanel';
import { testCatalog } from './testFixtures';

afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

it('shows the new blank deck button before collapsed settings', () => {
  render(<DeckLibrary catalog={testCatalog} />);
  const button = screen.getByRole('button', { name: '新建空白牌组' });
  expect(button.closest('[hidden]')).toBeNull();
  expect(screen.getByRole('button', { name: '识图导入卡组' })).toBeInTheDocument();
});

it('compresses large photos, previews matches and warnings, then applies once', async () => {
  const canvas = HTMLCanvasElement.prototype;
  vi.stubGlobal('Image', class {
    naturalWidth = 2000;
    naturalHeight = 1000;
    decode = vi.fn().mockResolvedValue(undefined);
  });
  vi.spyOn(URL, 'createObjectURL').mockReturnValue('blob:test');
  vi.spyOn(URL, 'revokeObjectURL').mockImplementation(() => {});
  vi.spyOn(canvas, 'getContext').mockReturnValue({ drawImage: vi.fn(), fillRect: vi.fn() } as unknown as CanvasRenderingContext2D);
  const jpeg = new Blob(['encoded'], { type: 'image/jpeg' });
  vi.spyOn(canvas, 'toBlob').mockImplementation(function (this: HTMLCanvasElement, callback, type) {
    expect([this.width, this.height, type]).toEqual([1600, 800, 'image/jpeg']);
    callback(jpeg);
  });
  const result = { cards: [{ cardId: 'JC125', count: 2 }], societyId: null, warnings: ['「不认识」未匹配'] };
  let reply!: (response: Response) => void;
  const fetch = vi.fn(() => new Promise<Response>(resolve => { reply = resolve; }));
  vi.stubGlobal('fetch', fetch);
  const apply = vi.fn();
  const { container } = render(<DeckImageImportPanel disabled={false} draftId="one" onApply={apply} nameOf={() => '无知路人'} />);
  fireEvent.change(container.querySelector('input')!, { target: { files: [new File(['source'], 'hand.png', { type: 'image/png' })] } });
  expect(screen.getByRole('status')).toHaveTextContent('正在识别');
  await waitFor(() => expect(fetch).toHaveBeenCalledWith('/api/deck/import-image', expect.objectContaining({ body: jpeg, method: 'POST' })));
  reply(Response.json(result));
  expect(await screen.findByText(/已匹配 2 张/)).toBeInTheDocument();
  expect(screen.getByText('无知路人（JC125） ×2')).toBeInTheDocument();
  expect(screen.getByText('「不认识」未匹配')).toBeInTheDocument();
  fireEvent.click(screen.getByRole('button', { name: '用识图结果替换当前草稿卡牌' }));
  expect(apply).toHaveBeenCalledExactlyOnceWith(result);
});
