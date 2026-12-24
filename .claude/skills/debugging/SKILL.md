---
name: debugging
description: Use when RustBlock itself has a bug, crash, freeze, failing test, wrong drawing or a problem on only one system, before proposing a fix.
---

# Debugging RustBlock

Use the `engineering:debug` skill (Claude's engineering plugin) when it is installed. Without it, follow the same four steps. This is about bugs in RustBlock; the debugger that students use is in [compile-and-run](../compile-and-run/SKILL.md).

1. **Reproduce.** Write down what should happen, what happens, and the exact steps. Note the system, how it draws (graphics card or processor) and the commit. Copy error messages exactly.
2. **Isolate.** Find the smallest file, setting or step that still shows it. Look at recent commits; `git bisect` finds the one that broke it.
3. **Diagnose.** Test one guess at a time and find the cause, not only the symptom. No fix before the cause is known. If it cannot be found, say so.
4. **Fix.** First add a test that fails because of the bug, then fix it and see the test pass. Check that nothing near it broke.

## Where to look first
| Symptom | Check |
|---|---|
| Crash | `RUST_BACKTRACE=1` with a debug build |
| Wrong or missing drawing | The same steps with `FLOEM_FORCE_TINY_SKIA=1`. If only one way is wrong, the drawing layer is the suspect |
| Window freezes | Slow work or a lock on the UI thread |
| Value on screen does not change | A signal read outside an effect or a view, or a result never sent back to the UI thread |
| Letters lost or doubled while typing Vietnamese | Handling of text that the keyboard has not committed yet |
| Student's program behaves differently here | The exact compile command, stack size, working folder and line endings |
| Output appears only at the end | The program writes to a pipe instead of a pseudo-terminal |
| Works on Mac, not on Windows, or the reverse | Paths, line endings, how processes are stopped, compiler differences |

## Report
```markdown
**Expected / actual:**
**Steps:**
**Cause:**
**Fix:**
**Test that now covers it:**
**Checked on:** (systems you really ran it on)
```
