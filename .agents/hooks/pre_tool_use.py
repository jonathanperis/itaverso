#!/usr/bin/env python3
"""Antigravity PreToolUse guardrail hook for run_command in jonathanperis/itaverso."""

from __future__ import annotations

import json
import os
import re
import shlex
import subprocess
import sys
from datetime import datetime, timezone
from pathlib import Path
from typing import Any, Callable

CONVENTIONAL_COMMIT_RE = re.compile(
    r"^(feat|fix|docs|chore|ci|refactor|test|perf|build|style|revert)"
    r"(\([a-z0-9._/-]+\))?!?: \S"
)
COAUTHOR_RE = re.compile(r"co-authored-by\s*:", re.IGNORECASE)
AI_ATTRIBUTION_RE = re.compile(
    r"(?:(?:generated|authored|written|created|assisted|built|made)\s+(?:by|with)"
    r"|signed-off-by\s*:|ai-authored-by\s*:|^\s*(?:[a-z][a-z0-9-]*-by|via|tool|agent)\s*:)"
    r".*\b(?:claude|anthropic|gemini|antigravity|openai|chatgpt|copilot|cursor)\b",
    re.IGNORECASE | re.MULTILINE,
)

FORBIDDEN_STAGED_PATTERNS = (
    re.compile(r"^tiles-out/"),
    re.compile(r"^\.work/"),
    re.compile(r"(^|/)raw[-_]?render", re.IGNORECASE),
    re.compile(r"(^|/)google[-_]?3d[-_]?raw", re.IGNORECASE),
    re.compile(r"(^|/)\.env($|\.(?!example$|sample$|template$))"),
    re.compile(r"\.(pem|key|p12|pfx)$", re.IGNORECASE),
    re.compile(r"(^|/)id_(rsa|ed25519|ecdsa)$"),
)

PAID_XAI_WORKFLOWS = {
    "generate-tiles",
    "xai-smoke-test",
    "style-bakeoff",
    "style-bake-off",
}
PAID_GOOGLE_WORKFLOWS = {
    "photo-audit",
    "audit-tiles-against-photos",
    "3d-tiles-coverage",
    "3d-tiles-coverage-spike",
    "google-tiles-smoke-test",
    "google-map-tiles-smoke-test",
}

GIT_GLOBAL_VALUE_FLAGS = {
    "-C",
    "-c",
    "--git-dir",
    "--work-tree",
    "--namespace",
    "--super-prefix",
    "--config-env",
    "--exec-path",
}
GIT_PUSH_VALUE_FLAGS = {
    "-o",
    "--push-option",
    "--repo",
    "--receive-pack",
    "--exec",
    "--upload-pack",
}
GH_WORKFLOW_VALUE_FLAGS = {"-R", "--repo", "-r", "--ref", "-f", "--raw-field", "-F", "--field"}


def split_shell_commands(command_line: str) -> list[str]:
    """Split a shell command string on unquoted &&, ||, ;, |, and newlines."""
    segments: list[str] = []
    buf: list[str] = []
    in_single = False
    in_double = False
    escaped = False
    i = 0
    n = len(command_line)

    while i < n:
        ch = command_line[i]
        if escaped:
            buf.append(ch)
            escaped = False
            i += 1
            continue
        if in_single:
            if ch == "'":
                in_single = False
            buf.append(ch)
            i += 1
            continue
        if in_double:
            if ch == "\\":
                escaped = True
            elif ch == '"':
                in_double = False
            buf.append(ch)
            i += 1
            continue

        if ch == "\\":
            escaped = True
            buf.append(ch)
            i += 1
            continue
        if ch == "'":
            in_single = True
            buf.append(ch)
            i += 1
            continue
        if ch == '"':
            in_double = True
            buf.append(ch)
            i += 1
            continue

        if ch in (";", "|", "\n"):
            if ch == "|" and i + 1 < n and command_line[i + 1] == "|":
                i += 2
            else:
                i += 1
            seg = "".join(buf).strip()
            if seg:
                segments.append(seg)
            buf = []
            continue
        if ch == "&" and i + 1 < n and command_line[i + 1] == "&":
            i += 2
            seg = "".join(buf).strip()
            if seg:
                segments.append(seg)
            buf = []
            continue

        buf.append(ch)
        i += 1

    tail = "".join(buf).strip()
    if tail:
        segments.append(tail)
    return segments


