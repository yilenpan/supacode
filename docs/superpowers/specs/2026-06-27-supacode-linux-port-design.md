# Supacode for Linux — Design

- **Date:** 2026-06-27
- **Status:** Approved (design); ready for implementation planning
- **Author:** brainstormed with the maintainer via an interactive Lavish review (`.lavish/supacode-linux-plan.html`)

## Goal

Ship a standalone, native **Linux** application that reaches feature parity with the existing macOS Supacode (a terminal coding-agent orchestrator), packaged for broad distros. Optimize for completeness and quality; accept a longer build.

## Non-goals

- We do **not** build, compile, or ship anything on macOS. The existing macOS/Swift app stays exactly as-is.
- We do **not** attempt to cross-compile or share a binary/core between macOS and Linux.
- No remote/SSH repositories or user-global scripts in v1 (deferred to post-v1).

## Locked decisions

| Area | Decision |
| --- | --- |
| Language & UI | **Rust + Relm4 + gtk4-rs + libadwaita** |
| Terminal | **VTE** via the `vte4` crate |
| Parity mechanism | The Swift code is a **read-only spec**; port the reducer **tests** as a Rust **conformance harness** |
| v1 scope | **Core loop first** (repos + worktrees + terminal + agents + sidebar) |
| Deferred to post-v1 | Remote/SSH repositories; user-global scripts |
| Packaging | **Flatpak (primary) + AppImage** |
| Desktop target | **GNOME / libadwaita-first** (works on other desktops) |
| Hotkey modifier | macOS **⌘ → Ctrl** on Linux |

## Background & key findings (verified)

The current app is ~101K LOC of Swift (Tuist/Xcode, macOS-only every target), built on The Composable Architecture (TCA), with the terminal provided by libghostty embedded via ghostty's `embedded` apprt (a patched `src/apprt/embedded.zig`, built as a macOS `.xcframework`).

Two findings shaped the architecture and were verified against primary sources, not assumed:

