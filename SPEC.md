Source issue: #38 Add mandatory pre-workflow cleanup for stale plans and TODO artifacts

# Verbindliches Cleanup vor jedem Workflow — V1

Status: Entwurf zur Freigabe

## Assumptions

- Q1: Fabro verwaltet pro Lauf ein vertrauenswürdiges Verzeichnis erzeugter Artefakte im Run-Speicher. Bekannte Altpfade ohne Herkunftsnachweis erfordern Prüfung.
- Q2: Ein frischer Lauf blockiert bei einem schmutzigen Git-Arbeitsbaum auch dann, wenn die Änderungen augenscheinlich unabhängig sind.
- Q3: Der API-Retry mit neuer Run-ID startet mit leerem Planungskontext. Wiederholungen innerhalb derselben Run-ID behalten ihren Kontext.

## Objective

Wer mehrere Issues mit Fabro bearbeitet, soll bei jedem neuen Lauf ausschließlich vom aktuellen Auftrag und der dafür ausgewählten Spezifikation ausgehen können. Cleanup ist eine verbindliche Vorbedingung der Ausführung. Seine Klassifikation, Isolation und Protokollierung bilden zusammen eine Freigabeentscheidung pro Arbeitsbereich.

## Verhalten

1. **Zeitpunkt.** Nach Bereitstellung des Arbeitsbereichs einschließlich Checkout oder Wiederherstellung und vor dem ersten Zugriff durch Workflow-Knoten führt Fabro Cleanup aus. Das gilt auch für Setup-Skripte, eigene Graphen ohne Setup, lokale Ordner, leere Ziele und entfernte Sandboxes. Ein übersprungener Checkout überspringt Cleanup nicht. Jeder neu erworbene Arbeitsbereich durchläuft die Prüfung. Wiederholte Acquires dürfen laufende Arbeit nicht entwerten.
2. **Herkunft.** Fabro erfasst beim Erzeugen temporärer Pläne, TODOs, Checklisten, Status- und Reviewberichte mindestens Repository, Run-ID, ggf. Issue, relativen Pfad, Zweck und Inhaltsfingerabdruck. Neue Artefakte und ihre gesicherten Versionen gehören in einen laufbezogenen Speicher. Eigene Workflows können temporäre Ausgaben explizit deklarieren. Eine Deklaration allein beweist weder Urheberschaft noch Unverändertheit. Bestehende Dateien beim Start niemals nachträglich als eigene Ausgabe registrieren.
3. **Prüfung vor Änderung.** Inventar aus registrierten Ausgaben, deklarierten Planungseingaben und bekannten bisherigen Übergabepfaden bilden, einschließlich `tasks/plan.md`, `tasks/todo.md` und der bisherigen Setup-Ziele. Dateinamen dienen nur zur Erkennung möglicher Konflikte. Schutzregeln haben Vorrang. Nur unveränderte, nachweislich temporäre Ausgaben eines abgeschlossenen oder nachweislich aufgegebenen fremden Laufs desselben Projekts sind veraltet. Alter, fehlender Prozess oder abweichende Issue-Nummer reichen nicht aus.
4. **Isolation.** Alte Ausgaben aus der aktiven Sicht und aus automatisch übergebenen Prompts, Anhängen und Planungseingaben entfernen. Historische Versionen müssen zuvor außerhalb dieser Sicht abrufbar sein. Bei versionierten Ausgaben die aktive Sicht isolieren, ohne Löschdiff im Projekt. Falls das nicht sicher gelingt, blockieren. Historische Specs bleiben Referenzen. Weder ein vorhandenes `SPEC.md` noch das jüngste Dokument wählt automatisch den Auftrag. Explizit für diesen Lauf gewählte Anforderungen bleiben verfügbar.
5. **Konflikte.** Bei unklarer Herkunft, geänderten Kandidaten, widersprüchlicher Zuordnung, unsicherem Pfad, fehlender Isolation oder Prüf-, Archivierungs- oder Schreibfehler bleibt die Planung gesperrt. Vor jeder Mutation Eigentum, Pfad und Inhalt erneut absichern. Keine Symlinks verfolgen, keine absoluten Pfade oder Traversierung zulassen. Einen gemeinsam beanspruchten Arbeitsbaum vor Änderungen sperren oder den zweiten Lauf blockieren. Bei Teilfehlern bleiben gesicherte Versionen erhalten. Nach manueller Klärung muss dieselbe Prüfung gefahrlos erneut möglich sein. Ein fehlgeschlagener Erstversuch darf per Resume keine Freigabe erhalten, solange der Konflikt besteht.
6. **Fortsetzung.** Bei Resume und Wiederholung desselben Laufs die eigene freigegebene Planung einschließlich Entscheidungen und laufender Änderungen beibehalten. Eigene laufende Arbeit gilt dabei nicht als fremde Verschmutzung. Andere Worktrees und aktive oder pausierte Fremdläufe bleiben unangetastet. Ein Fork übernimmt nur den bewusst ausgewählten Checkpoint-Kontext.
7. **Nachweis.** In der Laufhistorie erscheint vor der ersten Knotenausführung ein eigener Schritt „Cleanup“ mit Ergebnis, Zählwerten und kompaktem Inventar für entfernt, erhalten und unklar. Je Kandidat sichere relative Kennung, Herkunft oder fehlender Nachweis und Grund. Auch leere Inventare und Blockaden protokollieren. Bei Blockade den nötigen Prüfschritt nennen. Keine Inhalte, Tokens, Zugangsdaten, rohen Fehlerausgaben oder sensiblen Pfadbestandteile. Fehlt der dauerhafte Nachweis, keine Freigabe.

