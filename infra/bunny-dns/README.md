# Bunny Scriptable DNS: s3 geo-steering + RF failover (script ID 91629)

`handleQuery.js` is deployed as Bunny DNS script `origa-s3-geo` (ID 91629) and
attached (SCRIPT records, TTL 60) to **four** names in two zones:

- `s3.origa.uwuwu.net` → RF: A 193.233.217.243 while the RF VM is online
  (nginx SNI-demux → Tigris); world — and RF during VM death — CNAME
  `d3gbi3wo8j4c2w.cloudfront.net` (CloudFront in front of the public Tigris
  bucket). Zone `uwuwu.net` (873317); the soft fallback CDN name (origa#3235).
- `s3.origa.jp` → RF: the RF VM's A record while the VM is online (same
  gate as above); world — and RF during VM death — CNAME
  `origa-content.t3.tigrisbucket.io` (the Tigris bucket `origa-content`
  behind its own custom domain and certificate, no CloudFront), TTL 60.
  Zone `origa.jp` (1100689); the main CDN name since origa#3235.
- `umami.origa.jp` → RF: the RF VM's A record while the VM is online (same
  gate as above; nginx SNI-demux → the Railway edge of the analytics
  service); world — and RF during VM death — CNAME
  `ayqpxoee.up.railway.app` (the Railway edge of the Umami custom domain),
  TTL 300. Zone `origa.jp` (1100689); since uwuwu#3451.
- `content.origa.uwuwu.net` → CNAME `origa.t3.tigrisbucket.io` for everyone
  (diagnostic name, no RF branch)

Everything else in the zone is plain records and stays out of the script:
`origa`, `app.origa`, `umami.origa.uwuwu.net` are plain CNAMEs to the Railway edge
since ADR-072 (2026-11-06) — script-attached names break LE-issuance paths
that resolve through Google resolvers, so never re-attach Railway-LE names;
`pass` is a plain A record (85.192.63.249) and was never in the blast
radius. In the `origa.jp` zone only `s3.origa` and `umami.origa` are attached; the apex
`origa.jp` (CNAME to the Railway edge) stays unattached for the same reason. The script answers only the four attached names (hostname guard) and
returns `undefined` for anything else — a newly attached name without a
branch fails loudly (grey answer) instead of silently resolving elsewhere.

## RF failover gate (`Monitoring.getStatus`)

On the RF geo branch the script consults Bunny's built-in background
monitoring: `Monitoring.getStatus("193.233.217.243").isOnline`.

- VM online → RF resolvers get the A record, TTL 60.
- VM offline → RF resolvers get the same CNAME the world gets for that
  name (the world targets are listed in the header above): the Tigris
  CNAME of `origa-content`, TTL 60, for `s3.origa.jp`; the CloudFront
  CNAME, TTL 300, for `s3.origa.uwuwu.net`; the Railway CNAME, TTL 300, for
  `umami.origa.jp`. Degraded but working, instead of silently dead.
- Any non-`true` status (offline, unknown shape, `Monitoring` global absent)
  is treated as offline — **fail-closed**: degrade to the working world path,
  never grey-answer.

Monitoring semantics (Bunny docs): ICMP ping only (700 ms × 3 retries, one
reply = online); actively queried IPs are re-checked roughly every 10 s; the
status is per DNS server — "reachable from the PoP answering the query".
The first query for an IP synchronously waits for the initial check.

**What the gate does NOT cover:** an nginx crash on a live VM keeps
answering ping, so no failover happens. That failure class belongs to the
uptime poller's pinned HTTP probe (alert to the owner, monitoring task
20261104060619), not to DNS. A VM-side watchdog that blinds ping when nginx
dies is a possible future task, deliberately out of scope here.

## Convergence (asymmetric by design)

- **Failover (VM dies):** the RF A answer carries TTL 60 and Bunny re-checks
  ~every 10 s, so RF clients land on the failover CNAME within roughly a
  minute of the actual death (both names).
- **Recovery (VM returns):** clients that already received the failover
  CNAME hold it for its TTL, so the return to the A record converges up to
  ~1 minute after Bunny sees the VM alive again for `s3.origa.jp` (Tigris
  CNAME, TTL 60) and up to ~5 minutes for `s3.origa.uwuwu.net` (CloudFront
  CNAME, TTL 300). The slower recovery on the old name is the cost of the
  stable CNAME answer — not a bug. Measured numbers from
  the drills live in the Bunny-failover task body and the wiki Deployment
  doc.

## Drill (VM-death rehearsal)

The gate triggers on ICMP loss, so the drill is an ICMP black hole on the
RF VM — not an nginx stop:

```bash
# on the RF VM — drop ping, auto-revert after 4 minutes
iptables -I INPUT -p icmp --icmp-type echo-request -j DROP
nohup sh -c 'sleep 240 && iptables -D INPUT -p icmp --icmp-type echo-request -j DROP' \
  >/dev/null 2>&1 &
```

