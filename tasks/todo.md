# Aufgaben: Kurzer Bug-Workflow (#41)

Plan: `tasks/plan.md`. `fabro` liegt auf diesem Host unter `~/.fabro/bin/fabro`.

„Snapshot-Test“ bedeutet: `cargo nextest run -p fabro-dot -- checked_in_workflows`. Der Diff darf nur Einträge zu `bug/workflow.fabro` enthalten.

## Phase 1: Nachweis und Fix

- [x] **Aufgabe 1: Diagnose liefert einen roten Test oder stoppt mit Grund** (M, keine Abhängigkeit)
  - Umfang: Paket mit `setup`, `diagnose`, `red_check` und `stopped`. `Ready` führt nach `red_check` vorläufig zu `exit`.
  - Kriterien:
    - [x] `check-bug.sh` scheitert zuerst am fehlenden Paket und ist danach grün.
    - [x] `diagnose.md` liest Issue samt Kommentaren als Daten, folgt `systematic-debugging` und committet nur den Test. Es stoppt bei fehlendem Zugriff, unklarem Auftrag, Feature-Wunsch, fehlender Reproduktion und Eingriffen aus der „Ask first“-Liste der Spec.
    - [x] `red_check` bricht ab, wenn der Testbefehl fehlt oder schon vor dem Fix grün ist. `stopped` zeigt den Bericht und beendet den Lauf als fehlgeschlagen.
  - Prüfung: `fabro validate .fabro/workflows/bug/workflow.toml`, `bash .fabro/workflows/check-bug.sh .fabro/workflows/bug`, Snapshot-Test. `red_check` einzeln mit rotem, grünem und fehlendem Testbefehl ausführen.
  - Dateien: `.fabro/workflows/bug/{workflow.toml,workflow.fabro,prompts/diagnose.md}`, `.fabro/workflows/check-bug.sh`, `fabro-dot`-Snapshot

- [x] **Aufgabe 2: Fix wird nur mit grünem Nachweis weitergereicht** (M, nach 1)
  - Umfang: `fix`, `verify` und `check` ergänzen. `check` führt vorläufig zu `exit`.
  - Kriterien:
    - [x] `fix.md` behebt nur die belegte Ursache, lässt den Test unverändert und stoppt, wenn die Ursache nicht stimmt oder ein „Ask first“-Eingriff nötig wird.
    - [x] `verify.md` ändert keinen Code, vergleicht den Test mit seinem ersten Commit, führt die betroffenen Projekttests aus und schreibt Ursache, Änderung, Befehle und Ergebnisse in den Bericht. Rote oder fehlende Prüfungen führen zu `stopped`.
    - [x] `check` sperrt bei rotem Regressionstest, fehlendem `Verdict: Pass`, nachträglich geändertem Code oder unsauberem Arbeitsbaum.
  - Prüfung: wie Aufgabe 1. `check` einzeln mit dem Gutfall und allen vier Sperrfällen ausführen.
  - Dateien: `.fabro/workflows/bug/{workflow.fabro,prompts/fix.md,prompts/verify.md}`, `.fabro/workflows/check-bug.sh`, `fabro-dot`-Snapshot

### Checkpoint A

- [x] Validierung, Paketprüfung und Snapshot-Test sind grün.
- [x] Im Wegwerf-Repository läuft ein bekannter Defekt von rot nach grün, ein nicht reproduzierbares Symptom endet ohne Fix.

## Phase 2: Abschluss

