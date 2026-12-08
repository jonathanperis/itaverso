# Seasonality and holiday crowd factor (#65)

`itaverso_shared::season` ([`crates/shared/src/season.rs`](../crates/shared/src/season.rs)) defines a shared calendar multiplier so the server car simulation (#64) and the viewer beach life simulation (#67) agree on seasonal and holiday surges across Itanhaém. Any date can be previewed in the viewer with the `?time=` override from #59 (`itaverso_shared::daylight::parse_time`).

> **Scope note:** All multipliers below are **relative dimensionless simulation weights** normalized to `1.0` on an ordinary off-season weekday. They are **not** census estimates or guessed population figures.

## Time zone and entry points

- Timestamps are Unix seconds (UTC), converted to Itanhaém local calendar dates in Brasília time (**UTC−3**, `daylight::BRT_OFFSET_S`; Brazil has observed no daylight saving time since Decreto nº 9.772/2019).
- `crowd_factor(unix_s) -> f32` returns the town-wide factor (`1.0` fallback for non-finite or out-of-range inputs).
- `crowd_factor_at(unix_s, in_centro) -> f32`, `crowd_factor_centro(unix_s) -> f32`, `crowd_factor_px(unix_s, x, y) -> f32`, and `crowd_factor_lonlat(unix_s, pos) -> f32` evaluate the Centro-specific **Festa de Sant'Ana (26 July)** boost inside the 37 Centro cells from [`pipeline/cells.json`](../pipeline/cells.json) (matching `CENTRO_CELLS`, centered on seed cell `(0, 0)` at the Igreja Matriz de Sant'Ana).

## Multiplier tiers and precedence

Rules are evaluated in strict top-to-bottom precedence in `season_tier_on`:

| Tier | Constant | Factor | When it applies |
|---|---|---:|---|
| Peak | `FACTOR_PEAK` | `2.6` | Réveillon (`31 Dec – 1 Jan`) and Carnaval (`Saturday – Tuesday` before Ash Wednesday, `Easter − 50 ..= Easter − 47`) |
| Sant'Ana (Centro) | `FACTOR_SANT_ANA` | `2.2` | `26 July` inside Centro (`CENTRO_CELLS`, around Praça Narciso de Andrade / Igreja Matriz de Sant'Ana) |
| Long weekend / high weekend | `FACTOR_LONG_WEEKEND` | `2.0` | National or São Paulo state *feriado prolongado* (holidays on Mon, Tue, Thu, Fri plus weekend and optional Mon/Fri bridge day), or any Saturday/Sunday in summer or July school holidays |
| High season / single holiday | `FACTOR_HIGH` | `1.75` | Weekdays in summer (`15 Dec` through Ash Wednesday), weekdays in July school holidays (`1–31 July`), or an isolated statutory holiday (mid-week national/state/municipal holiday or weekend holiday not bridged to a weekday) |
| Off-season weekend | `FACTOR_WEEKEND` | `1.35` | Saturday or Sunday outside high season and holidays |
| Ordinary weekday | `FACTOR_WEEKDAY` | `1.0` | Monday–Friday off-season with no holiday |

## Fixed annual calendar table (`FIXED_DATES`)

| Date | Label | Kind | Official source / legal basis |
|---|---|---|---|
| `01-01` | Confraternização Universal / Réveillon | `Reveillon` (+ national holiday bridge) | Lei Federal nº 662/1949 (redação da Lei nº 10.607/2002) |
| `04-21` | Tiradentes | `NationalHoliday` | Lei Federal nº 662/1949 (redação da Lei nº 10.607/2002) |
| `04-22` | Aniversário de Itanhaém | `MunicipalHoliday` | Lei Municipal de Itanhaém nº 825/1968 |
| `05-01` | Dia Mundial do Trabalho | `NationalHoliday` | Lei Federal nº 662/1949 (redação da Lei nº 10.607/2002) |
| `06-09` | Dia de São José de Anchieta | `MunicipalHoliday` | Lei Municipal nº 1.155/1975 (confirmado nos decretos municipais anuais de expediente, e.g. Decreto nº 4.749/2025 para 2026) |
| `07-09` | Revolução Constitucionalista de 1932 | `StateHoliday` | Lei Estadual (SP) nº 9.497/1997 (Data Magna do Estado de São Paulo) |
| `07-26` | Festa de Sant'Ana (Centro) | `SantAnaCentro` | Data litúrgica tradicional da Igreja Matriz de Sant'Ana (Praça Narciso de Andrade, Centro); não é feriado civil municipal (a padroeira municipal em lei é 8 dez.), modelada localmente para o Centro conforme #65 |
| `09-07` | Independência do Brasil | `NationalHoliday` | Lei Federal nº 662/1949 (redação da Lei nº 10.607/2002) |
| `10-12` | Nossa Senhora Aparecida | `NationalHoliday` | Lei Federal nº 6.802/1980 |
| `11-02` | Finados | `NationalHoliday` | Lei Federal nº 10.607/2002 |
| `11-15` | Proclamação da República | `NationalHoliday` | Lei Federal nº 662/1949 (redação da Lei nº 10.607/2002) |
| `11-20` | Dia Nacional de Zumbi e da Consciência Negra | `NationalHoliday` | Lei Federal nº 14.759/2023 (também Lei Estadual SP nº 17.746/2023) |
| `12-08` | Nossa Senhora da Conceição (Padroeira do Município) | `MunicipalHoliday` | Lei Municipal de Itanhaém nº 825/1968 |
| `12-25` | Natal | `NationalHoliday` | Lei Federal nº 662/1949 (redação da Lei nº 10.607/2002) |
| `12-31` | Véspera de Ano Novo / Réveillon | `Reveillon` | Portarias anuais de expediente do MGI (e.g. Portaria MGI nº 11.460/2025: ponto facultativo após as 13h) e temporada de Réveillon |

