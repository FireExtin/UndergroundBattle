import { fireEvent, render, screen } from '@testing-library/react';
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
  const { container } = render(<CityAir name="纽约" awakened={false} />);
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
  for (const selector of ['.hg-region', '.city-inspect']) {
    const host = container.querySelector(selector)!;
    expect(host).toHaveAttribute('data-leader', 'theirs');
    expect(host.querySelector('.veil-air')).toHaveAttribute('data-weather', 'petals');
    expect(host.querySelector('.veil-eye')).toBeInTheDocument();
  }
});
