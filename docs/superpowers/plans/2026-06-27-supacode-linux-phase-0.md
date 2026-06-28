# Supacode for Linux — Phase 0 (De-risking Spikes) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Prove the two riskiest assumptions of the Supacode-for-Linux port — (A) a `vte4` terminal embeds and runs in a Rust/libadwaita window with tabs + a split, and (B) a TCA reducer + its tests translate faithfully to Relm4/Rust — and measure real port velocity before committing a schedule to the full re-port.

**Architecture:** A new Cargo workspace `supacode-linux/` with two crates: `core` (pure Rust logic, no GTK — where reducers/domain are ported and tested) and `app` (the GTK4/libadwaita/vte4 shell). Phase 0 only seeds each crate with one vertical slice. Spike B lives entirely in `core` (pure, TDD); Spike A lives in `app`.

**Tech Stack:** Rust (edition 2021), `gtk4` (gtk4-rs), `libadwaita`, `vte4`, `relm4` (pinned 0.10.x), `tokio`. Reference (read-only): the existing Swift app at the repo root (`supacode/Features/CommandPalette/...`).

**Design doc:** `docs/superpowers/specs/2026-06-27-supacode-linux-port-design.md`

**Scope note:** This plan covers **only Phase 0**. Phases 1–4 each get their own plan, authored after Phase 0 reports port velocity and confirms the translation pattern. Do not attempt later phases from this document.

**Prerequisites (host, one-time):** A Linux box (or VM) with GNOME, `rustup` (stable toolchain), and the GTK4 stack dev packages:
- Debian/Ubuntu: `sudo apt install libgtk-4-dev libadwaita-1-dev libvte-2.91-gtk4-dev build-essential`
- Fedora: `sudo dnf install gtk4-devel libadwaita-devel vte291-gtk4-devel`
- Arch: `sudo pacman -S gtk4 libadwaita vte4 base-devel`

---

## File Structure

```
supacode-linux/                      # new Cargo workspace (sibling concept; lives at repo subdir)
├── Cargo.toml                       # [workspace] members = ["core"] (+ "app" from Task 4)
├── rust-toolchain.toml              # pin stable
├── core/
│   ├── Cargo.toml
│   └── src/
│       ├── lib.rs                   # re-exports
│       └── command_palette/
│           ├── mod.rs               # module wiring
│           ├── item.rs              # CommandPaletteItem + Kind (ported model)
│           └── filter.rs            # filter_items() ranking + #[cfg(test)] ported tests
└── app/
    ├── Cargo.toml
    └── src/
        ├── main.rs                  # libadwaita Application bootstrap
        └── terminal.rs              # vte4 terminal widget + AdwTabView + GtkPaned split
```

Responsibilities: `core` has zero GTK dependencies so reducer logic stays pure and fast to test (mirrors the Swift design where reducers are platform-neutral). `app` owns all GTK/vte4. Files are split by responsibility, not layer, so Spike A and Spike B never touch the same file.

---

## Task 1: Initialize the Cargo workspace

**Files:**
- Create: `supacode-linux/Cargo.toml`
- Create: `supacode-linux/rust-toolchain.toml`
- Create: `supacode-linux/core/Cargo.toml`
- Create: `supacode-linux/core/src/lib.rs`
- Create: `supacode-linux/.gitignore`

- [ ] **Step 1: Create the workspace manifest**

`supacode-linux/Cargo.toml`:

```toml
[workspace]
resolver = "2"
members = ["core"]          # "app" is added in Task 4 so the core tasks (1-3) build fully offline

[workspace.package]
edition = "2021"
license = "MIT"

[workspace.dependencies]
relm4 = "0.10"
gtk4 = { version = "0.10", package = "gtk4" }
libadwaita = { version = "0.8", features = ["v1_5"] }
vte4 = "0.10"
tokio = { version = "1", features = ["rt-multi-thread", "macros", "sync", "process"] }
```

- [ ] **Step 2: Pin the toolchain**

