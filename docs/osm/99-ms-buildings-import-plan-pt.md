# Plano de Importação — Edificações Microsoft ML em Itanhaém (SP) (#99)

> **Estado:** Proposta pronta para discussão comunitária (`community.openstreetmap.org` — categoria Brasil e lista `talk-br`). **Nenhuma importação em massa deve ocorrer antes da aprovação comunitária e criação de conta dedicada `*_import`.**

---

## 1. Visão geral e objetivo

Este plano propõe a importação assistida e revisada por lote das pegadas de edificações do conjunto **Microsoft Global ML Building Footprints** dentro da faixa urbana mapeada de Itanhaém (SP), seguindo as [Diretrizes de Importação do OpenStreetMap](https://wiki.openstreetmap.org/wiki/Import/Guidelines).

- **Problema identificado:** Em 2026-12-08, o município possuía apenas **1.393 edificações** mapeadas na área envolvente (**1.164** na faixa de cobertura), concentradas majoritariamente no Centro e trechos da orla (~2 % de cobertura real).
- **Benefício comunitário:** Completar o mapeamento básico de edificações residenciais e comerciais de Itanhaém, mantendo 100 % das edificações já existentes no OSM intactas e atribuindo apenas `building=yes` após revisão visual contra imagens aéreas.
- **Reprodutibilidade:** Todo o recorte, conflação e geração de lotes é reproduzido offline/localmente por [`tools/osm/prepare_ms_buildings_import.py`](../../tools/osm/prepare_ms_buildings_import.py).

## 2. Fonte e compatibilidade de licença

- **Fonte:** Microsoft Global ML Building Footprints (`Location=Brazil`, `QuadKey=210311123`, publicação de `2026-02-23`, obtido via `dataset-links.csv` oficial da Microsoft).
- **Licença:** [Open Data Commons Open Database License (ODbL 1.0)](https://github.com/microsoft/GlobalMLBuildingFootprints/blob/main/LICENSE) — compatível diretamente com a licença ODbL 1.0 do OpenStreetMap.
- **Limitações conhecidas:** Os dados trazem apenas a geometria (`Polygon`), sem alturas (`height=-1`) nem nomes/endereços.

## 3. Área de cobertura e números de conflação (2026-12-08)

Área delimitada por [`docs/grid/coverage.geojson`](../grid/coverage.geojson) (faixa costeira e urbana de Itanhaém + margem do Rio Itanhaém; caixa envolvente `-24.25384, -46.917898` a `-24.135088, -46.708532`).

| Etapa / Métrica | Contagem |
|---|---:|
| Polígonos Microsoft lidos no quadkey `210311123` | 211.869 |
| Polígonos Microsoft na caixa envolvente | 74.622 |
| Polígonos Microsoft dentro de `docs/grid/coverage.geojson` | **60.767** |
| Edificações OSM existentes (`way["building"]` + `relation["building"]`) na caixa / faixa | 1.393 / 1.164 |
| Excluídos por sobreposição ou interseção com edificação OSM existente | **−1.181** |
| Excluídos por cruzar eixo viário OSM (`crates/server/data/roads.bin`) | **−297** |
| Excluídos por área degenerada (`< 8 m²` ou `> 25.000 m²`) | 0 |
| **Candidatos limpos para revisão e importação** | **59.289** |
| Lotes gerados para revisão manual (`<= 500` feições/lote, `upload="never"`) | **119 lotes** |
| Distribuição de áreas (`p10` / `mediana p50` / `p90` / `máxima`) | 37,4 m² / 114,2 m² / 255,4 m² / 13.513,1 m² |

### Quebra por região de [`docs/grid/coverage.geojson`](../grid/coverage.geojson)

| Região | Polígonos MS | Sobreposições OSM excluídas | Candidatos finais |
|---|---:|---:|---:|
| Centro | 2.455 | 88 | 2.337 |
| Praia dos Sonhos + Cama de Anchieta + Boca da Barra | 2.093 | 96 | 1.988 |
| Cibratel, Jardim Suarão, Belas Artes | 40.318 | 444 | 39.655 |
| Gaivota, Loty, Jardim Coronel and the south strip | 10.950 | 498 | 10.435 |
| River and Atlantic Forest edge | 4.951 | 55 | 4.874 |

## 4. Regras de conflação, etiquetagem e validação

1. **Preservação integral do OSM existente:** qualquer polígono Microsoft cuja envolvente e geometria toquem ou se sobreponham a uma feição `building=*` existente é descartado automaticamente (`−1.181`).
2. **Filtro viário e geométrico:** descartam-se polígonos que cruzem vias dirigíveis do OSM (`−297`) ou possuam área anômala (`< 8 m²` ou `> 25.000 m²`).
3. **Etiquetagem mínima e limpa:** apenas `building=yes` em caminhos fechados sem nós duplicados; nenhuma tag proprietária por objeto.
4. **Validação pré-envio:** cada lote `batch_XXX.osm` (`<= 500` vias) é aberto no **JOSM** com o validador ativado (edificações sobrepostas, nós próximos, cruzamento com vias, ortogonalização quando aplicável) sobre ortofoto oficial/Esri/Bing mais nítida antes de qualquer envio manual.
5. **Conta dedicada:** toda subida aprovada será feita exclusivamente por conta dedicada no formato `<usuário>_import` (nunca na conta pessoal de mapeamento).
6. **Metadados de changeset obrigatórios:**
   - `comment=Importação revisada de edificações Microsoft ML em Itanhaém (lote XXX/119)`
   - `import=yes`
   - `source=microsoft/BuildingFootprints`
   - `source:date=2026-02-23`
   - `url=<link para a página da Wiki do OSM após criação>`

## 5. Plano de reversão

Como cada envio é pequeno (`<= 500` edificações por lote em um changeset isolado) e marcado com `import=yes` e conta dedicada `*_import`, qualquer problema localizado pode ser revertido integralmente via plugin **Reverter** do JOSM (`osm-revert`) sem afetar mapeamentos pré-existentes.

## 6. Amostra estratificada de qualidade (50 edificações para conferência visual)

Amostra determinística gerada em `/tmp/ms-import-out/summary.json` para auditoria manual contra imagens aéreas antes da aprovação final:

| # | Região | Centroide (lat, lon) | Área | Inspecionar | Estado |
|---:|---|---|---:|---|---|
| 1 | Centro | -24.187574, -46.797257 | 51,0 m² | [OSM](https://www.openstreetmap.org/#map=19/-24.187574/-46.797257) | pendente |
| 2 | Centro | -24.17706, -46.787754 | 94,4 m² | [OSM](https://www.openstreetmap.org/#map=19/-24.17706/-46.787754) | pendente |
| 3 | Praia dos Sonhos + Cama de Anchieta + Boca da Barra | -24.180281, -46.816495 | 57,6 m² | [OSM](https://www.openstreetmap.org/#map=19/-24.180281/-46.816495) | pendente |
| 4 | Praia dos Sonhos + Cama de Anchieta + Boca da Barra | -24.196226, -46.805187 | 237,9 m² | [OSM](https://www.openstreetmap.org/#map=19/-24.196226/-46.805187) | pendente |
| 5 | Cibratel, Jardim Suarão, Belas Artes | -24.215761, -46.87592 | 33,5 m² | [OSM](https://www.openstreetmap.org/#map=19/-24.215761/-46.87592) | pendente |
| 6 | Cibratel, Jardim Suarão, Belas Artes | -24.215022, -46.867392 | 121,0 m² | [OSM](https://www.openstreetmap.org/#map=19/-24.215022/-46.867392) | pendente |
| 7 | Cibratel, Jardim Suarão, Belas Artes | -24.220179, -46.864008 | 141,9 m² | [OSM](https://www.openstreetmap.org/#map=19/-24.220179/-46.864008) | pendente |
| 8 | Cibratel, Jardim Suarão, Belas Artes | -24.224647, -46.860619 | 35,5 m² | [OSM](https://www.openstreetmap.org/#map=19/-24.224647/-46.860619) | pendente |
| 9 | Cibratel, Jardim Suarão, Belas Artes | -24.208719, -46.856951 | 26,2 m² | [OSM](https://www.openstreetmap.org/#map=19/-24.208719/-46.856951) | pendente |
| 10 | Cibratel, Jardim Suarão, Belas Artes | -24.205782, -46.852555 | 114,9 m² | [OSM](https://www.openstreetmap.org/#map=19/-24.205782/-46.852555) | pendente |
| 11 | Cibratel, Jardim Suarão, Belas Artes | -24.211133, -46.848368 | 216,1 m² | [OSM](https://www.openstreetmap.org/#map=19/-24.211133/-46.848368) | pendente |
| 12 | Cibratel, Jardim Suarão, Belas Artes | -24.209296, -46.84391 | 65,0 m² | [OSM](https://www.openstreetmap.org/#map=19/-24.209296/-46.84391) | pendente |
| 13 | Cibratel, Jardim Suarão, Belas Artes | -24.200538, -46.83997 | 232,3 m² | [OSM](https://www.openstreetmap.org/#map=19/-24.200538/-46.83997) | pendente |
| 14 | Cibratel, Jardim Suarão, Belas Artes | -24.209443, -46.835544 | 232,9 m² | [OSM](https://www.openstreetmap.org/#map=19/-24.209443/-46.835544) | pendente |
| 15 | Cibratel, Jardim Suarão, Belas Artes | -24.206047, -46.831262 | 223,5 m² | [OSM](https://www.openstreetmap.org/#map=19/-24.206047/-46.831262) | pendente |
| 16 | Cibratel, Jardim Suarão, Belas Artes | -24.202092, -46.828707 | 137,8 m² | [OSM](https://www.openstreetmap.org/#map=19/-24.202092/-46.828707) | pendente |
| 17 | Cibratel, Jardim Suarão, Belas Artes | -24.175794, -46.8264 | 126,0 m² | [OSM](https://www.openstreetmap.org/#map=19/-24.175794/-46.8264) | pendente |
| 18 | Cibratel, Jardim Suarão, Belas Artes | -24.199359, -46.824046 | 151,4 m² | [OSM](https://www.openstreetmap.org/#map=19/-24.199359/-46.824046) | pendente |
| 19 | Cibratel, Jardim Suarão, Belas Artes | -24.20101, -46.821905 | 226,8 m² | [OSM](https://www.openstreetmap.org/#map=19/-24.20101/-46.821905) | pendente |
| 20 | Cibratel, Jardim Suarão, Belas Artes | -24.197348, -46.820141 | 17,0 m² | [OSM](https://www.openstreetmap.org/#map=19/-24.197348/-46.820141) | pendente |
| 21 | Cibratel, Jardim Suarão, Belas Artes | -24.188122, -46.818314 | 29,3 m² | [OSM](https://www.openstreetmap.org/#map=19/-24.188122/-46.818314) | pendente |
| 22 | Cibratel, Jardim Suarão, Belas Artes | -24.190529, -46.816049 | 50,1 m² | [OSM](https://www.openstreetmap.org/#map=19/-24.190529/-46.816049) | pendente |
| 23 | Cibratel, Jardim Suarão, Belas Artes | -24.198476, -46.813425 | 113,2 m² | [OSM](https://www.openstreetmap.org/#map=19/-24.198476/-46.813425) | pendente |
| 24 | Cibratel, Jardim Suarão, Belas Artes | -24.196355, -46.807787 | 86,8 m² | [OSM](https://www.openstreetmap.org/#map=19/-24.196355/-46.807787) | pendente |
| 25 | Cibratel, Jardim Suarão, Belas Artes | -24.162146, -46.791044 | 112,2 m² | [OSM](https://www.openstreetmap.org/#map=19/-24.162146/-46.791044) | pendente |
| 26 | Cibratel, Jardim Suarão, Belas Artes | -24.170535, -46.781851 | 52,5 m² | [OSM](https://www.openstreetmap.org/#map=19/-24.170535/-46.781851) | pendente |
| 27 | Cibratel, Jardim Suarão, Belas Artes | -24.166325, -46.77665 | 78,3 m² | [OSM](https://www.openstreetmap.org/#map=19/-24.166325/-46.77665) | pendente |
| 28 | Cibratel, Jardim Suarão, Belas Artes | -24.165646, -46.772097 | 132,5 m² | [OSM](https://www.openstreetmap.org/#map=19/-24.165646/-46.772097) | pendente |
| 29 | Cibratel, Jardim Suarão, Belas Artes | -24.171337, -46.768309 | 48,1 m² | [OSM](https://www.openstreetmap.org/#map=19/-24.171337/-46.768309) | pendente |
| 30 | Cibratel, Jardim Suarão, Belas Artes | -24.158754, -46.764788 | 119,6 m² | [OSM](https://www.openstreetmap.org/#map=19/-24.158754/-46.764788) | pendente |
| 31 | Cibratel, Jardim Suarão, Belas Artes | -24.166364, -46.760681 | 250,8 m² | [OSM](https://www.openstreetmap.org/#map=19/-24.166364/-46.760681) | pendente |
| 32 | Cibratel, Jardim Suarão, Belas Artes | -24.159268, -46.756355 | 25,1 m² | [OSM](https://www.openstreetmap.org/#map=19/-24.159268/-46.756355) | pendente |
| 33 | Cibratel, Jardim Suarão, Belas Artes | -24.158858, -46.752068 | 261,3 m² | [OSM](https://www.openstreetmap.org/#map=19/-24.158858/-46.752068) | pendente |
| 34 | Cibratel, Jardim Suarão, Belas Artes | -24.158227, -46.745055 | 74,8 m² | [OSM](https://www.openstreetmap.org/#map=19/-24.158227/-46.745055) | pendente |
| 35 | Cibratel, Jardim Suarão, Belas Artes | -24.154789, -46.737916 | 91,9 m² | [OSM](https://www.openstreetmap.org/#map=19/-24.154789/-46.737916) | pendente |
| 36 | Cibratel, Jardim Suarão, Belas Artes | -24.152599, -46.731236 | 71,2 m² | [OSM](https://www.openstreetmap.org/#map=19/-24.152599/-46.731236) | pendente |
| 37 | Cibratel, Jardim Suarão, Belas Artes | -24.148549, -46.723335 | 182,0 m² | [OSM](https://www.openstreetmap.org/#map=19/-24.148549/-46.723335) | pendente |
| 38 | Gaivota, Loty, Jardim Coronel and the south strip | -24.239933, -46.914541 | 144,4 m² | [OSM](https://www.openstreetmap.org/#map=19/-24.239933/-46.914541) | pendente |
| 39 | Gaivota, Loty, Jardim Coronel and the south strip | -24.240154, -46.899974 | 43,3 m² | [OSM](https://www.openstreetmap.org/#map=19/-24.240154/-46.899974) | pendente |
| 40 | Gaivota, Loty, Jardim Coronel and the south strip | -24.228584, -46.896355 | 88,9 m² | [OSM](https://www.openstreetmap.org/#map=19/-24.228584/-46.896355) | pendente |
| 41 | Gaivota, Loty, Jardim Coronel and the south strip | -24.234007, -46.893086 | 30,7 m² | [OSM](https://www.openstreetmap.org/#map=19/-24.234007/-46.893086) | pendente |
| 42 | Gaivota, Loty, Jardim Coronel and the south strip | -24.235481, -46.890299 | 129,2 m² | [OSM](https://www.openstreetmap.org/#map=19/-24.235481/-46.890299) | pendente |
| 43 | Gaivota, Loty, Jardim Coronel and the south strip | -24.235558, -46.886909 | 26,9 m² | [OSM](https://www.openstreetmap.org/#map=19/-24.235558/-46.886909) | pendente |
| 44 | Gaivota, Loty, Jardim Coronel and the south strip | -24.223517, -46.883032 | 153,2 m² | [OSM](https://www.openstreetmap.org/#map=19/-24.223517/-46.883032) | pendente |
| 45 | Gaivota, Loty, Jardim Coronel and the south strip | -24.218818, -46.878336 | 74,6 m² | [OSM](https://www.openstreetmap.org/#map=19/-24.218818/-46.878336) | pendente |
| 46 | Gaivota, Loty, Jardim Coronel and the south strip | -24.229769, -46.873989 | 199,7 m² | [OSM](https://www.openstreetmap.org/#map=19/-24.229769/-46.873989) | pendente |
| 47 | River and Atlantic Forest edge | -24.236584, -46.915267 | 50,7 m² | [OSM](https://www.openstreetmap.org/#map=19/-24.236584/-46.915267) | pendente |
| 48 | River and Atlantic Forest edge | -24.2061, -46.861584 | 97,5 m² | [OSM](https://www.openstreetmap.org/#map=19/-24.2061/-46.861584) | pendente |
| 49 | River and Atlantic Forest edge | -24.159389, -46.796634 | 77,4 m² | [OSM](https://www.openstreetmap.org/#map=19/-24.159389/-46.796634) | pendente |
| 50 | River and Atlantic Forest edge | -24.149474, -46.737276 | 100,1 m² | [OSM](https://www.openstreetmap.org/#map=19/-24.149474/-46.737276) | pendente |

---

## 7. Texto pronto para consulta à comunidade (`community.openstreetmap.org` — Brasil / `talk-br`)

> **Assunto:** Proposta de importação revisada de edificações (Microsoft Building Footprints) em Itanhaém (SP)
>
> Olá, pessoal!
>
> Gostaria de submeter à comunidade brasileira do OpenStreetMap uma proposta de importação assistida das pegadas de edificações do conjunto **Microsoft Global ML Building Footprints** (licença ODbL 1.0, publicação 2026-02-23, quadkey `210311123`) para a faixa urbana do município de **Itanhaém (SP)**.
>
> Atualmente Itanhaém conta com apenas 1.164 edificações mapeadas dentro dessa área no OSM. O script de conflação (`prepare_ms_buildings_import.py`) removeu integralmente os 1.181 polígonos Microsoft que se sobrepõem às edificações OSM existentes, além de 297 polígonos que cruzam eixos viários do OSM, resultando em **59.289 candidatos** divididos em **119 lotes de até 500 feições** para revisão manual no JOSM.
>
> - **Etiquetas propostas:** apenas `building=yes` por feição.
> - **Conta dedicada:** será utilizada conta exclusiva `<usuário>_import` após o período mínimo de discussão (≥ 2 semanas).
> - **Changesets:** pequenos (`<= 500` edificações), com `import=yes` e `source=microsoft/BuildingFootprints`.
> - **Documentação, script reprodutível e amostra de 50 edificações para conferência visual:** `https://github.com/jonathanperis/itaverso/blob/main/docs/osm/99-ms-buildings-import-plan-pt.md`.
>
> Críticas, sugestões de melhoria na conflação ou apontamentos sobre qualidade geométrica nas imagens aéreas de Itanhaém são muito bem-vindos!
