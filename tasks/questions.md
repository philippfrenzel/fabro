### Q1 — Einstieg
Question: Wo soll der kurze Bug-Ablauf verfügbar sein?
Why it matters: Eine eigene Auswahl erhält die bisherigen Abläufe für komplexe Fehler.
Options:
- A) Als separat startbarer Workflow bug
- B) Als Ersatz der Bugfix-Route in agent-skills
- C) Als Ersatz der Bug-Route in superpowers
Default: A — Beide bestehenden Workflows bleiben unverändert.

### Q2 — Abschluss
Question: Wann soll ein zugehöriges GitHub-Issue geschlossen werden?
Why it matters: Die Wahl bestimmt die PR-Verknüpfung und ob der Workflow Schreibrechte auf Issues braucht.
Options:
- A) Manuell durch einen Menschen nach einem Draft-PR mit Refs
- B) Durch GitHub beim Merge des PR in den Standardbranch mit Fixes
- C) Direkt durch den Workflow nach erfolgreicher Prüfung und PR-Erstellung
Default: A — Der Draft-PR verweist auf das offene Issue.

### Q3 — Freigabe
Question: Welche menschliche Freigabe soll ein erfolgreicher Lauf für einen gewöhnlichen Bug verlangen?
Why it matters: Jede Freigabe unterbricht die automatische Bearbeitung.
Options:
- A) Nur vor dem Erstellen des Draft-PR
- B) Keine, den Draft-PR nach grüner Prüfung automatisch erstellen
- C) Vor der Korrektur und vor dem Draft-PR
Default: A — Eine Freigabe entscheidet über die Veröffentlichung.

### Q4 — Debugging-Skill
Question: Welchen Skill soll der Workflow für die Ursachenanalyse verwenden?
Why it matters: Die Wahl legt fest, welche Skill-Sammlung das Setup installiert und welche Diagnoseanleitung gilt.
Options:
- A) systematic-debugging aus obra/superpowers
- B) debugging-and-error-recovery aus addyosmani/agent-skills
Default: A — Der Workflow nutzt den bestehenden Superpowers-Ansatz.

### Q5 — Eingabe
Question: Welche Fehlerberichte soll der Workflow annehmen?
Why it matters: Davon hängt ab, ob ein Lauf ohne GitHub-Issue starten kann.
Options:
- A) GitHub-Issue oder konkrete Fehlerbeschreibung im Ziel
- B) Ausschließlich ein GitHub-Issue des Zielrepositories
Default: A — Eine eigenständige Fehlerbeschreibung genügt.

### Q6 — Fehlernachweis
Question: Was soll passieren, wenn sich der Fehler nur manuell reproduzieren lässt?
Why it matters: Die Entscheidung bestimmt, ob etwa ein rein visueller Defekt ohne automatisierten Test bearbeitet wird.
Options:
- A) Ohne fehlschlagenden automatisierten Test vor der Korrektur stoppen
- B) Dokumentierte manuelle Reproduktion mit überprüfbarem Vorher-Nachher-Vergleich zulassen
Default: A — Ein automatisierter Regressionstest ist Voraussetzung für den Fix.
