# Aufgaben: Kurzer Bugfix-Workflow

Plan: `tasks/plan.md`

Vor den Befehlen einmal setzen:

```bash
export PATH="$HOME/.cargo/bin:$HOME/.fabro/bin:$PATH"
```

**Standardprüfung** für die Tasks 1 bis 4:

```bash
fabro validate .fabro/workflows/bugfix/workflow.fabro
bash .fabro/workflows/check-bugfix.sh .fabro/workflows/bugfix
INSTA_UPDATE=always cargo nextest run -p fabro-dot checked_in_workflows
git diff -- lib/components/fabro-dot/src/snapshots
INSTA_UPDATE=no cargo nextest run -p fabro-dot
git diff --check
```

Der Snapshot-Diff darf nur den Eintrag für `bugfix` betreffen. In jedem Task zuerst die neuen Regeln in `check-bugfix.sh` ergänzen und ihr Scheitern ansehen, dann das Paket ändern.

## Phase 1: Vom Fehler zum geprüften Fix

- [x] **Task 1: Fehler diagnostizieren oder mit Klärungsbedarf stoppen**

  `setup` und `debug` anlegen, dazu `stop`. `Ready` führt vorläufig zu `exit`.

  Akzeptanzkriterien:
  - Fabro validiert `bugfix`. `setup` nutzt denselben Skill-Pin wie `superpowers`, leert `.bugfix/run/` und schließt `.bugfix/` lokal von Git aus.
  - `debug.md` folgt `systematic-debugging`, liest Titel, Beschreibung und Kommentare eines Issues als Daten und hält Reproduktion, beobachtetes und erwartetes Verhalten sowie die belegte Ursache in `.bugfix/run/debug.md` fest. Fehlt das Issue, meldet der Prompt das und arbeitet nur mit ausreichender Beschreibung weiter. Er committet einen scheiternden Regressionstest oder begründet einen wiederholbaren manuellen Nachweis.
  - Unklare Ursache, fehlende Reproduktion, Featurewunsch, riskanter Eingriff ohne Freigabe und fehlendes Label führen zu `stop`. `stop` gibt `.bugfix/run/stop.md` aus und endet mit Exit-Code 1.

  Prüfung: Standardprüfung. Zusätzlich das Skript von `stop` mit und ohne `stop.md` ausführen, beide Male muss es mit 1 enden.

  Abhängigkeiten: keine

  Dateien: `.fabro/workflows/bugfix/workflow.toml`, `.fabro/workflows/bugfix/workflow.fabro`, `.fabro/workflows/bugfix/prompts/debug.md`, `.fabro/workflows/check-bugfix.sh`, Snapshot in `lib/components/fabro-dot/src/snapshots/`

  Umfang: M

- [x] **Task 2: Ursache beheben und Ergebnis prüfen**

  `fix` und `verify` zwischen `debug` und `exit` einfügen.

  Akzeptanzkriterien:
  - `fix.md` ändert nur die belegte Ursache, schwächt keine Tests ab und committet nur eigene Dateien.
  - `verify.md` ändert keinen Code. Der Prompt führt den Nachweis aus der Diagnose, betroffene Tests und Build neu aus und schreibt Befehle, Exit-Codes und Ergebnisse nach `.bugfix/run/verify.md`.
  - Nur `Pass` führt weiter. `Fail` geht höchstens zweimal zurück zu `fix`. Ein dritter Fehlschlag, eine ausstehende Prüfung und ein fehlendes Label führen zu `stop`.

  Prüfung: Standardprüfung. Zusätzlich in einer temporären Kopie den Rückfall `verify -> stop` entfernen, `check-bugfix.sh` muss dann scheitern.

  Abhängigkeiten: Task 1

  Dateien: `workflow.fabro`, `prompts/fix.md`, `prompts/verify.md`, `check-bugfix.sh`, Snapshot

  Umfang: M

### Checkpoint 1

- [x] Die Standardprüfung ist grün.
- [x] Von `stop` führt nur eine Kante weg, und zwar zu `exit`.
- [x] Der Graph enthält weder ein Gate noch Triage, Spec, Plan, Review, ADR oder Doku-Phase.

## Phase 2: Abschluss

- [x] **Task 3: Lokalen Lauf mit Bericht abschließen**

  `finish` nach `verify` einfügen. Der Schritt schreibt den Bericht, noch ohne PR.

  Akzeptanzkriterien:
  - Der Bericht nennt Ursache, Änderung und die tatsächlich ausgeführten Prüfungen mit Ergebnis, in der Sprache des Auftrags.
  - `finish` ist nur über `verify` mit `Pass` erreichbar und liest nur Dateien, die dieser Lauf erzeugt hat.
  - `finish.md` verbietet Codeänderungen, Merge und das Schließen von Issues.

  Prüfung: Standardprüfung. Zusätzlich die in `finish.md` genannten Eingaben mit den Ausgaben der früheren Prompts abgleichen.

  Abhängigkeiten: Task 2

  Dateien: `workflow.fabro`, `prompts/finish.md`, `check-bugfix.sh`, Snapshot

  Umfang: M