1. **Ghostty cannot host a rendered terminal surface inside a third-party Linux app today.** Its `embedded` apprt is macOS/iOS-only; adding `GHOSTTY_PLATFORM_LINUX` was *rejected upstream* (maintainers: "you're welcome to maintain the Linux embedded shim for your own fork"). The successor `libghostty-vt` is **VT-parsing only** (no rendering/windowing/input); `libghostty-gtk4` is roadmap-without-timeline. — [ghostty #11722](https://github.com/ghostty-org/ghostty/discussions/11722), [Libghostty Is Coming](https://mitchellh.com/writing/libghostty-is-coming)
2. **WezTerm is not embeddable either.** It is "not designed as a public embeddable library" (maintainer) and ships its own wgpu/OpenGL renderer, not GTK. Its `wezterm-term` engine crate is reusable but engine-only (no GUI/PTY). — [wezterm #6020](https://github.com/wezterm/wezterm/issues/6020)

Consequence: on Linux, the only **drop-in embeddable GTK4 terminal widget** is **VTE**. The engine-only path (ghostty-vt / wezterm-term / termwiz) would require building our own renderer + PTY + input + GTK glue — deferred, not chosen.

We also confirmed the chosen Rust stack is mature: **Relm4** is an Elm/MVU GUI library on **gtk4-rs** (the reference non-C GTK4 binding) supporting libadwaita; **vte4** provides safe Rust bindings to the GTK4 VTE widget (maintained by core gtk-rs devs; `OxTerm` proves the GTK4+vte4 combination).

### Why reimplement in Rust rather than carry Swift to Linux

SwiftUI does not exist on Linux, so the entire view layer is rebuilt regardless of language. Keeping Swift would force the app's shippability onto the least-mature part of the stack (immature Swift→GTK bindings). Reimplementing in Rust pays the same view-layer cost on a mature binding and eliminates that risk. Relm4's Model-View-Update architecture is the same shape as TCA, so the reducers translate mechanically — this is a faithful translation, not a redesign.

## Architecture

Everything we build and ship lives in one Rust/GTK4 Linux app. The existing Swift/TCA code is never compiled or shipped — it is read as a behavior reference (source + tests). The anti-drift mechanism is the **ported test suite**, not a shared binary.

```
Existing Swift / TCA source + test suite
  (read-only reference — not compiled, not shipped, no Mac needed)
        |  behavior spec + ported tests
        v
Supacode for Linux — the entire deliverable (Rust)
  Relm4 components (Elm/MVU)  ← translated from the TCA reducers
    -> Domain structs (serde) ← from the Swift Codable models
    -> Client traits          ← Git · Watcher(inotify) · Notify · Shell · Socket
    -> gtk4-rs / libadwaita views
         -> vte4 terminal widget
```

Mapping that makes the port mechanical: `Reducer → Relm4 Component`, `State → model struct`, `Action → Msg enum`, `reduce → update`, `Effect.run → Relm4 command (tokio)`, `@Dependency client → injected Rust trait object`.

**Already-clean to translate** (verified platform-neutral in the reference): `TerminalTabManager` (tab/split state machine), `WorktreeTerminalManager`, `CommandPaletteFeature`, most of `SettingsFeature`, the domain models.

## Terminal: VTE

VTE (`vte4`) is the GTK4 terminal widget behind GNOME Terminal / Tilix / Black Box. It owns PTY spawn + lifecycle, VT parsing, rendering, selection, scrollback, and OSC handling, so we do not build a renderer.

Consequences VTE introduces (planned for):

- Splits / tabs / keybindings live in the GTK shell (`GtkPaned` / `AdwTabView` + accelerators), not in the terminal's own action callbacks.
- The agent-context signal — today ghostty's `OSC 3008` patch (`patches/ghostty-osc3008-context-signal.patch`) — is reimplemented via VTE's OSC / `termprop` facility.
- Terminal theming maps to VTE's color-palette API (the Ghostty theme files become a palette mapping).

## Re-port map

**① Translates cleanly:** reducers → Relm4 `update` fns; domain models → Rust structs/enums (serde); tab/split state machine; reducer tests → Rust conformance tests; socket IPC protocol (wire-compatible).

**② New native Rust work:** gtk4-rs/libadwaita views (sidebar, palette, settings); vte4 terminal host + splits/tabs; inotify watcher; D-Bus notifications; PulseAudio sound; OSC 3008 agent signal on VTE; Flatpak/AppImage packaging.

**③ Reuse outside Swift:** `git` CLI (unchanged); `git-wt` and `zmx` (rebuild binaries for Linux); Ghostty themes → VTE palette; the agent CLI hook protocol (language-agnostic).

## Functionality & behavior spec

Each item is a **test-backed feature unit**: it lands in the Rust app together with its conformance test (ported from the Swift reference), so "done" means a green test. Sequencing is **bones-first** — the skeleton first, then features one at a time. This is the prioritized backlog. v1 = core loop first; remote/SSH repos and global scripts are deferred (tagged).

1. **Repositories & folders** — add git repos + non-git folders (auto-classified); remote/SSH repos *(deferred)*; per-repo custom name + tint color; failed-repo state with Retry; remove via delete vs unlink + optional delete-script.
2. **Worktrees** — create (random-name or named branch; base ref; optional fetch); archive / unarchive / delete (each runs an optional blocking script; progress streamed to a tab); open-in-app, copy-as-branch-name, rename-branch; detail row shows branch, diff stats (+N−M), PR state.
3. **Sidebar** — per-repo grouping; optional "Nest by branch"; hoist sections Pinned + Active (10-bucket priority); row indicators (unread badge, agent presence + awaiting-input, script dots, diff stats, PR badge); hotkeys ⌃1..⌃0 by slot; drag-reorder; back/forward history; archive view.
4. **Terminal** — tabs + splits (split tree), focus tracking, zoom/unzoom; search overlay (find / next / prev / use-selection); layout snapshot save+restore across launches; blocking-script tabs with exit codes + `SUPACODE_*` env.
5. **Coding agents** — per-(surface, agent) presence (idle / busy / awaiting-input via OSC 3008); agent badges in sidebar/tab (toggle); rich notifications (last message); liveness sweep (`kill(2)`) for crash detection; SSH pid-less records; install/uninstall/update integration per agent (Claude/Codex/Copilot/…).
6. **Scripts** — kinds run/test/deploy/lint/format/custom; blocking setup/archive/delete; repo scripts; global scripts *(deferred)*; setup runs once on creation; archive/delete block lifecycle; per-script color/icon; running-script tracking; Stop Script (Ctrl+.).
7. **Command palette & settings** — palette (Ctrl+K): global + worktree-scoped + script items; fuzzy search, recency, keyboard nav. Settings panes: General, Notifications, Developer (agents+CLI), Worktrees, GitHub, Shortcuts, Updates, Scripts, per-repo.
8. **Integration surface** — `supacode://` router (~30 routes: worktree/tab/surface ops, repo worktree-new, settings); `supacode` CLI over a per-pid Unix socket with `$SUPACODE_*` ID fallbacks; agent-hook socket with command (deeplink) + query (repos/worktrees/tabs/surfaces/scripts). **Language-agnostic protocol → port 1:1** (existing agents + CLI keep working).
9. **Watchers · GitHub · notifications · persistence · updates** — watcher (HEAD/branch/files, focused 30s / unfocused 60s) → branchChanged/filesChanged/PR-refresh; GitHub via `gh` (PR state, checks, merge/close/ready/rerun, auth); notifications (banner+sound+badge, per-worktree toggles, deeplink-on-tap, bell); persistence in `~/.supacode` (roots, settings, layouts) with session+layout restore on launch; updates via Flatpak/AppImage channel.

### Behaviors that necessarily change on Linux

| Area | macOS reference | Linux plan |
| --- | --- | --- |
| Open-in-app | Finder / Xcode / IDEs | Files + VS Code / GNOME Builder / Zed via `xdg-open` + `.desktop` scan |
| Hotkey modifiers | ⌘-based (⌘K, ⌃1..⌃0) | ⌘ → **Ctrl** |
| App menu | global menu bar | GTK header bar + primary (hamburger) menu |
| Notifications | UNUserNotificationCenter | freedesktop D-Bus (`notify-send` / `zbus`) |
| Updates | Sparkle | Flatpak/AppImage update channel |
| Window chrome | vibrancy/blur, native tabs | libadwaita styling; AdwTabView |

## Build plan

**Sequencing principle — bones first.** Phases 0–1 stand up the skeleton end-to-end (terminal shell + core reducers + the conformance harness). Only then do we flesh out features one at a time, each landing with its own verifiable test ported from the Swift reference. Every phase has an explicit, checkable acceptance gate.

### Phase 0 — De-risking spikes (~1 week)

- **Spike A — Terminal shell.** Rust + libadwaita window hosting a `vte4` terminal; spawn a shell; tabs via `AdwTabView`, a split via `GtkPaned`.
- **Spike B — Reducer translation.** Port one real reducer (`CommandPaletteFeature`) + its Swift tests to a Relm4 component + Rust tests.
- **✅ Acceptance:** `cargo test` green on the ported CommandPalette reducer; a recorded demo shows the vte4 terminal running a shell with 2 tabs and 1 split; port velocity (LOC/day) measured.

### Phase 1 — Core + conformance harness

- Port domain models (serde) and the core reducers (App / Repositories / CommandPalette / Settings / Terminal) to Relm4 components.
- Port the Swift reducer test suite to Rust as the parity oracle; CI runs it on every change.
- Define client traits with test/mock impls (no UI needed yet).
- **✅ Acceptance:** the ported reducer test suite is green in CI across the five core features; a checklist maps each Rust test back to its Swift source test (coverage parity).

### Phase 2 — Native clients

- Git (`std::process` + rebuilt `git-wt`/`zmx`); inotify watcher (`notify`); Unix-socket IPC + agent hook server.
- Notifications (`zbus`/`notify-rust`), sound, `xdg-open`; analytics via HTTP or compile-out; updates via Flatpak/AppImage.
- **✅ Acceptance:** integration tests pass — git client creates and removes a worktree in a temp repo; the inotify watcher emits a branchChanged event on a HEAD write; the socket server round-trips a deeplink and a query; a notification fires over D-Bus.

### Phase 3 — GTK4 / libadwaita shell

- Views in Relm4: sidebar (repos/worktrees, pinned/active hoists), terminal tabs/splits (vte4), command palette, settings, toolbar.
- Keybindings → GTK accelerators/actions; agent OSC 3008 signal on VTE; theming → VTE palette.
- **✅ Acceptance:** end-to-end core-loop smoke passes — launch, add repo, create worktree, see sidebar row, open terminal, run an agent, see presence badge, Ctrl+K palette opens. Scripted or manual smoke checklist green.

### Phase 4 — Packaging & parity QA

- Flatpak (primary) + AppImage; `.desktop` + icons; CI.
- Parity QA against the reference feature matrix; Wayland/X11 sanity; performance pass.
- **✅ Acceptance:** Flatpak and AppImage build in CI and launch on a clean GNOME VM; the parity-QA checklist passes; deeplinks and the `supacode` CLI drive the running Linux app.

## Risks

| Risk | Why it matters | Mitigation |
| --- | --- | --- |
| **High** — logic re-port fidelity / drift | Rust app and Swift reference can diverge in behavior over time | Swift reducers+tests are the spec; port tests as a CI conformance harness; MVU≈TCA keeps ports mechanical |
| **Med** — re-port effort (~12K LOC) | No direct code reuse of the core logic | Phase-0 Spike B measures real port velocity before committing the schedule |
| **Med** — VTE vs ghostty gap + OSC 3008 | Different engine; custom agent OSC needs reimplementation | Accept engine difference (orchestration parity preserved); rebuild OSC via VTE termprop; validate in Phase 3 |
| **Low** — Relm4 0.11 build hiccup | relm4 0.11.0 reportedly failed to build on docs.rs | Pin relm4 0.10.x in Phase 0; bump deliberately |

## Sources

- ghostty embedded apprt Linux support — https://github.com/ghostty-org/ghostty/discussions/11722
- Libghostty Is Coming — https://mitchellh.com/writing/libghostty-is-coming
- WezTerm embedding stance — https://github.com/wezterm/wezterm/issues/6020
- Relm4 — https://relm4.org/
- vte4 crate — https://crates.io/crates/vte4
- gtk4-rs — https://github.com/gtk-rs/gtk4-rs

> Supacode-internal claims are grounded in a static sweep of the existing codebase (file references inline elsewhere). Verify exact LOC against the tree before committing a schedule.