def tokenize_segment(segment: str) -> list[str]:
    """Tokenize one shell command segment and strip env/assignment prefixes."""
    try:
        tokens = shlex.split(segment, comments=True)
    except ValueError:
        tokens = segment.split()

    idx = 0
    while idx < len(tokens):
        tok = tokens[idx]
        if tok in ("env", "command"):
            idx += 1
            while idx < len(tokens) and tokens[idx].startswith("-") and tokens[idx] != "--":
                idx += 1
            if idx < len(tokens) and tokens[idx] == "--":
                idx += 1
            continue
        if re.match(r"^[A-Za-z_][A-Za-z0-9_]*=.*", tok):
            idx += 1
            continue
        break
    return tokens[idx:]


def has_disallowed_attribution(text: str) -> str | None:
    """Return a denial reason if text includes Co-authored-by or AI attribution."""
    if COAUTHOR_RE.search(text):
        return "Commit or PR text must not include a `Co-authored-by:` trailer."
    if AI_ATTRIBUTION_RE.search(text):
        return "Commit or PR text must not attribute authorship to an AI agent or tool."
    return None


def first_subject_line(text: str) -> str:
    """Return the first non-empty, non-comment line from a commit message."""
    for line in text.splitlines():
        stripped = line.strip()
        if not stripped or stripped.startswith("#"):
            continue
        return stripped
    return ""


def parse_git_invocation(tokens: list[str], cwd: str) -> tuple[str, str | None, list[str]]:
    """Extract repo directory, git subcommand, and subcommand arguments."""
    repo_dir = cwd
    i = 1
    while i < len(tokens):
        tok = tokens[i]
        if tok == "--":
            i += 1
            break
        if tok in GIT_GLOBAL_VALUE_FLAGS:
            if tok == "-C" and i + 1 < len(tokens):
                repo_dir = os.path.normpath(os.path.join(repo_dir, tokens[i + 1]))
            i += 2
            continue
        if tok.startswith("-C") and len(tok) > 2:
            repo_dir = os.path.normpath(os.path.join(repo_dir, tok[2:]))
            i += 1
            continue
        if any(tok.startswith(f"{flag}=") for flag in GIT_GLOBAL_VALUE_FLAGS if flag.startswith("--")):
            i += 1
            continue
        if tok.startswith("-"):
            i += 1
            continue
        return repo_dir, tok, tokens[i + 1 :]
    return repo_dir, None, []


def default_get_staged_files(repo_dir: str) -> list[str]:
    """Return currently staged paths via local git diff."""
    try:
        res = subprocess.run(
            ["git", "-C", repo_dir, "diff", "--cached", "--name-only"],
            capture_output=True,
            text=True,
            timeout=3,
            check=False,
        )
        if res.returncode != 0:
            return []
        return [line.strip() for line in res.stdout.splitlines() if line.strip()]
    except (OSError, subprocess.SubprocessError):
        return []


def default_get_current_branch(repo_dir: str) -> str:
    """Return the current git branch via local git rev-parse."""
    try:
        res = subprocess.run(
            ["git", "-C", repo_dir, "rev-parse", "--abbrev-ref", "HEAD"],
            capture_output=True,
            text=True,
            timeout=3,
            check=False,
        )
        return res.stdout.strip() if res.returncode == 0 else ""
    except (OSError, subprocess.SubprocessError):
        return ""


def default_get_gh_variable(name: str, cwd: str, repo_slug: str | None = None) -> str | None:
    """Fetch a GitHub Actions repository variable via gh CLI."""
    cmd = ["gh", "variable", "get", name]
    if repo_slug:
        cmd.extend(["-R", repo_slug])
    try:
        res = subprocess.run(
            cmd,
            cwd=cwd if os.path.isdir(cwd) else None,
            capture_output=True,
            text=True,
            timeout=4,
            check=False,
        )
        return res.stdout.strip() if res.returncode == 0 else None
    except (OSError, subprocess.SubprocessError):
        return None


