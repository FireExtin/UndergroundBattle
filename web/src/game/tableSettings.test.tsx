import { fireEvent, render, screen } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import { Table } from './Table';
import { slowFrames } from './astralRenderer';
import { cue, setVolume, volume } from './sound';
import { testCatalog, testView } from './testFixtures';

afterEach(() => { localStorage.clear(); vi.restoreAllMocks(); vi.unstubAllGlobals(); });

it('drops quality only on six consecutive visible callback gaps above 65ms', () => {
  const slow = slowFrames();
  let now = 0;
  expect(slow(now)).toBe(false);
  for (const reset of [65, null]) {
    for (let i = 0; i < 5; i++) expect(slow(now += 66)).toBe(false);
    expect(slow(reset === null ? null : now += reset)).toBe(false);
  }
  expect(slow(now += 1000)).toBe(false);
  for (let i = 1; i <= 7; i++) expect(slow(now += 66)).toBe(i === 6);
});

it('remembers the slider across tables and keeps the mute switch independent', () => {
  const table = <Table view={{ ...testView, status: 'playing' }} catalog={testCatalog} busy={false} onAction={vi.fn()} />;
  const first = render(table);
  const slider = () => screen.getByLabelText('音效音量');
  expect(slider()).toHaveValue('100');
  fireEvent.change(slider(), { target: { value: '34' } });
  fireEvent.click(screen.getByText('♪ 声音开'));
  first.unmount();
  render(table);
  expect(slider()).toHaveValue('34');
  expect(screen.getByText('♪ 声音关')).toBeInTheDocument();
  expect(volume()).toBe(34);
});

it('scales the shared output and accepts the first cue, other cues and an exact 80ms repeat', () => {
  const start = vi.fn(), master = { value: 1 };
  const param = { setValueAtTime: vi.fn(), exponentialRampToValueAtTime: vi.fn() };
  let first = true;
  vi.stubGlobal('AudioContext', class {
    state = 'running'; currentTime = 0;
    createGain() { const gain = first ? master : param; first = false; return { gain, connect: vi.fn() }; }
    createOscillator() { return { frequency: param, connect: (node: GainNode) => node, start, stop: vi.fn() }; }
  });
  let now = 0;
  vi.spyOn(performance, 'now').mockImplementation(() => now);
  setVolume(40);
  cue('turn');
  expect(master.value).toBe(.4);
  expect(start).toHaveBeenCalledTimes(2);
  now = 79;
  cue('turn');
  expect(start).toHaveBeenCalledTimes(2);
  cue('score');
  expect(start).toHaveBeenCalledTimes(5);
  now = 80;
  cue('turn');
  expect(start).toHaveBeenCalledTimes(7);
  setVolume(0);
  expect(master.value).toBe(0);
  now = 200;
  cue('turn');
  expect(start).toHaveBeenCalledTimes(7);
});
