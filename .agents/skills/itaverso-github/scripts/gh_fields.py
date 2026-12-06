#!/usr/bin/env python3
"""Manage GitHub fields, sub-issues, dependencies, and Project #2 for jonathanperis/itaverso."""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
from typing import Any, Callable

REPO = "jonathanperis/itaverso"
OWNER = "jonathanperis"
PROJECT_NUMBER = 2
PROJECT_ID = "PVT_kwHOANUiRs4Bthtd"
STATUS_FIELD_ID = "PVTSSF_lAHOANUiRs4BthtdzhrqyMo"
STATUS_OPTIONS = {
    "Todo": "f75ad846",
    "In Progress": "47fc9ee4",
    "Done": "98236657",
}

TYPE_LABELS = {
    "task",
    "bug",
    "epic",
    "spike",
    "decision",
    "documentation",
    "enhancement",
    "risk",
}

Runner = Callable[[list[str]], tuple[int, str, str]]


def default_runner(cmd: list[str]) -> tuple[int, str, str]:
    """Execute a gh CLI command and return (returncode, stdout, stderr)."""
    res = subprocess.run(cmd, capture_output=True, text=True, check=False)
    return res.returncode, res.stdout, res.stderr


def _run_checked(
    cmd: list[str],
    runner: Runner,
    *,
    dry_run: bool = False,
    allow_422_already_linked: bool = False,
) -> str:
    if dry_run:
        print(f"[dry-run] {' '.join(cmd)}")
        return ""
    rc, out, err = runner(cmd)
    if rc == 0:
        return out.strip()
    combined = f"{out}\n{err}".lower()
    if allow_422_already_linked and "422" in combined and any(
        kw in combined for kw in ("already", "duplicate", "taken", "exists")
    ):
        return out.strip()
    raise RuntimeError(f"Command failed ({rc}): {' '.join(cmd)}\n{err.strip() or out.strip()}")


def _parse_csv(raw: str | None) -> list[str]:
    if not raw:
        return []
    return [part.strip() for part in raw.split(",") if part.strip()]


def resolve_milestone_title(
    milestone: str,
    runner: Runner,
    *,
    dry_run: bool = False,
) -> str:
    """Resolve a numeric milestone ID to its title, or return a title string unchanged."""
    text = milestone.strip()
    if not text.isdigit():
        return text
    if dry_run:
        # In dry-run mode, still resolve if possible without failing offline tests.
        rc, out, _ = runner(["gh", "api", f"repos/{REPO}/milestones/{text}", "--jq", ".title"])
        return out.strip() if rc == 0 and out.strip() else text
    return _run_checked(
        ["gh", "api", f"repos/{REPO}/milestones/{text}", "--jq", ".title"],
        runner,
        dry_run=False,
    )


def get_issue_database_id(number: int, runner: Runner, *, dry_run: bool = False) -> str:
    """Fetch the numeric GitHub database ID for an issue."""
    if dry_run:
        return f"<id:{number}>"
    out = _run_checked(
        ["gh", "api", f"repos/{REPO}/issues/{number}", "--jq", ".id"],
        runner,
        dry_run=False,
    )
    if not out:
        raise RuntimeError(f"Could not resolve database ID for issue #{number}")
    return out


def item_url(number: int, is_pr: bool) -> str:
    kind = "pull" if is_pr else "issues"
    return f"https://github.com/{REPO}/{kind}/{number}"


def add_to_project_and_set_status(
    url: str,
    status: str | None,
    runner: Runner,
    *,
    dry_run: bool = False,
) -> None:
    """Add an issue or PR to Project #2 and optionally set its Status field."""
    add_cmd = [
        "gh",
        "project",
        "item-add",
        str(PROJECT_NUMBER),
        "--owner",
        OWNER,
        "--url",
        url,
        "--format",
        "json",
    ]
    out = _run_checked(add_cmd, runner, dry_run=dry_run)
    if not status:
        return

    if status not in STATUS_OPTIONS:
        raise ValueError(f"Invalid status {status!r}; expected one of {list(STATUS_OPTIONS)}")

    item_id = ""
    if out:
        try:
            data = json.loads(out)
            if isinstance(data, dict):
                item_id = str(data.get("id") or "")
        except json.JSONDecodeError:
            item_id = ""

    if item_id:
        edit_cmd = [
            "gh",
            "project",
            "item-edit",
            "--id",
            item_id,
            "--project-id",
            PROJECT_ID,
            "--field-id",
            STATUS_FIELD_ID,
            "--single-select-option-id",
            STATUS_OPTIONS[status],
        ]
    else:
        edit_cmd = [
            "gh",
            "project",
            "item-edit",
            str(PROJECT_NUMBER),
            "--owner",
            OWNER,
            "--url",
            url,
            "--field",
            "Status",
            "--value",
            status,
        ]
    _run_checked(edit_cmd, runner, dry_run=dry_run)