def _read_optional_file(path_str: str, cwd: str) -> str | None:
    if not path_str or path_str == "-":
        return None
    target = Path(path_str)
    if not target.is_absolute():
        target = Path(cwd) / target
    try:
        return target.read_text(encoding="utf-8", errors="replace")
    except OSError:
        return None


def _check_git_commit(
    args: list[str],
    repo_dir: str,
    cwd: str,
    get_staged_files: Callable[[str], list[str]],
) -> dict[str, str]:
    messages: list[str] = []
    message_files: list[str] = []
    no_edit = False
    reused_message = False
    i = 0
    while i < len(args):
        tok = args[i]
        if tok == "--":
            break
        if tok in ("-m", "--message"):
            if i + 1 < len(args):
                messages.append(args[i + 1])
                i += 2
                continue
        elif tok.startswith("--message="):
            messages.append(tok.split("=", 1)[1])
        elif tok in ("-F", "--file"):
            if i + 1 < len(args):
                message_files.append(args[i + 1])
                i += 2
                continue
        elif tok.startswith("--file="):
            message_files.append(tok.split("=", 1)[1])
        elif tok == "--no-edit":
            no_edit = True
        elif tok in ("-C", "-c", "--reuse-message", "--reedit-message", "--fixup", "--squash"):
            reused_message = True
            if tok in ("-C", "-c") and i + 1 < len(args):
                i += 2
                continue
        elif tok.startswith("-") and not tok.startswith("--"):
            # Handle bundled short flags such as -am "msg" or -m"msg" or -Ffile.
            rest = tok[1:]
            j = 0
            consumed_next = False
            while j < len(rest):
                opt = rest[j]
                if opt == "m":
                    inline = rest[j + 1 :]
                    if inline:
                        messages.append(inline)
                    elif i + 1 < len(args):
                        messages.append(args[i + 1])
                        consumed_next = True
                    break
                if opt == "F":
                    inline = rest[j + 1 :]
                    if inline:
                        message_files.append(inline)
                    elif i + 1 < len(args):
                        message_files.append(args[i + 1])
                        consumed_next = True
                    break
                j += 1
            if consumed_next:
                i += 2
                continue
        i += 1

    collected_texts: list[str] = list(messages)
    for file_arg in message_files:
        content = _read_optional_file(file_arg, cwd)
        if content is not None:
            collected_texts.append(content)

    for text in collected_texts:
        reason = has_disallowed_attribution(text)
        if reason:
            return {"decision": "deny", "reason": reason}

    if collected_texts:
        subject = first_subject_line(collected_texts[0])
        if not CONVENTIONAL_COMMIT_RE.match(subject):
            return {
                "decision": "deny",
                "reason": (
                    f"Commit subject {subject!r} must use Conventional Commits "
                    "(e.g. `feat:`, `fix(viewer):`, `chore(infra):`)."
                ),
            }
    elif not (no_edit or reused_message):
        # Empty `-m ""` already lands in `messages`; missing `-m`/`-F` only happens interactively.
        pass

    for path in get_staged_files(repo_dir):
        for pat in FORBIDDEN_STAGED_PATTERNS:
            if pat.search(path):
                return {
                    "decision": "deny",
                    "reason": f"Refusing to commit forbidden path `{path}` (raw render, local output, or secret).",
                }

    return {"decision": "allow"}


def _refspec_targets_main(refspec: str, current_branch: str) -> bool:
    clean = refspec.lstrip("+")
    if ":" in clean:
        _, dst = clean.split(":", 1)
        return dst in ("main", "refs/heads/main")
    if clean in ("main", "refs/heads/main"):
        return True
    if clean == "HEAD" and current_branch == "main":
        return True
    return False