Then watch, from anywhere:

```bash
watch -n 15 'for h in s3.origa.jp s3.origa.uwuwu.net; do dig +short $h @77.88.8.8; echo ---; dig +short $h @1.1.1.1; echo ===; done'
```

Expected: the RU resolver flips to the failover CNAME of each name (the
Tigris CNAME for `s3.origa.jp`, the CloudFront CNAME for
`s3.origa.uwuwu.net`) within the failover window, and back to the A record
after the revert; the world answer never changes. Dropping ping does not touch nginx or the xray VPN (TCP).

Coordination: if the uptime poller (monitoring task 20261104060619) is
already live, its DNS assert "s3 RU → strictly A VM" fires during the drill
— warn the owner about the expected Telegram alert before opening the
window.

## RF VM side (nginx on 193.233.217.243, ADR-061)

nginx stream SNI-demultiplexer on :443 routes RF TLS to either the http
proxy blocks (loopback :8443 → Tigris, PROXY protocol carries the real
client IP) or the xray Reality VPN (loopback :4430 via a
PROXY-header-stripper bridge on :4432). TLS certificates are issued by
acme.sh **DNS-01 via Bunny** on the VM (HTTP-01 cannot pass: world resolvers
land on CloudFront directly); renewal via the acme.sh crontab on the VM.
Upstream hostnames are resolved once at start/reload — after any edge
change run `dig` first, then `nginx -s reload` (reload fails closed with
"host not found in upstream" if DNS is unreachable).

`umami.origa` keeps its own certificate and nginx snippet on the VM even
though the name is now a plain CNAME (ADR-072) — the config is dormant, not
removed, so a future geo-split return for a specific name is one Bunny
operation (nginx configs alive, ADR-072).

Legacy reference (superseded 2026-09-30, host TSPU-blocked from RF): the
old Aeza Frankfurt VPS (85.192.63.249) served the same RF branch via Caddy.
Caddy on that box remains authoritative for `pass.uwuwu.net`, `uwuwu.ru`
redirects and personal services.

## Change procedure

**Deploys come from `origin/master` only.** A pre-stage deploy from an
unmerged task branch is allowed only with a flag block in the task body: the
owner request quote, the `ReleaseId` it overwrites, and the restore plan
(re-deploy master after merge). One script — one slot: the latest deploy
silently overwrites whatever a parallel session shipped (the 2026-11-08
incident).

```bash
# edit handleQuery.js, then:
node infra/bunny-dns/smoke.test.mjs                 # branch matrix + README doc-contract pins must stay green
node infra/bunny-dns/docpin-redpin.test.mjs         # red-pin gate: each pinned drift must turn the suite red
node --check infra/bunny-dns/handleQuery.js         # syntax gate
bunny dns scripts deploy infra/bunny-dns/handleQuery.js 91629   # upload + publish
```

Deploy is a production change, and Bunny never returns the deployed code —
the verifiable contract is the metadata pair. Canonical probe (single path;
these raw fields are exactly what the poller's drift check compares):

```bash
curl -fsS -H "AccessKey: $BUNNY_API_KEY" https://api.bunny.net/compute/script \
  | jq -r '.Items[] | select(.Id == 91629) | "\(.CurrentReleaseId):\(.LastModified)"'
```

- **Right after a deploy:** run the probe and record `CurrentReleaseId` +
  `LastModified` (+ the source commit SHA/branch) in the task body — the
  deploy record. Once the uptime poller is live (runbook «Uptime Monitoring
  Runbook (ADR-074)» in the project wiki, uwuwu #421), every deploy also
  produces exactly one CHANGED Telegram alert: your own CHANGED is the
  post-deploy confirmation, an unexplained one means someone overwrote you.
- **Before closing the task:** re-run the probe — the pair must be unchanged
  since the record (nobody overwrote the deploy in between) — and record the
  live dig matrix (RU `@77.88.8.8` / world `@1.1.1.1` × `s3`/`content`): it
  must be identical while the VM is alive.

Rollback: `git revert` the change commit, redeploy. Convergence depends on
what clients currently hold: a stale RF A record expires within TTL 60, but
clients that already received the failover CNAME keep it for its TTL — in
the main rollback scenario (the gate falsely failing over) the return to
the previous answer is bounded by TTL 60 for `s3.origa.jp` and TTL 300 for
`s3.origa.uwuwu.net`, not by the TTL 60 of the A record (see Convergence
above).
The same rollback treats a misbehaving
gate: the previous script revision has no monitoring dependency. The smoke
test runs outside CI on purpose (`infra/**` is not in ci.yml path filters);
`node infra/bunny-dns/smoke.test.mjs` is part of this procedure for the same
reason.
