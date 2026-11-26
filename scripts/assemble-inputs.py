"""Assemble only the current run's Rust outputs for the browser and Worker tests."""
import json
import os
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[1]
OUTPUT = Path(os.environ['NATIVE_FIXTURE_DIR']).resolve()
RAW = OUTPUT / 'raw'
TOOLS = ROOT / 'tools/fixture-tools'
WASM = ROOT / 'rust-game-wasm/pkg/hegemony_wasm_bg.wasm'


def read(file):
    return json.loads(file.read_bytes())


def write(name, data):
    (OUTPUT / (name + '.json')).write_text(json.dumps(data, ensure_ascii=False, separators=(',', ':')))


def rows(directory):
    paths = sorted(directory.glob('*.json'))
    if not paths:
        raise ValueError(f'No Native exports in {directory}')
    return {path.stem: read(path) for path in paths}


def run(*command):
    subprocess.run(command, cwd=ROOT, check=True)


def pack_public_room(path):
    with path.open() as stream:
        initial = json.loads(next(stream))
        assert initial['kind'] == 'initial' and initial['case'] == path.stem
        state, steps, complete = initial['state'], [], False
        for line in stream:
            row = json.loads(line)
            if row['kind'] == 'step':
                assert row['state'] == state and not complete
                state = row['expected']['state']
                steps.append(row)
            elif row['kind'] == 'complete':
                assert row['commands'] == len(steps) and row['finalState'] == state
                complete = True
        assert complete, path
    view = initial['views'][0]
    write(path.stem, {**initial, 'initialState': initial['state'], 'nativeRoomId': view['roomId'],
                      'nativeInviteCode': view['inviteCode'], 'steps': steps})


def pack_source_regions():
    raw = read(RAW / 'jc041-p2/p2.json')
    catalog = read(OUTPUT / 'jc041.json')['catalog']
    assert raw['currentIdentity'] == catalog['engineVersion']
    assert raw['originalState'] == raw['legal'][0]['initial']['state']
    assert raw['originalViews'] == raw['legal'][0]['initial']['views']
    view = raw['originalViews'][0]
    invalid = [{**row, 'roomId': view['roomId'], 'inviteCode': view['inviteCode'], 'revision': view['version']}
               for row in raw['cases']]
    write('jc041-regions', {'catalog': catalog, 'scenarios': raw['legal'], 'invalid': invalid})