`supacode-linux/rust-toolchain.toml`:

```toml
[toolchain]
channel = "stable"
components = ["clippy", "rustfmt"]
```

- [ ] **Step 3: Create the core crate manifest**

`supacode-linux/core/Cargo.toml`:

```toml
[package]
name = "supacode-core"
version = "0.0.0"
edition.workspace = true
license.workspace = true

[dependencies]

[dev-dependencies]
```

- [ ] **Step 4: Create the core lib root**

`supacode-linux/core/src/lib.rs`:

```rust
//! Pure, platform-neutral logic ported from the Swift/TCA reference app.
//! No GTK dependencies live here.

pub mod command_palette;
```

(This will not compile yet — `command_palette` is created in Task 2. That is expected; we add it now so the module path is fixed.)

- [ ] **Step 5: Add a gitignore**

`supacode-linux/.gitignore`:

```
/target
```

- [ ] **Step 6: Commit**

```bash
cd supacode-linux
git add Cargo.toml rust-toolchain.toml .gitignore core/Cargo.toml core/src/lib.rs
git commit -m "chore(linux): scaffold Cargo workspace (core + app)"
```

---

## Task 2: Port the CommandPaletteItem model (Spike B, part 1)

This is a direct, mechanical translation of `supacode/Features/CommandPalette/CommandPaletteItem.swift`. It demonstrates `Action`/`Kind` enum → Rust enum and computed properties → methods.

**Files:**
- Create: `supacode-linux/core/src/command_palette/mod.rs`
- Create: `supacode-linux/core/src/command_palette/item.rs`

- [ ] **Step 1: Create the module wiring**

`supacode-linux/core/src/command_palette/mod.rs`:

```rust
mod item;
pub mod filter;

pub use item::{CommandPaletteItem, Kind, DEFAULT_PRIORITY_TIER};
```

- [ ] **Step 2: Write the model**

`supacode-linux/core/src/command_palette/item.rs` (ported 1:1 from `CommandPaletteItem.swift`; `Worktree.ID` and `Repository.ID` are `String` in this slice, `ScriptDefinition` is reduced to its id for the spike):

```rust
pub const DEFAULT_PRIORITY_TIER: i32 = 100;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandPaletteItem {
    pub id: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub kind: Kind,
    pub priority_tier: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    CheckForUpdates,
    OpenRepository,
    AddRemoteRepository,
    WorktreeSelect(String),
    OpenSettings,
    NewWorktree,
    RemoveWorktree(String, String),
    ArchiveWorktree(String, String),
    RenameBranch(String, String),
    ViewArchivedWorktrees,
    RefreshWorktrees,
    TerminalCommand(String), // terminal-agnostic (was ghosttyCommand); maps to GTK shell pane/split actions
    OpenPullRequest(String),
    MarkPullRequestReady(String),
    MergePullRequest(String),
    ClosePullRequest(String),
    CopyFailingJobUrl(String),
    CopyCiFailureLogs(String),
    RerunFailedJobs(String),
    OpenFailingCheckDetails(String),
    RunScript(String),
    StopScript(String, String),
}

impl CommandPaletteItem {
    pub fn new(
        id: impl Into<String>,
        title: impl Into<String>,
        subtitle: Option<String>,
        kind: Kind,
    ) -> Self {
        Self::with_tier(id, title, subtitle, kind, DEFAULT_PRIORITY_TIER)
    }

    pub fn with_tier(
        id: impl Into<String>,
        title: impl Into<String>,
        subtitle: Option<String>,
        kind: Kind,
        priority_tier: i32,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            subtitle,
            kind,
            priority_tier,
        }
    }

    /// Mirrors `CommandPaletteItem.isGlobal` in the Swift reference.
    pub fn is_global(&self) -> bool {
        use Kind::*;
        matches!(
            self.kind,
            CheckForUpdates
                | OpenRepository
                | AddRemoteRepository
                | OpenSettings
                | NewWorktree
                | ViewArchivedWorktrees
                | RefreshWorktrees
                | OpenPullRequest(_)
                | MarkPullRequestReady(_)
                | MergePullRequest(_)
                | ClosePullRequest(_)
                | CopyFailingJobUrl(_)
                | CopyCiFailureLogs(_)
                | RerunFailedJobs(_)
                | OpenFailingCheckDetails(_)
                | RenameBranch(_, _)
                | RunScript(_)
                | StopScript(_, _)
        )
    }

    /// Mirrors `CommandPaletteItem.isRootAction` in the Swift reference.
    pub fn is_root_action(&self) -> bool {
        use Kind::*;
        matches!(
            self.kind,
            CheckForUpdates
                | OpenRepository
                | AddRemoteRepository
                | OpenSettings
                | NewWorktree
                | ViewArchivedWorktrees
                | RefreshWorktrees
        )
    }
}
```

