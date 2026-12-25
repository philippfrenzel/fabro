Source spec: SPEC.md
Source issue: #38 Add mandatory pre-workflow cleanup for stale plans and TODO artifacts

# Umsetzungsplan: Verbindliches Cleanup vor jedem Workflow

Aufgaben mit Akzeptanzkriterien und Prüfschritten: `tasks/todo.md`.

## Überblick

Jeder Arbeitsbereich eines Laufs bekommt vor dem ersten Arbeitsknoten eine Freigabeentscheidung. Fabro registriert dafür die temporären Ausgaben jedes Laufs mit Inhaltsfingerabdruck. Der nächste Lauf im selben Projekt blendet genau die Dateien aus, die nachweislich unveränderte Ausgaben eines beendeten Laufs sind. Alles Unklare bleibt liegen und blockiert den Start. Jede Entscheidung steht als Record in der Laufhistorie.

## Befunde aus dem Code, die den Plan bestimmen

1. **Ein Einstiegspunkt reicht nicht.** Die Spec nennt `scope_acquired`. Für GitHub-Ziele stimmt das, denn Fabro checkt dort selbst aus. Lokale Ordner klont Petri aber erst im `start`-Knoten (`attractor/steps/src/checkout.rs`), also nach `scope_acquired`. Dort wäre der Arbeitsbereich noch leer und das Cleanup sähe nichts.
2. **Uncommittete Änderungen lokaler Ordner erreichen den Lauf nie.** Petri klont `HEAD`. Der Dirty-Check aus Q2 muss deshalb den Quellordner lesen, nicht die Arbeitskopie.
3. **Einfaches `skip-worktree` ist unsicher.** Es isoliert ohne Löschdiff, aber ein neu geschriebenes `tasks/plan.md` wird von `git add` und `git status` still übergangen. Der Plan des neuen Laufs ginge verloren. Mit `core.sparseCheckout=true` und Muster `/*` wird die neue Datei normal erfasst (geprüft mit Git 2.43 in einem Wegwerf-Repo). Dafür holen `git reset --hard` und `git checkout -B` die alte Datei zurück, also muss Fabro die Isolation danach erneuern.
4. **Ein blockierter Lauf würde heute trotzdem committen.** `scope_acquired` trägt die Umgebung vor der Prüfung ein, und auch fehlgeschlagene Knoten werden committet und gepusht. Das widerspricht der Vorgabe „keine zusätzlichen Commits oder Pushes“.
5. **Ein Worker kann fremde Läufe nicht lesen.** Seine Endpunkte sind auf die eigene Run-ID beschränkt. Der Herkunftsabgleich braucht eine serverseitige Abfrage.
6. **Petri lehnt unbekannte `[run.*]`-Abschnitte ab.** Schlüssel innerhalb von `[run.artifacts]` prüft es nicht. Die Deklaration gehört deshalb dorthin.

## Architekturentscheidungen

- **Neues Modul `fabro-petri/src/cleanup/`.** `hooks.rs` hat schon 2297 Zeilen und bekommt nur die Aufrufe.
- **Eine Prüfung, zwei Aufrufstellen.** `scope_acquired` nach Restore und Checkout; bei lokalen Ordnern `prepare_result` des Wurzel-`start`, vor dessen Checkpoint. In diesem Fall steht der Cleanup-Record nach `start`, aber vor dem ersten Arbeitsknoten.
- **Blockade beendet den Lauf** mit Fehlerklasse `cleanup_blocked`, auf demselben Weg wie `checkpoint_failed`: keine Route, kein Commit, kein Push.
- **Zwei neue Platform-Records.** `planning.output` hält eine registrierte Ausgabe fest, `workspace.cleanup` die Entscheidung pro Arbeitsbereich. Inhalte liegen im vorhandenen Artefaktspeicher.
- **Herkunft heißt gleicher Pfad, gleicher SHA-256, gleiches Projekt, beendeter Lauf.** Das Projekt bestimmt der Server aus der Spec des anfragenden Laufs: GitHub-Slug oder kanonischer Ordnerpfad. Läufe ohne Ziel haben kein Projekt.
- **Nur exakte Pfade, keine Globs.** Bekannte Pfade: `tasks/{plan,todo,questions,answers,triage,verify,review,fix-rounds,adr,docs,pr-body}.md` sowie `tasks/ship/security-auditor.md` und `tasks/ship/test-engineer.md`. Andere Dateien unter `tasks/` bleiben unberührt.
- **Isolation wird vor jedem Knoten erneuert.** Liegt am Pfad wieder exakt der alte Inhalt, wird er erneut ausgeblendet. Anderer Inhalt gilt als Ausgabe des laufenden Laufs.
- **Läufe, die vor dem Update begonnen haben,** behalten beim Resume ihren Stand. Vorhandene Checkpoints ohne Cleanup-Record beweisen den früheren Beginn, weil blockierte Läufe nie Checkpoints haben.

