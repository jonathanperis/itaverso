#!/usr/bin/env python3
"""Unit tests for gh_fields.py."""

from __future__ import annotations

import io
import json
import sys
import unittest
from contextlib import redirect_stdout
from pathlib import Path

SCRIPTS_DIR = Path(__file__).resolve().parent
if str(SCRIPTS_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPTS_DIR))

import gh_fields  # noqa: E402


class FakeRunner:
    def __init__(self, responses: dict[tuple[str, ...], tuple[int, str, str]] | None = None):
        self.calls: list[list[str]] = []
        self.responses = responses or {}

    def __call__(self, cmd: list[str]) -> tuple[int, str, str]:
        self.calls.append(cmd)
        key = tuple(cmd)
        if key in self.responses:
            return self.responses[key]
        return 0, "", ""


class GhFieldsSetTests(unittest.TestCase):
    def test_set_issue_with_numeric_milestone_and_422_idempotency(self) -> None:
        runner = FakeRunner(
            responses={
                (
                    "gh",
                    "api",
                    "repos/jonathanperis/itaverso/milestones/2",
                    "--jq",
                    ".title",
                ): (0, "Phase 1: Foundations\n", ""),
                ("gh", "api", "repos/jonathanperis/itaverso/issues/225", "--jq", ".id"): (
                    0,
                    "9001\n",
                    "",
                ),
                ("gh", "api", "repos/jonathanperis/itaverso/issues/148", "--jq", ".id"): (
                    0,
                    "8001\n",
                    "",
                ),
                (
                    "gh",
                    "api",
                    "-X",
                    "POST",
                    "repos/jonathanperis/itaverso/issues/26/sub_issues",
                    "-F",
                    "sub_issue_id=9001",
                ): (1, "", "HTTP 422: sub_issue has already been taken"),
                (
                    "gh",
                    "project",
                    "item-add",
                    "2",
                    "--owner",
                    "jonathanperis",
                    "--url",
                    "https://github.com/jonathanperis/itaverso/issues/225",
                    "--format",
                    "json",
                ): (0, json.dumps({"id": "PVTI_abc"}), ""),
            }
        )

        rc = gh_fields.main(
            [
                "set",
                "225",
                "--labels",
                "task,area:infra",
                "--milestone",
                "2",
                "--type",
                "Task",
                "--parent",
                "26",
                "--blocked-by",
                "148",
                "--status",
                "In Progress",
            ],
            runner=runner,
        )
        self.assertEqual(rc, 0)
        self.assertIn(
            [
                "gh",
                "issue",
                "edit",
                "225",
                "--repo",
                "jonathanperis/itaverso",
                "--add-assignee",
                "jonathanperis",
                "--add-label",
                "task",
                "--add-label",
                "area:infra",
                "--milestone",
                "Phase 1: Foundations",
            ],
            runner.calls,
        )
        self.assertIn(
            [
                "gh",
                "api",
                "-X",
                "PATCH",
                "repos/jonathanperis/itaverso/issues/225",
                "-f",
                "type=Task",
            ],
            runner.calls,
        )
        self.assertIn(
            [
                "gh",
                "project",
                "item-edit",
                "--id",
                "PVTI_abc",
                "--project-id",
                gh_fields.PROJECT_ID,
                "--field-id",
                gh_fields.STATUS_FIELD_ID,
                "--single-select-option-id",
                gh_fields.STATUS_OPTIONS["In Progress"],
            ],
            runner.calls,
        )

    def test_set_pr_and_dry_run(self) -> None:
        runner = FakeRunner(
            responses={
                (
                    "gh",
                    "project",
                    "item-add",
                    "2",
                    "--owner",
                    "jonathanperis",
                    "--url",
                    "https://github.com/jonathanperis/itaverso/pull/226",
                    "--format",
                    "json",
                ): (0, json.dumps({"id": "PVTI_pr"}), ""),
            }
        )
        rc = gh_fields.main(
            [
                "set",
                "226",
                "--pr",
                "--labels",
                "task,area:infra",
                "--milestone",
                "Phase 1: Foundations",
                "--status",
                "In Progress",
            ],
            runner=runner,
        )
        self.assertEqual(rc, 0)
        self.assertIn(
            [
                "gh",
                "pr",
                "edit",
                "226",
                "--repo",
                "jonathanperis/itaverso",
                "--add-assignee",
                "jonathanperis",
                "--add-label",
                "task",
                "--add-label",
                "area:infra",
                "--milestone",
                "Phase 1: Foundations",
            ],
            runner.calls,
        )

        dry_runner = FakeRunner()
        buf = io.StringIO()
        with redirect_stdout(buf):
            rc_dry = gh_fields.main(
                ["set", "225", "--type", "Task", "--status", "Done", "--dry-run"],
                runner=dry_runner,
            )
        self.assertEqual(rc_dry, 0)
        self.assertEqual(dry_runner.calls, [])
        self.assertIn("[dry-run]", buf.getvalue())