def _check_git_push(
    args: list[str],
    repo_dir: str,
    get_current_branch: Callable[[str], str],
) -> dict[str, str]:
    dry_run = False
    push_all = False
    tags_only = False
    positionals: list[str] = []

    i = 0
    while i < len(args):
        tok = args[i]
        if tok == "--":
            positionals.extend(args[i + 1 :])
            break
        if tok in ("-n", "--dry-run"):
            dry_run = True
        elif tok in ("--all", "--mirror"):
            push_all = True
        elif tok == "--tags":
            tags_only = True
        elif tok in GIT_PUSH_VALUE_FLAGS:
            i += 2
            continue
        elif tok.startswith("-"):
            if "n" in tok[1:] and not tok.startswith("--"):
                dry_run = True
        else:
            positionals.append(tok)
        i += 1

    if dry_run:
        return {"decision": "allow"}
    if push_all:
        return {
            "decision": "deny",
            "reason": "Direct push to `main` via `--all` or `--mirror` is blocked; push a specific feature branch.",
        }

    refspecs = positionals[1:] if len(positionals) > 1 else []
    current_branch = get_current_branch(repo_dir)

    for refspec in refspecs:
        if _refspec_targets_main(refspec, current_branch):
            return {
                "decision": "deny",
                "reason": "Direct pushes to `main` are blocked. Push a feature branch and open a PR.",
            }

    if not refspecs and not tags_only and current_branch == "main":
        return {
            "decision": "deny",
            "reason": "Current branch is `main`; direct pushes to `main` are blocked. Branch off `main` first.",
        }

    return {"decision": "allow"}


def _extract_gh_repo_flag(args: list[str]) -> str | None:
    i = 0
    while i < len(args):
        tok = args[i]
        if tok in ("-R", "--repo") and i + 1 < len(args):
            return args[i + 1]
        if tok.startswith("--repo="):
            return tok.split("=", 1)[1]
        i += 1
    return None


def _check_gh_pr(args: list[str], subcmd: str, cwd: str) -> dict[str, str]:
    titles: list[str] = []
    texts: list[str] = []
    body_files: list[str] = []
    has_assignee = False

    i = 0
    while i < len(args):
        tok = args[i]
        if tok in ("-t", "--title") and i + 1 < len(args):
            titles.append(args[i + 1])
            i += 2
            continue
        if tok.startswith("--title="):
            titles.append(tok.split("=", 1)[1])
        elif tok in ("-b", "--body") and i + 1 < len(args):
            texts.append(args[i + 1])
            i += 2
            continue
        elif tok.startswith("--body="):
            texts.append(tok.split("=", 1)[1])
        elif tok in ("-F", "--body-file") and i + 1 < len(args):
            body_files.append(args[i + 1])
            i += 2
            continue
        elif tok.startswith("--body-file="):
            body_files.append(tok.split("=", 1)[1])
        elif tok in ("-a", "--assignee"):
            has_assignee = True
            i += 2
            continue
        elif tok.startswith("--assignee=") or (tok.startswith("-a") and len(tok) > 2):
            has_assignee = True
        i += 1

    for bf in body_files:
        content = _read_optional_file(bf, cwd)
        if content is not None:
            texts.append(content)

    for text in titles + texts:
        reason = has_disallowed_attribution(text)
        if reason:
            return {"decision": "deny", "reason": reason}

    if subcmd == "create":
        for title in titles:
            if not CONVENTIONAL_COMMIT_RE.match(title.strip()):
                return {
                    "decision": "deny",
                    "reason": (
                        f"PR title {title!r} must use Conventional Commits "
                        "(repo squash-merges with PR_TITLE)."
                    ),
                }
        if not has_assignee:
            return {
                "decision": "deny",
                "reason": "PR creation must assign the owner: pass `--assignee jonathanperis` (or `-a @me`).",
            }

    return {"decision": "allow"}


