# Aufgaben: Verbindliches Cleanup (#38)

Plan und Entscheidungen: `tasks/plan.md`. Reihenfolge wie aufgeführt. Tests zuerst schreiben. `cargo nextest run` darf durch `cargo test` ersetzt werden, wenn nextest fehlt.

## Phase 1: Grundlage

- [x] **Aufgabe 1: Versionierte Datei ohne Löschdiff ausblenden** (M, abhängig von: keine)
  - Akzeptanz:
    - [x] Nach dem Ausblenden fehlt die Datei im Arbeitsbaum, `git status` ist leer, und ein Checkpoint-Commit enthält sie unverändert.
    - [x] Eine neue Datei am selben Pfad wird von `git add <pfad>` und vom Checkpoint erfasst.
    - [x] Nach `reset --hard` und `checkout -B` stellt ein erneuter Aufruf die Isolation her. Nutzt das Projekt schon Sparse Checkout, liefert die Funktion einen Fehler und ändert nichts.
  - Prüfung: `cargo nextest run -p fabro-petri -- cleanup::isolation` auf Host und über die Sandbox-Umgebung
  - Dateien: `lib/components/fabro-petri/src/cleanup/{mod,isolation}.rs`, `src/lib.rs`, `src/checkpoint.rs`
  - Rückfall: Hält der Ansatz nicht, blockieren versionierte Altdateien immer (Spec, Verhalten 4). Dann weiter mit Aufgabe 2 und das Ergebnis melden.

- [x] **Aufgabe 2: Cleanup-Ergebnis in der Laufhistorie zeigen** (M, abhängig von: keine)
  - Akzeptanz:
    - [x] `workspace.cleanup` speichert Arbeitsbereich, Ergebnis, Zählwerte und Einträge (Pfad, Kategorie entfernt/erhalten/unklar, Ursprungslauf, Grund als Enum) und übersteht einen JSON-Roundtrip.
    - [x] `fabro events --pretty` zeigt „Cleanup“ mit Ergebnis und Zählwerten, bei Blockade auch Pfade und nächsten Schritt. Die Web-Ereignisliste zeigt den Record.
  - Prüfung: `cargo nextest run -p fabro-store -p fabro-cli -- cleanup`; `cd apps/fabro-web && bun run test && bun run typecheck`
  - Dateien: `lib/components/fabro-store/src/platform_records.rs`, `lib/components/fabro-petri/src/projection/platform.rs`, `lib/apps/fabro-cli/src/commands/run/petri_stream.rs`, `apps/fabro-web/app/lib/petri-stream.test.ts`, `docs/public/api-reference/fabro-api.yaml`

- [x] **Aufgabe 3: Git- und leere Ziele vor dem ersten Knoten prüfen** (M, abhängig von: 2)
  - Akzeptanz:
    - [x] Ein eigener Graph ohne Cleanup-Knoten zeigt den Record vor dem ersten Knoten, auch bei leerem Ziel und leerem Inventar.
    - [x] Ein bekannter Pfad ohne Herkunft blockiert mit `cleanup_blocked`: Marker des ersten Knotens fehlt, Datei bytegleich, kein Commit, kein Push, auch bei Fehlerkanten im Graphen.
    - [x] Lässt sich der Record nicht speichern, startet kein Knoten.
  - Prüfung: `cargo nextest run -p fabro-petri --test cleanup`; danach `--test hooks` und `--test resume`
  - Dateien: `lib/components/fabro-petri/src/cleanup/{mod,inventory}.rs`, `src/hooks.rs`, `tests/cleanup.rs`

- [x] **Aufgabe 3b: Lokale Ordner nach dem Petri-Klon prüfen** (S, abhängig von: 3)
  - Akzeptanz:
    - [x] Bei einem Folder-Ziel läuft die Prüfung nach dem Klon und vor dem Checkpoint von `start`. Ein Altplan im Repository blockiert vor dem ersten Arbeitsknoten.
    - [x] Uncommittete Änderungen im Quellordner blockieren einen frischen Lauf (Q2). Die Prüfung liest den Ordner live und verändert dort nichts, auch nicht den Git-Index.
    - [x] Ein Ordner ohne Git startet wie bisher mit leerem Arbeitsbereich.
  - Prüfung: `cargo nextest run -p fabro-petri --test cleanup -- folder`
  - Dateien: `lib/components/fabro-petri/src/hooks.rs`, `src/cleanup/mod.rs`, `lib/apps/fabro-cli/src/commands/run/petri_worker.rs`, `lib/apps/fabro-server/src/server/petri_runs.rs`, `tests/cleanup.rs`

### Checkpoint 1
- [ ] `cargo build --workspace` und alle Tests von `fabro-petri` und `fabro-store` sind grün.
- [ ] Kein Zielart-Pfad (Git, leer, Ordner, Dry Run) erreicht einen Arbeitsknoten ohne Cleanup-Record.

## Phase 2: Herkunft