def cmd_set(args: argparse.Namespace, runner: Runner = default_runner) -> int:
    """Set metadata fields, native issue type, parent/blocked-by links, and Project #2 status."""
    number: int = args.number
    is_pr: bool = args.pr
    dry_run: bool = args.dry_run
    labels = _parse_csv(args.labels)

    edit_cmd = ["gh", "pr" if is_pr else "issue", "edit", str(number), "--repo", REPO]
    needs_edit = False
    if args.assignee:
        edit_cmd.extend(["--add-assignee", args.assignee])
        needs_edit = True
    for label in labels:
        edit_cmd.extend(["--add-label", label])
        needs_edit = True
    if args.milestone:
        ms_title = resolve_milestone_title(args.milestone, runner, dry_run=dry_run)
        edit_cmd.extend(["--milestone", ms_title])
        needs_edit = True

    if needs_edit:
        _run_checked(edit_cmd, runner, dry_run=dry_run)

    if not is_pr:
        if args.type:
            _run_checked(
                [
                    "gh",
                    "api",
                    "-X",
                    "PATCH",
                    f"repos/{REPO}/issues/{number}",
                    "-f",
                    f"type={args.type}",
                ],
                runner,
                dry_run=dry_run,
            )

        if args.parent is not None:
            child_id = get_issue_database_id(number, runner, dry_run=dry_run)
            _run_checked(
                [
                    "gh",
                    "api",
                    "-X",
                    "POST",
                    f"repos/{REPO}/issues/{args.parent}/sub_issues",
                    "-F",
                    f"sub_issue_id={child_id}",
                ],
                runner,
                dry_run=dry_run,
                allow_422_already_linked=True,
            )

        for blocker_raw in _parse_csv(args.blocked_by):
            blocker_num = int(blocker_raw)
            blocker_id = get_issue_database_id(blocker_num, runner, dry_run=dry_run)
            _run_checked(
                [
                    "gh",
                    "api",
                    "-X",
                    "POST",
                    f"repos/{REPO}/issues/{number}/dependencies/blocked_by",
                    "-F",
                    f"issue_id={blocker_id}",
                ],
                runner,
                dry_run=dry_run,
                allow_422_already_linked=True,
            )

    add_to_project_and_set_status(
        item_url(number, is_pr),
        args.status,
        runner,
        dry_run=dry_run,
    )
    return 0


def cmd_close(args: argparse.Namespace, runner: Runner = default_runner) -> int:
    """Close an issue and set its Project #2 Status to Done."""
    reason = "not planned" if args.reason == "not_planned" else args.reason
    close_cmd = [
        "gh",
        "issue",
        "close",
        str(args.number),
        "--repo",
        REPO,
        "--reason",
        reason,
    ]
    if args.comment:
        close_cmd.extend(["--comment", args.comment])
    _run_checked(close_cmd, runner, dry_run=args.dry_run)
    add_to_project_and_set_status(
        item_url(args.number, False),
        "Done",
        runner,
        dry_run=args.dry_run,
    )
    return 0


def _flatten_paginated_json(raw: str) -> list[dict[str, Any]]:
    data = json.loads(raw) if raw else []
    if not isinstance(data, list):
        return []
    if data and isinstance(data[0], list):
        return [item for page in data for item in page if isinstance(item, dict)]
    return [item for item in data if isinstance(item, dict)]


def evaluate_audit(
    open_items: list[dict[str, Any]],
    project_items: list[dict[str, Any]],
    milestone_filter: int | None = None,
) -> tuple[list[dict[str, Any]], int, int]:
    """Check open issues & PRs against Itaverso GitHub field rules."""
    proj_by_url: dict[str, dict[str, Any]] = {}
    proj_by_key: dict[tuple[int, bool], dict[str, Any]] = {}
    for p_item in project_items:
        content = p_item.get("content") or {}
        url = str(content.get("url") or "")
        if url:
            proj_by_url[url] = p_item
        num = content.get("number")
        ctype = str(content.get("type") or "")
        if isinstance(num, int) and ctype in ("Issue", "PullRequest"):
            proj_by_key[(num, ctype == "PullRequest")] = p_item

    findings: list[dict[str, Any]] = []
    issue_count = 0
    pr_count = 0

    for item in open_items:
        ms = item.get("milestone")
        ms_num = ms.get("number") if isinstance(ms, dict) else None
        if milestone_filter is not None and ms_num != milestone_filter:
            continue

        number = int(item["number"])
        is_pr = "pull_request" in item
        if is_pr:
            pr_count += 1
        else:
            issue_count += 1

        missing: list[str] = []
        assignees = [a.get("login") for a in (item.get("assignees") or []) if isinstance(a, dict)]
        if OWNER not in assignees:
            missing.append("assignee")

        if ms is None:
            missing.append("milestone")

        labels = {
            str(lbl.get("name") or "")
            for lbl in (item.get("labels") or [])
            if isinstance(lbl, dict)
        }
        is_renovate_pr = is_pr and "dependencies" in labels
        if not (labels & TYPE_LABELS) and not is_renovate_pr:
            missing.append("type-label")
        if not any(lbl.startswith("area:") for lbl in labels) and not is_renovate_pr:
            missing.append("area-label")

        if not is_pr:
            native_type = item.get("type")
            type_name = native_type.get("name") if isinstance(native_type, dict) else ""
            if not type_name:
                missing.append("issue-type")

        html_url = str(item.get("html_url") or item_url(number, is_pr))
        proj_entry = proj_by_url.get(html_url) or proj_by_key.get((number, is_pr))
        if proj_entry is None:
            missing.append("project")
        elif not str(proj_entry.get("status") or "").strip():
            missing.append("project-status")

        if missing:
            findings.append(
                {
                    "number": number,
                    "kind": "PR" if is_pr else "Issue",
                    "title": str(item.get("title") or ""),
                    "missing": missing,
                }
            )

    return findings, issue_count, pr_count


