# NOTICE

Adapted from [heygen-com/hyperframes](https://github.com/heygen-com/hyperframes),
path `.agents/skills/changelog-video` (upstream: repo-native skill), licensed
Apache-2.0. A copy of the license accompanies this directory as `LICENSE`
(§4(a)).

Snapshot base: before local edits, the package was byte-identical to upstream
at commit `e8cbf0ca85` (2026-09-14); two files have local changes since (below).
Current upstream HEAD has diverged too: it adds `await` to the player seek
calls (`SKILL.md`, `references/build-spec.md`, later upstream commit
`fc13420de8`) and a `skill-scripts` header comment — those differences come
from the snapshot, not from edits here.

Local modifications (Apache-2.0 §4(b)):

- `SKILL.md` — description kept to the trigger text; bootstrap section carries
  the local-assets note.
- `references/build-spec.md` — font-copy step notes that fonts are local-only.

Not in git (see `marketing/.gitignore`): `assets/fonts/` (font licensing for
redistribution unverified — files stay on the workspace machine),
`assets/bgm.mp3` and `assets/bg-pattern.mp4` (retrievable from the upstream
repository, which serves the objects). Everything else — verbatim the snapshot
above.