def _check_gh_issue_create(args: list[str], cwd: str) -> dict[str, str]:
    has_assignee = False
    texts: list[str] = []
    body_files: list[str] = []

    i = 0
    while i < len(args):
        tok = args[i]
        if tok in ("-a", "--assignee"):
            has_assignee = True
            i += 2
            continue
        if tok.startswith("--assignee=") or (tok.startswith("-a") and len(tok) > 2):
            has_assignee = True
        elif tok in ("-b", "--body") and i + 1 < len(args):
            texts.append(args[i + 1])
            i += 2
            continue
        elif tok.startswith("--body="):
            texts.append(tok.split("=", 1)[1])
        elif tok in ("-F", "--body-file") and i + 1 < len(args):
            body_files.append(args[i + 1])
            i += 2
            continue
        elif tok.startswith("--body-file="):
            body_files.append(tok.split("=", 1)[1])
        i += 1

    for bf in body_files:
        content = _read_optional_file(bf, cwd)
        if content is not None:
            texts.append(content)

    for text in texts:
        reason = has_disallowed_attribution(text)
        if reason:
            return {"decision": "deny", "reason": reason}

    if not has_assignee:
        return {
            "decision": "deny",
            "reason": "Issue creation must assign the owner: pass `--assignee jonathanperis` (or `-a @me`).",
        }
    return {"decision": "allow"}


def _normalize_workflow_name(raw_name: str) -> str:
    base = os.path.basename(raw_name.strip()).lower()
    for ext in (".yml", ".yaml"):
        if base.endswith(ext):
            base = base[: -len(ext)]
    return re.sub(r"\s+", "-", base)


def _parse_iso_utc(raw: str) -> datetime | None:
    text = raw.strip()
    if not text:
        return None
    try:
        dt = datetime.fromisoformat(text)
    except ValueError:
        return None
    if dt.tzinfo is None:
        return dt.replace(tzinfo=timezone.utc)
    return dt.astimezone(timezone.utc)


def _extract_workflow_field(args: list[str], field_name: str) -> str | None:
    """Return the value for `-f/-F/--field/--raw-field field_name=val` in `gh workflow run`."""
    prefix = f"{field_name}="
    i = 0
    while i < len(args):
        tok = args[i]
        if tok == "--":
            break
        if tok in ("-f", "-F", "--field", "--raw-field") and i + 1 < len(args):
            val = args[i + 1]
            if val.startswith(prefix):
                return val[len(prefix) :]
            i += 2
            continue
        for flag in ("--field=", "--raw-field=", "-f", "-F"):
            if tok.startswith(flag) and tok[len(flag) :].startswith(prefix):
                return tok[len(flag) + len(prefix) :]
        i += 1
    return None


def _check_gh_workflow_run(
    args: list[str],
    cwd: str,
    get_gh_variable: Callable[[str, str, str | None], str | None],
    now_utc: datetime,
) -> dict[str, str]:
    repo_slug = _extract_gh_repo_flag(args)
    workflow_arg: str | None = None
    i = 0
    while i < len(args):
        tok = args[i]
        if tok == "--":
            if i + 1 < len(args):
                workflow_arg = args[i + 1]
            break
        if tok in GH_WORKFLOW_VALUE_FLAGS:
            i += 2
            continue
        if tok.startswith("-"):
            i += 1
            continue
        workflow_arg = tok
        break

    if not workflow_arg:
        return {"decision": "allow"}

    norm = _normalize_workflow_name(workflow_arg)
    if norm in PAID_XAI_WORKFLOWS:
        if norm == "generate-tiles":
            prompt_ver = _extract_workflow_field(args, "prompt_version") or ""
            if "gemini" in prompt_ver.lower():
                return {
                    "decision": "ask",
                    "reason": (
                        "Paid Gemini + Google Map Tiles workflow dispatch: confirm Gemini monthly "
                        "credit headroom, cumulative ~$325 Google trial cap, and ADR-001 transient render handling."
                    ),
                }
        paused_raw = get_gh_variable("XAI_PAUSED_UNTIL", cwd, repo_slug)
        if paused_raw:
            paused_dt = _parse_iso_utc(paused_raw)
            if paused_dt and paused_dt > now_utc:
                return {
                    "decision": "deny",
                    "reason": (
                        f"xAI generation is paused until {paused_raw} (`XAI_PAUSED_UNTIL`). "
                        "Do not dispatch paid xAI workflows before reset."
                    ),
                }
        return {
            "decision": "ask",
            "reason": (
                "Paid xAI workflow dispatch: confirm weekly shared xAI pool usage is < 95% "
                "(including Cursor Bugbot headroom) and hard request caps are set."
            ),
        }

    if norm in PAID_GOOGLE_WORKFLOWS:
        return {
            "decision": "ask",
            "reason": (
                "Paid Google Map Tiles workflow dispatch: confirm hard request caps, "
                "cumulative ~$325 trial cap, and ADR-001 transient render handling."
            ),
        }

    return {"decision": "allow"}


