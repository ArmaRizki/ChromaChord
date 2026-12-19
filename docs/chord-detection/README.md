# Chord detection design handoff

This folder is a document bundle for handing to an AI coding agent (or engineer)
so they can implement chord detection without needing to see the APK, binaries,
or earlier conversations.

## Contents

| File | Audience | Contents |
|---|---|---|
| `SPEC-chord-detection.md` | agent | full specification: pipeline, parameters, contract, tests |
| `AGENT-BRIEF.md` | agent | working instructions: rules, milestone order, definition of done |
| `EVAL.md` | anyone changing the engine | how to measure accuracy, corpus, and 1.1.6 results |
| `schemas/analysis-result.schema.json` | agent + code | output JSON contract |
| `README.md` | you | this file |

## Three ways to hand it over

### A. Same repo (most reliable)

The agent is given access to the project folder. One instruction is enough:

> Read `docs/chord-detection/AGENT-BRIEF.md` and do the work. Follow
> `docs/chord-detection/SPEC-chord-detection.md`. Start at Milestone 1,
> stop and report before moving on to Milestone 3.

The agent reads the referenced files itself. This loses the least context.

### B. Upload three files

Attach `SPEC-chord-detection.md`, `AGENT-BRIEF.md`, and
`schemas/analysis-result.schema.json`. Do not upload only the SPEC: the brief
holds the working rules and definition of done that keep the agent from
"getting creative" outside scope.

### C. Paste in chat

Paste the contents of `AGENT-BRIEF.md` first, then the SPEC. Order matters: the
agent needs to know how to work before the technical details. The JSON schema
can be summarized as a table if it cannot be attached.

## Why this format, not one long document

1. **One entry file.** The agent needs one door: "read this first". Documents
   that cross-reference each other without an entry point make the agent guess
   the reading order.
2. **Explicit contract.** The JSON schema + Kotlin interface remove ambiguity
   about "what the result looks like".
3. **Evidence labels.** `[V]` / `[I]` / `[R]` keep the agent from equating
   guesses with facts — the most common problem when handing over reverse
   engineering results.
4. **Definition of done + milestones.** The agent stops at clear boundaries
   instead of writing 8,000 lines and handing over something that cannot run.
5. **Numbers, not narrative.** "Phase weights `[1,1000,10,10]`" can be
   implemented; "the model favors strong beats" cannot.

## What you need to decide before starting

| Decision | Default in SPEC | When to change |
|---|---|---|
| Implementation path | 6A (template matching, no model) | switch to 6B if a labeled dataset is available |
| Model runtime | ONNX Runtime for Android | TFLite if the team already uses it |
| Language | Kotlin (this project) | — |
| Initial scope | Milestones 1–2 only | — |

## What is **not** in this bundle

- Third-party model weights (must not be redistributed).
- Code from the APK.
- Labeled audio dataset.

That absence is deliberate and is already accommodated by path 6A.
