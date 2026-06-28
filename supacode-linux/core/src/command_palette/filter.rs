use super::{CommandPaletteItem, DEFAULT_PRIORITY_TIER};
use std::cmp::Ordering;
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
    // `String.trimmingCharacters(in: .whitespacesAndNewlines)`.
    let trimmed = query.trim();
    if trimmed.is_empty() {
        // Empty query: keep only the contextual global actions (PR/CI/etc.), drop
        // root actions and worktrees, then order them by tier/recency.
        let visible: Vec<&CommandPaletteItem> = items
            .iter()
            .filter(|item| item.is_global() && !item.is_root_action())
            .collect();
        return prioritize_items(&visible, recency, now);
    }
    let scorer = FuzzyScorer::new(trimmed, recency, now, true);
    scorer.ranked_items(items)
}

// MARK: - Empty-query prioritization.

/// Port of `prioritizeItems(items:recencyByID:now:)`.
fn prioritize_items(
    items: &[&CommandPaletteItem],
    recency: &HashMap<String, f64>,
    now: f64,
) -> Vec<CommandPaletteItem> {
    struct Scored<'a> {
        item: &'a CommandPaletteItem,
        index: usize,
        recency: f64,
    }
    let mut scored: Vec<Scored> = items
        .iter()
        .enumerate()
        .map(|(index, &item)| Scored {
            item,
            index,
            recency: recency_score(item, recency, now),
        })
        .collect();
    scored.sort_by(|left, right| {
        if left.item.priority_tier != right.item.priority_tier {
            return left.item.priority_tier.cmp(&right.item.priority_tier);
        }
        if left.item.priority_tier < DEFAULT_PRIORITY_TIER && left.recency != right.recency {
            // Higher recency first.
            return right
                .recency
                .partial_cmp(&left.recency)
                .unwrap_or(Ordering::Equal);
        }
        left.index.cmp(&right.index)
    });
    scored.into_iter().map(|s| s.item.clone()).collect()
}

/// Port of `commandPaletteRecencyScore(_:recencyByID:now:)`.
fn recency_score(item: &CommandPaletteItem, recency: &HashMap<String, f64>, now: f64) -> f64 {
    match recency.get(&item.id) {
        None => 0.0,
        Some(&last_activated) => {
            let age_seconds = (now - last_activated).max(0.0);
            let age_days = age_seconds / 86_400.0;
            let capped_age_days = age_days.min(30.0);
            0.5_f64.powf(capped_age_days / 7.0)
        }
    }
}

// MARK: - Fuzzy scorer (port of `CommandPaletteFuzzyScorer`).

const LABEL_PREFIX_SCORE_THRESHOLD: i64 = 1 << 17;
const LABEL_SCORE_THRESHOLD: i64 = 1 << 16;

#[derive(Clone, Copy)]
struct Match {
    start: i64,
    end: i64,
}

struct ItemScore {
    score: i64,
    label_match: Option<Vec<Match>>,
    description_match: Option<Vec<Match>>,
}

struct QueryPiece {
    normalized: Vec<char>,
    normalized_lower: Vec<char>,
    expect_contiguous_match: bool,
}

struct PreparedQuery {
    piece: QueryPiece,
    values: Option<Vec<QueryPiece>>,
}

struct ScoredItem {
    item: CommandPaletteItem,
    score: ItemScore,
    recency_score: f64,
    index: usize,
}

struct FuzzyScorer<'a> {
    query: PreparedQuery,
    allow_non_contiguous_matches: bool,
    recency: &'a HashMap<String, f64>,
    now: f64,
}

impl<'a> FuzzyScorer<'a> {
    fn new(
        query: &str,
        recency: &'a HashMap<String, f64>,
        now: f64,
        allow_non_contiguous_matches: bool,
    ) -> Self {
        FuzzyScorer {
            query: prepare_query(query),
            allow_non_contiguous_matches,
            recency,
            now,
        }
    }

    fn ranked_items(&self, items: &[CommandPaletteItem]) -> Vec<CommandPaletteItem> {
        let mut scored: Vec<ScoredItem> = Vec::new();
        for (index, item) in items.iter().enumerate() {
            let score = self.score_item(item);
            if score.score > 0 {
                let recency = recency_score(item, self.recency, self.now);
                scored.push(ScoredItem {
                    item: item.clone(),
                    score,
                    recency_score: recency,
                    index,
                });
            }
        }
        scored.sort_by(|a, b| match compare(a, b) {
            c if c < 0 => Ordering::Less,
            c if c > 0 => Ordering::Greater,
            _ => Ordering::Equal,
        });
        scored.into_iter().map(|s| s.item).collect()
    }

