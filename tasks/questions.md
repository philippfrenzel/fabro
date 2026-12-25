### Q1 — Herkunft temporärer Artefakte
Question: Wie soll Fabro nachweisen, dass eine unveränderte Datei als temporäre Ausgabe eines früheren Laufs erzeugt wurde?
Why it matters: Die Wahl bestimmt, welche Workflows ohne zusätzliche Repository-Konfiguration automatisch bereinigt werden können.
Options:
- A) Fabro führt ein laufbezogenes Manifest im Run-Speicher und erfasst bekannte sowie explizit deklarierte temporäre Ausgaben.
- B) Nur explizit im Repository freigegebene Einzelpfade mit passendem Erzeugungsnachweis des früheren Laufs automatisch berücksichtigen.
Default: A — Fabro verwaltet die Herkunft selbst und blockiert bei ungeklärten Altbeständen.

### Q2 — Unabhängige lokale Änderungen
Question: Darf ein frischer Lauf starten, wenn Git ausschließlich Änderungen außerhalb des Planungskontexts meldet?
Why it matters: Eine generelle Sperre betrifft auch lokale Entwicklung mit uncommitteten Quelltextänderungen.
Options:
- A) Jeden schmutzigen Arbeitsbaum bis zur manuellen Klärung blockieren.
- B) Nachweislich unabhängige Änderungen erhalten und im Cleanup-Bericht ausweisen, bei sicher isolierter Planung den Start zulassen.
Default: A — Frische Läufe benötigen einen sauberen Git-Arbeitsbaum.

### Q3 — Retry mit neuer Run-ID
Question: Soll der Fabro-Befehl retry, der serverseitig eine neue Run-ID erzeugt, die Planung des Ursprungslaufs übernehmen?
Why it matters: Eine Übernahme setzt bestehende Entscheidungen fort und kann einen alten Plan erneut aktivieren.
Options:
- A) Mit dem gespeicherten Auftrag frisch starten und die bisherige Planung nur beim Ursprungslauf aufbewahren.
- B) Die eindeutig zugeordnete aktuelle Planung des Ursprungslaufs samt Entscheidungen als isolierte Kopie übernehmen.
Default: A — Nur Wiederholungen und Resume innerhalb derselben Run-ID behalten automatisch die aktive Planung.