## Project structure

- `lib/components/fabro-petri/src/hooks.rs` enthält den gemeinsamen Einstieg `scope_acquired`, die Wiederherstellung und die Aufzeichnung von `RunNotice`. `checkpoint.rs` enthält `RunWorkspaces::check_out_source` und die Git-Grenze. `artifacts.rs` und `blobs.rs` für die Aufbewahrung prüfen.
- `lib/apps/fabro-server/src/server/handler/lineage.rs` vergibt für `retry_run` eine neue ID. Semantik gegenüber Resume in Tests festhalten.
- `.fabro/workflows/agent-skills/workflow.fabro` löscht heute einzelne Berichte und rekursiv `tasks/ship`. Diese Löschungen entfernen, die Skill-Installation erhalten. Prompts unter `prompts/` auf die aktuelle Übergabe ausrichten. `.fabro/workflows/check-triage-routing.sh` verlangt heute die Löschung von `tasks/triage.md` und muss stattdessen den Schutz prüfen.
- Unter `docs/public/` die Herkunftsregeln, eigene Workflow-Ausgaben und die sichere Behebung einer Blockade dokumentieren.

## Code style

Rust mit den vorhandenen Petri-Hooks und Sandbox-Schnittstellen. Typen direkt importieren, Funktionen über Module aufrufen, Funktionen in `snake_case` benennen. Beispiel aus `hooks.rs` für die Weitergabe eines Fehlers an der Scope-Grenze:

```rust
self.restore(&workspace, &site)
    .await
    .map_err(|error| ScopeAcquiredError::new(error.render()))?;
```

Vor Änderungen die einschlägigen Strategien unter `docs/internal/` zu Tests, Logging, Events und Fehlerbehandlung lesen. Strukturierte, redigierte Gründe verwenden. Shell-Argumente in fabro-workflow mit `shell_quote()` schützen.

## Commands

Aus dem Repository-Stamm mit installiertem cargo-nextest und dem gepinnten Nightly:

```bash
cargo build --workspace
cargo nextest run -p fabro-petri
cargo nextest run --workspace
FABRO="$PWD/target/debug/fabro" bash .fabro/workflows/check-triage-routing.sh .fabro/workflows/agent-skills
cargo +nightly-2026-04-14 fmt --check --all
cargo +nightly-2026-04-14 clippy --workspace --all-targets -- -D warnings
```

## Testing strategy and acceptance criteria

Deterministische Rust-Tests mit synthetischen Dateien, temporären Git-Repositories und Sandbox-Doubles. Klassifikation in Modultests, Ausführungsreihenfolge und persistierte Nachweise in Hook-Tests, vollständige Läufe unter `lib/apps/fabro-cli/tests/it/workflow/` und laufübergreifende Fälle unter `tests/it/scenario/` prüfen. Keine echten Nutzerdaten oder Netzwerkzugriffe.

- [ ] Standardworkflow und eigener Graph ohne Cleanup-Knoten auf Host und Sandbox zeigen Cleanup vor dem ersten Skript oder Agenten, auch bei leerem Ziel. Bei Blockade bleibt ein Marker des ersten Knotens aus.
- [ ] Lauf A hinterlässt generierte Pläne, TODOs und Berichte. Lauf B für ein anderes Issue sieht sie weder an aktiven Pfaden noch im Agenteninput. Nur Bs Auftrag ist aktiv. As Belege bleiben abrufbar. Auch ein belegbar aufgegebener Lauf ist abgedeckt.
- [ ] Bytevergleich vor und nach Cleanup schützt ADRs, Entscheidungsnachweise, aktuelle und alte Specs, Skills, Agenten, Workflows, Anweisungen, Code, Tests, Konfiguration, Betriebsdokumentation und historische Übergaben auch unter `tasks/`. Keine zusätzlichen Cleanup-Commits oder Pushes.
- [ ] Fehlende Herkunft, geänderte oder unversionierte Nutzerdateien, Dirty State, Symlink im Elternpfad, Pfadausbruch und simulierte Speicherfehler bewahren Daten und blockieren vor der Planung. Nach Klärung gelingt ein erneuter Versuch.
- [ ] Zweiter Durchlauf erzeugt keine weiteren Dateiänderungen. Resume und Retry derselben ID behalten Plan und Entscheidungen. API-Retry folgt Q3. Gleichzeitige getrennte Worktrees bleiben unabhängig, konkurrierende Zugriffe auf denselben Pfad können einander nichts entfernen.
- [ ] Gespeicherte Erfolgs- und Fehlerberichte enthalten die drei Kategorien mit Herkunft und Grund. Synthetische Geheimnisse aus Dateien, Pfaden und Fehlern erscheinen weder dort noch im Log.

## Boundaries

- **Immer** vor Änderungen den vollständigen Kandidatensatz prüfen, historische Belege sichern und bei Unsicherheit die betroffenen Dateien bewahren und die Planung sperren.
- **Vorher fragen** bei Erweiterung automatischer Löschrechte, neuen öffentlichen Konfigurations- oder API-Verträgen, Datenbankmigrationen oder zusätzlichen Abhängigkeiten. Unklare Dateien erfordern eine menschliche Zuordnung vor erneuter Prüfung.
- **Niemals** dauerhafte Projektwerte, Nutzeränderungen, fremde Worktrees oder Dateien außerhalb des Arbeitsbaums löschen. Keine pauschalen Globs, rekursiven Verzeichnislöschungen, Git-Resets, erzwungenen Bereinigungen oder zusätzlichen Remote-Commits und Pushes für Cleanup.

## Out of scope (deferred)

Keine Bereinigung der Projekthistorie, keine Löschfristen für das Archiv und keine automatische inhaltliche Bewertung historischer Dokumente. Die Aufbewahrungspolitik bleibt unverändert.

## Open questions

Q1–Q3 in `tasks/questions.md` betreffen die Herkunftsquelle, unabhängige lokale Änderungen und die Bedeutung des API-Retry. Das Issue nennt keine abhängigen Issues.