    fn score_item(&self, item: &CommandPaletteItem) -> ItemScore {
        if self.query.piece.normalized.is_empty() {
            return ItemScore {
                score: 0,
                label_match: None,
                description_match: None,
            };
        }

        let label: Vec<char> = item.title.chars().collect();
        let description: Option<Vec<char>> = item.subtitle.as_ref().map(|s| s.chars().collect());
        let description_ref = description.as_deref();

        if let Some(values) = &self.query.values {
            if !values.is_empty() {
                return self.score_item_multiple(&label, description_ref, values);
            }
        }

        self.score_item_single(&label, description_ref, &self.query.piece)
    }

    fn score_item_multiple(
        &self,
        label: &[char],
        description: Option<&[char]>,
        query: &[QueryPiece],
    ) -> ItemScore {
        let mut total_score = 0i64;
        let mut total_label_matches: Vec<Match> = Vec::new();
        let mut total_description_matches: Vec<Match> = Vec::new();

        for piece in query {
            let score = self.score_item_single(label, description, piece);
            if score.score == 0 {
                return ItemScore {
                    score: 0,
                    label_match: None,
                    description_match: None,
                };
            }
            total_score += score.score;
            if let Some(label_match) = score.label_match {
                total_label_matches.extend(label_match);
            }
            if let Some(description_match) = score.description_match {
                total_description_matches.extend(description_match);
            }
        }

        ItemScore {
            score: total_score,
            label_match: normalize_matches(&total_label_matches),
            description_match: normalize_matches(&total_description_matches),
        }
    }

    fn score_item_single(
        &self,
        label: &[char],
        description: Option<&[char]>,
        query: &QueryPiece,
    ) -> ItemScore {
        let allow = self.allow_non_contiguous_matches && !query.expect_contiguous_match;
        let (label_score, label_positions) = score_fuzzy(label, query, allow);
        if label_score > 0 {
            if let Some(label_prefix_match) = matches_prefix(&query.normalized_lower, label) {
                let prefix_length_boost =
                    ((query.normalized.len() as f64 / label.len() as f64) * 100.0).round() as i64;
                let base_score = LABEL_PREFIX_SCORE_THRESHOLD + prefix_length_boost;
                return ItemScore {
                    score: base_score + label_score,
                    label_match: Some(label_prefix_match),
                    description_match: None,
                };
            }
            let base_score = LABEL_SCORE_THRESHOLD;
            return ItemScore {
                score: base_score + label_score,
                label_match: Some(create_matches(&label_positions)),
                description_match: None,
            };
        }

        if let Some(description) = description {
            let description_prefix_length = description.len() as i64;
            let mut description_and_label: Vec<char> =
                Vec::with_capacity(description.len() + label.len());
            description_and_label.extend_from_slice(description);
            description_and_label.extend_from_slice(label);
            let (label_description_score, label_description_positions) =
                score_fuzzy(&description_and_label, query, allow);
            if label_description_score > 0 {
                let label_description_matches = create_matches(&label_description_positions);
                let mut label_match: Vec<Match> = Vec::new();
                let mut description_match: Vec<Match> = Vec::new();

                for m in label_description_matches {
                    if m.start < description_prefix_length && m.end > description_prefix_length {
                        label_match.push(Match {
                            start: 0,
                            end: m.end - description_prefix_length,
                        });
                        description_match.push(Match {
                            start: m.start,
                            end: description_prefix_length,
                        });
                    } else if m.start >= description_prefix_length {
                        label_match.push(Match {
                            start: m.start - description_prefix_length,
                            end: m.end - description_prefix_length,
                        });
                    } else {
                        description_match.push(m);
                    }
                }

                return ItemScore {
                    score: label_description_score,
                    label_match: Some(label_match),
                    description_match: Some(description_match),
                };
            }
        }

        ItemScore {
            score: 0,
            label_match: None,
            description_match: None,
        }
    }
}

