use std::cmp::Ordering;

use crate::tag::TagType;

/// The 4 sort modes supported by Redstone NBT (matching View -> Sort Order).
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TagSortMode {
    /// NBTExplorer default: Compounds -> Lists -> Scalars -> Arrays, then Natural Sort.
    #[default]
    ContainersFirst = 0,
    /// Natural Sort A-Z by tag name, then container order.
    Alphabetical = 1,
    /// Grouped by numeric TagType enum ID, then Natural Sort.
    TagType = 2,
    /// Original file insertion order.
    FileOrder = 3,
}

impl TagSortMode {
    pub fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::ContainersFirst,
            1 => Self::Alphabetical,
            2 => Self::TagType,
            3 => Self::FileOrder,
            _ => Self::ContainersFirst,
        }
    }
}

/// Compares two tag entries according to `mode`, matching `NBTExplorer.Model.TagKey.Compare`.
pub fn compare_tags(
    mode: TagSortMode,
    a_name: &str,
    a_type: TagType,
    a_insert: usize,
    b_name: &str,
    b_type: TagType,
    b_insert: usize,
) -> Ordering {
    match mode {
        TagSortMode::FileOrder => a_insert.cmp(&b_insert),
        TagSortMode::ContainersFirst => a_type
            .container_sort_order()
            .cmp(&b_type.container_sort_order())
            .then_with(|| natural_cmp(a_name, b_name))
            .then_with(|| a_insert.cmp(&b_insert)),
        TagSortMode::Alphabetical => natural_cmp(a_name, b_name)
            .then_with(|| {
                a_type
                    .container_sort_order()
                    .cmp(&b_type.container_sort_order())
            })
            .then_with(|| a_insert.cmp(&b_insert)),
        TagSortMode::TagType => (a_type as u8)
            .cmp(&(b_type as u8))
            .then_with(|| natural_cmp(a_name, b_name))
            .then_with(|| a_insert.cmp(&b_insert)),
    }
}

/// Natural string comparison matching `NBTExplorer.Utility.NaturalComparer`:
/// ignores spaces and compares embedded integers (including negative numbers) numerically.
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    if a == b {
        return Ordering::Equal;
    }

    let mut ia = NaturalTokens::new(a);
    let mut ib = NaturalTokens::new(b);

    loop {
        match (ia.next(), ib.next()) {
            (Some(ta), Some(tb)) => {
                let ord = match (ta, tb) {
                    (Token::Num(na), Token::Num(nb)) => na.cmp(&nb),
                    (Token::Text(sa), Token::Text(sb)) => sa.cmp(&sb),
                    (Token::Num(na), Token::Text(sb)) => na.to_string().as_str().cmp(sb.as_str()),
                    (Token::Text(sa), Token::Num(nb)) => sa.as_str().cmp(nb.to_string().as_str()),
                };
                if ord != Ordering::Equal {
                    return ord;
                }
            }
            (None, None) => return a.cmp(b),
            (Some(_), None) => return Ordering::Greater,
            (None, Some(_)) => return Ordering::Less,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Token {
    Num(i64),
    Text(String),
}

struct NaturalTokens<'a> {
    chars: std::iter::Peekable<std::str::Chars<'a>>,
}

impl<'a> NaturalTokens<'a> {
    fn new(s: &'a str) -> Self {
        Self {
            chars: s.chars().peekable(),
        }
    }

    fn skip_spaces(&mut self) {
        while matches!(self.chars.peek(), Some(' ')) {
            self.chars.next();
        }
    }
}

impl<'a> Iterator for NaturalTokens<'a> {
    type Item = Token;

    fn next(&mut self) -> Option<Self::Item> {
        self.skip_spaces();
        let &first = self.chars.peek()?;

        if first.is_ascii_digit() {
            let mut buf = String::new();
            while let Some(&c) = self.chars.peek() {
                if c.is_ascii_digit() {
                    buf.push(c);
                    self.chars.next();
                } else {
                    break;
                }
            }
            if let Ok(n) = buf.parse::<i64>() {
                return Some(Token::Num(n));
            }
            return Some(Token::Text(buf));
        }

        if first == '-' {
            let mut lookahead = self.chars.clone();
            lookahead.next();
            if matches!(lookahead.peek(), Some(c) if c.is_ascii_digit()) {
                let mut buf = String::from("-");
                self.chars.next();
                while let Some(&c) = self.chars.peek() {
                    if c.is_ascii_digit() {
                        buf.push(c);
                        self.chars.next();
                    } else {
                        break;
                    }
                }
                if let Ok(n) = buf.parse::<i64>() {
                    return Some(Token::Num(n));
                }
                return Some(Token::Text(buf));
            }
        }

        let mut buf = String::new();
        while let Some(&c) = self.chars.peek() {
            if c == ' ' {
                self.chars.next();
                continue;
            }
            if c.is_ascii_digit() {
                break;
            }
            if c == '-' {
                let mut lookahead = self.chars.clone();
                lookahead.next();
                if matches!(lookahead.peek(), Some(nc) if nc.is_ascii_digit()) {
                    break;
                }
            }
            buf.push(c);
            self.chars.next();
        }

        if buf.is_empty() {
            self.next()
        } else {
            Some(Token::Text(buf))
        }
    }
}
