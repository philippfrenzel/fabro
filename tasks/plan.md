Source spec: SPEC.md
Source issue: #41 Bug Workflow

# Umsetzungsplan: Kurzer Bugfix-Workflow

## Überblick

Ein neues Paket `.fabro/workflows/bugfix/` führt eine Fehlermeldung ohne reguläres Gate von der Diagnose über Fix und Prüfung zum Bericht und, bei GitHub-Ziel, zum Draft-PR. Jeder Task verlängert den lauffähigen Weg um einen Schritt. Graph, Prompt, Vertragstest und Snapshot ändern sich dabei gemeinsam.

Der Plan setzt die Vorgaben von Q1 bis Q3 voraus (jeweils A). Abweichende Antworten wirken so:

- Q1 = B oder C ersetzt das neue Paket durch eine Änderung an `superpowers` oder `agent-skills`. Spec und Plan müssen dann neu geschrieben werden.
- Q2 = B ändert in Task 4 `Refs` zu `Closes`. Bei Q2 = C entfällt Task 4.
- Q3 = B oder C ergänzt ein Gate in Task 2 oder Task 3.

## Zielgraph

```text
start -> setup -> debug --Ready--> fix -> verify --Pass--> finish -> confirm -> exit
                    |               ^        |
                    |               +--Fail--+  (höchstens zwei Reparaturen)
                    +--Unclear--> stop <--Blocked--+
```

`stop` gibt den Klärungsbedarf aus und endet mit Exit-Code 1. Der Lauf gilt damit als fehlgeschlagen.

## Entscheidungen

1. **Fehler stoppen den Lauf.** Der Graph setzt `on_failure="exit"`. So folgt nach einem abgestürzten Schritt nie die nächste Stufe.
2. **Fehlende Labels führen zu `stop`.** `Unclear` und `Blocked` tragen `weight=10`. In `superpowers` führt dieser Rückfall teils weiter, hier darf er nie zu Fix oder PR führen.
3. **`stop` und `confirm` sind Skriptknoten.** Ihr Ergebnis hängt am Exit-Code und nicht an der Aussage eines Agenten.
4. **PR-Fehler lassen den Lauf scheitern.** Der Prompt `superpowers/prompts/open-pr.md` meldet einen Fehler nur im Text, danach läuft der Workflow weiter. `finish` übernimmt dessen Skript, schreibt das Ergebnis aber nach `.bugfix/run/pr-result`. `confirm` lässt nur `created`, `updated` oder `skipped` durch.
5. **Nur `finish` erstellt den PR.** `.fabro/project.toml` aktiviert Fabros eigene PR-Erstellung. `bugfix/workflow.toml` muss sie deshalb mit `enabled = false` abschalten, sonst entstehen zwei Wege.
6. **Arbeitsdateien bleiben unversioniert.** Sie liegen in `.bugfix/run/`. `setup` leert das Verzeichnis und trägt `.bugfix/` in den lokalen Git-Exclude ein.
7. **Gleicher Skill-Pin wie `superpowers`.** Beide nutzen `~/.superpowers-skills`. Verschiedene Pins würden sich dort gegenseitig überschreiben, deshalb prüft der Vertragstest auf Gleichheit.
8. **Riskante Fixes enden bei `stop`.** Das betrifft Authentifizierung, Berechtigungen, Secrets, Zahlungen, destruktive Datenänderungen und Deployments. Ein neuer Lauf darf sie umsetzen, wenn der Auftrag die Freigabe ausdrücklich enthält.

## Abhängigkeiten

```text
Task 1 Diagnose -> Task 2 Fix und Prüfung -> Task 3 Bericht -> Task 4 Draft-PR -> Task 5 Probeläufe
```

Alle Tasks ändern dieselben Dateien und laufen deshalb nacheinander. Aufgaben, Akzeptanzkriterien und Checkpoints stehen in `tasks/todo.md`.

## Befunde aus dem Repository

- Der Test `checked_in_workflows_keep_their_shape_and_references` in `lib/components/fabro-dot/src/tests.rs` erfasst jeden eingecheckten Workflow. Ohne aktualisierten Snapshot schlägt er fehl. Die Spec nennt ihn nicht.
- `fabro` und `cargo` fehlen hier im `PATH`. Sie liegen in `~/.fabro/bin` und `~/.cargo/bin`.
- `fabro validate` meldet für `superpowers` und `agent-skills` `Validation: OK`, `check-triage-routing.sh` endet mit 0. Die Warnungen zu `run.integrations` und `run.pull_request` treten auch dort auf.
- Ein kleiner Probegraph mit `on_failure="exit"`, einem Stopp-Skript und dem Rückfall über `weight=10` validiert. Ausgeführt wurde er nicht, das Laufverhalten prüft Task 5.

## Risiken

| Risiko | Auswirkung | Umgang |
|---|---|---|
| Ein Agent meldet `Ready` oder `Pass` ohne Beleg. | Hoch | Die Prompts verlangen Befehl und Ergebnis. `verify` führt den Nachweis selbst neu aus. Task 5 prüft das im Lauf. |
| Fabro pusht den Run-Branch nach jedem Checkpoint, also vor der Prüfung. | Mittel | Das ist Verhalten der Engine und bleibt unverändert. Gesperrt wird der PR. |
| Ein lokaler Lauf hat einen GitHub-Origin, aber keinen gepushten Branch. | Mittel | Ein GitHub-Origin gilt als GitHub-Ziel. Der Lauf meldet den PR-Fehler, der Fix bleibt lokal erhalten. |
| Die Probeläufe brauchen Agenten-Abos und einen eigenen Server. | Mittel | Task 5 nutzt ein getrenntes Storage-Verzeichnis. Was nicht läuft, wird als offen gemeldet. |

## Nicht enthalten

Bestehende Workflows, Engine, Workflow-Auswahl und Slack bleiben unverändert. Unter `docs/public/` ändert sich nichts, weil dort auch die vorhandenen Repository-Workflows nicht beschrieben sind.

## Offene Fragen

Q1 bis Q3 stehen in `tasks/questions.md`. Weitere Fragen hat die Planung nicht ergeben.
