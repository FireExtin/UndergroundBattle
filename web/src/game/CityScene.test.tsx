import { act, fireEvent, render, screen } from '@testing-library/react';
import { expect, it, vi } from 'vitest';
import { CityAir, CityGallery } from './CityScene';
import { Table } from './Table';
import { testCatalog, testView } from './testFixtures';
import type { View } from './types';

it('previews the city and contest independently of any game', () => {
  const { container } = render(<CityGallery initial="莫斯科" />);
  expect(container.querySelector('.veil-air')).toHaveAttribute('data-weather', 'snow');
  fireEvent.click(screen.getByRole('button', { name: '争夺中' }));
  fireEvent.click(screen.getByRole('button', { name: '上海' }));
  expect(screen.getByRole('heading')).toHaveTextContent('上海');
  expect(container.querySelector('.city-boat')).toBeInTheDocument();
  expect(container.querySelector('.veil-eye')).toBeInTheDocument();
  fireEvent.click(screen.getByRole('button', { name: '我方领先' }));
  expect(container.querySelector('.veil-eye')).not.toBeInTheDocument();
  expect(container.querySelector('.city-window')).toHaveAttribute('data-leader', 'mine');
  fireEvent.click(screen.getByRole('button', { name: '常态' }));
  expect(container.querySelector('.city-window')).not.toHaveAttribute('data-leader');
});

it('keeps the printed art and weather in regions without a painted panorama', () => {
  const { container } = render(<CityAir name="巴黎" awakened={false} />);
  expect(container.querySelector('.veil-sky')).toBeInTheDocument();
  expect(container.querySelector('.veil-air')).toHaveAttribute('data-weather', 'rain');
  expect(container.querySelector('canvas')).toBeNull();
});

it('reflects actual influence and control threshold in both views of a region', () => {
  const view: View = { ...testView, status: 'playing', regions: [{
    id: 'region-one', index: 0, cardId: 'JC001', name: '京都', threshold: 3, points: 1,
    influence: [1, 3], characters: [],
  }] };
  const { container } = render(<Table view={view} catalog={testCatalog} busy={false} connection="online" onAction={vi.fn()} />);
  fireEvent.click(screen.getByRole('button', { name: '查看地区1 京都' }));
  expect(container.querySelector(".city-lead")).toHaveTextContent("对方领先");
  expect(container.querySelector(".city-tally")).toHaveTextContent("我方 1 · 对方 3");
  for (const selector of ['.hg-region', '.city-inspect']) {
    const host = container.querySelector(selector)!;
    expect(host).toHaveAttribute('data-leader', 'theirs');
    expect(host.querySelector('.veil-air')).toHaveAttribute('data-weather', 'petals');
    expect(host.querySelector('.veil-eye')).toBeInTheDocument();
  }
});

it('plays the reversal once and lets manual input interrupt it', () => {
  vi.useFakeTimers();
  try {
    const { container } = render(<CityGallery initial="沉没的废墟" />);
    expect(container.querySelector('.city-fish')).toBeInTheDocument();
    const play = () => fireEvent.click(screen.getByRole('button', { name: '播放争夺' }));
    const advance = (ms: number) => act(() => { vi.advanceTimersByTime(ms); });
    play();
    advance(1200);
    expect(screen.getByRole('status')).toHaveTextContent('对方领先');
    advance(2400);
    expect(screen.getByRole('status')).toHaveTextContent('争夺中');
    advance(2400);
    expect(screen.getByRole('status')).toHaveTextContent('我方领先');
    play();
    fireEvent.click(screen.getByRole('button', { name: '常态' }));
    advance(8000);
    expect(screen.queryByRole('status')).toBeNull();
    for (const name of ['纽约', '切尔诺贝利', '死者之城', '沉没的废墟']) {
      fireEvent.click(screen.getByRole('button', { name }));
      expect(container.querySelector('.city-camera')).toHaveAttribute('data-city', name);
    }
  } finally {
    vi.useRealTimers();
  }
});
