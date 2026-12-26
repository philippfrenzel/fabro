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

- [ ] Validierung, Paketprüfung und Snapshot-Test sind grün.
- [ ] Im Wegwerf-Repository läuft ein bekannter Defekt von rot nach grün, ein nicht reproduzierbares Symptom endet ohne Fix.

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

- [ ] **Aufgabe 5: Gesamten Ablauf abnehmen** (S, nach 4, nur Korrekturen am Paket)
  - Kriterien:
    - [ ] Im Wegwerf-Repository sind geprüft: rot → grün bis zum Gate, nicht reproduzierbares Symptom, scheiternder Folgetest, fehlender Issue-Zugriff, Ablehnung und Zustimmung.
    - [ ] Für jeden Fall sind Bericht, Diff und Zahl der PR-Schreibzugriffe festgehalten. Nicht ausführbare Fälle sind mit Grund benannt.
    - [ ] Kein echter PR ist entstanden, die bestehenden Workflows sind unverändert.
  - Prüfung: Fälle mit `fabro run bug --environment local --goal "..."` ausführen, danach `git diff --stat main...HEAD -- .fabro lib` lesen.

### Checkpoint B

- [ ] Alle fünf Erfolgskriterien der Spec sind einzeln belegt.
- [ ] `fabro validate`, `check-bug.sh`, `git diff --check` und `cargo nextest run -p fabro-dot` sind grün.
- [ ] Bereit für das Review.
