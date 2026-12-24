# RustBlock: agent guide

A small desktop editor for writing, running and debugging C++, with basic Python support, on Windows and Mac. It does the everyday job of Code::Blocks in a VS Code-style layout, is made for slow computers, and looks like part of the site [Minhfxb CP](https://github.com/Flexiating/Minhfxb-CP).

**State:** the design in [docs/design.md](docs/design.md) is approved. Step 1 is in progress: [spike/](spike/README.md) is a throwaway window that measures Floem, with the numbers in [docs/step-1-results.md](docs/step-1-results.md). The real app does not exist yet; do not build it on the spike's code.

Stack: Rust, with the UI toolkit [Floem](https://github.com/lapce/floem). If Floem misses the limits in step 1 of the plan, the fallback is Slint.

## Read the guide for your task
| Task | Read |
|---|---|
| What to build, what is left out, the plan, keys, settings | [docs/design.md](docs/design.md) |
| Windows, panels, colours, fonts, texts, anything that uses Floem | [.claude/skills/floem-ui/SKILL.md](.claude/skills/floem-ui/SKILL.md) |
| Designing or restyling a screen | [.claude/skills/unslop/SKILL.md](.claude/skills/unslop/SKILL.md), together with `floem-ui`, which wins where they differ |
| A bug, crash, freeze or failing test in RustBlock | [.claude/skills/debugging/SKILL.md](.claude/skills/debugging/SKILL.md), with `engineering:debug` when it is installed |
| Compiling, running, stopping, sample tests, `.INP`/`.OUT`, compiler settings, debugging | [.claude/skills/compile-and-run/SKILL.md](.claude/skills/compile-and-run/SKILL.md) |
| A new dependency, or a change to startup, typing, drawing or background work | [.claude/skills/performance-check/SKILL.md](.claude/skills/performance-check/SKILL.md) |

## Rules for every task
1. **Light first.** The target is 4 GB of memory, two cores and no separate graphics card. No web view, no Electron. Say in the pull request why each new dependency is needed.
2. **Never block the UI thread.** Compiling, running, testing, debugging and reading large files happen on other threads.
3. **Never lose or overwrite the user's code.** Save by writing a temporary file and renaming it. Tests run in a temporary folder.
4. **Stay within the design.** No connection to the site, plugins, Git, remote work or AI features in the first version. Ask the owner before adding something the design leaves out.
5. **Windows and Mac both count.** Keep code for one system in its own module, and say which systems you tested on.
6. **No hardcoded UI text.** Every text exists in Vietnamese (the default) and English.
7. **Licences.** Lapce's code is Apache 2.0: keep its notices and credit it. Never copy code from Zed's editor, which is GPL. The `unslop` skill is CC BY 4.0: keep its credit and licence file. RustBlock has no licence yet; the owner chooses it.
8. **Nothing invented.** Report only measurements and test results you really got.
9. No secrets in the repo.

## Before pushing
Once there is a Cargo project:
```bash
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test
```
If you change behaviour, update the matching guide in the same commit. When code first exists, replace "State" above and add a map of the folders.