- [ ] **Step 3: Verify it compiles**

Run: `cd supacode-linux && cargo build -p supacode-core`
Expected: builds, with a warning that `filter` module is empty/unused (acceptable until Task 3).

- [ ] **Step 4: Commit**

```bash
git add core/src/command_palette/mod.rs core/src/command_palette/item.rs
git commit -m "feat(linux/core): port CommandPaletteItem model from Swift reference"
```

---

## Task 3: Port the fuzzy filter + ranking via TDD (Spike B, part 2)

The contract is defined by the tests below, translated 1:1 from `supacodeTests/CommandPaletteFeatureTests.swift` (the `filterItems` cases). Write the tests first, watch them fail, then implement `filter_items` until green — consulting `CommandPaletteFeature.filterItems` in `supacode/Features/CommandPalette/Reducer/CommandPaletteFeature.swift` for the exact ranking algorithm. The expected values below are copied from the Swift assertions, so they are the authoritative spec.

**Files:**
- Create: `supacode-linux/core/src/command_palette/filter.rs`

- [ ] **Step 1: Write the failing tests**

`supacode-linux/core/src/command_palette/filter.rs` (start with the signature stub + tests):

```rust
use super::{CommandPaletteItem, Kind};
use std::collections::HashMap;

/// Filters + ranks palette items for a query.
/// Port of `CommandPaletteFeature.filterItems(items:query:recencyByID:now:)`.
/// `recency` maps item id -> last-used unix timestamp; `now` is the current unix time.
pub fn filter_items(
    items: &[CommandPaletteItem],
    query: &str,
    recency: &HashMap<String, f64>,
    now: f64,
) -> Vec<CommandPaletteItem> {
    let _ = (items, query, recency, now);
    todo!("implement to satisfy the tests below; see CommandPaletteFeature.filterItems")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str, title: &str, subtitle: Option<&str>, kind: Kind) -> CommandPaletteItem {
        CommandPaletteItem::new(id, title, subtitle.map(str::to_string), kind)
    }

    fn filter(items: &[CommandPaletteItem], query: &str) -> Vec<CommandPaletteItem> {
        filter_items(items, query, &HashMap::new(), 0.0)
    }

    fn ids(items: &[CommandPaletteItem]) -> Vec<String> {
        items.iter().map(|i| i.id.clone()).collect()
    }

    // Swift: emptyQueryHidesGhosttyCommands (renamed terminal-agnostic)
    #[test]
    fn empty_query_hides_terminal_commands_but_keeps_pr_actions() {
        let term_cmd = item(
            "terminal.goto_split:right|Focus Split Right",
            "Focus Split Right",
            None,
            Kind::TerminalCommand("goto_split:right".into()),
        );
        let pr = CommandPaletteItem::with_tier(
            "pr.open",
            "Open PR on GitHub",
            Some("PR title".into()),
            Kind::OpenPullRequest("wt-1".into()),
            2,
        );
        let result = filter(&[term_cmd.clone(), pr.clone()], "");
        assert!(!result.iter().any(|i| i.id == term_cmd.id));
        assert!(result.iter().any(|i| i.id == pr.id));
    }

    // Swift: emptyQueryStillHidesRootActionsAndWorktrees
    #[test]
    fn empty_query_hides_root_actions_and_worktrees() {
        let check = item("global.check-for-updates", "Check for Updates", None, Kind::CheckForUpdates);
        let wt = item("worktree.fox.select", "Repo / fox", None, Kind::WorktreeSelect("wt-fox".into()));
        let pr = CommandPaletteItem::with_tier(
            "pr.open", "Open PR on GitHub", Some("PR title".into()),
            Kind::OpenPullRequest("wt-1".into()), 2,
        );
        let result = filter(&[check.clone(), wt.clone(), pr.clone()], "");
        assert!(!result.iter().any(|i| i.id == check.id));
        assert!(!result.iter().any(|i| i.id == wt.id));
        assert!(result.iter().any(|i| i.id == pr.id));
    }

    // Swift: whitespaceOnlyQueryTreatedAsEmpty
    #[test]
    fn whitespace_only_query_equals_empty() {
        let check = item("global.check-for-updates", "Check for Updates", None, Kind::CheckForUpdates);
        let wt = item("worktree.fox.select", "Repo / fox", None, Kind::WorktreeSelect("wt-fox".into()));
        let empty = filter(&[check.clone(), wt.clone()], "");
        let ws = filter(&[check, wt], "   ");
        assert_eq!(ids(&empty), ids(&ws));
    }

    // Swift: nonMatchingItemsExcludedRegardlessOfType
    #[test]
    fn non_matching_excluded() {
        let check = item("global.check-for-updates", "Check for Updates", None, Kind::CheckForUpdates);
        let wt = item("worktree.fox.select", "Repo / fox", None, Kind::WorktreeSelect("wt-fox".into()));
        assert!(filter(&[check, wt], "zzz").is_empty());
    }

    // Swift: fuzzyMatchesSubtitleWhenLabelDoesNot
    #[test]
    fn matches_subtitle() {
        let it = item("worktree.fox.select", "Repo / fox", Some("main"), Kind::WorktreeSelect("wt-fox".into()));
        assert_eq!(ids(&filter(&[it.clone()], "main")), vec![it.id]);
    }

    // Swift: fuzzyMatchesMultiplePieces
    #[test]
    fn matches_multiple_pieces() {
        let it = item("worktree.fox.select", "Repo / fox", Some("main"), Kind::WorktreeSelect("wt-fox".into()));
        assert_eq!(ids(&filter(&[it.clone()], "repo main")), vec![it.id]);
    }

    // Swift: worktreeExactPrefixOutranksGlobalSubstringMatch
    #[test]
    fn worktree_exact_outranks_global_substring() {
        let open_settings = item("global.open-settings", "Open Settings", None, Kind::OpenSettings);
        let wt_open = item("worktree.open.select", "open", None, Kind::WorktreeSelect("wt-open".into()));
        let result = filter(&[open_settings, wt_open.clone()], "open");
        assert_eq!(result.first().map(|i| i.id.clone()), Some(wt_open.id));
    }

    // Swift: recencyBreaksFuzzyTiesWithinGroup
    #[test]
    fn recency_breaks_ties() {
        let now = 1_000_000.0_f64;
        let recent = item("global.recent", "Open", None, Kind::OpenRepository);
        let older = item("global.older", "Open", None, Kind::OpenSettings);
        let mut recency = HashMap::new();
        recency.insert(recent.id.clone(), now - 1.0 * 86_400.0);
        recency.insert(older.id.clone(), now - 10.0 * 86_400.0);
        let result = filter_items(&[older.clone(), recent.clone()], "open", &recency, now);
        assert_eq!(ids(&result), vec![recent.id, older.id]);
    }
}
```

