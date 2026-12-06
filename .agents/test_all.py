#!/usr/bin/env python3
"""Aggregate test loader so `unittest discover -s .agents` runs all sub-suites."""

from __future__ import annotations

import unittest
from pathlib import Path

AGENTS_DIR = Path(__file__).resolve().parent
TEST_DIRS = (
    AGENTS_DIR / "hooks",
    AGENTS_DIR / "skills" / "itaverso-github" / "scripts",
)


def load_tests(
    loader: unittest.TestLoader,
    tests: unittest.TestSuite,
    pattern: str,
) -> unittest.TestSuite:
    suite = unittest.TestSuite()
    pat = pattern or "test_*.py"
    for test_dir in TEST_DIRS:
        sub_loader = unittest.TestLoader()
        suite.addTests(
            sub_loader.discover(
                start_dir=str(test_dir),
                pattern=pat,
                top_level_dir=str(test_dir),
            )
        )
    return suite


if __name__ == "__main__":
    unittest.main()