/// Port of `CommandPaletteFuzzyScorer.compare(_:_:)`. Returns < 0 if `a` should be
/// ordered before `b`, > 0 if after, 0 if equal.
fn compare(a: &ScoredItem, b: &ScoredItem) -> i64 {
    let score_a = a.score.score;
    let score_b = b.score.score;

    if score_a > LABEL_SCORE_THRESHOLD || score_b > LABEL_SCORE_THRESHOLD {
        if score_a != score_b {
            return if score_a > score_b { -1 } else { 1 };
        }
        if score_a < LABEL_PREFIX_SCORE_THRESHOLD && score_b < LABEL_PREFIX_SCORE_THRESHOLD {
            let compared_by_match_length =
                compare_by_match_length(&a.score.label_match, &b.score.label_match);
            if compared_by_match_length != 0 {
                return compared_by_match_length;
            }
        }
        let label_a = a.item.title.chars().count() as i64;
        let label_b = b.item.title.chars().count() as i64;
        if label_a != label_b {
            return label_a - label_b;
        }
    }

    if score_a != score_b {
        return if score_a > score_b { -1 } else { 1 };
    }

    let a_has_label_matches = !label_match_is_empty(&a.score.label_match);
    let b_has_label_matches = !label_match_is_empty(&b.score.label_match);
    if a_has_label_matches && !b_has_label_matches {
        return -1;
    }
    if b_has_label_matches && !a_has_label_matches {
        return 1;
    }

    if let (Some(distance_a), Some(distance_b)) = (match_distance(a), match_distance(b)) {
        if distance_a != distance_b {
            return if distance_b > distance_a { -1 } else { 1 };
        }
    }

    if a.item.priority_tier != b.item.priority_tier {
        return if a.item.priority_tier < b.item.priority_tier {
            -1
        } else {
            1
        };
    }

    if a.recency_score != b.recency_score {
        return if a.recency_score > b.recency_score {
            -1
        } else {
            1
        };
    }

    let fallback = fallback_compare(&a.item, &b.item);
    if fallback != 0 {
        return fallback;
    }

    a.index as i64 - b.index as i64
}

fn label_match_is_empty(matches: &Option<Vec<Match>>) -> bool {
    match matches {
        Some(v) => v.is_empty(),
        None => true,
    }
}

/// Port of `matchDistance(_:)`.
fn match_distance(item: &ScoredItem) -> Option<i64> {
    let mut match_start: i64 = -1;
    let mut match_end: i64 = -1;

    let description_nonempty = item
        .score
        .description_match
        .as_ref()
        .is_some_and(|m| !m.is_empty());
    let label_nonempty = item
        .score
        .label_match
        .as_ref()
        .is_some_and(|m| !m.is_empty());

    if description_nonempty {
        match_start = item.score.description_match.as_ref().unwrap()[0].start;
    } else if label_nonempty {
        match_start = item.score.label_match.as_ref().unwrap()[0].start;
    }

    if label_nonempty {
        let label_match = item.score.label_match.as_ref().unwrap();
        match_end = label_match[label_match.len() - 1].end;
        if description_nonempty {
            if let Some(description) = &item.item.subtitle {
                match_end += description.chars().count() as i64;
            }
        }
    } else if description_nonempty {
        let description_match = item.score.description_match.as_ref().unwrap();
        match_end = description_match[description_match.len() - 1].end;
    }

    if match_start == -1 {
        return None;
    }
    Some(match_end - match_start)
}

/// Port of `compareByMatchLength(_:_:)`.
fn compare_by_match_length(a: &Option<Vec<Match>>, b: &Option<Vec<Match>>) -> i64 {
    let (matches_a, matches_b) = match (a, b) {
        (Some(x), Some(y)) => (x, y),
        _ => return 0,
    };
    if matches_a.is_empty() && matches_b.is_empty() {
        return 0;
    }
    if matches_b.is_empty() {
        return -1;
    }
    if matches_a.is_empty() {
        return 1;
    }

    let match_length_a = matches_a[matches_a.len() - 1].end - matches_a[0].start;
    let match_length_b = matches_b[matches_b.len() - 1].end - matches_b[0].start;

    if match_length_a == match_length_b {
        return 0;
    }
    if match_length_b < match_length_a {
        1
    } else {
        -1
    }
}

/// Port of `fallbackCompare(_:_:)`.
fn fallback_compare(a: &CommandPaletteItem, b: &CommandPaletteItem) -> i64 {
    let label_a = a.title.chars().count() as i64;
    let label_b = b.title.chars().count() as i64;
    let description_a = a.subtitle.as_ref().map_or(0, |s| s.chars().count()) as i64;
    let description_b = b.subtitle.as_ref().map_or(0, |s| s.chars().count()) as i64;

    let label_description_a_length = label_a + description_a;
    let label_description_b_length = label_b + description_b;

    if label_description_a_length != label_description_b_length {
        return label_description_a_length - label_description_b_length;
    }

    if a.title != b.title {
        return compare_strings(&a.title, &b.title);
    }

    if let (Some(sub_a), Some(sub_b)) = (&a.subtitle, &b.subtitle) {
        if sub_a != sub_b {
            return compare_strings(sub_a, sub_b);
        }
    }

    0
}

