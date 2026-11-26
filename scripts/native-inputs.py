"""Run the workspace tests and collect Native inputs for the JS test suites."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

# These names are the existing Rust test exporters, each producing fresh output.
PACKETS = {
    'batch20-review-normal': 'ABI112_REVIEW_NATIVE_OUT',
    'shared-rewards': 'ABI112_REWARD_NATIVE_OUT',
    'batch3-inspections': 'BATCH3_ABI94_SMOKE_OUT',
    'batch3-cleanup': 'BATCH3_ABI94_CLEANUP_SMOKE_OUT',
    'batch3-cq07': 'BATCH3_CQ07_SMOKE_OUT',
    'jz56-platform': 'BATCH4_ABI95_NATIVE_OUT',
    'bq044-trigger': 'BQ044_NATIVE_OUT', 'bq044-core': 'BQ044_CORE_OUT',
    'bq047-prepared': 'BQ047_NATIVE_OUT', 'bq047-natural': 'BQ047_NATURAL_OUT',
    'bq047-extra': 'BQ047_EXTRA_OUT', 'bq048-closure': 'BQ048_CLOSURE_NATIVE_OUT',
    'bq095-prepared': 'BQ095_NATIVE_OUT', 'bq095-natural': 'BQ095_NATURAL_OUT',
    'msbq01-prepared': 'MSBQ01_NATIVE_OUT', 'msbq01-natural': 'MSBQ01_NATURAL_OUT',
    'wm026-prepared': 'WM026_NATIVE_OUT', 'wm026-natural': 'WM026_NATURAL_OUT',
    'msbq02-entry': 'MSBQ02_ENTRY_NATIVE_OUT', 'core-candidate': 'BQ046_BQ055_NATIVE_OUT',
    'cq-pair': 'CQ_PAIR_NATIVE_OUT', 'cq13': 'CQ13_NATURAL_OUT', 'doom-clock': 'DOOM_NATURAL_OUT',
    'next20-candidate-room': 'NEXT20_CANDIDATE_NATIVE_OUT',
    'sentinel-worker': 'SENTINEL_WORKER_WITNESS', 'sentinel-platform': 'SENTINEL_PLATFORM_WITNESS',
    'xq24-invalid': 'XQ24_CONTAINER_EVIDENCE_FILE',
}
for name in """bq045 bq049 bq052 bq058 bq060 bq061 bq062 bq063 bq065 bq067 bq084 bq086
               bq088 cq09 cq10 cq11 cq27 jc028 jc053 jc097 jz53 lc04 msbq03 mscq02 msjc12
               msjc16 msjz04 mswm01 mswm02 mswm03 tentacle test034 wm027 wm031 wm036 wm063
               xg19 xq13 xq35""".split():
    PACKETS[name] = name.upper() + '_NATIVE_OUT'

DIRECTORIES = {
    'NEXT20_NATURAL_OUT_DIR': 'next20', 'BQ030_TRACE_DIR': 'bq030',
    'WIN_FLOW_EVIDENCE_DIR': 'win-flow', 'XQ24_TRACE_DIR': 'xq24',
    'BQ035_INVALID_DIR': 'bq035/invalid', 'WM062_NEGATIVE_DIR': 'wm062/invalid',
    'JZ46_INVALID_DIR': 'jz46/invalid', 'JC041_P2_DIR': 'jc041-p2',
    'XQ23_CURRENT_CORE_NATIVE_DIR': 'xq23/native', 'XQ23_CURRENT_NATIVE_DIR': 'xq23-owner/native',
}
for name in 'bq035 jc035 jc041 jc044 jc054 jc057 jc066 jz46 msjc0405 response_preview wm062'.split():
    DIRECTORIES[name.upper() + '_NATIVE_DIR'] = name.replace('_', '-') + '/native'

ROOT = Path(__file__).resolve().parents[1]
OUTPUT = Path(os.environ['NATIVE_FIXTURE_DIR']).resolve()
RAW = OUTPUT / 'raw'


def workspace():
    env = os.environ.copy()
    for name, variable in PACKETS.items():
        env[variable] = str(OUTPUT / (name + '.json'))
    groups = json.loads((ROOT / 'scripts/native-groups.json').read_text())
    directories = dict(DIRECTORIES, SEALING_UI_FIXTURE_DIR='sealed-ui', SEARCH_FRONTEND_DIR='search-ui')
    for group in groups.values():
        if 'GREEN_EVIDENCE_DIR' not in group['env']:
            directories.update(group['env'])
    for variable, name in directories.items():
        folder = RAW / name
        folder.mkdir(parents=True, exist_ok=True)
        env[variable] = str(folder)
    subprocess.run(['cargo', 'test', '--locked', '--workspace', '-j', '12'], env=env, check=True)
    # Rust embeds digests of the sources used to produce these traces.
    digests = {}
    for name in PACKETS:
        packet = json.loads((OUTPUT / (name + '.json')).read_bytes())
        binding = packet.get('sourceBindings') if isinstance(packet, dict) else None
        if not binding:
            continue
        assert binding['algorithm'] == 'sha256' and binding['files'], name
        for filename, expected in binding['files'].items():
            if filename not in digests:
                digests[filename] = hashlib.sha256((ROOT / filename).read_bytes()).hexdigest()
            assert expected == digests[filename], f'{name}: Native was compiled with a different {filename}'
    print(f'Checked compiler-bound hashes against {len(digests)} current files.', flush=True)


def native_tests(module, paths, tests=(), integration=None):
    env = os.environ.copy()
    for key, directory in paths.items():
        folder = RAW / directory
        folder.mkdir(parents=True, exist_ok=True)
        env[key] = str(folder)
    target = ['--test', integration] if integration else ['--lib']
    command = ['cargo', 'test', '--locked', '-j', '12', '-p', 'hegemony-server', *target]
    if tests:
        # libtest accepts multiple filters. Running a group in one process keeps
        # its Native trace sequence unique without exporting unrelated tests.
        filters = [module + '::' + test if module else test for test in tests]
        subprocess.run([*command, '--', '--exact', '--test-threads=1', *filters], env=env, check=True)
    else:
        subprocess.run([*command, module + '::', '--', '--test-threads=1'], env=env, check=True)


def selected_inputs():
    groups = json.loads((ROOT / 'scripts/native-groups.json').read_text())
    for group in groups.values():
        if 'GREEN_EVIDENCE_DIR' not in group['env']:
            continue
        paths = {k: v.replace('/{test}', '') for k, v in group['env'].items()}
        native_tests(group.get('module'), paths, group.get('tests'), group.get('integrationTarget'))
    for card in 'jc052 jc061 jc087 jc094 jz35 wm023 wm038 wm056 xq25'.split():
        native_tests(card + '_tests', {'GREEN_EVIDENCE_DIR': card + '/trace',
                                      card.upper() + '_EVIDENCE_DIR': card + '/native',
                                      card.upper() + '_INVALID_DIR': card + '/invalid'})
    for color, module, variable in [
        ('blue', 'blue_minimum_tests', 'BLUE_FRONTEND_DIR'),
        ('black', 'black_expansion_tests', 'BLACK_EXPANSION_EVIDENCE_DIR'),
        ('red', 'red_time_tests', 'RED_TIME_EVIDENCE_DIR'),
    ]:
        native_tests(module, {'GREEN_EVIDENCE_DIR': 'lifecycle/trace-' + color, variable: 'lifecycle/' + color})


def projected_inputs():
    subprocess.run(['cargo', 'test', '--locked', '-j', '12', '-p', 'hegemony-server', '--lib',
                    'shoggoth_tests::shoggoth_natural_closed_registry_50plus1_room_commands', '--', '--exact'],
                   env={**os.environ, 'SHOGGOTH_NATIVE_OUT': str(OUTPUT / 'shoggoth-natural.json')}, check=True)
    # Earlier UI cases select a projection from the Native rule tests.
    for name, variable in [('jz31', 'JZ31_FRONTEND_DIR'), ('jz48', 'JZ48_FRONTEND_DIR'),
                           ('jz55', 'JZ55_FRONTEND_DIR'), ('jc089', 'JC089_FRONTEND_DIR'),
                           ('mill_public', 'MILL_PUBLIC_FRONTEND_DIR')]:
        paths = {variable: name}
        if name != 'mill_public':
            paths['GREEN_EVIDENCE_DIR'] = name + '/trace'
            chain = {'jz31': 'JZ31_RESPONSE_EVIDENCE_DIR', 'jz48': 'JZ48_CHAIN_DIR',
                     'jz55': 'JZ55_RESPONSE_EVIDENCE_DIR', 'jc089': 'JC089_CHAIN_DIR'}
            paths[chain[name]] = name + '/chains'
        if name == 'jz55':
            paths['JZ55_RECEIPT_EVIDENCE_DIR'] = name + '/receipts'
        native_tests(name + '_tests', paths)
    native_tests('jz49_tests', {'GREEN_EVIDENCE_DIR': 'jz49/trace', 'JZ49_CHAIN_DIR': 'jz49/chains'})
    for module, variable, name in [('green_minimum_tests', 'GREEN_FRONTEND_FIXTURE_FILE', 'green-minimum'),
                                   ('jc030_tests', 'JC030_FRONTEND_FIXTURE_PATH', 'jc030')]:
        env = {**os.environ, variable: str(OUTPUT / (name + '.json'))}
        subprocess.run(['cargo', 'test', '--locked', '-j', '12', '-p', 'hegemony-server', '--lib', module + '::'],
                       env=env, check=True)


if __name__ == '__main__':
    os.chdir(ROOT)
    if sys.argv[1:] == ['workspace']:
        workspace()
    elif sys.argv[1:] == ['equivalence']:
        subprocess.run(['cargo', 'test', '--locked', '-j', '12', '-p', 'hegemony-server', '--lib', '--',
                        '--exact', 'bq058_tests::bq058_native_bounded_room_export',
                        'msbq01_tests::msbq01_real_room_nested_bounce_restore_and_duplicate'],
                       env={**os.environ, 'BQ058_NATIVE_OUT': str(OUTPUT / 'bq058.json'),
                            'MSBQ01_NATIVE_OUT': str(OUTPUT / 'death.json')}, check=True)
    elif sys.argv[1:] == ['selectors']:
        selected_inputs()
        projected_inputs()
    elif sys.argv[1:] == ['projections']:
        projected_inputs()
    else:
        sys.exit('Usage: native-inputs.py workspace|selectors')
