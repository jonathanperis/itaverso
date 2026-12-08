# Itaverso — Agent Instructions

Illustrated, live, isometric map of Itanhaém, SP, Brazil (`jonathanperis/itaverso`).
These rules apply to every coding agent working in this repository.

## 1. GitHub Is the Single Source of Truth

- **Track everything on GitHub**: planning, progress, issues, epics (sub-issues), milestones (phases), labels, ADRs (`docs/adr/` + `decision` issues), and the private **Itaverso** Project board (#2).
- **Never store plans, progress, decisions, or status in local memory or scratch notes.**
- **Start every session** by reading open issues, milestones, and open PRs:
  ```sh
  gh issue list --state open --limit 50 --json number,title,milestone,labels
  gh pr list --state open --json number,title,labels,milestone
  ```

## 2. Branding, Visibility & Privacy

- **Project name**: **Itaverso** (display) / `itaverso` (identifiers). Never reintroduce any retired pre-Itaverso project name.
- **Public repo, private board**: `jonathanperis/itaverso` is public; Project #2 stays private. Never put personal or private infrastructure details (VPS IP addresses, unrelated host service names, credentials, secrets, or raw Google pixels) into issues, PRs, commits, code, or docs.
- **Public site**: GitHub Pages at `https://jonathanperis.dev/itaverso/`. Never use a `.tech` domain or a site subdomain, and never ship sources or source maps on the site.
- **Approved subdomains & DNS**:
  - `tiles.jonathanperis.dev` serves stylized map tiles from Cloudflare R2 (`itaverso-tiles`, Free plan only).
  - `live.jonathanperis.dev` serves the live server via the `hostinger-root` SSH alias (`docs/dev.md`), DNS-only.
  - Cloudflare DNS runs on the Free plan with DNS-only records. Never remove or proxy pre-existing unrelated DNS records on `jonathanperis.dev` (other services or `_atproto`).

## 3. Google 3D Tiles & ADR-001

- **Base imagery** ([`docs/adr/001-base-imagery.md`](docs/adr/001-base-imagery.md)): Google Photorealistic 3D Tiles, redrawn by AI.
- **Raw Google renders stay strictly transient**: never commit, upload, publish, log, or display raw Google renders. Spike/debug artifacts expire in at most 1 day. Only stylized output and numeric audit scores may be stored.
- **Attribution**: attribute Google honestly; never help conceal the base source.
- **Plan B & depth**: the open-data render (#3) is Plan B; occlusion depth (#68) is permitted as derived depth/height rasters only under the [2026-12-08 ADR-001 amendment](docs/adr/001-base-imagery.md#amendment-2026-12-08-derived-depth-maps-for-occlusion-68) (raw colour renders remain strictly transient).

## 4. Costs, Quotas & No Auto-Renew

- **No auto-renew or recurring upgrades**: never enable auto-renew, auto-upgrade, auto top-up, or recurring paid plans on any owner account. Spending alerts are fine; automatic charges are not.
- **Manual dispatches only**: paid APIs run only through manual `workflow_dispatch` workflows with hard request/cost caps enforced in code — never on push.
- **Google Cloud cap**: the cumulative Google free-trial worst-case cap is **~US$ 325** (with a R$ 55/month budget alert; trial stops rather than auto-charging).
- **xAI shared weekly pool**: Grok API tile generation, Cursor Bugbot PR reviews, and Grok Build all share **one** weekly included budget.
  - Before any paid xAI dispatch, check exact usage (`usedCents`, `budgetCents`, `resetsAt`) and size `max_xai_images` (~$0.08 worst case each) so total usage stays under **95%**, reserving headroom for Bugbot.
  - At **>= 95%** from any source, stop paid xAI generation until the weekly reset.
  - Load skill `itaverso-pipeline` before running or changing tile workflows.

## 5. Git, Commits & Pull Requests

- **Branch off `main`**: never push directly to `main`.
- **Conventional Commits**: use `feat:`, `fix:`, `docs:`, `chore:`, `ci:`, `refactor:`, `test:`, `perf:`, `build:`, `style:`, or `revert:` (optional `(scope)`) for **every** commit message and PR title. The repo squash-merges using `PR_TITLE` + blank body.
- **No co-author trailers**: every commit is authored solely by the user (`jonathanperis`). **Never** add `Co-authored-by:` or any agent, tool, or assistant attribution to commits or PR bodies (also pass this rule to subagents; verify `t3_environment_read` preferences when running in T3 Code).
- **One PR per issue**: include `Closes #N` (or `Refs #N`) and record API spend (or `Free`). Avoid noisy multi-push cycles on open PRs because Cursor Bugbot consumes the shared xAI pool.

## 6. GitHub Routine & Issue Hygiene

Load skill `itaverso-github` (and use `.agents/skills/itaverso-github/scripts/gh_fields.py`) whenever creating, updating, or closing issues and PRs:

- **Fill every GitHub field** on each issue and PR you create or touch (including Renovate PRs):
  - Assignee: `jonathanperis`
  - Labels: type (`task`, `bug`, `epic`, `spike`, `decision`, `documentation`, `enhancement`, `risk`) + `area:*` (`area:pipeline`, `area:viewer`, `area:server`, `area:data`, `area:infra`, `area:sim`, `area:design`)
  - Milestone: matching phase
  - Native Issue Type (issues): `Feature` for epics, `Bug` for bugs, `Task` for tasks
  - Parent epic (sub-issue link) and `blocked by` dependencies where applicable
  - Project **Itaverso** (#2) membership and `Status` (`Todo`, `In Progress`, `Done`)
- **Hygiene**:
  - Close issues immediately once their PR merges or work is verified, with a concise summary and links.
  - Close epics once their sub-issues are complete; close obsolete/superseded issues as `not_planned` with a reason.
  - Keep every open issue concrete and actionable (checkboxes + acceptance criteria, never vague stubs).

## 7. Product, UI & Architecture

- **Priority**: map sharpness and real-world accuracy (#149 per-tile audit) come before Phase 3/4 expansion.
- **Viewer** ([`docs/adr/002-viewer.md`](docs/adr/002-viewer.md)): Bevy → `wasm32-unknown-unknown` (WebGPU + WebGL2), gzip-9 size **<= 8 MB** (`crates/viewer/check-size.sh`), smooth tile streaming, enforced min-zoom and pan bounds.
- **UI & language**:
  - Map-first layout: top-left wordmark is `"Itaverso / Itanhaém · SP"` with no author byline.
  - Bottom-left attribution collapses to `ⓘ` after ~5 s; full credits (`"Feito por: Jonathan Peris"`) live in the About sheet; `og-image` keeps `"por Jonathan Peris"`.
  - **PT-BR** is the default language; **EN-US** is second (`PT | EN` switch, `?lang=en`, persisted preference).
  - Rivers are styled in a darker green-teal than the sea.
- **Recorded product decisions**: Donations (#72) = Buy Me a Coffee + Pix; Analytics (#73) = Cloudflare Web Analytics; AIS (#51) = free sources only, non-blocking; Launch (#74) = no plans yet; CHM tides (#53), e-SIC (#97), and OSM import (#99) = very low priority.

## 8. Checks & Workspace Customizations

See [`docs/dev.md`](docs/dev.md) for full build instructions. Run the checks matching your changes before pushing:

```sh
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo clippy -p itaverso-viewer --target wasm32-unknown-unknown --no-default-features --features webgl2
cargo clippy -p itaverso-viewer --target wasm32-unknown-unknown --no-default-features --features webgpu
cd pipeline && npm test
python3 -m unittest discover -s .agents -p "test_*.py" -v
```

### Antigravity Customizations (`.agents/`)
- `.agents/hooks.json` — `SessionStart` branch/rule reminder and `PreToolUse` (`run_command`) guardrails enforcing Conventional Commits, zero `Co-authored-by`, no direct push to `main`, no staged raw renders/secrets, required `gh` assignees, and paid workflow gates.
- `.agents/skills/itaverso-github/` — GitHub issue, PR, Renovate, and Project #2 routine plus `scripts/gh_fields.py`.
- `.agents/skills/itaverso-pipeline/` — Tile generation, seam stitching, photo audits, xAI quota checks, and ADR-001 guardrails.