- [ ] **Step 2: Run the tests to confirm they fail**

Run: `cd supacode-linux && cargo test -p supacode-core`
Expected: compiles, all `command_palette::filter::tests::*` FAIL with a panic from `todo!()`.

- [ ] **Step 3: Implement `filter_items` until green**

Replace the `todo!()` body with a real implementation. Port the ranking from `CommandPaletteFeature.filterItems` in the Swift reference — the algorithm there is the source of truth. The included tests pin the observable behavior:
- Empty/whitespace query → keep only items where `is_global() && !is_root_action()` (the contextual PR/CI actions), drop everything else.
- Non-empty query → split on whitespace into lowercase pieces; an item matches only if every piece is contained in `lowercase(title) + " " + lowercase(subtitle)`.
- Rank survivors by match quality (exact title > title-prefix > title-substring > subtitle-only), then shorter title, then more-recent recency timestamp, then `priority_tier`, with non-ghostty winning ghostty ties — matching the Swift ordering the tests assert.

Implement, then iterate until the next step passes. (If a subtle ordering test fails, re-read the corresponding Swift assertion and the Swift algorithm; do not guess.)

- [ ] **Step 4: Run the tests to confirm they pass**

Run: `cd supacode-linux && cargo test -p supacode-core`
Expected: all tests PASS.