- [x] **Aufgabe 4: Temporäre Ausgaben beim Erzeugen registrieren** (M, abhängig von: 3)
  - Akzeptanz:
    - [x] Schreibt ein Knoten einen bekannten Pfad, liegt der Inhalt im Artefaktspeicher und danach ein `planning.output`-Record mit Pfad, SHA-256, Zweck, Knotenposition und optionaler Issue-Nummer vor. Jede neue Version bekommt einen Record, unveränderte nicht.
    - [x] Eine Datei, die beim Start schon mit diesem Inhalt vorhanden war, wird nie registriert.
    - [x] Schlägt die Registrierung fehl, läuft der Knoten weiter, das Problem steht am Übergang, und es entsteht kein Herkunftsnachweis.
  - Prüfung: `cargo nextest run -p fabro-petri --test cleanup -- register`
  - Dateien: `lib/components/fabro-petri/src/cleanup/register.rs`, `src/hooks.rs`, `lib/components/fabro-store/src/platform_records.rs`, `src/projection/platform.rs`, `tests/cleanup.rs`

- [ ] **Aufgabe 5: Herkunft projektweit abfragen** (M, abhängig von: 4)
  - Akzeptanz:
    - [ ] Der Endpunkt nimmt Pfade mit Fingerabdruck an und liefert Ursprungslauf, Status und Issue nur für Läufe desselben Projekts. Das Projekt leitet er aus der gespeicherten Spec des Aufrufers ab.
    - [ ] Fremde Worker-Tokens und Nutzer-Tokens werden abgelehnt. Treffer aus anderen Projekten und von Läufen ohne Ziel erscheinen nie.
    - [ ] Worker und In-Process-Pfad nutzen dieselbe Schnittstelle; für Tests gibt es einen Speicher-Double unter `test_support`.
  - Prüfung: `cargo build -p fabro-api`; `cargo nextest run -p fabro-server` (mit Konformitätstest); `cd lib/packages/fabro-api-client && bun run generate`
  - Dateien: `docs/public/api-reference/fabro-api.yaml`, `lib/apps/fabro-server/src/server/handler/petri.rs`, `lib/components/fabro-store/src/platform_records.rs`, `lib/components/fabro-petri/src/cleanup/provenance.rs`, `lib/apps/fabro-server/tests/it/api/petri_store.rs`, dazu generierter Client

- [ ] **Aufgabe 6: Veraltete Ausgaben ausblenden** (M, abhängig von: 1, 3b, 5)
  - Akzeptanz:
    - [ ] Lauf B sieht unveränderte Ausgaben des beendeten Laufs A nicht mehr im Arbeitsbaum. A's Versionen bleiben abrufbar, B's Diff enthält keine Löschung. Status `failed` und `dead` sind ebenso abgedeckt wie `succeeded`.
    - [ ] Geänderter Inhalt, laufender oder pausierter Ursprungslauf und widersprüchliche Treffer blockieren. Erst wird das ganze Inventar geprüft, dann geändert: Bei einem unklaren Eintrag wird nichts entfernt.
    - [ ] Vor jeder Änderung ist die gesicherte Version vorhanden und der Fingerabdruck erneut geprüft.
  - Prüfung: `cargo nextest run -p fabro-petri --test cleanup -- stale`
  - Dateien: `lib/components/fabro-petri/src/cleanup/{classify,mod}.rs`, `src/hooks.rs`, `tests/cleanup.rs`

### Checkpoint 2
- [ ] Zwei Läufe nacheinander über echten Server und Worker: A erzeugt Plan und TODO, B startet ohne sie und committet seinen eigenen `tasks/plan.md`.
- [ ] Bytevergleich: ADRs, Specs, Skills, Anweisungen, Code und übrige Dateien unter `tasks/` sind unverändert.

## Phase 3: Lebenszyklus

- [ ] **Aufgabe 7: Resume, Fork, Retry und mehrere Arbeitsbereiche** (M, abhängig von: 6)
  - Akzeptanz:
    - [ ] Resume behält eigenen Plan, Entscheidungen und laufende Änderungen und erneuert nur die Isolation. Ohne gespeicherte Freigabe prüft es neu. Läufe von vor dem Update laufen weiter.
    - [ ] Fork behält die Planung des gewählten Checkpoints. API-Retry mit neuer ID startet frisch (Q3).
    - [ ] Jeder neue Arbeitsbereich eines Kindlaufs wird geprüft, ein geerbter nicht erneut bereinigt. Parallele Zugriffe auf denselben Arbeitsbereich laufen nacheinander. Vor jedem Knoten wird die Isolation erneuert.
  - Prüfung: `cargo nextest run -p fabro-petri --test cleanup --test resume --test hooks`; `cargo nextest run -p fabro-cli -- scenario::petri_fork`
  - Dateien: `lib/components/fabro-petri/src/hooks.rs`, `src/cleanup/mod.rs`, `tests/cleanup.rs`, `lib/apps/fabro-cli/tests/it/scenario/petri_fork.rs`

