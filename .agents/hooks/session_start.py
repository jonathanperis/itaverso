#!/usr/bin/env python3
"""Antigravity SessionStart hook for jonathanperis/itaverso."""

from __future__ import annotations

import json
import os
import subprocess
import sys
from pathlib import Path
from typing import Any


def get_repo_root(cwd: str | None) -> Path:
    """Resolve the repository working directory from hook input or script path."""
    if cwd and os.path.isdir(cwd):
        return Path(cwd)
    return Path(__file__).resolve().parents[2]


def get_current_branch(repo_dir: Path) -> str:
    """Read the current local git branch without performing network I/O."""
    try:
        res = subprocess.run(
            ["git", "-C", str(repo_dir), "rev-parse", "--abbrev-ref", "HEAD"],
            capture_output=True,
            text=True,
            timeout=2,
            check=False,
        )
        branch = res.stdout.strip()
        return branch if res.returncode == 0 and branch else "unknown"
    except (OSError, subprocess.SubprocessError):
        return "unknown"


def build_session_message(branch: str) -> str:
    """Format the concise startup context injected at SessionStart."""
    branch_note = (
        f"Current branch: `{branch}` (branch off `main` before committing; direct pushes to `main` are blocked)."
        if branch == "main"
        else f"Current branch: `{branch}`."
    )
    lines = [
        "Itaverso workspace guardrails active:",
        "- GitHub (`jonathanperis/itaverso`) is the single source of truth; check open issues, milestones, and open PRs before starting.",
        f"- {branch_note}",
        "- Commits & PRs: Conventional Commits only; never add `Co-authored-by:` or AI attribution.",
        "- GitHub routine: fill all fields (`jonathanperis`, labels, milestone, issue type, parent/blocked-by, Project #2) via `.agents/skills/itaverso-github/scripts/gh_fields.py`.",
        "- Safety & quotas: raw Google 3D renders stay transient (ADR-001); check xAI shared pool (< 95%) and `XAI_PAUSED_UNTIL` before paid dispatches; never enable auto-renew.",
    ]
    return "\n".join(lines)


def build_output(payload: dict[str, Any]) -> dict[str, Any]:
    """Build the Antigravity SessionStart JSON response."""
    repo_dir = get_repo_root(payload.get("cwd"))
    branch = get_current_branch(repo_dir)
    return {
        "injectSteps": [
            {
                "systemMessage": {
                    "systemMessage": build_session_message(branch),
                }
            }
        ]
    }


def main() -> int:
    raw = sys.stdin.read().strip()
    try:
        payload = json.loads(raw) if raw else {}
    except json.JSONDecodeError:
        payload = {}
    if not isinstance(payload, dict):
        payload = {}
    print(json.dumps(build_output(payload)))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
