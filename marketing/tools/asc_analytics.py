#!/usr/bin/env python3
"""ASC Analytics Reports extractor. Env: ASC_KEY_ID, ASC_ISSUER_ID, ASC_PRIVATE_KEY_PATH, aud required.
Usage: asc_analytics.py <request_id> [report_name_filter] [out_dir]"""
import os, sys, json, time, gzip, urllib.request, urllib.error, jwt

BASE = 'https://api.appstoreconnect.apple.com'
env = {}
for line in open(os.path.join(os.path.dirname(__file__), '..', '.env')):
    line = line.strip()
    if line and not line.startswith('#') and '=' in line:
        k, v = line.split('=', 1); env[k] = v
now = int(time.time())
TOK = jwt.encode({'iss': env['ASC_ISSUER_ID'], 'iat': now, 'exp': now + 1200, 'aud': 'appstoreconnect-v1'},
                 open(env['ASC_PRIVATE_KEY_PATH']).read(), algorithm='ES256', headers={'kid': env['ASC_KEY_ID']})
H = {'Authorization': 'Bearer ' + TOK}

def get(path):
    req = urllib.request.Request(BASE + path, headers=H)
    with urllib.request.urlopen(req, timeout=60) as r:
        return json.load(r)

def main():
    rid = sys.argv[1]
    flt = sys.argv[2] if len(sys.argv) > 2 else 'Discovery'
    out = sys.argv[3] if len(sys.argv) > 3 else '/tmp/opencode/asc-analytics'
    os.makedirs(out, exist_ok=True)
    reports = get(f'/v1/analyticsReportRequests/{rid}/reports')['data']
    picked = [r for r in reports if flt.lower() in r['attributes'].get('name', '').lower()]
    print(f'reports matched "{flt}": {[r["attributes"]["name"] for r in picked]}')
    for rep in picked:
        name = rep['attributes']['name'].replace(' ', '_')
        inst = get(f"/v1/analyticsReports/{rep['id']}/instances?limit=200")['data']
        print(f'{name}: {len(inst)} instances')
        for i in inst:
            iid = i['id']
            segs = get(f'/v1/analyticsReportInstances/{iid}/segments')['data']
            for s in segs:
                url = s['attributes'].get('url')
                if not url:
                    continue
                pd = i['attributes'].get('processingDate', 'x')
                fn = f'{out}/{name}_{i["attributes"].get("granularity","DAILY")}_{pd}.csv.gz'
                urllib.request.urlretrieve(url, fn)
                print('  saved', fn)
                break  # one segment per instance is typical

if __name__ == '__main__':
    main()
