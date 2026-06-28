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
