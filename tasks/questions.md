### Q1 — Einstieg
Question: Wie soll der kurze Bugfix-Ablauf gestartet werden?
Why it matters: Eine eigene Auswahl lässt bestehende Läufe unverändert. Eine geänderte Route betrifft alle dort als Bug eingestuften Aufträge.
Options:
- A) Eigenen Workflow `bugfix` anbieten.
- B) Die Bug-Route in `superpowers` nach der Klassifikation verkürzen.
- C) Die Bugfix-Route in `agent-skills` nach der Klassifikation verkürzen.
Default: A — Der neue Ablauf ist separat auswählbar.

### Q2 — Abschluss
Question: Was soll nach erfolgreicher Prüfung eines GitHub-Issues passieren?
Why it matters: Davon hängt ab, ob und wann das Issue geschlossen wird.
Options:
- A) Draft-PR mit `Refs #N` öffnen und das Schließen dem Menschen überlassen.
- B) Draft-PR mit `Closes #N` öffnen, damit der Merge in den Standardbranch das Issue schließt.
- C) Mit geprüftem Fix auf dem Run-Branch und Kurzbericht ohne PR enden.
Default: A — Der Workflow folgt der bisherigen PR-Konvention.

### Q3 — Freigabe
Question: Welche menschliche Freigabe soll ein gewöhnlicher, reproduzierbarer Bugfix erfordern?
Why it matters: Jeder Stopp verlängert den Ablauf und erlaubt an dieser Stelle eine Korrektur.
Options:
- A) Ohne regulären Stopp bis zum Abschluss laufen.
- B) Die Diagnose vor dem Fix bestätigen lassen.
- C) Den geprüften Fix vor dem Abschluss bestätigen lassen.
Default: A — Nur unklare oder riskante Fälle erfordern Rücksprache.