def cmd_audit(args: argparse.Namespace, runner: Runner = default_runner) -> int:
    """Audit open issues and PRs for missing GitHub fields."""
    raw_items = _run_checked(
        ["gh", "api", "--paginate", "--slurp", f"repos/{REPO}/issues?state=open&per_page=100"],
        runner,
    )
    open_items = _flatten_paginated_json(raw_items)

    raw_proj = _run_checked(
        [
            "gh",
            "project",
            "item-list",
            str(PROJECT_NUMBER),
            "--owner",
            OWNER,
            "--limit",
            "500",
            "--format",
            "json",
        ],
        runner,
    )
    proj_data = json.loads(raw_proj) if raw_proj else {}
    proj_items = proj_data.get("items") if isinstance(proj_data, dict) else []
    if not isinstance(proj_items, list):
        proj_items = []

    findings, issue_count, pr_count = evaluate_audit(
        open_items, proj_items, milestone_filter=args.milestone
    )
    for f in findings:
        print(f"#{f['number']} [{f['kind']}] {f['title']} -> missing: {', '.join(f['missing'])}")
    print(
        f"Audited {issue_count + pr_count} open items "
        f"({issue_count} issues, {pr_count} PRs); {len(findings)} with missing fields."
    )
    return 1 if (args.strict and findings) else 0


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(description="Itaverso GitHub fields helper.")
    sub = parser.add_subparsers(dest="subcommand", required=True)

    p_set = sub.add_parser("set", help="Set all GitHub fields on an issue or PR.")
    p_set.add_argument("number", type=int, help="Issue or PR number.")
    p_set.add_argument("--pr", action="store_true", help="Target is a pull request.")
    p_set.add_argument(
        "--assignee",
        default=OWNER,
        help=f"Assignee login (default: {OWNER}; pass empty string to skip).",
    )
    p_set.add_argument("--labels", help="Comma-separated label names.")
    p_set.add_argument("--milestone", help="Milestone title or numeric ID.")
    p_set.add_argument("--type", choices=["Task", "Bug", "Feature"], help="Native issue type.")
    p_set.add_argument("--parent", type=int, help="Parent epic issue number.")
    p_set.add_argument("--blocked-by", help="Comma-separated blocking issue numbers.")
    p_set.add_argument(
        "--status",
        choices=list(STATUS_OPTIONS.keys()),
        help="Project #2 Status value.",
    )
    p_set.add_argument("--dry-run", action="store_true", help="Print commands without executing.")

    p_close = sub.add_parser("close", help="Close an issue and set Project #2 Status to Done.")
    p_close.add_argument("number", type=int, help="Issue number.")
    p_close.add_argument(
        "--reason",
        choices=["completed", "not_planned", "not planned", "duplicate"],
        default="completed",
        help="GitHub issue close reason.",
    )
    p_close.add_argument("--comment", help="Optional closing comment.")
    p_close.add_argument("--dry-run", action="store_true", help="Print commands without executing.")

    p_audit = sub.add_parser("audit", help="Audit open issues and PRs for missing fields.")
    p_audit.add_argument("--milestone", type=int, help="Filter by milestone number.")
    p_audit.add_argument("--strict", action="store_true", help="Exit 1 if any gaps are found.")

    return parser


def main(argv: list[str] | None = None, runner: Runner = default_runner) -> int:
    parser = build_parser()
    args = parser.parse_args(argv)
    if args.subcommand == "set":
        return cmd_set(args, runner=runner)
    if args.subcommand == "close":
        return cmd_close(args, runner=runner)
    if args.subcommand == "audit":
        return cmd_audit(args, runner=runner)
    return 1


if __name__ == "__main__":
    raise SystemExit(main())
