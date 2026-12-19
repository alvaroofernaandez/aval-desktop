//! The `@` menu: a fuzzy search over a list of project paths, pure. The app
//! supplies the list (a walk of the folder that honours `.gitignore`).

/// How many rows "Archivos" lists.
pub const LIMIT: usize = 8;

/// The word being typed when it starts with `@`: the text after the `@`.
pub fn query(text: &str) -> Option<&str> {
    let word = text.rsplit(char::is_whitespace).next()?;
    word.strip_prefix('@')
}

/// Greedy subsequence match of `q` in `hay`: runs and word starts score more.
fn run(hay: &[char], q: &[char]) -> Option<i32> {
    let (mut score, mut at, mut last) = (0, 0, None);
    for (i, h) in hay.iter().enumerate() {
        if at < q.len() && *h == q[at] {
            score += 1;
            score += 4 * i32::from(last == Some(i.wrapping_sub(1)));
            score += 3 * i32::from(i == 0 || "/._- ".contains(hay[i - 1]));
            (at, last) = (at + 1, Some(i));
        }
    }
    (at == q.len()).then_some(score)
}

fn score(path: &str, q: &[char]) -> Option<i32> {
    let lower = |s: &str| s.to_lowercase().chars().collect::<Vec<_>>();
    let name = path.rsplit('/').next().unwrap_or(path);
    // A hit inside the file name outranks any hit spread over the folders.
    match run(&lower(name), q) {
        Some(s) => Some(s + 100),
        None => run(&lower(path), q),
    }
}

/// The paths that contain `query` as a subsequence, best first: a hit in the
/// file name beats one in the folders, runs and word starts beat gaps.
pub fn fuzzy<'a>(query: &str, paths: &'a [String], limit: usize) -> Vec<&'a str> {
    let q: Vec<char> = query.to_lowercase().chars().collect();
    let mut hits: Vec<(i32, usize, &str)> = paths
        .iter()
        .filter_map(|p| Some((score(p, &q)?, p.len(), p.as_str())))
        .collect();
    // Stable: equal score and length keep the list's order.
    hits.sort_by_key(|(score, len, _)| (std::cmp::Reverse(*score), *len));
    hits.into_iter().map(|(_, _, p)| p).take(limit).collect()
}

/// The paths the text mentions as `@path`, in order, once each. A mention is
/// an exact path of the list at the start of a word.
pub fn linked<'a>(text: &str, files: &'a [String]) -> Vec<&'a str> {
    let mut found: Vec<&str> = Vec::new();
    for (i, _) in text.match_indices('@') {
        let starts_word = text[..i]
            .chars()
            .next_back()
            .is_none_or(char::is_whitespace);
        let rest = &text[i + 1..];
        let best = files
            .iter()
            .filter(|f| rest.strip_prefix(f.as_str()).is_some_and(ends_word))
            .max_by_key(|f| f.len());
        if let (true, Some(f)) = (starts_word, best)
            && !found.contains(&f.as_str())
        {
            found.push(f);
        }
    }
    found
}

fn ends_word(after: &str) -> bool {
    after
        .chars()
        .next()
        .is_none_or(|c| c.is_whitespace() || ",;:)".contains(c))
}