- [ ] **Step 5: Port the remaining filterItems cases**

Translate the remaining `filterItems`/`commandPaletteItems` ranking tests from `supacodeTests/CommandPaletteFeatureTests.swift` (e.g. `queryRanksByFuzzyScoreAcrossAllItems`, `worktreeOutranksGlobalWhenBetterMatch`, `globalAndWorktreeItemsInterleavedByScore`, `multipleWorktreesCanAppearBeforeGlobalItems`, `priorityTierBreaksTiesAcrossItemTypes`, `recencyBreaksTiesAcrossItemTypes`, `supacodeItemsBeatGhosttyItemsWhenScoresTie`, `inputOrderDoesNotAffectScoreBasedRanking`) into the `tests` module, one `#[test]` each, using the exact expected values from the Swift assertions. Run `cargo test -p supacode-core` after each addition; fix `filter_items` as needed.

- [ ] **Step 6: Record the per-test porting checklist**

Create `supacode-linux/core/src/command_palette/PORTED.md` listing every Swift test name and its Rust counterpart (the Phase-1 "coverage parity" checklist starts here). Mark any Swift test intentionally skipped in Phase 0 (e.g. the `commandPaletteItems(from:)` builder tests that need `RepositoriesFeature.State`, which is not ported until Phase 1) with a reason.

- [ ] **Step 7: Commit**

```bash
git add core/src/command_palette/filter.rs core/src/command_palette/PORTED.md
git commit -m "feat(linux/core): port command-palette fuzzy filter + ranking with tests"
```

---

## Task 4: vte4 terminal in a libadwaita window (Spike A)

Stand up the visible bones: a libadwaita app window containing an `AdwTabView`; each tab hosts a `vte4::Terminal` running the user's shell; an action splits the current tab into two terminals via a `GtkPaned`.

**Files:**
- Create: `supacode-linux/app/Cargo.toml`
- Create: `supacode-linux/app/src/terminal.rs`
- Create: `supacode-linux/app/src/main.rs`

- [ ] **Step 1: Register the app crate in the workspace, then create its manifest**

First add `"app"` to `members` in `supacode-linux/Cargo.toml` so it reads `members = ["core", "app"]`. Then create the manifest.

`supacode-linux/app/Cargo.toml`:

```toml
[package]
name = "supacode-app"
version = "0.0.0"
edition.workspace = true
license.workspace = true

[dependencies]
gtk4.workspace = true
libadwaita.workspace = true
vte4.workspace = true
supacode-core = { path = "../core" }
```

- [ ] **Step 2: Write the terminal factory**

`supacode-linux/app/src/terminal.rs`:

```rust
use gtk4::prelude::*;
use vte4::prelude::*;
use vte4::{PtyFlags, Terminal};

/// Build a VTE terminal that spawns the user's login shell in `$HOME`.
pub fn new_shell_terminal() -> Terminal {
    let terminal = Terminal::new();
    terminal.set_vexpand(true);
    terminal.set_hexpand(true);

    let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".to_string());
    let home = std::env::var("HOME").unwrap_or_else(|_| "/".to_string());
    let argv: [&str; 1] = [shell.as_str()];

    // NOTE (spike): confirm this exact signature against the pinned vte4 docs
    // (`Terminal::spawn_async`) — the argument list has shifted across vte4 releases.
    terminal.spawn_async(
        PtyFlags::DEFAULT,
        Some(&home),
        &argv,
        &[],                       // inherit parent env
        gtk4::glib::SpawnFlags::DEFAULT,
        || {},                     // child setup
        -1,                        // timeout: no limit
        gtk4::gio::Cancellable::NONE,
        |_res| {},                 // spawn result callback
    );

    terminal
}

/// Wrap an existing terminal next to a new shell terminal in a horizontal split.
pub fn split_horizontally(existing: &Terminal) -> gtk4::Paned {
    let paned = gtk4::Paned::new(gtk4::Orientation::Horizontal);
    // Detach `existing` from its current parent before re-parenting (spike: real
    // app tracks the split tree; here we just demonstrate two live terminals).
    if let Some(parent) = existing.parent() {
        if let Some(b) = parent.downcast_ref::<gtk4::Box>() {
            b.remove(existing);
        }
    }
    paned.set_start_child(Some(existing));
    paned.set_end_child(Some(&new_shell_terminal()));
    paned
}
```

- [ ] **Step 3: Write the application bootstrap**

`supacode-linux/app/src/main.rs`:

```rust
mod terminal;

use gtk4::prelude::*;
use libadwaita as adw;
use adw::prelude::*;

fn main() {
    let app = adw::Application::builder()
        .application_id("app.supabit.supacode.linux")
        .build();

    app.connect_activate(build_ui);
    app.run();
}

fn build_ui(app: &adw::Application) {
    let tab_view = adw::TabView::new();

    let add_tab = {
        let tab_view = tab_view.clone();
        move || {
            let term = terminal::new_shell_terminal();
            let holder = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
            holder.append(&term);
            let page = tab_view.append(&holder);
            page.set_title("shell");
        }
    };

    // Two tabs to satisfy the acceptance criterion.
    add_tab();
    add_tab();

    let tab_bar = adw::TabBar::new();
    tab_bar.set_view(Some(&tab_view));

    let header = adw::HeaderBar::new();
    let new_tab_btn = gtk4::Button::from_icon_name("tab-new-symbolic");
    {
        let add_tab = add_tab.clone();
        new_tab_btn.connect_clicked(move |_| add_tab());
    }
    let split_btn = gtk4::Button::from_icon_name("view-dual-symbolic");
    {
        let tab_view = tab_view.clone();
        split_btn.connect_clicked(move |_| {
            if let Some(page) = tab_view.selected_page() {
                if let Ok(holder) = page.child().downcast::<gtk4::Box>() {
                    if let Some(child) = holder.first_child() {
                        if let Ok(term) = child.downcast::<vte4::Terminal>() {
                            holder.remove(&term);
                            holder.append(&terminal::split_horizontally(&term));
                        }
                    }
                }
            }
        });
    }
    header.pack_start(&new_tab_btn);
    header.pack_start(&split_btn);

    let content = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    content.append(&header);
    content.append(&tab_bar);
    content.append(&tab_view);

    let window = adw::ApplicationWindow::builder()
        .application(app)
        .default_width(1100)
        .default_height(720)
        .content(&content)
        .build();
    window.present();
}
```

- [ ] **Step 4: Build the app**

Run: `cd supacode-linux && cargo build -p supacode-app`
Expected: builds. If `spawn_async` or any widget setter signature mismatches the pinned crate, fix it against `cargo doc -p vte4 --open` / `gtk4` docs — resolving these exact signatures **is** the spike's job. Do not move on until it builds.

- [ ] **Step 5: Run, record a video while manipulating it, then watch the video to verify**