- [ ] **Aufgabe 8: Eigene temporäre Ausgaben deklarieren** (M, abhängig von: 4)
  - Akzeptanz:
    - [ ] `[run.artifacts] temporary` ergänzt die bekannten Pfade für Registrierung und Prüfung. `fabro validate` nimmt eine `workflow.toml` damit an.
    - [ ] Globs, absolute Pfade, `..` und geschützte Ziele (Specs, ADR-Verzeichnisse, `.fabro/`, `.claude/`, `AGENTS.md`, `CLAUDE.md`) werden mit verständlicher Meldung abgelehnt.
    - [ ] Eine Deklaration ohne Herkunftsnachweis führt nie zum Entfernen.
  - Prüfung: `cargo nextest run -p fabro-config -p fabro-petri`
  - Dateien: `lib/foundation/fabro-config/src/layers/run.rs`, `src/resolve/run.rs`, `src/tests/resolve_run.rs`, `lib/foundation/fabro-types/src/settings/run.rs`, `lib/components/fabro-petri/src/hooks.rs`

- [ ] **Aufgabe 9: Unsichere Pfade, Teilfehler und Geheimnisse** (M, abhängig von: 7, 8)
  - Akzeptanz:
    - [ ] Symlink am Pfad oder in einem Elternordner, Verzeichnis statt Datei und Änderung zwischen Prüfung und Entfernen blockieren. Dateien außerhalb des Arbeitsbereichs bleiben bytegleich.
    - [ ] Fehler beim Lesen, Sichern, Ausblenden oder Speichern lassen gesicherte Versionen bestehen. Nach Behebung gelingt derselbe Vorgang, ein zweiter Durchlauf ändert nichts.
    - [ ] Synthetische Geheimnisse in Inhalt, Pfad und Fehlertext erscheinen weder in Records noch in Logs.
  - Prüfung: `cargo nextest run -p fabro-petri --test cleanup`
  - Dateien: `lib/components/fabro-petri/src/cleanup/{inventory,isolation,mod}.rs`, `tests/cleanup.rs`

### Checkpoint 3
- [ ] Alle sechs Akzeptanzpunkte der Spec sind mindestens einem Test zugeordnet; Lücken stehen hier.

## Phase 4: Auslieferung

- [ ] **Aufgabe 10: agent-skills auf das Cleanup umstellen** (M, abhängig von: 9)
  - Akzeptanz:
    - [ ] `setup` installiert nur noch Skills und löscht nichts unter `tasks/`.
    - [ ] `prompts/docs.md` entfernt keine von Fabro ausgeblendeten Dateien. `prompts/plan.md` behält den Schutz offener Aufgaben.
    - [ ] Das Prüfskript verbietet `rm` auf `tasks/` in `setup`, die zwei überholten Regeln sind korrigiert, und es endet mit 0.
  - Prüfung: `cargo build -p fabro-cli && FABRO="$PWD/target/debug/fabro" bash .fabro/workflows/check-triage-routing.sh .fabro/workflows/agent-skills`
  - Dateien: `.fabro/workflows/agent-skills/workflow.fabro`, `prompts/{docs,plan}.md`, `.fabro/workflows/check-triage-routing.sh`

- [ ] **Aufgabe 11: Verhalten und Behebung dokumentieren** (S, abhängig von: 10)
  - Akzeptanz:
    - [ ] Beschrieben sind Zeitpunkt, Herkunftsregel, bekannte Pfade, `temporary`, Dirty-Check und die Grenzen aus der Risikotabelle.
    - [ ] Eine Anleitung führt von der Blockade zum erneuten Start, auch für Repositories mit alten `tasks/*.md`.
  - Prüfung: Beispiele mit `fabro validate` prüfen, interne Links kontrollieren
  - Dateien: `docs/public/execution/{run-configuration,checkpoints,failures,observability}.mdx`, `docs/internal/events-strategy.md`

- [ ] **Aufgabe 12: Gesamtabnahme über Server und Sandbox** (M, abhängig von: 11)
  - Akzeptanz:
    - [ ] Ein Szenario über echten Server und Worker deckt Lauf A, Lauf B, Blockade, Klärung und erneuten Start ab.
    - [ ] Der Fall A nach B läuft auch in Docker. Ist Docker nicht nutzbar, steht das als offener Punkt im Prüfbericht.
    - [ ] Vollständige Testsuite, Format, Clippy und Build ohne `test-support` sind grün.
  - Prüfung: `cargo nextest run --workspace`; `cargo +nightly-2026-04-14 fmt --check --all`; `cargo +nightly-2026-04-14 clippy --workspace --all-targets -- -D warnings`; `cargo build --workspace`
  - Dateien: `lib/apps/fabro-cli/tests/it/scenario/{mod,petri_cleanup}.rs`, `lib/components/fabro-petri/tests/cleanup.rs`

### Checkpoint 4
- [ ] Alle Akzeptanzpunkte der Spec sind erfüllt und die Änderung ist bereit für Verify.
