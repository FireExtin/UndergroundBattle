"""Translate the frozen 116 tape to 117's private frame layout, for test replay only."""
import hashlib
import json
from pathlib import Path
import sys

OLD = 'rust-v0.2.116-plan-search'
NEW = 'rust-v0.2.117-printed-steps'
ABILITIES = {
    'death-source-influence': 'JZ31', 'death-find-nightmare': 'JZ61',
    'search-cheap-spell-book-entry': 'JC007', 'airdrop': 'JC131',
    'search-any-private': 'WM003', 'cq11-generate-cultist': 'CQ11',
    'return-magic': 'JC006', 'rescue': 'JC075', 'cq27-prepare-bottom-walker': 'CQ27',
    'take-bottom': 'JC049', 'bq046-bottom-hand': 'BQ046', 'clock-wm037-play': 'WM037',
    'batch3-bq037-feed': 'BQ037', 'cq13-leave-destroy': 'CQ13',
    'jc052-destroy-other-original-region-characters': 'JC052',
    'recover-entry': 'JC086', 'batch20-bq080-return': 'BQ080',
    'jz53-entry-recover': 'JZ53', 'recover-grave-discard': 'XQ38',
}
SEARCH = {'JZ61', 'JC007', 'JC131', 'WM003'}
FRAGMENTS = {'XQ38', 'CQ13', 'CQ27', 'JC049', 'BQ046', 'WM037'}


def reference(card):
    return {'card': card, **({} if card in FRAGMENTS else {'ability': 0}), 'slot': 0}


def printed_ops(ops, card):
    if card == 'CQ27':
        return [*ops, {'Plan': reference(card)}]
    if card == 'BQ037':
        obs = ops[0]['BQ037FeedPair']['observation']
        if obs:
            ops[0]['BQ037FeedPair']['observation'] = {'event_id': obs['event_id'], 'entered': obs['entered']['card']['id']}
    else:
        ops[int(card == 'WM037')] = {'Plan': reference(card)}
    return ops


def frame_encoding(obj):
    if 'ability' in obj and 'source' in obj and isinstance(obj['ability'], dict):
        ability = obj['ability']
        card = ABILITIES.get(ability['key'])
        if card == obj['source']['card']['definition']:
            ability['ops'] = printed_ops(ability['ops'], card)
            if card == 'JZ53':
                ability['targets'][0]['predicate'] = {'Plan': reference(card)}
            if card == 'BQ037':
                ability['event'] = 'PlanObserved'
    if 'steps' in obj and 'ability_key' in obj:
        card = ABILITIES.get(obj['ability_key'])
        if card == obj['source']['card']['definition']:
            if card == 'JZ53':
                obj['targets'][0]['spec']['predicate'] = {'Plan': reference(card)}
            steps = obj['steps']
            ops = printed_ops([s['op'] for s in steps], card)
            if card == 'CQ27':
                steps.append({'context': obj['actor'], 'op': ops[-1]})
            for step, op in zip(steps, ops):
                step['op'] = op
    if 'choice' in obj and 'frame' in obj:
        frame = obj['frame']
        if isinstance(frame, dict) and isinstance(obj['choice'], dict) and 'Search' in obj['choice']:
            card = ABILITIES.get(frame['ability_key'])
            if card in SEARCH and card == frame['source']['card']['definition']:
                obj['choice'] = {'PlanSearch': reference(card)}


def encode(obj):
    return json.dumps(obj, ensure_ascii=False, separators=(',', ':'))


def translate(obj, state=False):
    if isinstance(obj, dict):
        if state:
            frame_encoding(obj)
        for key, value in obj.items():
            if key in ('engine', 'engineVersion') and value == OLD:
                obj[key] = NEW
            elif key in ('state', 'initialState', 'finalState') and isinstance(value, str):
                obj[key] = encode(translate(json.loads(value), True))
            elif key == 'args' and obj.get('operation') == 'initialFixture':
                value[0] = encode(translate(json.loads(value[0]), True))
            else:
                translate(value, state)
    elif isinstance(obj, list):
        for value in obj:
            translate(value, state)
    return obj


def main():
    source, dest = map(Path, sys.argv[1:])
    index = json.loads((source / 'commands.json').read_bytes())
    old = index['catalog']['engineVersion']
    current = json.loads(Path('rust-game/data/cards.json').read_bytes())['engineVersion']
    if old == current:
        print(source)
        return
    if (old, current) != (OLD, NEW):
        sys.exit(f'No equivalence mapping from {old} to {current}')
    (dest / 'commands.json.cases').mkdir()
    for entry in index['cases']:
        path = entry['fixtureFile']
        data = translate(json.loads((source / path).read_bytes()))
        encoded = encode(data).encode()
        (dest / path).write_bytes(encoded)
        entry.update(bytes=len(encoded), sha256=hashlib.sha256(encoded).hexdigest())
    (dest / 'commands.json').write_text(encode(translate(index)))
    for path in ['bq058.json', 'death.json']:
        (dest / path).write_text(encode(translate(json.loads((source / path).read_bytes()))))
    print(dest)


if __name__ == '__main__':
    main()
