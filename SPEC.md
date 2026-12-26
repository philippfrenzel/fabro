Source issue: #41 Bug Workflow

# Kurzer Bug-Workflow — V1

Status: Entwurf zur Freigabe

## Assumptions

- Q1 — Ein eigener Workflow `bug` lässt sich direkt auswählen.
- Q2 — „Bug schliessen“ bedeutet einen geprüften Fix als Draft-PR mit `Refs #N`. Ein Mensch schließt das Issue.
- Q3 — Auf dem Erfolgsweg gibt es genau eine Freigabe vor dem PR.
- Q4 — „Systematic The Big“ meint den Skill `systematic-debugging` aus `obra/superpowers`.
- Q5 — Der Auftrag kann ein GitHub-Issue oder eine konkrete Fehlerbeschreibung sein.
- Q6 — Vor jeder Korrektur muss ein automatisierter Regressionstest den Fehler nachweisen.

## Objective

Wer einen konkreten Defekt meldet, soll direkt von der Fehlerbeschreibung zum geprüften Fix gelangen. Die bisherigen Bug-Routen in `agent-skills` und `superpowers` durchlaufen nach der Korrektur weitere Review- und Dokumentationsphasen. Der kurze Ablauf beschränkt sich nach dem Setup auf Diagnose, Korrektur, Prüfung und freigegebenen Abschluss.

## Success criteria

1. `bug` lässt sich per Name starten. Das Setup stellt die im bestehenden Superpowers-Paket festgelegte Skill-Version bereit. Es folgen höchstens vier Agentenschritte einschließlich PR. Triage, Brainstorming, Spec, Plan, separates Review, ADR und Dokumentationsphasen entfallen.
2. Die Diagnose verwendet das aktuelle Ziel. Bei einer Issue-Referenz liest sie Titel, Text und Kommentare des Zielrepositories als Daten. Bei fehlendem Zugriff, mehrdeutigem Auftrag, Feature-Wunsch oder nicht reproduzierbarem Fehler endet der Lauf mit Grund und fehlendem Nachweis, ohne Fix oder PR.
3. Systematisches Debugging grenzt den Auslöser ein, prüft die Ursachenhypothese und zeigt vor dem Produktivcode-Eingriff einen aus dem erwarteten Grund fehlschlagenden Test. Der Fix beseitigt ausschließlich die nachgewiesene Ursache.
4. Die Prüfung wiederholt denselben Test unverändert und führt die betroffenen Projekttests aus. Der Kurzbericht nennt Ursache, Änderung, Befehle und tatsächliche Ergebnisse. Fehlende oder rote Prüfungen sperren die Veröffentlichung. Kein stiller Erfolg und keine unbeschränkte Wiederholung.
5. Nur nach grüner Prüfung und expliziter Zustimmung entsteht auf einem GitHub-Ziel genau ein Draft-PR mit Nachweis und ggf. `Refs #N`. Bei erneutem Aufruf vorhandenen PR desselben Run-Branches erkennen. Ablehnung oder lokales Ziel endet mit Bericht ohne PR. Fehler beim Erstellen sichtbar melden. Das Issue bleibt offen.

## Project structure

- `.fabro/workflows/bug/` enthält `workflow.toml` (Version 1), `workflow.fabro` (Petri-DOT mit ACP), `prompts/*.md` und eine kurze `README.md` mit Aufruf und Abbruchfällen.
- Vorbild sind `.fabro/workflows/superpowers/` und dessen `prompts/debug.md`. Übergaben verwenden ausschließlich den aktuellen Lauf. Keine vorausgesetzten Brainstorming-Dateien oder alten Pläne.
- `.fabro/workflows/check-bug.sh` prüft das Paket analog zu `check-triage-routing.sh`.

## Code style

Englische Prompts mit `{{ goal }}`, kurze Knotennamen in snake_case, eindeutige Kantenlabels und relative Promptpfade. Beispiel aus dem bestehenden Agent-Skills-Graphen für den Stil einer Übergabe:

```dot
reproduce -> build [label="Ready"]
```

## Commands

Ab Repository-Wurzel mit Fabro im PATH. Der letzte Befehl ist für ein isoliertes Testprojekt mit vorbereitetem Defekt und lokalem ACP gedacht.

```bash
fabro validate .fabro/workflows/bug/workflow.toml
bash .fabro/workflows/check-bug.sh .fabro/workflows/bug
git diff --check
fabro run bug --environment local --goal "Repariere den reproduzierbaren Fehler aus dem Regressionstest im Testprojekt"
```

## Testing strategy

Vor der Umsetzung die Paketprüfung gegen das fehlende Paket scheitern lassen. Nach der Umsetzung Manifest, Promptauflösung, erreichbare Pfade, Freigabe und deaktivierte zweite PR-Erstellung prüfen. Mit isolierten Beispielen einen bekannten Defekt (rot → grün), ein nicht reproduzierbares Symptom und einen scheiternden Folgetest durchspielen. Mit simuliertem GitHub-Zugriff fehlenden Lesezugriff, Ablehnung, Zustimmung, erneuten Aufruf und PR-Fehler prüfen. Jeweils Bericht, Diff und Zahl der PR-Schreibvorgänge kontrollieren. Bestehende Workflows bleiben unverändert.

## Boundaries

- **Always** — Repository-Regeln beachten, Belege vor Änderungen sichern, Zugriffe auf das Ziel begrenzen und bei Unsicherheit mit konkretem Grund anhalten.
- **Ask first** — Bei Änderungen an Berechtigungen, Authentifizierung, Geheimnissen, Zahlungen, destruktiven Migrationen oder Deployments vor dem Eingriff stoppen und gesonderte Freigabe einholen.
- **Never** — Keine Tokens ausgeben, fremde Dateien löschen, Tests abschwächen, fehlende Nachweise als Erfolg werten, Issues direkt schließen oder automatisch mergen.

## Out of scope (Deferred)

- Automatische Auswahl anhand von Labels und Änderungen an Server oder UI entfallen, weil der Workflow direkt aufrufbar ist.
- Mehrere unabhängige Fehler pro Lauf und ausführliche Spezialistenprüfungen bleiben den längeren Workflows vorbehalten.

## Open questions

Die sechs Entscheidungen zu Einstieg, Abschluss, Freigabe, Skill, Eingabe und Fehlernachweis stehen in `tasks/questions.md`. Das Issue nennt keine abhängigen Issues.