def assemble():
    for group, parts in {
        'bq044': ['bq044-core', 'bq044-trigger'],
        'bq047': ['bq047-natural', 'bq047-prepared', 'bq047-extra'],
        'bq095': ['bq095-prepared', 'bq095-natural'],
        'wm026': ['wm026-natural', 'wm026-prepared'],
        'msbq01': ['msbq01-natural', 'msbq01-prepared'],
    }.items():
        cases = []
        for part in parts:
            packet = read(OUTPUT / (part + '.json'))
            cases.extend(packet.get('cases', [packet]))
        write(group, {'cases': cases})
    for name, marker in [('cq13', 'conversionDeclarationStep'), ('cq-pair', 'firstMechanismStep'),
                         ('lc04', 'firstMechanismStep'), ('doom-clock', None)]:
        packet = read(OUTPUT / (name + '.json'))
        cases = packet.get('cases', [packet])
        if marker:
            for case in cases:
                start = case['construction'][marker]
                if start:
                    case['initial'] = {'state': case['steps'][start]['state'], 'views': case['steps'][start-1]['views']}
                    case['steps'] = case['steps'][start:]
                    case['construction'][marker] = 0
                case.setdefault('nativePreparationCommands', start)
        write(name, {'cases': cases, 'catalog': packet['catalog']})
    core = read(OUTPUT / 'core-candidate.json')
    natural = read(OUTPUT / 'shoggoth-natural.json')
    assert natural['construction']['noLayoutOrResourceMutation']
    core['cases'] = [case for case in core['cases'] if case['name'] != natural['name']] + [natural]
    write('core-candidate', core)
    for name in 'jc035 jc041 jc044 jc054 jc057 jc066 msjc0405 response-preview xq23 xq23-owner'.split():
        packet, = rows(RAW / name / 'native').values()
        write(name, packet)
    pack_source_regions()
    for name in ['bq035', 'wm062', 'jz46']:
        scenarios = rows(RAW / name / 'native')
        invalid = rows(RAW / name / 'invalid')
        for key, row in invalid.items():
            row['inputName'] = key + '.json'
        write(name, {'catalog': next(iter(scenarios.values()))['catalog'], 'scenarios': list(scenarios.values()),
                     'invalid': list(invalid.values()), 'negative': [{'file': k + '.json'} for k in invalid]})
    for path in sorted((RAW / 'next20').glob('*.jsonl')):
        pack_public_room(path)
    sealed = rows(RAW / 'sealed-ui')
    write('sealed-ui', {'catalog': next(iter(sealed.values()))['catalog'], 'cases': sealed})
    search = rows(RAW / 'search-ui')
    write('search-ui', {'private': search['jz50-private-choice-0'], 'empty': search['jz50-empty-choice-0'],
                        'selected': search['jz50-one']})
    scenarios = list(rows(RAW / 'xq24').values())
    write('xq24', {'catalog': scenarios[0]['catalog'], 'scenarios': scenarios})
    for name in ['jz31', 'jz48', 'jz55', 'jc089', 'mill_public', 'blue-minimum']:
        folder = RAW / ('lifecycle/blue' if name == 'blue-minimum' else name)
        projections = [row for row in rows(folder).values() if 'kind' in row and 'views' in row]
        assert projections, name
        write(name.replace('_', '-'), {'fixtures': projections})
    checkpoints = [read(path) for path in sorted((RAW / 'jz49/trace').glob('checkpoint-*.json'))]
    def board(row):
        return [c for region in row['views'][0]['regions'] for c in region['characters'] if c.get('cardId') == 'JZ49']
    entry = next(row for row in checkpoints if board(row) and
                 (row['views'][0].get('pendingChoice') or {}).get('kind') == 'trigger')
    hidden = next(row for row in checkpoints if any(c.get('faceDown') for c in board(row)))
    chain = read(RAW / 'jz49/chains/paid-response-chain.json')['steps']
    snapshots = {'entry-declaration': entry, 'hidden-deployment': hidden, 'mill-stack': chain[0],
                 'response-composing': next(row for row in chain if
                     (row['views'][2].get('responseWindow') or {}).get('myIntentId') == 'jz49-destroy-response'),
                 'final': chain[-1]}
    write('jz49', {'fixtures': [{'kind': key, 'views': row['views']} for key, row in snapshots.items()]})
    run('node', TOOLS / 'current-classic.mjs', RAW)
    for name in 'jc052 jc061 jc087 jc094 wm023 wm038 wm056 xq25 jz35'.split():
        run('python3', TOOLS / (name + '-current.py'), RAW / name, OUTPUT / (name + '.json'))
    run('python3', TOOLS / 'current-four-faction-choices.py', RAW / 'lifecycle', OUTPUT / 'lifecycle.json')
    run('python3', TOOLS / 'current-win-flow.py', RAW / 'win-flow', OUTPUT)
    run('node', TOOLS / 'current-bq030.mjs', RAW / 'bq030', WASM.with_name('hegemony_wasm.js'), OUTPUT)
    for example, args in [
        ('current_jc052_worker_fixtures', [OUTPUT / 'jc052.json', OUTPUT / 'jc052-worker.json']),
        ('seven_card_ui_fixtures', [OUTPUT / 'seven-card.json']),
    ]:
        run('cargo', 'run', '--locked', '-j', '12', '-p', 'hegemony-wasm', '--example', example, '--', *args)


if __name__ == '__main__':
    assemble()
    run('node', ROOT / 'rust-game-wasm/tests/compare-room.mjs', '--generated', OUTPUT)