## Movable dates (computed dynamically from Easter)

Gregorian Easter Sunday (`easter_sunday(year)`) is computed via the Meeus/Jones/Butcher algorithm, so movable dates remain valid indefinitely without a per-year expiration table:

| Event | Offset from Easter Sunday | Classification | Official basis |
|---|---|---|---|
| Carnaval (Sat–Tue) | `−50 ..= −47` days | `Peak` (`2.6`) | Portarias anuais do MGI (segunda e terça-feira de Carnaval como ponto facultativo nacional) + fim de semana de Carnaval |
| Quarta-feira de Cinzas | `−46` days | End of summer season (`High` `1.75`) | Portarias anuais do MGI (ponto facultativo até as 14h) |
| Sexta-feira Santa (Paixão de Cristo) | `−2` days | `NationalHoliday` + `MunicipalHoliday` → 3-day `LongWeekend` (`2.0`) | Lei Federal nº 9.093/1995 e Lei Municipal nº 825/1968 |
| Domingo de Páscoa | `0` days | Weekend of Good Friday `LongWeekend` (`2.0`) | Calendário oficial |
| Corpus Christi (Thursday) | `+60` days | `MunicipalHoliday` + statewide `LongWeekend` (`2.0`) | Lei Municipal de Itanhaém nº 825/1968 e ponto facultativo federal / estadual em SP (4 dias, qui–dom) |

Computed dates verified in unit tests for 2026–2029:

| Year | Carnaval (Sat–Tue) | Ash Wednesday | Good Friday | Easter Sunday | Corpus Christi |
|---|---|---|---|---|---|
| 2026 | 14–17 Feb | 18 Feb | 3 Apr | 5 Apr | 4 Jun |
| 2027 | 6–9 Feb | 10 Feb | 26 Mar | 28 Mar | 27 May |
| 2028 | 26–29 Feb | 1 Mar | 14 Apr | 16 Apr | 15 Jun |
| 2029 | 10–13 Feb | 14 Feb | 30 Mar | 1 Apr | 31 May |

## Seasonal and school-holiday windows

- **Summer season (`15 Dec` through Ash Wednesday):** Covers the coastal summer high season from mid-December (aligned with the end of classes in the São Paulo state school calendar, e.g., 18 Dec 2026) through Carnaval / Ash Wednesday.
- **July school holidays (`1–31 July`):** Covers *férias escolares de julho* across São Paulo state schools (SEDUC-SP calendars place the core student recess around 7–23 July in 2026 and 7–25 July in 2027 per Resolução SEDUC nº 80/2026) as well as staggered private-school and university breaks across July. Weekdays return `1.75` and weekends return `2.0`; inside Centro on `26 July`, `FACTOR_SANT_ANA` (`2.2`) takes precedence.
- **Feriados prolongados:** Triggered by **national** and **São Paulo state** holidays (including Good Friday and Corpus Christi) that drive coastal travel from Greater São Paulo:
  - **Monday holiday:** Saturday, Sunday, Monday (`3` days).
  - **Tuesday holiday:** Saturday, Sunday, Monday bridge (*emenda*), Tuesday (`4` days).
  - **Thursday holiday:** Thursday, Friday bridge (*emenda*), Saturday, Sunday (`4` days).
  - **Friday holiday:** Friday, Saturday, Sunday (`3` days).
  - Municipal-only holidays (`22 Apr`, `9 Jun`, `8 Dec`) elevate that day locally (`FACTOR_HIGH`) without creating a statewide bridge day.

## Sources and previewing

- Federal holidays and annual *pontos facultativos*: Lei nº 662/1949, Lei nº 6.802/1980, Lei nº 9.093/1995, Lei nº 10.607/2002, Lei nº 14.759/2023; Portaria MGI nº 11.460/2025 (2026 calendar, `gov.br`).
- São Paulo state holidays and school calendar: Lei Estadual nº 9.497/1997 (9 Julho), Lei Estadual nº 17.746/2023 (20 Novembro); SEDUC-SP Calendário Escolar 2026 and Resolução SEDUC nº 80/2026 (2027 calendar, `educacao.sp.gov.br` / `doe.sp.gov.br`).
- Itanhaém municipal holidays: Lei Municipal nº 825/1968 (`22 Apr`, Sexta-feira Santa, Corpus Christi, `8 Dec`), Lei Municipal nº 1.155/1975 (`9 Jun`), and annual municipal calendar decrees (e.g. Decreto nº 4.749/2025 for 2026).
- Viewer preview (`?time=` from #59): e.g. `?time=2027-02-09T14:00-03:00` (Carnaval 2027), `?time=2027-07-26T16:00-03:00` (Sant'Ana in Centro), `?time=2027-05-11T12:00-03:00` (ordinary Tuesday in May = `1.0`).
