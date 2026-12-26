Source spec: SPEC.md
Source issue: #41 Bug Workflow

# Umsetzungsplan: Kurzer Bug-Workflow

## Überblick

Neues Workflow-Paket `.fabro/workflows/bug/`: Diagnose mit fehlschlagendem Test, Korrektur, Prüfung, eine Freigabe, Draft-PR. Kein Rust- oder UI-Code. Angepasst wird außerhalb des Pakets nur der Snapshot in `fabro-dot`, der alle eingecheckten Workflows auflistet. Der Plan setzt die Standardantworten aus `tasks/questions.md` voraus.

## Ablauf und Abhängigkeiten

```
start -> setup -> diagnose -> red_check -> fix -> verify -> check -> publish_gate -> open_pr -> exit
                     |                      |       |                     |
                     +------- Stop ---------+-------+--> stopped          +-- ohne PR --> exit
```

- **Agentenschritte (4):** `diagnose`, `fix`, `verify`, `open_pr`
- **Skripte:** `setup`, `red_check`, `check`, `stopped`
- **Reihenfolge:** Aufgabe 1 → 2 → 3 → 4 → 5. Alle ändern denselben Graphen oder bauen darauf auf, daher keine Parallelarbeit.

## Entscheidungen

1. **Keine Schleife von `verify` zu `fix`.** `fix` arbeitet innerhalb seines Schritts bis zum grünen Test. Ist die Prüfung danach rot, endet der Lauf mit Bericht. So bleibt es bei höchstens vier Agentenschritten.
2. **Skripte sichern den Nachweis.** `diagnose` legt den Testbefehl in `.superpowers/run/regression.sh` ab und nennt den Commit des Tests. `red_check` verlangt, dass der Befehl vor dem Fix scheitert. `check` verlangt danach Erfolg, `Verdict: Pass`, denselben Code wie bei der Prüfung und einen sauberen Arbeitsbaum. Ob der Test aus dem richtigen Grund scheitert und unverändert blieb, beurteilen `diagnose` und `verify`, weil Rust-Tests oft in derselben Datei wie der Produktivcode stehen.
3. **Im Zweifel stoppen.** Fehlt ein gültiges Label, führt die Kante mit `weight=10` zu `stopped`. Dieser Knoten zeigt den Bericht und beendet den Lauf als fehlgeschlagen. Eine Ablehnung am Gate ist dagegen ein reguläres Ende.
4. **`--auto-approve` darf nichts veröffentlichen.** Fabro wählt damit die erste Option. Deshalb steht „ohne PR beenden“ an erster Stelle.
5. **PR-Skript auf Basis von `agent-skills/prompts/open-pr.md`.** Es deckt auch lokale Läufe mit GitHub-Origin ab, deren Branch Fabro nicht pusht. Neu sind die Suche nach einem offenen PR vor dem Anlegen, ein fehlgeschlagener Lauf bei PR-Fehlern und eine per `GITHUB_API_URL` umstellbare API-Adresse für Tests. „Lokales Ziel“ heißt hier: kein GitHub-Origin.
6. **Übergaben in `.superpowers/run/`.** Das Verzeichnis ist von Git ausgeschlossen und wird vom Setup geleert. `tasks/` bleibt unberührt, passend zu ADR 0001.

## Aufgaben

Kriterien und Prüfschritte stehen in `tasks/todo.md`.

- **Phase 1, Nachweis und Fix:** Aufgabe 1 (Diagnose mit Abbruch), Aufgabe 2 (Fix und Prüfung), Checkpoint A
- **Phase 2, Abschluss:** Aufgabe 3 (Freigabe und Draft-PR), Aufgabe 4 (README), Aufgabe 5 (Abnahme), Checkpoint B

## Risiken

| Risiko | Auswirkung | Gegenmaßnahme |
|---|---|---|
| Der neue Graph ändert den `fabro-dot`-Snapshot, CI wird rot | Hoch | Snapshot in jeder Aufgabe mitführen, die den Graphen ändert |
| Agent meldet Erfolg ohne Beleg | Hoch | `red_check` und `check` führen den Test selbst aus |
| Testläufe berühren das echte Repository oder GitHub | Hoch | Wegwerf-Repository, lokaler API-Ersatz, kein echter PR |
| ACP-Anmeldung fehlt in der Build-Umgebung | Mittel | Skripte einzeln prüfen, den offenen Lauf als „nicht geprüft“ melden |
| `cargo insta` ist auf diesem Host nicht installiert | Niedrig | `.snap.new` lesen, dann mit `INSTA_UPDATE=always` übernehmen |

## Offene Fragen

Q1 bis Q6 stehen in `tasks/questions.md`. Andere Antworten wirken so:

- **Q1 B/C:** anderer Einstieg, der Plan muss neu geschrieben werden.
- **Q2 B/C, Q3 B/C:** betrifft Aufgabe 3, Q3 C zusätzlich Aufgabe 1.
- **Q4 B, Q5 B:** betrifft Setup und Diagnose in Aufgabe 1.
- **Q6 B:** betrifft `red_check` und `check` in den Aufgaben 1 und 2.
