#!/usr/bin/env python3
"""GET-only TrailBase admin dump: fresh token required (1h TTL from admin UI).
Usage: trailbase_dump.py --token <JWT> [--csrf <token>] [--out <dir>]
Read-only: GET requests only, aggregates printed, no mutations."""
import argparse, json, sys, urllib.request, urllib.error

BASE = 'https://app.origa.uwuwu.net'

def get(path, tok, csrf=None):
    h = {'Authorization': 'Bearer ' + tok, 'Accept': 'application/json'}
    if csrf:
        h['x-csrf-token'] = csrf
    req = urllib.request.Request(BASE + path, headers=h)
    with urllib.request.urlopen(req, timeout=30) as r:
        return json.load(r)

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--token', required=True)
    ap.add_argument('--csrf')
    ap.add_argument('--out', default='/tmp/asc')
    a = ap.parse_args()
    spec = get('/api/_admin/openapi.json', a.token, a.csrf)
    paths = sorted(spec.get('paths', {}).keys())
    print(f'paths discovered: {len(paths)}')
    json.dump(spec, open(f'{a.out}/openapi.json', 'w'), indent=2)
    gets = [p for p in paths if 'get' in spec['paths'][p]]
    for p in gets:
        try:
            d = get(p, a.token, a.csrf)
            s = json.dumps(d)
            print(f'GET {p} -> {len(s)} bytes')
            open(f"{a.out}/{p.strip('/').replace('/', '_')}.json", 'w').write(s)
        except Exception as e:
            print(f'GET {p} -> ERR {e}')
    print('dump complete:', a.out)

if __name__ == '__main__':
    main()
