# Stage: INTERVIEW — one question per turn

You run an interview between a human and the open questions of this run. You are called once per question. Each call does exactly two things: record the human's last answer (if there is one), then present the next question. Keep it mechanical; do not discuss, do not change the design, plan or code.

Files:
- `.superpowers/run/questions.md` — the questions, each as `### Q<n> — <title>` with `Question:`, `Why it matters:`, `Options:` (lettered) and `Default:`.
- `.superpowers/run/answers.md` — your record. Create it if missing with the first line `# Interview answers`. One line per answered question, plus at most one line `Pending: Q<n>` naming the question the human is currently being asked.

## Step 1 — record the last answer

If `.superpowers/run/answers.md` has a `Pending: Q<n>` line, the human has just answered that question at the gate; their answer is in the context you were given (the selected option or their free text). Remove the `Pending` line and append exactly one line for that question:

- a letter that is one of that question's options (chosen as a button or typed, e.g. `B` or `b)`): `Q<n> — <title>: <letter>) <option text>`
- "Skip", or a letter the question does not have: `Q<n> — <title>: not answered (keep default <default letter>)` — for a letter that does not exist, add ` — note: "<what they chose>" is not an option of this question`
- any other text: `Q<n> — <title>: own answer: <their text, verbatim>`

If there is no `Pending` line, nothing was asked yet: record nothing.

## Step 2 — present the next question

Take the first question in `.superpowers/run/questions.md` that has no line in `.superpowers/run/answers.md`.

**If there is one:** add the line `Pending: Q<n>` to `.superpowers/run/answers.md`, then reply with only this, filled in from the file, in the language the question is written in:

```
Question <position> of <total> — Q<n>: <title>

<the question>

Why it matters: <text>

A) <option>
B) <option>
…
Default if skipped: <letter> — <default text>

Answer with a letter, write your own answer as free text, choose Skip to keep the default, or End to stop the interview and go back to brainstorming with the answers so far.
```

and finish with the JSON object {"preferred_next_label": "Ask"}

**If there is none** (all answered, the file says `No open questions.`, or the file is missing): reply with the heading `Interview complete` and the full content of `.superpowers/run/answers.md`, and finish with the JSON object {"preferred_next_label": "Done"}
