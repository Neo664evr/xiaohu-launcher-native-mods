"""read_record.py <record-*.txt or a log of Native> ... [--src <folder native>] [--out page.txt] : one page for each: did it live, where did it die, what was
refused, the 30 dearest programs. A log is read too, as far as it has the same things in it."""
import collections, os, re, sys

NAME = re.compile(r'\b(cs|ms|vs|ps)=([0-9a-f]{16})\b')
WHO = {'0x3e7c51f5a390d0f0': 'CURES bounced light', '0x39f0e9aeb156a61c': 'JOINS'}
for h in 'c5d4ff74b695d1f2 b37565055f2f7d3b 35dff73759428365 1af4a50c7fb40c97'.split(): WHO['0x' + h] = 'glass, leaves at the kill'
for h in '43fc2af1f70920f1 59b1ba494f18c894 c10e7d95d8266d2a'.split(): WHO['0x' + h] = 'CURES leaves at the kill'
for h in '175b7bea0cfc9a9c 64974027a11daa59 89e9ab1395b5d1c9'.split(): WHO['0x' + h] = 'CURES rain'
for h in '3592426e3e9142d8 136986812880cead 2561af9577c47289 7c1419b5888b6d38 c4183d3cbee28e8e'.split(): WHO['0x' + h] = 'LONGER'
for h in '0873f80dd84a3c5c 36f04a4ed0ad1d9b b58eb3ca6ee46427 f22a76fcb967ee59'.split(): WHO['0x' + h] = 'TEST'
for h in '34fb51b8a0312e82'.split(): WHO['0x' + h] = 'OWN / TEST light of before'
for h in '6697dff15287e544 915ed81ea580a276 0a5ecfee6b79e13b 5cf00dc39042edaf 8bbcbda6008eaa37 5a51983c7d66607b a53a7977fe762268 2fe078146e7045ff'.split(): WHO['0x' + h] = 'TAILS (dearest)'


def more_from(src):
    """The lists of 23 and what else stands in the sources themselves, if they are at hand."""
    try: t = open(os.path.join(src, 'crates/xiaohu-native-shader/src/emit/radeon.rs'), encoding='utf-8').read()
    except OSError: return
    m = re.search(r'const WHOLE_WAVES[^=]*= \[(.*?)\];', t, re.S)
    for h in re.findall(r'0x([0-9a-f_]+)', m[1]) if m else (): WHO.setdefault('0x' + h.replace('_', ''), 'WAVES (RX 9000)')


def group(name):
    out = [WHO['0x' + h] for _, h in NAME.findall(name) if '0x' + h in WHO]
    if re.search(r'\bms=', name): out.append('MESH')
    return ', '.join(dict.fromkeys(out))


def lines(path):
    """(seconds, kind, text) of a record; the same out of a log."""
    first = None
    for l in open(path, encoding='utf-8', errors='replace'):
        l = l.rstrip('\n'); m = re.match(r'\s*(\d+\.\d{3})  (\S+)\s+(.*)$', l)
        if m: yield float(m[1]), m[2], m[3]; continue
        m = re.match(r'\d{4}-\d\d-\d\dT(\d\d):(\d\d):(\d\d\.\d+)Z\s+(\w+) ([\w:]+): (.*)$', l)
        if not m: continue
        at = int(m[1]) * 3600 + int(m[2]) * 60 + float(m[3]); first = at if first is None else first; at = (at - first) % 86400; who, t = m[5], m[6]
        if 'the card: ' in t and who.endswith('::card'): yield at, 'card', t.split('the card: ', 1)[1]
        elif "the card's time per frame" in t: yield at, 'times', t.split('PC renderer: ', 1)[-1]
        elif 'a pipeline that will not draw' in t or 'the driver refuses' in t or 'not compiled: ' in t: yield at, 'refused', t
        elif "the card's device is gone" in t or 'host GPU device removed' in t: yield at, 'LOST', t
        elif who.endswith('render::frames') and re.match(r'[\d.]+ fps, ', t): yield at, 'alive', t
        elif 'the game ends: ' in t: yield at, 'ends', t
        elif 'crashed' in t and 'compiles' in t: yield at, 'before', t


