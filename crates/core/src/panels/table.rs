//! The agent's `table` panel (#15): read-only rows and columns that sort by
//! any column. Pure: no drawing, no I/O.

use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Asc,
    Desc,
}

/// What a cell measures; two families never compare by value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    Plain,
    Time,
    Size,
    Percent,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quantity {
    /// In the base unit of its family (ms, B, %).
    pub value: f64,
    pub family: Family,
}

/// A JSON number, or a string `"<number> <unit>"`, as a quantity. Units: ms s
/// min h, B KB MB GB (1024) and %.
pub fn parse_unit(cell: &Value) -> Option<Quantity> {
    let plain = |value| Quantity {
        value,
        family: Family::Plain,
    };
    let text = match cell {
        Value::Number(n) => return n.as_f64().map(plain),
        Value::String(s) => s.trim(),
        _ => return None,
    };
    let at = text
        .find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '-' | '+')))
        .unwrap_or(text.len());
    let (number, unit) = text.split_at(at);
    let value: f64 = number.parse().ok().filter(|v: &f64| v.is_finite())?;
    let (scale, family) = match unit.trim() {
        "" => (1., Family::Plain),
        "ms" => (1., Family::Time),
        "s" => (1e3, Family::Time),
        "min" => (6e4, Family::Time),
        "h" => (3.6e6, Family::Time),
        "B" => (1., Family::Size),
        "KB" => (1024., Family::Size),
        "MB" => (1024. * 1024., Family::Size),
        "GB" => (1024. * 1024. * 1024., Family::Size),
        "%" => (1., Family::Percent),
        _ => return None,
    };
    Some(Quantity {
        value: value * scale,
        family,
    })
}

/// Click on column `col`: ascending, descending, original order.
pub fn cycle(current: Option<(usize, Dir)>, col: usize) -> Option<(usize, Dir)> {
    match current {
        Some((c, Dir::Asc)) if c == col => Some((col, Dir::Desc)),
        Some((c, Dir::Desc)) if c == col => None,
        _ => Some((col, Dir::Asc)),
    }
}

/// How a cell reads: strings as they are, the rest as compact JSON, cut to
/// `max` characters with an ellipsis.
pub fn cell_text(cell: &Value, max: usize) -> String {
    let text = match cell {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    };
    if text.chars().count() <= max {
        return text;
    }
    let cut: String = text.chars().take(max.saturating_sub(1)).collect();
    format!("{cut}…")
}

/// Row indexes in display order. Stable; nulls last either way. A column
/// compares by value only when every filled cell is a quantity of one family;
/// otherwise as case-insensitive text (a pairwise mix is not a total order).
pub fn sort_rows(rows: &[Vec<Value>], col: usize, dir: Dir) -> Vec<usize> {
    let cell = |i: usize| rows[i].get(col).filter(|v| !v.is_null());
    let quantities: Option<Vec<Option<Quantity>>> = (0..rows.len())
        .map(|i| match cell(i) {
            None => Some(None),
            Some(v) => parse_unit(v).map(Some),
        })
        .collect();
    // Plain numbers go with any one family; two real families never mix.
    let numeric = quantities.filter(|qs| {
        let mut real = qs
            .iter()
            .flatten()
            .map(|q| q.family)
            .filter(|f| *f != Family::Plain);
        real.next().is_none_or(|first| real.all(|f| f == first))
    });
    let keys: Vec<Option<String>> = (0..rows.len())
        .map(|i| cell(i).map(|v| cell_text(v, usize::MAX).to_lowercase()))
        .collect();
    let mut order: Vec<usize> = (0..rows.len()).collect();
    order.sort_by(|&a, &b| {
        let ord = match (&numeric, &keys[a], &keys[b]) {
            (_, None, None) => return std::cmp::Ordering::Equal,
            (_, None, _) => return std::cmp::Ordering::Greater,
            (_, _, None) => return std::cmp::Ordering::Less,
            (Some(q), _, _) => q[a].zip(q[b]).map_or(std::cmp::Ordering::Equal, |(x, y)| {
                x.value.total_cmp(&y.value)
            }),
            (None, x, y) => x.cmp(y),
        };
        if dir == Dir::Desc { ord.reverse() } else { ord }
    });
    order
}

/// One table panel, as the agent last showed it.
#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    pub id: String,
    pub rev: u64,
    pub title: Option<String>,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<Value>>,
    /// The sorted column by name, so a new rev keeps it while it exists.
    sort: Option<(String, Dir)>,
}

impl Table {
    /// `{title?, columns: string[], rows: any[][]}`; `None` when it is not one.
    pub fn from_payload(id: &str, rev: u64, payload: &Value) -> Option<Table> {
        let columns = payload
            .get("columns")?
            .as_array()?
            .iter()
            .map(|c| c.as_str().map(str::to_string))
            .collect::<Option<Vec<_>>>()?;
        let rows = payload
            .get("rows")?
            .as_array()?
            .iter()
            .map(|r| r.as_array().cloned())
            .collect::<Option<Vec<_>>>()?;
        Some(Table {
            id: id.into(),
            rev,
            title: payload
                .get("title")
                .and_then(Value::as_str)
                .map(str::to_string),
            columns,
            rows,
            sort: None,
        })
    }

    /// The same id shown again: a higher `rev` replaces the content and keeps
    /// the sort column when it still exists. False when nothing changed.
    pub fn show(&mut self, rev: u64, payload: &Value) -> bool {
        if rev <= self.rev {
            return false;
        }
        let Some(mut next) = Table::from_payload(&self.id, rev, payload) else {
            return false;
        };
        next.sort = self
            .sort
            .take()
            .filter(|(name, _)| next.columns.contains(name));
        *self = next;
        true
    }

    /// The sorted column index and direction, if any.
    pub fn sorted(&self) -> Option<(usize, Dir)> {
        let (name, dir) = self.sort.as_ref()?;
        Some((self.columns.iter().position(|c| c == name)?, *dir))
    }

    /// A header was chosen: next step of the cycle.
    pub fn cycle(&mut self, col: usize) {
        self.sort = cycle(self.sorted(), col)
            .and_then(|(c, dir)| Some((self.columns.get(c)?.clone(), dir)));
    }

    /// What a pinned row is called: its first two filled cells joined by
    /// " · ", cut to `max` characters. Empty for a row that does not exist.
    pub fn row_label(&self, row: usize, max: usize) -> String {
        let cells = self.rows.get(row).map(Vec::as_slice).unwrap_or_default();
        let texts: Vec<String> = cells
            .iter()
            .map(|c| cell_text(c, usize::MAX))
            .filter(|t| !t.is_empty())
            .take(2)
            .collect();
        cell_text(&Value::String(texts.join(" · ")), max)
    }

    /// Row indexes in display order.
    pub fn order(&self) -> Vec<usize> {
        match self.sorted() {
            Some((col, dir)) => sort_rows(&self.rows, col, dir),
            None => (0..self.rows.len()).collect(),
        }
    }
}
