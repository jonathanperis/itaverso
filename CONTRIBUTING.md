# Contributing to Itaverso

Thanks for your interest! Itaverso is an illustrated, live, isometric map of Itanhaém, SP, Brazil. The repository is public (source-available, All rights reserved — see LICENSE); open an issue before starting work on a pull request.

## How work is tracked
- **Everything lives on GitHub.** Milestones are phases, issues labeled `epic` are epics with their tasks as sub-issues, and issues labeled `decision` are architecture decisions (ADRs in `docs/adr/`). The "Itaverso" project board shows status.
- **Pick an issue that isn't blocked.** Check its "blocked by" links first. Comment on it before starting.
- **One PR per issue.** Use `Closes #N` in the description, and fill in labels, milestone, assignee and board status.

## Rules that matter here
- **Google 3D Tiles content stays transient** (ADR-001). Never commit, upload or post raw Google renders. Only stylized output is stored.
- **Paid APIs run only through manual `workflow_dispatch` workflows,** each with a hard request/cost cap enforced in code, and every PR records what it spent.
- **No secrets in the repo,** ever. Keys live in GitHub Actions secrets.
- **Record the license and attribution** of every dataset or model you add.
- **Keep the wasm viewer under 8 MB compressed** (ADR-002).

## Development
See [`docs/dev.md`](docs/dev.md) for the Cargo workspace, how to build the viewer and how to run the checks. CI must be green before merging, and PRs are squash-merged.

## Conduct
This project follows the [Code of Conduct](CODE_OF_CONDUCT.md).
