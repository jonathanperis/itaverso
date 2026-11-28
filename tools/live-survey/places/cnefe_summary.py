#!/usr/bin/env python3
"""Summarise IBGE CNEFE 2022 address points for Itanhaém (IBGE 3522109).

Downloads the municipality CSV zip (~2.3 MB) from the IBGE FTP, caches it in
./cache (git-ignored), and prints counts by address species, coordinate
quality level, and how many records carry an establishment name.
Source: IBGE, Censo Demográfico 2022, CNEFE. Cite IBGE when using.

Usage:  python3 -I cnefe_summary.py [--refresh]
"""
import csv
import io
import pathlib
import sys
import urllib.request
import zipfile
from collections import Counter

UA = "itaverso-research (github.com/jonathanperis)"
URL = ("https://ftp.ibge.gov.br/Cadastro_Nacional_de_Enderecos_para_Fins_Estatisticos/"
       "Censo_Demografico_2022/Arquivos_CNEFE/CSV/Municipio/35_SP/3522109_ITANHAEM.zip")
HERE = pathlib.Path(__file__).resolve().parent
CACHE = HERE / "cache"
ESPECIE = {
    "1": "private household", "2": "collective household", "3": "agricultural establishment",
    "4": "education establishment", "5": "health establishment", "6": "other purposes (shops, services...)",
    "7": "under construction", "8": "religious establishment",
}
NV = {"1": "original (on the address)", "2": "modified", "3": "estimated: block face", "4": "estimated: block",
      "5": "estimated: census tract", "6": "estimated: locality"}


def main() -> None:
    CACHE.mkdir(exist_ok=True)
    p = CACHE / "cnefe_3522109.zip"
    if "--refresh" in sys.argv or not p.exists():
        req = urllib.request.Request(URL, headers={"User-Agent": UA})
        with urllib.request.urlopen(req, timeout=300) as r:
            p.write_bytes(r.read())
    z = zipfile.ZipFile(p)
    with z.open(z.namelist()[0]) as f:
        rows = list(csv.DictReader(io.TextIOWrapper(f, encoding="latin-1"), delimiter=";"))
    n = len(rows)
    print(f"CNEFE 2022 records in Itanhaém: {n}\n")
    print("| species | count | named establishments |\n|---|---:|---:|")
    sp, named = Counter(r["COD_ESPECIE"] for r in rows), Counter(r["COD_ESPECIE"] for r in rows if r["DSC_ESTABELECIMENTO"].strip())
    for k, v in sorted(sp.items()):
        print(f"| {k} {ESPECIE.get(k, '?')} | {v} | {named.get(k, 0)} |")
    print("\n| coordinate level | count | share |\n|---|---:|---:|")
    for k, v in sorted(Counter(r["NV_GEO_COORD"] for r in rows).items()):
        print(f"| {k} {NV.get(k, '?')} | {v} | {100 * v / n:.1f}% |")
    print(f"\nwith house number (not 0/SN): {sum(r['NUM_ENDERECO'] not in ('0', '') for r in rows)}")
    print(f"distinct census tracts (COD_SETOR): {len({r['COD_SETOR'] for r in rows})}")
    print(f"distinct street segments (NOM_SEGLOGR): {len({(r['NOM_TIPO_SEGLOGR'], r['NOM_SEGLOGR']) for r in rows})}")


if __name__ == "__main__":
    main()