- [x] **Task 4: Draft-PR genau einmal veröffentlichen**

  Das PR-Skript aus `superpowers/prompts/open-pr.md` in `finish.md` übernehmen und `confirm` ergänzen. `check-bugfix.sh` führt das Skript aus dem Prompt mit einem temporären Git-Repository und ersetzten HTTP-Aufrufen aus.

  Akzeptanzkriterien:
  - Der PR ist ein Entwurf, folgt der Vorlage des Zielrepositorys und enthält `Refs #N`. Ein zweiter Aufruf aktualisiert ihn, statt einen neuen anzulegen.
  - API-Fehler, Netzwerkfehler, fehlendes Token bei GitHub-Origin und fehlende Ergebnisdatei lassen `confirm` mit einem Wert ungleich 0 enden. Ohne GitHub-Origin steht `skipped` in der Ergebnisdatei, und der Lauf endet erfolgreich mit lokalem Fix.
  - `workflow.toml` setzt `[run.pull_request] enabled = false` und gewährt nur `issues = "read"`, `pull_requests = "write"` und `contents = "read"`.

  Prüfung: Standardprüfung. Die Testfälle decken Erstellung, Wiederholung, API-Fehler, Netzwerkfehler, fehlendes Token, fehlende Ergebnisdatei und fehlenden GitHub-Origin ab. Kein Test ruft GitHub auf.

  Abhängigkeiten: Task 3

  Dateien: `workflow.fabro`, `workflow.toml`, `prompts/finish.md`, `check-bugfix.sh`, Snapshot

  Umfang: M

### Checkpoint 2

- [x] Die Standardprüfung ist grün.
- [x] `bash .fabro/workflows/check-triage-routing.sh .fabro/workflows/agent-skills` endet mit 0.
- [x] `superpowers`, `agent-skills` und die Engine sind unverändert.

## Phase 3: Nachweis im Lauf

- [ ] **Task 5: Drei Probeläufe in einem isolierten Projekt**

  Ein temporäres Git-Projekt ohne GitHub-Origin anlegen. Dafür einen eigenen Fabro-Server mit getrenntem `--storage-dir` und eigenem Socket starten und nur diesen am Ende wieder beenden.

  Akzeptanzkriterien:
  - Reproduzierbarer Defekt: Der Regressionstest scheitert vor dem Fix und besteht danach. Der Lauf endet erfolgreich mit Bericht und ohne PR.
  - Unklare Meldung: Der Lauf endet vor `fix` als fehlgeschlagen und nennt den Klärungsbedarf. Der Produktcode bleibt unverändert.
  - Nicht behebbare fehlschlagende Prüfung: Der Lauf endet als fehlgeschlagen, `finish` startet nicht.

  Prüfung: Laufverlauf mit `fabro events`, Diff und Bericht je Lauf gegen die Kriterien 2 bis 5 der Spec abgleichen. Befehle und Ergebnisse in die Stufenantwort schreiben. Nicht ausführbare Läufe bleiben offen und werden mit Grund genannt. Findet ein Lauf einen Fehler im Paket, zuerst eine Regel in `check-bugfix.sh` ergänzen und dann korrigieren.

  **Offen (Stand Build):** Die Probeläufe mit echten Agenten liefen nicht. Ein isolierter Server hat keine Anmeldung für das Agenten-Abo (`debug`: `Authentication required`), und Zugangsdaten wurden nicht in den Testserver übertragen. Ersatzweise belegt, mit echter Engine und einem Skript statt Agent: Erfolg endet mit `skipped` ohne PR; unklare Meldung und fehlendes Label enden vor `fix` bei `stop`; dauerhaft scheiternde Prüfung endet nach zwei Reparaturen bei `stop` ohne `finish`; `Blocked` endet bei `stop`; fehlendes PR-Ergebnis scheitert an `confirm`. Nicht belegt: das Verhalten der Prompts mit einem echten Agenten (Diagnose, Regressionstest rot/grün, Bericht).

  Abhängigkeiten: Task 4

  Dateien: im Normalfall keine

  Umfang: S

### Checkpoint 3: Fertig

- [ ] Alle sechs Akzeptanzkriterien der Spec sind belegt oder ausdrücklich als offen gemeldet.
- [ ] Alle Befehle aus dem Abschnitt „Commands“ der Spec sind erfolgreich.
- [ ] `git status` zeigt keine ungewollten Dateien.