class GhFieldsCloseTests(unittest.TestCase):
    def test_close_maps_not_planned_and_sets_done(self) -> None:
        runner = FakeRunner(
            responses={
                (
                    "gh",
                    "project",
                    "item-add",
                    "2",
                    "--owner",
                    "jonathanperis",
                    "--url",
                    "https://github.com/jonathanperis/itaverso/issues/225",
                    "--format",
                    "json",
                ): (0, json.dumps({"id": "PVTI_done"}), ""),
            }
        )
        rc = gh_fields.main(
            ["close", "225", "--reason", "not_planned", "--comment", "Superseded"],
            runner=runner,
        )
        self.assertEqual(rc, 0)
        self.assertIn(
            [
                "gh",
                "issue",
                "close",
                "225",
                "--repo",
                "jonathanperis/itaverso",
                "--reason",
                "not planned",
                "--comment",
                "Superseded",
            ],
            runner.calls,
        )
        self.assertIn(
            [
                "gh",
                "project",
                "item-edit",
                "--id",
                "PVTI_done",
                "--project-id",
                gh_fields.PROJECT_ID,
                "--field-id",
                gh_fields.STATUS_FIELD_ID,
                "--single-select-option-id",
                gh_fields.STATUS_OPTIONS["Done"],
            ],
            runner.calls,
        )


class GhFieldsAuditTests(unittest.TestCase):
    def test_audit_reports_clean_and_missing_fields(self) -> None:
        open_items_pages = [
            [
                {
                    "number": 10,
                    "title": "Clean issue",
                    "html_url": "https://github.com/jonathanperis/itaverso/issues/10",
                    "assignees": [{"login": "jonathanperis"}],
                    "milestone": {"number": 2, "title": "Phase 1: Foundations"},
                    "labels": [{"name": "task"}, {"name": "area:infra"}],
                    "type": {"name": "Task"},
                },
                {
                    "number": 11,
                    "title": "Renovate PR",
                    "html_url": "https://github.com/jonathanperis/itaverso/pull/11",
                    "pull_request": {"url": "..."},
                    "assignees": [{"login": "jonathanperis"}],
                    "milestone": {"number": 2, "title": "Phase 1: Foundations"},
                    "labels": [{"name": "dependencies"}],
                },
                {
                    "number": 12,
                    "title": "Incomplete issue",
                    "html_url": "https://github.com/jonathanperis/itaverso/issues/12",
                    "assignees": [],
                    "milestone": None,
                    "labels": [{"name": "task"}],
                    "type": None,
                },
            ]
        ]
        proj_items = {
            "items": [
                {
                    "status": "In Progress",
                    "content": {
                        "number": 10,
                        "type": "Issue",
                        "url": "https://github.com/jonathanperis/itaverso/issues/10",
                    },
                },
                {
                    "status": "Todo",
                    "content": {
                        "number": 11,
                        "type": "PullRequest",
                        "url": "https://github.com/jonathanperis/itaverso/pull/11",
                    },
                },
            ]
        }
        runner = FakeRunner(
            responses={
                (
                    "gh",
                    "api",
                    "--paginate",
                    "--slurp",
                    "repos/jonathanperis/itaverso/issues?state=open&per_page=100",
                ): (0, json.dumps(open_items_pages), ""),
                (
                    "gh",
                    "project",
                    "item-list",
                    "2",
                    "--owner",
                    "jonathanperis",
                    "--limit",
                    "500",
                    "--format",
                    "json",
                ): (0, json.dumps(proj_items), ""),
            }
        )

        buf = io.StringIO()
        with redirect_stdout(buf):
            rc = gh_fields.main(["audit", "--strict"], runner=runner)
        self.assertEqual(rc, 1)
        out = buf.getvalue()
        self.assertNotIn("#10", out)
        self.assertNotIn("#11", out)
        self.assertIn(
            "#12 [Issue] Incomplete issue -> missing: assignee, milestone, area-label, issue-type, project",
            out,
        )

        buf_clean = io.StringIO()
        with redirect_stdout(buf_clean):
            rc_clean = gh_fields.main(["audit", "--milestone", "2", "--strict"], runner=runner)
        self.assertEqual(rc_clean, 0)
        self.assertIn("0 with missing fields.", buf_clean.getvalue())


if __name__ == "__main__":
    unittest.main()