def times(text):
    """{(queue, kind): (ms, times a frame)}, {queue: ms}, frames"""
    out, queues = {}, {}; frames = int((re.search(r'over (\d+) frames', text) or [0, 0])[1])
    for q, worked, rest in re.findall(r'the (graphics|compute) queue worked ([\d.]+) ms(.*?)(?= the compute queue worked|$)', text):
        queues[q] = float(worked)
        for part in rest.split(' | ')[1:]:
            m = re.match(r'([\d.]+) ms \(([\d.]+)x\) (.*?);?$', part.strip())
            if not m: continue
            # (The numbers of the pictures change from look to look: what they are for stays.)
            what = re.sub(r'\btex\d+:', '', m[3]); what = re.sub(r'\bdraws (.*?) to \[(.*)\]', lambda x: f'draw {x[1]}' if x[1].strip() else f'draws to [{x[2]}]', what).strip(' ;'); a = out.get((q, what), (0, 0)); out[q, what] = (a[0] + float(m[1]), a[1] + float(m[2]))
    return out, queues, frames


def page(path):
    all_ = list(lines(path)); of = collections.defaultdict(list); out = []; say = out.append
    for at, kind, text in all_: of[kind].append((at, text))
    if not all_: return f'{os.path.basename(path)}: nothing in it that this reader knows\n'
    end = all_[-1][0]; record = bool(of['begins']); setup = record and 'pipelines are compiled' in of['begins'][-1][1]; clock = lambda s: f'{int(s) // 60}:{int(s) % 60:02d}'
    say(f'=== {os.path.basename(path)}'); [say(f'{k}: {t}') for k in ('begins', 'before', 'card', 'can', 'pc', 'mode', 'pack', 'switches', 'settings', 'marks', 'crash') for _, t in of[k]]
    say('')
    # Did it live?
    if of['LOST']:
        at, text = of['LOST'][0]; say(f'DIED: the card was lost after {clock(at)} (min:s).'); why = re.search(r'device is gone: (.*?)(?=; |$)', text); say(f"  why: {why[1] if why else text[:200]}")
        for what in ('(?<!no address )(?<!of an address )it could not read', 'a list of the PC renderer', 'another list', 'no address it could not read', 'nothing of an address', 'by our marks', r'\d+ lists (?:of which nothing|with no command)'):
            for m in re.finditer(what + r'.*?(?=; (?:a list of|another list|\d+ lists|no address|nothing of|it could|by our|addresses of)|$)', text): say('  ' + m[0][:1500])
        here = re.findall(r'\[\d+ HERE ([^\]]*)\]', text) or re.findall(r'of "([^"]*)"', text)
        here = list(dict.fromkeys(here)); say(f"  THE CARD WAS AT{'' if len(here) == 1 else f' ONE OF THESE {len(here)}, the record cannot say which'}:" if here else '  what the card was at is not known')
        for h in here[:40]: say(f'    {h}   {group(h)}')
        [say('  ' + t[:400]) for _, t in of['LOST'][1:]]
        last = [(a, t) for a, t in of['first'] if a >= at - 20]; say(f'  new to the card in the last 20 s: {len(last)}'); [say(f'    -{at - a:.1f} s  {t}  {group(t)}') for a, t in last[-12:]]
    elif setup:
        done = of['setup'][-1][1] if of['setup'] else 'nothing said how far'; m = re.search(r'(\d+) of (\d+) made', done); whole = m and m[1] == m[2] or any('every pipeline is compiled' in t for k in of for _, t in of[k])
        say(f"SETUP {'WENT THROUGH' if whole else 'DID NOT GET TO ITS END (as far as this file says)'} after {clock(end)}: {done}")
        if len(of['begins']) > 1: say(f"  it was begun {len(of['begins'])} times: {'; '.join(t for _, t in of['before']) or 'nobody said why'}")
    else:
        still = of['alive'] and 'NO FRAME' in of['alive'][-1][1]; ended = of['ends'][-1][1] if of['ends'] else ''
        if ended: say(f'LIVED {clock(end)}: {ended}')
        elif still: say(f"STOOD STILL: {of['alive'][-1][1]} (last line at {clock(end)}); the card was not reported lost")
        else: say(f'THE FILE ENDS at {clock(end)} without a lost card' + (': ended by the player, a crash of the program, or the whole PC (see crashes.log in the report)' if record else ''))
        [say(f'  still compiling: {t}') for a, t in of['slow'] if a >= end - 30]
    if of['alive']: say(f"last sign of life: {clock(of['alive'][-1][0])}  {of['alive'][-1][1]}")
    fps = [float(m[1]) for _, t in of['alive'] for m in [re.search(r'([\d.]+) fps', t)] if m and 'in the world: false' not in t]
    if fps: s = sorted(fps); say(f'fps, by {len(fps)} lines: lowest {s[0]:.1f}, middle {s[len(s) // 2]:.1f}, highest {s[-1]:.1f}')
    # Refused.
    bad = collections.OrderedDict()
    for a, t in of['refused'] + of['broken']: bad.setdefault(re.sub(r'^[0-9a-f]{32} ', '', t), a)
    say(f'\nREFUSED OR LEFT OUT: {len(bad)}'); [say(f'  {clock(a)}  {t[:260]}  {group(t)}') for t, a in list(bad.items())[:40]]
    # Times.
    total, queues, frames, looks = collections.Counter(), collections.Counter(), 0, 0; count = collections.Counter()
    few = any(t.startswith('few marks') for _, t in of['times'])
    for a, t in of['times']:
        if few and t.startswith('many marks'): continue
        if not record and a < 90: continue          # (a log's first looks are at a loading screen)
        o, q, n = times(t)
        if not o or sum(q.values()) < 0.5: continue
        looks += 1; frames += n; [total.update({k: v[0]}) or count.update({k: v[1]}) for k, v in o.items()]; queues.update(q)
    if looks:
        say(f"\nTHE CARD'S TIME, the mean of {looks} looks, {frames} frames: graphics {queues['graphics'] / looks:.2f} ms, compute {queues['compute'] / looks:.2f} ms a frame")
        if record: say('  WITH THE RECORD ON. ' + ('Looks with FEW marks alone: near what a player has.' if few else 'All looks were made in the first minutes, with a mark at every draw and dispatch: read the order and the shares; kinds with many calls look dearer than they are.') + ' What marks cost was never measured on a Radeon.')
        worked = sum(queues.values()) / looks
        for (q, k), v in total.most_common(30): say(f"  {v / looks:7.3f} ms {100 * v / looks / worked:5.1f} %  {count[q, k] / looks:6.1f}x  {'c' if q == 'compute' else ' '} {k[:110]}  {group(k)}")
    else: say("\nTHE CARD'S TIME: no look at the world in this file")
    n = len({h for _, t in of['first'] for h in NAME.findall(t)})
    if n: say(f'\n{n} programs were met.')
    return '\n'.join(out) + '\n'


if __name__ == '__main__':
    a = sys.argv[1:]; opt = {k: a.pop(a.index(k) + 1) for k in ('--src', '--out') if k in a}; a = [x for x in a if x not in ('--src', '--out')]; more_from(opt.get('--src', ''))
    text = '\n'.join(page(p) for p in a)
    if '--out' in opt: open(opt['--out'], 'w', encoding='utf-8').write(text)
    else: sys.stdout.reconfigure(encoding='utf-8'); print(text)