/// Approximates Swift's `localizedStandardCompare`. Only reached as a deep
/// tiebreaker (equal score / match presence / distance / tier / recency / total
/// length), which none of the ported tests exercise; for ASCII content this
/// case-insensitive-then-case-sensitive ordering is a faithful stand-in.
fn compare_strings(a: &str, b: &str) -> i64 {
    match a.to_lowercase().cmp(&b.to_lowercase()) {
        Ordering::Less => -1,
        Ordering::Greater => 1,
        Ordering::Equal => match a.cmp(b) {
            Ordering::Less => -1,
            Ordering::Greater => 1,
            Ordering::Equal => 0,
        },
    }
}

// MARK: - Fuzzy scoring primitives.

/// Port of `scoreFuzzy(target:query:allowNonContiguousMatches:)`.
fn score_fuzzy(
    target: &[char],
    query: &QueryPiece,
    allow_non_contiguous_matches: bool,
) -> (i64, Vec<usize>) {
    if target.is_empty() || query.normalized.is_empty() {
        return (0, Vec::new());
    }
    if target.len() < query.normalized.len() {
        return (0, Vec::new());
    }
    let target_lower = lowercased(target);
    do_score_fuzzy(
        &query.normalized,
        &query.normalized_lower,
        target,
        &target_lower,
        allow_non_contiguous_matches,
    )
}

/// Port of `doScoreFuzzy(...)` (the VS Code fuzzy DP).
fn do_score_fuzzy(
    query: &[char],
    query_lower: &[char],
    target: &[char],
    target_lower: &[char],
    allow_non_contiguous_matches: bool,
) -> (i64, Vec<usize>) {
    let query_length = query.len();
    let target_length = target.len();
    let mut scores = vec![0i64; query_length * target_length];
    let mut matches = vec![0i64; query_length * target_length];

    for query_index in 0..query_length {
        let query_index_offset = query_index * target_length;
        let query_index_gt_null = query_index > 0;
        let query_char_at_index = query[query_index];
        let query_lower_char_at_index = query_lower[query_index];

        for target_index in 0..target_length {
            let target_index_gt_null = target_index > 0;

            let current_index = query_index_offset + target_index;

            let left_score = if target_index_gt_null {
                scores[current_index - 1]
            } else {
                0
            };
            let (diag_score, matches_sequence_length) =
                if query_index_gt_null && target_index_gt_null {
                    let diag_index = (query_index - 1) * target_length + (target_index - 1);
                    (scores[diag_index], matches[diag_index])
                } else {
                    (0, 0)
                };

            let score = if diag_score != 0 && query_index_gt_null {
                compute_char_score(
                    query_char_at_index,
                    query_lower_char_at_index,
                    target,
                    target_lower,
                    target_index,
                    matches_sequence_length,
                )
            } else if query_index_gt_null {
                0
            } else {
                compute_char_score(
                    query_char_at_index,
                    query_lower_char_at_index,
                    target,
                    target_lower,
                    target_index,
                    matches_sequence_length,
                )
            };

            let is_valid_score = score > 0 && diag_score + score >= left_score;

            if is_valid_score
                && (allow_non_contiguous_matches
                    || query_index_gt_null
                    || starts_with(target_lower, query_lower, target_index))
            {
                matches[current_index] = matches_sequence_length + 1;
                scores[current_index] = diag_score + score;
            } else {
                matches[current_index] = 0;
                scores[current_index] = left_score;
            }
        }
    }

    let mut positions: Vec<usize> = Vec::new();
    let mut query_index = query_length as i64 - 1;
    let mut target_index = target_length as i64 - 1;
    while query_index >= 0 && target_index >= 0 {
        let current_index = (query_index as usize) * target_length + (target_index as usize);
        if matches[current_index] == 0 {
            target_index -= 1;
        } else {
            positions.push(target_index as usize);
            query_index -= 1;
            target_index -= 1;
        }
    }

    positions.reverse();
    let final_score = scores[query_length * target_length - 1];
    (final_score, positions)
}

