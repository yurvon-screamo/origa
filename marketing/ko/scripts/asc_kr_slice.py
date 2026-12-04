#!/usr/bin/env python3
"""ASC Analytics: KR-territory aggregator over Discovery & Engagement DAILY dump.
Usage: python3 asc_kr_slice.py [csv.gz path] (default: marketing/asc-analytics latest daily standard)."""
import gzip, csv, sys, glob, os
path = sys.argv[1] if len(sys.argv) > 1 else sorted(
    glob.glob(os.path.expanduser("~/origa/marketing/asc-analytics/*_Standard_DAILY_*.csv.gz")))[-1]
with gzip.open(path, 'rt', encoding='utf-8') as f:
    rows = list(csv.DictReader(f, delimiter='\t'))
kr = [r for r in rows if r['Territory'] == 'KR']
imp = sum(int(r['Counts']) for r in kr if r['Event'] == 'Impression')
print(f"file: {os.path.basename(path)}; KR rows: {len(kr)}")
print(f"impressions: {imp}; taps: {sum(int(r['Counts']) for r in kr if r['Event']=='Tap')}; page views: {sum(int(r['Counts']) for r in kr if r['Event']=='Page view')}")