Run: `cd supacode-linux && cargo run -p supacode-app`

Record a screen **video** and manipulate the app on camera: open a second tab, type `echo hi` into each shell and confirm it echoes, then click the split button. Save it as `supacode-linux/docs/phase0-spike-a.mp4`.
- Wayland: `wf-recorder -f supacode-linux/docs/phase0-spike-a.mp4` (start before, Ctrl-C after).
- X11: `ffmpeg -f x11grab -framerate 30 -i :0.0 supacode-linux/docs/phase0-spike-a.mp4`.

Then **open the video and watch it**, confirming visually: two tabs each with a live prompt; `echo hi` echoes in both; the split shows two terminals side by side. Do not mark this step done from the code compiling alone — confirm the behavior from the recording.

- [ ] **Step 6: Commit**

```bash
git add app/Cargo.toml app/src/main.rs app/src/terminal.rs
git commit -m "feat(linux/app): vte4 terminal in libadwaita window with tabs + split (spike A)"
```

---

## Task 5: Phase 0 acceptance + velocity report

**Files:**
- Create: `supacode-linux/docs/phase-0-report.md`

- [ ] **Step 1: Run the full acceptance check**

```bash
cd supacode-linux
cargo test -p supacode-core            # Spike B: all ported palette tests green
cargo run -p supacode-app              # Spike A: terminal window, 2 tabs + 1 split (record + watch)
```
Expected: `cargo test` reports all passing; `supacode-linux/docs/phase0-spike-a.mp4` exists and, **on watching it**, visibly shows two tabs each with a live prompt, `echo hi` echoing in both, and a working side-by-side split.

- [ ] **Step 2: Write the velocity + findings report**

`supacode-linux/docs/phase-0-report.md` must record, with real numbers:
- Number of Swift `filterItems` tests ported vs total in `CommandPaletteFeatureTests.swift`, and time spent → **LOC/day and tests/day port velocity**.
- Any place the Relm4/TCA mapping or the vte4/gtk4 API diverged from the design's assumptions (e.g. `spawn_async` signature, libadwaita version features).
- A go/no-go recommendation for Phase 1 with the schedule implied by the measured velocity against the ~12K-LOC estimate.

- [ ] **Step 3: Commit**

```bash
git add docs/phase-0-report.md docs/phase0-spike-a.*
git commit -m "docs(linux): phase 0 acceptance + port-velocity report"
```

---

## Self-Review

**Spec coverage (Phase 0 only):** Spike A (Task 4) — vte4 terminal in libadwaita with tabs + split; covered. Spike B (Tasks 2–3) — port one real reducer slice + its tests; covered. Acceptance gate (`cargo test` green + recorded terminal demo + velocity measured) — Task 5; covered. Phases 1–4 are explicitly out of scope and deferred to their own plans.

**Placeholder scan:** The only deliberately-open step is Task 3 Step 3 (implement `filter_items` to green) and Task 4 Step 4 (confirm exact vte4 signature) — both are the genuine work of a *spike* and are bounded by concrete, included tests / a concrete build target, not vague "handle edge cases" placeholders. The ranking contract is pinned by translated tests with exact expected values.

**Type consistency:** `CommandPaletteItem`, `Kind`, `DEFAULT_PRIORITY_TIER`, `filter_items(items, query, recency, now)`, `new_shell_terminal()`, and `split_horizontally()` are used with the same signatures everywhere they appear across Tasks 2–5.

---

## Execution Handoff

Plan complete and saved to `docs/superpowers/plans/2026-06-27-supacode-linux-phase-0.md`. Two execution options:

1. **Subagent-Driven (recommended)** — a fresh subagent per task with review between tasks. Note: Tasks 4–5 require a Linux desktop session to run `cargo run` and capture the demo; a subagent without a display can complete Tasks 1–3 (pure `core`, headless) but must hand Tasks 4–5 to a human-attended run.
2. **Inline Execution** — execute tasks in this session with checkpoints.

Which approach?
