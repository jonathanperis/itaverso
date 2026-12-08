#!/usr/bin/env python3
"""Check whether Prefeitura de Itanhaém's timetable PDF URL changed (#66).

Scrapes links to `.pdf` files from `https://www.itanhaem.sp.gov.br/horario-do-onibus/`
and compares the newest `Anexo-II` timetable PDF filename/URL against the one
recorded in `tools/buses/municipal_schedule.json`.

Exits 0 if unchanged, 2 if a new PDF URL/filename was published (or 1 on fetch/parse error).
Usage:
  python3 -I tools/buses/check_prefeitura_pdf.py [--spec tools/buses/municipal_schedule.json] [--html-file path] [--json]
"""

from __future__ import annotations

import argparse
import html.parser
import json
import pathlib
import sys
import urllib.parse
import urllib.request

HERE = pathlib.Path(__file__).resolve().parent
DEFAULT_SPEC = HERE / "municipal_schedule.json"
DEFAULT_PAGE = "https://www.itanhaem.sp.gov.br/horario-do-onibus/"
UA = "itaverso-buses/1 (https://jonathanperis.dev/itaverso/; schedule check)"


class _PdfLinkParser(html.parser.HTMLParser):
    def __init__(self) -> None:
        super().__init__()
        self.links: list[str] = []

    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        attr_map = dict(attrs)
        for key in ("href", "src"):
            val = attr_map.get(key)
            if val and ".pdf" in val.lower():
                self.links.append(val.strip())


def extract_pdf_urls(html_text: str, base_url: str = DEFAULT_PAGE) -> list[str]:
    """Return deduplicated absolute PDF URLs in document order from HTML."""
    p = _PdfLinkParser()
    p.feed(html_text)
    seen: set[str] = set()
    out: list[str] = []
    for raw in p.links:
        abs_url = urllib.parse.urljoin(base_url, raw)
        if abs_url not in seen:
            seen.add(abs_url)
            out.append(abs_url)
    return out


def pick_current_timetable_pdf(pdf_urls: list[str]) -> str | None:
    """Return the first `Anexo-II` / `Linhas` timetable PDF URL on the page."""
    for u in pdf_urls:
        low = u.lower()
        if "anexo-ii" in low or "projeto-basico" in low or "linhas" in low:
            return u
    return pdf_urls[0] if pdf_urls else None


def check_page(expected_url: str, page_url: str = DEFAULT_PAGE, html_text: str | None = None) -> dict:
    if html_text is None:
        req = urllib.request.Request(page_url, headers={"User-Agent": UA})
        with urllib.request.urlopen(req, timeout=30) as resp:
            html_text = resp.read().decode("utf-8", errors="replace")

    pdfs = extract_pdf_urls(html_text, base_url=page_url)
    current = pick_current_timetable_pdf(pdfs)
    if not current:
        raise ValueError(f"no PDF links found on {page_url}")

    exp_name = pathlib.PurePosixPath(urllib.parse.urlparse(expected_url).path).name
    cur_name = pathlib.PurePosixPath(urllib.parse.urlparse(current).path).name
    changed = (cur_name != exp_name) or (current != expected_url)
    return {
        "changed": changed,
        "expected_url": expected_url,
        "expected_filename": exp_name,
        "current_url": current,
        "current_filename": cur_name,
        "all_pdfs": pdfs,
    }


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--spec", default=str(DEFAULT_SPEC))
    ap.add_argument("--html-file", default=None, help="inspect a local saved HTML file instead of fetching")
    ap.add_argument("--json", action="store_true", help="print machine-readable JSON output")
    args = ap.parse_args()

    spec = json.loads(pathlib.Path(args.spec).read_text(encoding="utf-8"))
    expected_url = spec["source_url"]
    page_url = spec.get("source_page", DEFAULT_PAGE)
    html_text = pathlib.Path(args.html_file).read_text(encoding="utf-8", errors="replace") if args.html_file else None

    try:
        res = check_page(expected_url=expected_url, page_url=page_url, html_text=html_text)
    except Exception as exc:  # noqa: BLE001
        sys.exit(f"prefeitura check error: {exc}")

    if args.json:
        print(json.dumps(res, ensure_ascii=False, indent=2))
    else:
        status = "CHANGED" if res["changed"] else "UNCHANGED"
        print(f"prefeitura pdf {status}: expected={res['expected_filename']} current={res['current_filename']} ({res['current_url']})")

    if res["changed"]:
        sys.exit(2)


if __name__ == "__main__":
    main()