## Mit der Planfreigabe genehmigt

Die Spec verlangt Rückfrage bei neuen öffentlichen Verträgen. Die Freigabe umfasst:

1. die Record-Arten `planning.output` und `workspace.cleanup` im öffentlichen Laufstream,
2. den Worker-Endpunkt `POST /api/v1/runs/{id}/petri/planning-provenance`,
3. den Konfigurationsschlüssel `[run.artifacts] temporary = ["pfad/datei.md"]`,
4. geänderte Git-Konfiguration (`core.sparseCheckout`) in der Arbeitskopie des Laufs, nie im Ordner des Nutzers.

Keine Datenbankmigration und keine neue Abhängigkeit.

## Abhängigkeiten

```text
2 Record ── 3 Prüfung (Git) ─┬─ 3b lokale Ordner ──────────┐
                             └─ 4 Registrieren ─ 5 Abfrage ┼─ 6 Ausblenden ─ 7 Fortsetzung ─ 9 Härtung
1 Isolation ─────────────────────────────────────────────── ┘                                 │
                                4 ─ 8 Deklaration ────────────────────────────────────────────┤
                                                                 10 agent-skills ─ 11 Doku ─ 12 Abnahme
```

Nach Aufgabe 3 sind 3b und 4 fachlich unabhängig, ändern aber beide `hooks.rs` und laufen deshalb nacheinander.

## Aufgabenliste

- Phase 1, Grundlage: 1 Isolation, 2 Cleanup-Record, 3 Prüfung für Git- und leere Ziele, 3b lokale Ordner
- Phase 2, Herkunft: 4 Ausgaben registrieren, 5 Herkunft abfragen, 6 veraltete Ausgaben ausblenden
- Phase 3, Lebenszyklus: 7 Resume, Fork und Retry, 8 eigene Deklarationen, 9 Härtung
- Phase 4, Auslieferung: 10 agent-skills, 11 Dokumentation, 12 Gesamtabnahme

## Auswirkungen der offenen Fragen

| Frage | Plan folgt | Andere Antwort ändert |
|---|---|---|
| Q1 | A, Manifest im Run-Speicher | B: Aufgabe 4 registriert nur deklarierte Pfade, Aufgabe 8 rückt vor Aufgabe 4 |
| Q2 | A, schmutziger Baum blockiert | B: Aufgabe 3b weist unabhängige Änderungen nur im Bericht aus |
| Q3 | A, Retry startet frisch | B: Aufgabe 7 übernimmt zusätzlich eine Kopie der Planung des Ursprungslaufs |

## Risiken

| Risiko | Folge | Umgang |
|---|---|---|
| Repositories mit bereits committeten `tasks/*.md` haben keinen Herkunftsnachweis | Der erste Lauf nach dem Update blockiert, bis jemand die Dateien zuordnet oder entfernt. Das trifft auch dieses Repository, falls die Dateien dieses Laufs nach `main` gelangen. | Klare Meldung mit Pfaden, Anleitung in Aufgabe 11, Hinweis im Pull Request |
| Ein Agent führt innerhalb eines Knotens `git checkout` oder `git reset` aus | Die alte Datei ist bis zum nächsten Knoten wieder sichtbar | Erneuerung vor jedem Knoten, Restrisiko dokumentieren |
| Das Projekt nutzt selbst Sparse Checkout | Die Isolation würde dessen Einstellung überschreiben | Nicht überschreiben, sondern blockieren |
| Der Ursprungslauf wurde gelöscht oder die Datei ist größer als 10 MB | Der Nachweis fehlt, der nächste Lauf blockiert | Grund im Bericht nennen, dokumentieren |
| `[[run.hooks]]` laufen bei Sandbox-Bereitschaft vor dem Cleanup | Ein Hook kann alte Dateien lesen | Dokumentieren; Hooks sind keine Workflow-Knoten |

## Voraussetzungen der Umgebung

Hier fehlen `cargo-nextest` und das Toolchain `nightly-2026-04-14`. `cargo` liegt unter `~/.cargo/bin`, `bun` unter `~/.bun/bin`; beide sind nicht im `PATH`. Vor Aufgabe 1 beide Werkzeuge installieren. Gelingt das nicht, Tests mit `cargo test -p <crate>` ausführen und Format und Clippy als nicht geprüft melden.

`.fabro/workflows/check-triage-routing.sh` schlägt schon heute fehl (`plan runs on codex-acp`, `code_reviewer runs on agy acp`). Beide Regeln sind durch frühere Commits überholt. Aufgabe 10 korrigiert sie.
