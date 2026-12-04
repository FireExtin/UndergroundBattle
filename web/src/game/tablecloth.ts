import { factions } from './factions';
import type { Card, CardDefinition, View } from './types';

const byColor = new Map<string, string>(factions.map(item => [item.color, item.id]));

/** The two most-played faction ids among weighted cards, strongest first; neutral when nothing is known. */
function topTwo(weights: Map<string, number>): [string, string] {
  const ranked = [...weights].sort((a, b) => b[1] - a[1]).map(([id]) => id);
  return [ranked[0] || 'neutral', ranked[1] || ranked[0] || 'neutral'];
}

function add(weights: Map<string, number>, color: string | undefined, weight: number) {
  const id = color && byColor.get(color);
  if (id) weights.set(id, (weights.get(id) || 0) + weight);
}

/**
 * Tablecloth factions for each side of the table: the viewer's team reads its own deck list,
 * the other team reads its societies and every face-up card it owns.
 */
export function tablecloth(view: View, definitions: Map<string, CardDefinition>) {
  const team = view.players.find(player => player.id === view.you)?.team ?? 0;
  const teamOf = new Map(view.players.map(player => [player.id, player.team]));
  const sides = [new Map<string, number>(), new Map<string, number>()];
  const side = (owner: string) => sides[teamOf.get(owner) === team ? 0 : 1];
  for (const entry of view.yourDeck?.cards || []) add(sides[0], definitions.get(entry.cardId)?.color, entry.count);
  for (const zone of view.societyZones || []) if (zone.card) add(side(zone.playerId), zone.card.color || definitions.get(zone.card.cardId || '')?.color, 6);
  const seen: Card[] = [...view.regions.flatMap(region => region.characters), ...view.graveyard, ...view.assets, ...view.scoreCards];
  for (const card of seen) if (!card.faceDown) add(side(card.owner), card.color || definitions.get(card.cardId || '')?.color, 1);
  return { mine: topTwo(sides[0]), theirs: topTwo(sides[1]) };
}
