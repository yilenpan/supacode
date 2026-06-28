# Command Palette — Swift → Rust port checklist

Source of truth: `supacode/Features/CommandPalette/Reducer/CommandPaletteFeature.swift`
(`filterItems` + the `CommandPaletteFuzzyScorer`) and its spec
`supacodeTests/CommandPaletteFeatureTests.swift`.

This file tracks coverage parity between the Swift XCTest/Swift-Testing cases and
their Rust `#[test]` counterparts in `filter.rs`. It starts the Phase-1 parity
checklist; the builder cases below are intentionally deferred to Phase 1.

## Ported — `filterItems` ranking/filtering tests (Phase 0)

All 20 ranking-focused Swift tests are ported. Any `Kind.ghosttyCommand` /
`ghostty.*` id in a Swift case becomes `Kind::TerminalCommand` / `terminal.*`
(terminal-agnostic rename); the ranking semantics are identical.

| Swift test (`CommandPaletteFeatureTests`)                 | Rust test (`filter.rs::tests`)                                 |
| --------------------------------------------------------- | ------------------------------------------------------------- |
| `emptyQueryHidesGhosttyCommands`                          | `empty_query_hides_terminal_commands_but_keeps_pr_actions`    |
| `emptyQueryStillHidesRootActionsAndWorktrees`             | `empty_query_hides_root_actions_and_worktrees`                |
| `whitespaceOnlyQueryTreatedAsEmpty`                       | `whitespace_only_query_equals_empty`                          |
| `showsGlobalItemsWhenQueryEmpty`                          | `shows_global_items_when_query_empty`                         |
| `nonMatchingItemsExcludedRegardlessOfType`                | `non_matching_excluded`                                       |
| `fuzzyMatchesSubtitleWhenLabelDoesNot`                    | `matches_subtitle`                                            |
| `fuzzyMatchesMultiplePieces`                              | `matches_multiple_pieces`                                     |
| `worktreeExactPrefixOutranksGlobalSubstringMatch`         | `worktree_exact_outranks_global_substring`                    |
| `recencyBreaksFuzzyTiesWithinGroup`                       | `recency_breaks_ties`                                         |
| `queryRanksByFuzzyScoreAcrossAllItems`                    | `query_ranks_by_fuzzy_score_across_all_items`                 |
| `fuzzyRanksPrefixAndShorterLabelFirst`                    | `fuzzy_ranks_prefix_and_shorter_label_first`                  |
| `worktreeOutranksGlobalWhenBetterMatch`                   | `worktree_outranks_global_when_better_match`                  |
| `globalAndWorktreeItemsInterleavedByScore`                | `global_and_worktree_items_interleaved_by_score`              |
| `multipleWorktreesCanAppearBeforeGlobalItems`             | `multiple_worktrees_can_appear_before_global_items`           |
| `priorityTierBreaksTiesAcrossItemTypes`                   | `priority_tier_breaks_ties_across_item_types`                 |
| `recencyBreaksTiesAcrossItemTypes`                        | `recency_breaks_ties_across_item_types`                       |
| `supacodeItemsBeatGhosttyItemsWhenScoresTie`              | `supacode_items_beat_terminal_items_when_scores_tie`          |
| `worktreeWithLabelMatchOutranksGlobalWithDescriptionMatch`| `worktree_with_label_match_outranks_global_with_description_match` |
| `shorterWorktreeLabelWinsOverLongerGlobalLabel`           | `shorter_worktree_label_wins_over_longer_global_label`        |
| `inputOrderDoesNotAffectScoreBasedRanking`                | `input_order_does_not_affect_score_based_ranking`             |

## Skipped — `commandPaletteItems(from:)` builder tests (deferred to Phase 1)

These construct a `RepositoriesFeature.State` (repositories, worktrees, sidebar
buckets, pull-request rollups, scripts) and assert on the *item builder*
(`commandPaletteItems` / `globalActionItems` / `pullRequestItems` / `scriptItems`
/ `renameBranchItem` / `recencyRetentionIDs`). None of that state machine is
ported in Phase 0 — only the pure `filter_items` ranking is. They will be ported
once `RepositoriesFeature.State` lands in Phase 1.

- `commandPaletteItems_onlyGlobalWhenEmpty`
- `commandPaletteItems_skipsPendingAndDeletingWorktrees`
- `commandPaletteItems_includeGhosttyCommandsWhenWorktreeSelected`
- `commandPaletteItems_includesRenameBranchOnlyForSelectedWorktree`
- `commandPaletteItems_omitsRenameBranchForDetachedHeadSelection`
- `commandPaletteItems_includesRenameBranchForMainWorktreeSelection`
- `commandPaletteItems_omitGhosttyCommandsWithoutSelectedWorktree`
- `commandPaletteItems_omitsSubActionsForMainWorktree`
- `commandPaletteItems_omitsSubActionsForNonMainWorktree`
- `commandPaletteItems_trimsDetailToNil`
- `commandPaletteItems_keepsFullWorktreeName`
- `commandPaletteItems_respectsRowOrderWithinRepository`
- `commandPaletteItems_respectsRepositoryOrder`
- `commandPaletteDraftActionRanksFirst` (builder + filter; needs PR rollup state)
- `commandPaletteFailingActionRanksFirst`
- `commandPaletteFailingActionFallsBackToLogsWhenCheckURLMissing`
- `commandPaletteMergeActionRanksFirstWhenMergeable`
- `commandPaletteShowsCloseActionForOpenPullRequest`
- `commandPaletteDoesNotShowCloseActionForMergedPullRequest`
- `commandPaletteDoesNotShowMergeActionWhenBlocked`
- `commandPaletteItems_includesRunItemsForConfiguredScripts`
- `commandPaletteItems_showsStopForRunningScripts`
- `commandPaletteItems_surfacesEmptyCommandScriptsAsConfigure`
- `commandPaletteItems_excludesScriptsWithoutSelectedWorktree`
- `recencyRetentionIDs_includesScriptIDs`

## Skipped — TCA reducer tests (deferred to Phase 1, reducer not ported)

These drive `CommandPaletteFeature` (the TCA `@Reducer`) via `TestStore` —
binding/selection/recency-write/delegate behavior — which is out of scope for the
pure `core` filter slice.

- `queryKeepsSelectionWhenEmpty`
- `activateDispatchesDelegateAndUpdatesRecency`
- `activateGhosttyCommandDispatchesDelegate`
