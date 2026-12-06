---
name: itaverso-github
description: >-
  Manage GitHub issues, pull requests, Renovate PRs, milestones, dependencies,
  and Project #2 ("Itaverso") fields on jonathanperis/itaverso. Use this skill
  when creating, updating, reviewing, merging, closing, or auditing issues or PRs.
---

# Itaverso GitHub Routine

GitHub is the single source of truth for `jonathanperis/itaverso`. Every issue and
PR — including Renovate PRs — must have every field populated and be assigned to
`jonathanperis`.

## Reference IDs & Values

- **Repository**: `jonathanperis/itaverso` (public)
- **Project**: `Itaverso` (#2, private), owner `jonathanperis`
  - Project node ID: `PVT_kwHOANUiRs4Bthtd`
  - `Status` field ID: `PVTSSF_lAHOANUiRs4BthtdzhrqyMo`
  - `Status` options: `Todo` (`f75ad846`), `In Progress` (`47fc9ee4`), `Done` (`98236657`)
- **Assignee**: `jonathanperis` (sole collaborator; reviewers are not set)
- **Type labels** (pick one): `task`, `bug`, `epic`, `spike`, `decision`, `documentation`, `enhancement`, `risk` (Renovate PRs use `dependencies` + `area:infra`)
- **Area labels** (pick >= 1): `area:pipeline`, `area:viewer`, `area:server`, `area:data`, `area:infra`, `area:sim`, `area:design`
- **Native Issue Types**: `Feature` (epics), `Task` (tasks/spikes/docs/decisions), `Bug` (bugs)
- **Milestones**: `#1` Phase 0, `#2` Phase 1: Foundations, `#3` Phase 2: First neighborhood, `#5` Phase 4: Simulated city, `#6` Phase 5: Public launch, `#7` Phase 6: Expansion

## Helper CLI (`scripts/gh_fields.py`)

Use [gh_fields.py](./scripts/gh_fields.py) instead of manual multi-step GraphQL/REST calls:

```sh
# Populate all fields on an issue
python3 .agents/skills/itaverso-github/scripts/gh_fields.py set 225 \
  --labels task,area:infra \
  --milestone 2 \
  --type Task \
  --parent 26 \
  --status "In Progress"

# Populate all fields on a PR (including Renovate PRs)
python3 .agents/skills/itaverso-github/scripts/gh_fields.py set 226 --pr \
  --labels task,area:infra \
  --milestone "Phase 1: Foundations" \
  --status "In Progress"

# Close an issue and mark Project #2 Status = Done
python3 .agents/skills/itaverso-github/scripts/gh_fields.py close 225 \
  --comment "Merged in #226."

# Audit all open issues & PRs for missing fields
python3 .agents/skills/itaverso-github/scripts/gh_fields.py audit
python3 .agents/skills/itaverso-github/scripts/gh_fields.py audit --milestone 3 --strict
```

## Standard Workflows

### 1. Session Start Check

```sh
gh issue list --state open --limit 50 --json number,title,milestone,labels
gh pr list --state open --json number,title,labels,milestone
```

### 2. Creating an Issue

1. Write concrete checkboxes and acceptance criteria (no vague "details to be refined" stubs).
2. Pass `--assignee jonathanperis`, type + `area:*` labels, and `--milestone` at creation time.
3. Immediately run `gh_fields.py set <N>` to set `--type`, `--parent` (epic), `--blocked-by`, and Project #2 `--status`.
4. In T3 Code, link the issue URL to the current thread with `link_issue`.

### 3. Opening, Reviewing & Merging a PR

1. Branch off `main` (never commit to `main`).
2. Use Conventional Commits for every commit and PR title (`PR_TITLE` is used for squash merge). Never add `Co-authored-by:` trailers or AI/agent attribution.
3. Include `Closes #N` (or `Refs #N`) and exact API spend (`Free` if no paid API calls) in the PR body.
4. Set all PR fields and Project #2 status with `gh_fields.py set <PR> --pr ...`.
5. Keep pushes clean and minimal — Cursor Bugbot reviews consume the shared weekly xAI pool.
6. Fix valid CI or Bugbot findings, squash-merge once green, verify the linked issue closed (or run `gh_fields.py close <N>`), and mark the PR `Done` in Project #2.

### 4. Backlog Hygiene Sweep

Periodically run `gh_fields.py audit`:
- Close completed issues immediately with a 1-line summary and links.
- Close epics when all their sub-issues are done.
- Close obsolete/superseded issues as `not planned` (`--reason not_planned`) with the reason.
- Keep Renovate PRs assigned to `jonathanperis` with labels, milestone, and Project #2 status.
