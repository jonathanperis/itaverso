#!/usr/bin/env python3
"""Unit tests for Itaverso Antigravity SessionStart and PreToolUse hooks."""

from __future__ import annotations

import json
import sys
import tempfile
import unittest
from datetime import datetime, timezone
from pathlib import Path
from unittest import mock

HOOKS_DIR = Path(__file__).resolve().parent
if str(HOOKS_DIR) not in sys.path:
    sys.path.insert(0, str(HOOKS_DIR))

import pre_tool_use  # noqa: E402
import session_start  # noqa: E402


class SessionStartTests(unittest.TestCase):
    def test_build_output_on_main_warns_to_branch(self) -> None:
        with mock.patch.object(session_start, "get_current_branch", return_value="main"):
            out = session_start.build_output({"cwd": "/tmp"})
        msg = out["injectSteps"][0]["systemMessage"]["systemMessage"]
        self.assertIn("Current branch: `main`", msg)
        self.assertIn("branch off `main`", msg)
        self.assertIn("gh_fields.py", msg)

    def test_build_output_on_feature_branch(self) -> None:
        with mock.patch.object(session_start, "get_current_branch", return_value="chore/agy-setup"):
            out = session_start.build_output({"cwd": "/tmp"})
        msg = out["injectSteps"][0]["systemMessage"]["systemMessage"]
        self.assertIn("Current branch: `chore/agy-setup`", msg)
        self.assertNotIn("branch off `main` before committing", msg)


class SplitShellCommandsTests(unittest.TestCase):
    def test_splits_compound_preserving_quotes(self) -> None:
        cmd = 'echo "a && b; c" && git status | grep main; ls -la\npwd'
        parts = pre_tool_use.split_shell_commands(cmd)
        self.assertEqual(
            parts,
            ['echo "a && b; c"', "git status", "grep main", "ls -la", "pwd"],
        )

    def test_echo_mentioning_git_push_is_allowed(self) -> None:
        res = pre_tool_use.evaluate_command('echo "git push origin main"', "/tmp")
        self.assertEqual(res["decision"], "allow")