def evaluate_segment(
    segment: str,
    cwd: str,
    *,
    get_staged_files: Callable[[str], list[str]] = default_get_staged_files,
    get_current_branch: Callable[[str], str] = default_get_current_branch,
    get_gh_variable: Callable[[str, str, str | None], str | None] = default_get_gh_variable,
    now_utc: datetime | None = None,
) -> dict[str, str]:
    """Evaluate a single command segment and return a PreToolUse decision dict."""
    tokens = tokenize_segment(segment)
    if not tokens:
        return {"decision": "allow"}

    exe = os.path.basename(tokens[0])
    if exe == "git":
        repo_dir, subcmd, sub_args = parse_git_invocation(tokens, cwd)
        if subcmd == "commit":
            return _check_git_commit(sub_args, repo_dir, cwd, get_staged_files)
        if subcmd == "push":
            return _check_git_push(sub_args, repo_dir, get_current_branch)
        return {"decision": "allow"}

    if exe == "gh" and len(tokens) >= 3:
        if tokens[1] == "pr" and tokens[2] in ("create", "edit", "merge"):
            return _check_gh_pr(tokens[3:], tokens[2], cwd)
        if tokens[1] == "issue" and tokens[2] == "create":
            return _check_gh_issue_create(tokens[3:], cwd)
        if tokens[1] == "workflow" and tokens[2] == "run":
            return _check_gh_workflow_run(
                tokens[3:],
                cwd,
                get_gh_variable,
                now_utc or datetime.now(timezone.utc),
            )

    return {"decision": "allow"}


def evaluate_command(
    command_line: str,
    cwd: str,
    *,
    get_staged_files: Callable[[str], list[str]] = default_get_staged_files,
    get_current_branch: Callable[[str], str] = default_get_current_branch,
    get_gh_variable: Callable[[str, str, str | None], str | None] = default_get_gh_variable,
    now_utc: datetime | None = None,
) -> dict[str, str]:
    """Evaluate a compound shell command line. Precedence: deny > ask > allow."""
    if not command_line.strip():
        return {"decision": "allow"}

    ask_result: dict[str, str] | None = None
    for segment in split_shell_commands(command_line):
        result = evaluate_segment(
            segment,
            cwd,
            get_staged_files=get_staged_files,
            get_current_branch=get_current_branch,
            get_gh_variable=get_gh_variable,
            now_utc=now_utc,
        )
        decision = result.get("decision", "allow")
        if decision == "deny":
            return result
        if decision == "ask" and ask_result is None:
            ask_result = result

    return ask_result if ask_result is not None else {"decision": "allow"}


def main() -> int:
    try:
        raw = sys.stdin.read().strip()
        payload: dict[str, Any] = json.loads(raw) if raw else {}
    except json.JSONDecodeError:
        payload = {}

    tool_call = payload.get("toolCall") if isinstance(payload, dict) else {}
    args = tool_call.get("args") if isinstance(tool_call, dict) else {}
    command_line = ""
    if isinstance(args, dict):
        command_line = str(args.get("CommandLine") or args.get("command") or "")
    cwd = str(payload.get("cwd") or os.getcwd()) if isinstance(payload, dict) else os.getcwd()

    try:
        result = evaluate_command(command_line, cwd)
    except Exception:
        # Fail open on unexpected internal errors while always emitting a valid decision.
        result = {"decision": "allow"}

    print(json.dumps(result))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