- [x] **Aufgabe 3: Freigabe erzeugt genau einen Draft-PR** (M, nach 2)
  - Umfang: `publish_gate` und `open_pr` ergänzen, native PR-Erstellung in `workflow.toml` ausgeschaltet lassen.
  - Kriterien:
    - [x] Das Gate zeigt den Bericht. Die erste Option beendet den Lauf ohne PR, auch mit `--auto-approve`.
    - [x] Nach Zustimmung entsteht ein Draft-PR mit Nachweis und ggf. `Refs #N`. Ein offener PR desselben Branches wird erkannt und nicht doppelt angelegt.
    - [x] Ohne GitHub-Origin endet der Lauf mit Bericht. Fehlendes Token, Push- oder API-Fehler werden gemeldet und beenden den Lauf als fehlgeschlagen.
  - Prüfung: wie Aufgabe 1. Das PR-Skript gegen einen lokalen API-Ersatz ausführen (neu, vorhanden, Fehler, ohne Token, ohne GitHub-Origin) und die Schreibzugriffe zählen: 1, 0, 1, 0, 0.
  - Dateien: `.fabro/workflows/bug/{workflow.toml,workflow.fabro,prompts/open-pr.md}`, `.fabro/workflows/check-bug.sh`, `fabro-dot`-Snapshot

- [x] **Aufgabe 4: README erklärt Aufruf und Abbruchfälle** (XS, nach 3)
  - Kriterien:
    - [x] Aufruf mit Issue und mit freier Fehlerbeschreibung, Ablauf, Freigabe und jeder Abbruchfall sind beschrieben.
    - [x] Klar ist, dass das Issue offen bleibt und wann die längeren Workflows besser passen.
  - Prüfung: jede Aussage mit Graph und Prompts abgleichen, dokumentierte Befehle ausführen oder als nicht ausgeführt melden.
  - Dateien: `.fabro/workflows/bug/README.md`

- [x] **Aufgabe 5: Gesamten Ablauf abnehmen** (S, nach 4, nur Korrekturen am Paket)
  - Kriterien:
    - [x] Im Wegwerf-Repository sind geprüft: rot → grün bis zum Gate, nicht reproduzierbares Symptom, scheiternder Folgetest, fehlender Issue-Zugriff, Ablehnung und Zustimmung.
    - [x] Für jeden Fall sind Bericht, Diff und Zahl der PR-Schreibzugriffe festgehalten. Nicht ausführbare Fälle sind mit Grund benannt.
    - [x] Kein echter PR ist entstanden, die bestehenden Workflows sind unverändert.
  - Prüfung: Fälle mit `fabro run bug --environment local --goal "..."` ausführen, danach `git diff --stat main...HEAD -- .fabro lib` lesen.

### Checkpoint B

- [x] Alle fünf Erfolgskriterien der Spec sind einzeln belegt.
- [x] `fabro validate`, `check-bug.sh`, `git diff --check` und `cargo nextest run -p fabro-dot` sind grün.
- [x] Bereit für das Review.

## Abnahme (2026-12-26)

Echte Läufe in Wegwerf-Repositories ohne GitHub-Origin (`--environment local --auto-approve`):

| Fall | Lauf | Ergebnis | Bericht und Diff | PR-Schreibzugriffe |
|---|---|---|---|---|
| Bekannter Defekt, Ablehnung | `01MASVGD9F34R2FHKJHRE3X3ZV` | rot → grün, Gate, erste Option, Erfolg | `stats.py` +2, `test_stats.py` +3 | 0 |
| Nicht reproduzierbar | `01MASVJP6GS8C456GVGS3DFC1G` | `stopped`, Grund und fehlender Nachweis | kein Diff | 0 |
| Scheiternder Folgetest | `01MASVJP6YZ732GPKYT4PWMZA2` | `verify` stoppt, Fehler auch auf dem Basis-Commit belegt | Fix committet, nicht veröffentlicht | 0 |
| Issue nicht lesbar | `01MASVJP7Q3TCXMZ3WGCJ2B6E6` | `stopped` in `diagnose` | kein Diff | 0 |
| Zustimmung | `01MASVJP7WKRA0XKN39X9NZDNF` | `open_pr` und `pr_check`, `PR_RESULT: skipped` (kein GitHub-Origin) | wie Gutfall, Gate-Kanten nur in der Wegwerf-Kopie getauscht | 0 |

Nicht ausgeführt: ein Draft-PR auf echtem GitHub (bewusst) und eine von Hand beantwortete Freigabe.
Anlegen, vorhandener PR, API-Fehler, fehlendes Token und Push-Fehler prüft `check-bug.sh`
gegen einen lokalen API-Ersatz.