class GitCommitHookTests(unittest.TestCase):
    def test_valid_conventional_commit_allowed(self) -> None:
        res = pre_tool_use.evaluate_command(
            'git commit -m "chore(infra): add Antigravity rules, hooks, and GitHub routine"',
            "/tmp",
            get_staged_files=lambda _: ["AGENTS.md", ".agents/hooks.json"],
        )
        self.assertEqual(res["decision"], "allow")

    def test_invalid_commit_subject_denied(self) -> None:
        res = pre_tool_use.evaluate_command(
            'git commit -m "wip fix things"',
            "/tmp",
            get_staged_files=lambda _: ["AGENTS.md"],
        )
        self.assertEqual(res["decision"], "deny")
        self.assertIn("Conventional Commits", res["reason"])

    def test_coauthored_by_in_m_denied(self) -> None:
        res = pre_tool_use.evaluate_command(
            'git commit -m "feat: add feature" -m "Co-authored-by: Claude <noreply@anthropic.com>"',
            "/tmp",
            get_staged_files=lambda _: ["AGENTS.md"],
        )
        self.assertEqual(res["decision"], "deny")
        self.assertIn("Co-authored-by", res["reason"])

    def test_coauthored_by_in_file_denied(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            msg_file = Path(td) / "commit.txt"
            msg_file.write_text("feat: x\n\nCo-authored-by: someone <a@b.c>\n", encoding="utf-8")
            res = pre_tool_use.evaluate_command(
                f"git commit -F {msg_file}",
                td,
                get_staged_files=lambda _: ["AGENTS.md"],
            )
        self.assertEqual(res["decision"], "deny")

    def test_amend_no_edit_allowed_when_clean(self) -> None:
        res = pre_tool_use.evaluate_command(
            "git commit --amend --no-edit",
            "/tmp",
            get_staged_files=lambda _: ["AGENTS.md"],
        )
        self.assertEqual(res["decision"], "allow")

    def test_forbidden_staged_paths_denied(self) -> None:
        for bad_path in (
            ".env",
            "pipeline/.env.local",
            "tiles-out/foo.png",
            ".work/temp.png",
            "raw-render.png",
            "google_3d_raw/x.jpg",
            "certs/prod.pem",
            "ssh/id_ed25519",
        ):
            with self.subTest(bad_path=bad_path):
                res = pre_tool_use.evaluate_command(
                    'git commit -m "chore: update"',
                    "/tmp",
                    get_staged_files=lambda _, p=bad_path: [p],
                )
                self.assertEqual(res["decision"], "deny")

    def test_env_example_allowed(self) -> None:
        res = pre_tool_use.evaluate_command(
            'git commit -m "chore: add env example"',
            "/tmp",
            get_staged_files=lambda _: [".env.example"],
        )
        self.assertEqual(res["decision"], "allow")

    def test_compound_git_add_and_bad_commit_denied(self) -> None:
        res = pre_tool_use.evaluate_command(
            'git add AGENTS.md && git commit -am "not conventional"',
            "/tmp",
            get_staged_files=lambda _: ["AGENTS.md"],
        )
        self.assertEqual(res["decision"], "deny")


class GitPushHookTests(unittest.TestCase):
    def test_push_to_main_variants_denied(self) -> None:
        for cmd in (
            "git push origin main",
            "git push origin +main",
            "git push origin HEAD:main",
            "git push origin refs/heads/main",
            "git push origin :main",
            "git push origin *:refs/heads/main",
            "git push --all",
            "git push --mirror",
        ):
            with self.subTest(cmd=cmd):
                res = pre_tool_use.evaluate_command(
                    cmd,
                    "/tmp",
                    get_current_branch=lambda _: "chore/agy-setup",
                )
                self.assertEqual(res["decision"], "deny")

    def test_plain_push_on_main_denied_but_allowed_on_feature_branch(self) -> None:
        denied = pre_tool_use.evaluate_command(
            "git push",
            "/tmp",
            get_current_branch=lambda _: "main",
        )
        self.assertEqual(denied["decision"], "deny")

        allowed = pre_tool_use.evaluate_command(
            "git push",
            "/tmp",
            get_current_branch=lambda _: "chore/agy-setup",
        )
        self.assertEqual(allowed["decision"], "allow")

    def test_push_feature_tiles_and_dry_run_allowed(self) -> None:
        for cmd in (
            "git push -u origin chore/agy-setup",
            "git push origin tiles",
            "git push --dry-run origin main",
        ):
            with self.subTest(cmd=cmd):
                res = pre_tool_use.evaluate_command(
                    cmd,
                    "/tmp",
                    get_current_branch=lambda _: "main",
                )
                self.assertEqual(res["decision"], "allow")


class GhCommandHookTests(unittest.TestCase):
    def test_gh_pr_create_validation(self) -> None:
        bad_title = pre_tool_use.evaluate_command(
            'gh pr create --assignee jonathanperis --title "Bad title" --body "Closes #1"',
            "/tmp",
        )
        self.assertEqual(bad_title["decision"], "deny")

        no_assignee = pre_tool_use.evaluate_command(
            'gh pr create --title "chore: ok" --body "Closes #1"',
            "/tmp",
        )
        self.assertEqual(no_assignee["decision"], "deny")

        coauthor_body = pre_tool_use.evaluate_command(
            'gh pr create -a @me -t "chore: ok" -b "Co-authored-by: Gemini"',
            "/tmp",
        )
        self.assertEqual(coauthor_body["decision"], "deny")

        with tempfile.TemporaryDirectory() as td:
            bf = Path(td) / "pr.md"
            bf.write_text("Summary\n\nCo-authored-by: Bot <b@example.com>\n", encoding="utf-8")
            coauthor_file = pre_tool_use.evaluate_command(
                f'gh pr create -a jonathanperis -t "chore: ok" -F {bf}',
                td,
            )
            self.assertEqual(coauthor_file["decision"], "deny")

        valid = pre_tool_use.evaluate_command(
            'gh pr create --assignee jonathanperis --title "chore(infra): add AGY setup" --body "Closes #225"',
            "/tmp",
        )
        self.assertEqual(valid["decision"], "allow")

    def test_gh_issue_create_requires_assignee(self) -> None:
        denied = pre_tool_use.evaluate_command(
            'gh issue create --title "Something" --body "Details"',
            "/tmp",
        )
        self.assertEqual(denied["decision"], "deny")

        allowed = pre_tool_use.evaluate_command(
            'gh issue create --assignee jonathanperis --title "Something" --body "Details"',
            "/tmp",
        )
        self.assertEqual(allowed["decision"], "allow")

    def test_gh_workflow_run_gates(self) -> None:
        now = datetime(2026, 12, 6, 21, 0, tzinfo=timezone.utc)

        paused = pre_tool_use.evaluate_command(
            "gh workflow run generate-tiles.yml -f max_xai_images=10",
            "/tmp",
            get_gh_variable=lambda name, cwd, repo: "2026-12-09T03:00:00Z",
            now_utc=now,
        )
        self.assertEqual(paused["decision"], "deny")
        self.assertIn("XAI_PAUSED_UNTIL", paused["reason"])

        unpaused = pre_tool_use.evaluate_command(
            "gh workflow run generate-tiles.yml",
            "/tmp",
            get_gh_variable=lambda name, cwd, repo: "2026-12-01T00:00:00Z",
            now_utc=now,
        )
        self.assertEqual(unpaused["decision"], "ask")

        gemini_while_paused = pre_tool_use.evaluate_command(
            "gh workflow run generate-tiles.yml -f prompt_version=tile-gemini-v1-inland-nb -f max_xai_images=12",
            "/tmp",
            get_gh_variable=lambda name, cwd, repo: "2026-12-09T03:00:00Z",
            now_utc=now,
        )
        self.assertEqual(gemini_while_paused["decision"], "ask")
        self.assertIn("Gemini", gemini_while_paused["reason"])

        google = pre_tool_use.evaluate_command(
            "gh workflow run photo-audit.yml",
            "/tmp",
            get_gh_variable=lambda name, cwd, repo: None,
            now_utc=now,
        )
        self.assertEqual(google["decision"], "ask")

        free = pre_tool_use.evaluate_command(
            "gh workflow run stitch-tiles.yml",
            "/tmp",
            get_gh_variable=lambda name, cwd, repo: "2026-12-09T03:00:00Z",
            now_utc=now,
        )
        self.assertEqual(free["decision"], "allow")

    def test_compound_ask_and_deny_returns_deny(self) -> None:
        now = datetime(2026, 12, 6, 21, 0, tzinfo=timezone.utc)
        res = pre_tool_use.evaluate_command(
            "gh workflow run photo-audit.yml && git push origin main",
            "/tmp",
            get_current_branch=lambda _: "chore/agy-setup",
            now_utc=now,
        )
        self.assertEqual(res["decision"], "deny")


if __name__ == "__main__":
    unittest.main()