/// Port of `computeCharScore(_:)`.
fn compute_char_score(
    query_char: char,
    query_lower_char: char,
    target: &[char],
    target_lower: &[char],
    target_index: usize,
    matches_sequence_length: i64,
) -> i64 {
    if !consider_as_equal(query_lower_char, target_lower[target_index]) {
        return 0;
    }

    let mut score: i64 = 1;

    if matches_sequence_length > 0 {
        score += matches_sequence_length.min(3) * 6;
        score += (matches_sequence_length - 3).max(0) * 3;
    }

    if query_char == target[target_index] {
        score += 1;
    }

    if target_index == 0 {
        score += 8;
    } else {
        let separator_bonus = score_separator_at_pos(target[target_index - 1]);
        if separator_bonus > 0 {
            score += separator_bonus;
        } else if target[target_index].is_uppercase() && matches_sequence_length == 0 {
            score += 2;
        }
    }

    score
}

fn consider_as_equal(lhs: char, rhs: char) -> bool {
    if lhs == rhs {
        return true;
    }
    if lhs == '/' || lhs == '\\' {
        return rhs == '/' || rhs == '\\';
    }
    false
}

fn score_separator_at_pos(c: char) -> i64 {
    match c {
        '/' | '\\' => 5,
        '_' | '-' | '.' | ' ' | '\'' | '"' | ':' => 4,
        _ => 0,
    }
}

fn starts_with(target: &[char], query: &[char], index: usize) -> bool {
    if index + query.len() > target.len() {
        return false;
    }
    for query_index in 0..query.len() {
        if target[index + query_index] != query[query_index] {
            return false;
        }
    }
    true
}

/// Port of `createMatches(_:)`. Replicates the Swift optional-binding semantics
/// where the merge of a contiguous run uses the *outer* `lastMatch` (which is
/// only ever advanced in the non-merge branch).
fn create_matches(offsets: &[usize]) -> Vec<Match> {
    let mut matches: Vec<Match> = Vec::new();
    let mut last_match: Option<Match> = None;

    for &position in offsets {
        let position = position as i64;
        match last_match {
            Some(lm) if lm.end == position => {
                let mut updated = lm;
                updated.end += 1;
                let last = matches.len() - 1;
                matches[last] = updated;
                // Outer `last_match` is intentionally not advanced (mirrors Swift).
            }
            _ => {
                let m = Match {
                    start: position,
                    end: position + 1,
                };
                matches.push(m);
                last_match = Some(m);
            }
        }
    }

    matches
}

/// Port of `normalizeMatches(_:)`.
fn normalize_matches(matches: &[Match]) -> Option<Vec<Match>> {
    if matches.is_empty() {
        return None;
    }

    let mut sorted = matches.to_vec();
    sorted.sort_by_key(|a| a.start);

    let mut normalized: Vec<Match> = Vec::new();
    let mut current: Option<Match> = None;

    for m in sorted {
        if let Some(existing) = current {
            if match_overlaps(existing, m) {
                let merged = Match {
                    start: existing.start.min(m.start),
                    end: existing.end.max(m.end),
                };
                current = Some(merged);
                let last = normalized.len() - 1;
                normalized[last] = merged;
                continue;
            }
        }
        current = Some(m);
        normalized.push(m);
    }

    Some(normalized)
}

fn match_overlaps(a: Match, b: Match) -> bool {
    if a.end < b.start {
        return false;
    }
    if b.end < a.start {
        return false;
    }
    true
}

/// Port of `matchesPrefix(query:target:)`.
fn matches_prefix(query_lower: &[char], target: &[char]) -> Option<Vec<Match>> {
    let target_lower = lowercased(target);
    if target_lower.len() < query_lower.len() {
        return None;
    }
    for i in 0..query_lower.len() {
        if target_lower[i] != query_lower[i] {
            return None;
        }
    }
    Some(vec![Match {
        start: 0,
        end: query_lower.len() as i64,
    }])
}

/// Per-character lowercasing keeps the lowercased array length-aligned with its
/// source (the DP indexes both in parallel); ASCII-identical to Swift's
/// `String.lowercased()`.
fn lowercased(chars: &[char]) -> Vec<char> {
    chars
        .iter()
        .map(|c| c.to_lowercase().next().unwrap_or(*c))
        .collect()
}

// MARK: - Query preparation (port of `prepareQuery` / `normalizeQuery`).

fn prepare_query(original: &str) -> PreparedQuery {
    let expect_contiguous_match = query_expects_exact_match(original);
    let (normalized, normalized_lower) = normalize_query(original);
    let piece = QueryPiece {
        normalized,
        normalized_lower,
        expect_contiguous_match,
    };

    // `original.split(separator: " ")` omits empty subsequences.
    let split_pieces: Vec<&str> = original.split(' ').filter(|s| !s.is_empty()).collect();
    let mut values: Vec<QueryPiece> = Vec::new();
    if split_pieces.len() > 1 {
        for piece_value in split_pieces {
            let expect_exact_match_piece = query_expects_exact_match(piece_value);
            let (normalized_piece, normalized_piece_lower) = normalize_query(piece_value);
            if normalized_piece.is_empty() {
                continue;
            }
            values.push(QueryPiece {
                normalized: normalized_piece,
                normalized_lower: normalized_piece_lower,
                expect_contiguous_match: expect_exact_match_piece,
            });
        }
    }

    PreparedQuery {
        piece,
        values: if values.is_empty() {
            None
        } else {
            Some(values)
        },
    }
}

fn normalize_query(original: &str) -> (Vec<char>, Vec<char>) {
    // Replace `\` with `/`.
    let path_normalized: Vec<char> = original
        .chars()
        .map(|c| if c == '\\' { '/' } else { c })
        .collect();

    let mut normalized: Vec<char> = Vec::with_capacity(path_normalized.len());
    for c in path_normalized {
        if c == '*' || c == '…' || c == '"' || c.is_whitespace() {
            continue;
        }
        normalized.push(c);
    }

    if normalized.len() > 1 && normalized.last() == Some(&'#') {
        normalized.pop();
    }

    let normalized_lower = lowercased(&normalized);
    (normalized, normalized_lower)
}

fn query_expects_exact_match(query: &str) -> bool {
    query.starts_with('"') && query.ends_with('"')
}

#[cfg(test)]
mod tests {
    use super::super::Kind;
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
        let check = item(
            "global.check-for-updates",
            "Check for Updates",
            None,
            Kind::CheckForUpdates,
        );
        let wt = item(
            "worktree.fox.select",
            "Repo / fox",
            None,
            Kind::WorktreeSelect("wt-fox".into()),
        );
        let pr = CommandPaletteItem::with_tier(
            "pr.open",
            "Open PR on GitHub",
            Some("PR title".into()),
            Kind::OpenPullRequest("wt-1".into()),
            2,
        );
        let result = filter(&[check.clone(), wt.clone(), pr.clone()], "");
        assert!(!result.iter().any(|i| i.id == check.id));
        assert!(!result.iter().any(|i| i.id == wt.id));
        assert!(result.iter().any(|i| i.id == pr.id));
    }

    // Swift: whitespaceOnlyQueryTreatedAsEmpty
    #[test]
    fn whitespace_only_query_equals_empty() {
        let check = item(
            "global.check-for-updates",
            "Check for Updates",
            None,
            Kind::CheckForUpdates,
        );
        let wt = item(
            "worktree.fox.select",
            "Repo / fox",
            None,
            Kind::WorktreeSelect("wt-fox".into()),
        );
        let empty = filter(&[check.clone(), wt.clone()], "");
        let ws = filter(&[check, wt], "   ");
        assert_eq!(ids(&empty), ids(&ws));
    }

    // Swift: showsGlobalItemsWhenQueryEmpty
    #[test]
    fn shows_global_items_when_query_empty() {
        let open_settings = item(
            "global.open-settings",
            "Open Settings",
            None,
            Kind::OpenSettings,
        );
        let new_worktree = item(
            "global.new-worktree",
            "New Worktree",
            None,
            Kind::NewWorktree,
        );
        let select_fox = item(
            "worktree.fox.select",
            "Repo / fox",
            Some("main"),
            Kind::WorktreeSelect("wt-fox".into()),
        );
        let archive_fox = item(
            "worktree.fox.archive",
            "Repo / fox",
            Some("Archive Worktree - main"),
            Kind::ArchiveWorktree("wt-fox".into(), "repo-fox".into()),
        );
        let remove_fox = item(
            "worktree.fox.remove",
            "Repo / fox",
            Some("Remove Worktree - main"),
            Kind::RemoveWorktree("wt-fox".into(), "repo-fox".into()),
        );
        let result = filter(
            &[
                open_settings,
                new_worktree,
                select_fox,
                archive_fox,
                remove_fox,
            ],
            "",
        );
        assert!(result.is_empty());
    }

    // Swift: nonMatchingItemsExcludedRegardlessOfType
    #[test]
    fn non_matching_excluded() {
        let check = item(
            "global.check-for-updates",
            "Check for Updates",
            None,
            Kind::CheckForUpdates,
        );
        let wt = item(
            "worktree.fox.select",
            "Repo / fox",
            None,
            Kind::WorktreeSelect("wt-fox".into()),
        );
        assert!(filter(&[check, wt], "zzz").is_empty());
    }

    // Swift: fuzzyMatchesSubtitleWhenLabelDoesNot
    #[test]
    fn matches_subtitle() {
        let it = item(
            "worktree.fox.select",
            "Repo / fox",
            Some("main"),
            Kind::WorktreeSelect("wt-fox".into()),
        );
        assert_eq!(ids(&filter(std::slice::from_ref(&it), "main")), vec![it.id]);
    }

    // Swift: fuzzyMatchesMultiplePieces
    #[test]
    fn matches_multiple_pieces() {
        let it = item(
            "worktree.fox.select",
            "Repo / fox",
            Some("main"),
            Kind::WorktreeSelect("wt-fox".into()),
        );
        assert_eq!(
            ids(&filter(std::slice::from_ref(&it), "repo main")),
            vec![it.id]
        );
    }

    // Swift: worktreeExactPrefixOutranksGlobalSubstringMatch
    #[test]
    fn worktree_exact_outranks_global_substring() {
        let open_settings = item(
            "global.open-settings",
            "Open Settings",
            None,
            Kind::OpenSettings,
        );
        let wt_open = item(
            "worktree.open.select",
            "open",
            None,
            Kind::WorktreeSelect("wt-open".into()),
        );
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

    // Swift: queryRanksByFuzzyScoreAcrossAllItems
    #[test]
    fn query_ranks_by_fuzzy_score_across_all_items() {
        let open_settings = item(
            "global.open-settings",
            "Open Settings",
            None,
            Kind::OpenSettings,
        );
        let select_settings = item(
            "worktree.settings.select",
            "Repo / settings",
            Some("main"),
            Kind::WorktreeSelect("wt-settings".into()),
        );
        let result = filter(&[select_settings.clone(), open_settings.clone()], "set");
        assert_eq!(ids(&result), vec![select_settings.id, open_settings.id]);
    }

    // Swift: fuzzyRanksPrefixAndShorterLabelFirst
    #[test]
    fn fuzzy_ranks_prefix_and_shorter_label_first() {
        let short = item(
            "worktree.set.select",
            "Set",
            None,
            Kind::WorktreeSelect("wt-set".into()),
        );
        let long = item(
            "worktree.settings.select",
            "Settings",
            None,
            Kind::WorktreeSelect("wt-settings".into()),
        );
        let result = filter(&[long.clone(), short.clone()], "set");
        assert_eq!(ids(&result), vec![short.id, long.id]);
    }

    // Swift: worktreeOutranksGlobalWhenBetterMatch
    #[test]
    fn worktree_outranks_global_when_better_match() {
        let check = item(
            "global.check-for-updates",
            "Check for Updates",
            None,
            Kind::CheckForUpdates,
        );
        let fox = item(
            "worktree.fox.select",
            "Repo / fox",
            None,
            Kind::WorktreeSelect("wt-fox".into()),
        );
        let result = filter(&[check, fox.clone()], "fox");
        assert_eq!(ids(&result), vec![fox.id]);
    }

    // Swift: globalAndWorktreeItemsInterleavedByScore
    #[test]
    fn global_and_worktree_items_interleaved_by_score() {
        let open_repo = item(
            "global.open-repository",
            "Open Repository",
            None,
            Kind::OpenRepository,
        );
        let wt_repo = item(
            "worktree.repo.select",
            "repo",
            None,
            Kind::WorktreeSelect("wt-repo".into()),
        );
        let refresh = item(
            "global.refresh-worktrees",
            "Refresh Worktrees",
            None,
            Kind::RefreshWorktrees,
        );
        let result = filter(
            &[open_repo.clone(), wt_repo.clone(), refresh.clone()],
            "repo",
        );
        assert!(result.iter().any(|i| i.id == wt_repo.id));
        assert!(result.iter().any(|i| i.id == open_repo.id));
        assert!(!result.iter().any(|i| i.id == refresh.id));
    }

    // Swift: multipleWorktreesCanAppearBeforeGlobalItems
    #[test]
    fn multiple_worktrees_can_appear_before_global_items() {
        let open_settings = item(
            "global.open-settings",
            "Open Settings",
            None,
            Kind::OpenSettings,
        );
        let alpha = item(
            "worktree.alpha.select",
            "set",
            None,
            Kind::WorktreeSelect("wt-alpha".into()),
        );
        let beta = item(
            "worktree.beta.select",
            "sett",
            None,
            Kind::WorktreeSelect("wt-beta".into()),
        );
        let result = filter(&[open_settings, alpha.clone(), beta.clone()], "set");
        assert_eq!(result.len(), 3);
        assert_eq!(result[0].id, alpha.id);
        assert_eq!(result[1].id, beta.id);
    }

    // Swift: priorityTierBreaksTiesAcrossItemTypes
    #[test]
    fn priority_tier_breaks_ties_across_item_types() {
        let pr = CommandPaletteItem::with_tier(
            "pr.merge",
            "Merge PR",
            Some("Ready".into()),
            Kind::MergePullRequest("wt-1".into()),
            0,
        );
        let wt_merge = item(
            "worktree.merge.select",
            "Merge",
            None,
            Kind::WorktreeSelect("wt-merge".into()),
        );
        let result = filter(&[wt_merge.clone(), pr.clone()], "merge");
        assert_eq!(result.len(), 2);
        let pr_index = result.iter().position(|i| i.id == pr.id).unwrap();
        let wt_index = result.iter().position(|i| i.id == wt_merge.id).unwrap();
        assert!(wt_index < pr_index);
    }

    // Swift: recencyBreaksTiesAcrossItemTypes
    #[test]
    fn recency_breaks_ties_across_item_types() {
        let now = 1_000_000.0_f64;
        let global_item = item(
            "global.open-settings",
            "Open Settings",
            None,
            Kind::OpenSettings,
        );
        let worktree_item = item(
            "worktree.settings.select",
            "Repo / settings",
            None,
            Kind::WorktreeSelect("wt-settings".into()),
        );
        let mut recency = HashMap::new();
        recency.insert(worktree_item.id.clone(), now - 1.0 * 86_400.0);
        recency.insert(global_item.id.clone(), now - 20.0 * 86_400.0);
        let result = filter_items(
            &[global_item, worktree_item.clone()],
            "settings",
            &recency,
            now,
        );
        assert_eq!(result.first().map(|i| i.id.clone()), Some(worktree_item.id));
    }

    // Swift: supacodeItemsBeatGhosttyItemsWhenScoresTie (renamed terminal-agnostic)
    #[test]
    fn supacode_items_beat_terminal_items_when_scores_tie() {
        let supacode_item = item(
            "global.open-settings",
            "Open Settings",
            None,
            Kind::OpenSettings,
        );
        let terminal_item = CommandPaletteItem::with_tier(
            "terminal.open-settings|Open Settings",
            "Open Settings",
            None,
            Kind::TerminalCommand("open_settings".into()),
            DEFAULT_PRIORITY_TIER + 100,
        );
        let result = filter(
            &[terminal_item.clone(), supacode_item.clone()],
            "open settings",
        );
        assert_eq!(ids(&result), vec![supacode_item.id, terminal_item.id]);
    }

    // Swift: worktreeWithLabelMatchOutranksGlobalWithDescriptionMatch
    #[test]
    fn worktree_with_label_match_outranks_global_with_description_match() {
        let global_item = item(
            "global.pr.open",
            "Open PR on GitHub",
            Some("deploy-fixes"),
            Kind::OpenPullRequest("wt-1".into()),
        );
        let worktree_item = item(
            "worktree.deploy.select",
            "Repo / deploy-fixes",
            None,
            Kind::WorktreeSelect("wt-deploy".into()),
        );
        let result = filter(&[global_item, worktree_item.clone()], "deploy");
        assert_eq!(result.first().map(|i| i.id.clone()), Some(worktree_item.id));
    }

    // Swift: shorterWorktreeLabelWinsOverLongerGlobalLabel
    #[test]
    fn shorter_worktree_label_wins_over_longer_global_label() {
        let global_item = item(
            "global.new-worktree",
            "New Worktree",
            None,
            Kind::NewWorktree,
        );
        let worktree_item = item(
            "worktree.new.select",
            "new",
            None,
            Kind::WorktreeSelect("wt-new".into()),
        );
        let result = filter(&[global_item, worktree_item.clone()], "new");
        assert_eq!(result.first().map(|i| i.id.clone()), Some(worktree_item.id));
    }

    // Swift: inputOrderDoesNotAffectScoreBasedRanking
    #[test]
    fn input_order_does_not_affect_score_based_ranking() {
        let global_item = item(
            "global.open-settings",
            "Open Settings",
            None,
            Kind::OpenSettings,
        );
        let worktree_item = item(
            "worktree.open.select",
            "open",
            None,
            Kind::WorktreeSelect("wt-open".into()),
        );
        let result_ab = filter(&[global_item.clone(), worktree_item.clone()], "open");
        let result_ba = filter(&[worktree_item.clone(), global_item.clone()], "open");
        assert_eq!(
            result_ab.first().map(|i| i.id.clone()),
            result_ba.first().map(|i| i.id.clone())
        );
    }
}
