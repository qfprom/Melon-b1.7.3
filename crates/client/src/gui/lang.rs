//! Text from the user's own jar: translations, the allowed character set and menu splashes.

use std::collections::HashMap;

/// Translation table. Missing keys return themselves.
#[derive(Clone, Debug, Default)]
pub struct Lang {
    map: HashMap<String, String>,
}

impl Lang {
    /// Parses `.lang` files (Java properties syntax, Latin-1), later files winning.
    pub fn parse<'a>(files: impl IntoIterator<Item = &'a [u8]>) -> Self {
        const BLANK: [char; 3] = [' ', '\t', '\x0c'];
        let mut map = HashMap::new();
        for file in files {
            let text: String = file.iter().map(|&b| b as char).collect();
            let mut lines = text.split(['\n', '\r']);
            while let Some(first) = lines.next() {
                let mut line = first.trim_start_matches(BLANK).to_string();
                if line.is_empty() || line.starts_with(['#', '!']) {
                    continue;
                }
                while line.chars().rev().take_while(|&c| c == '\\').count() % 2 == 1 {
                    line.pop();
                    line.push_str(lines.next().unwrap_or("").trim_start_matches(BLANK));
                }
                let (k, v) = split_property(&line);
                map.insert(k, v);
            }
        }
        Self { map }
    }

    pub fn get<'a>(&'a self, key: &'a str) -> &'a str {
        self.map.get(key).map_or(key, String::as_str)
    }

    /// The `<key>.name` entry, or nothing.
    pub fn name(&self, key: &str) -> &str {
        self.map.get(&format!("{key}.name")).map_or("", String::as_str)
    }

    pub fn format(&self, key: &str, args: &[&str]) -> String {
        format_text(self.get(key), args)
    }
}

fn split_property(line: &str) -> (String, String) {
    let mut parts = [String::new(), String::new()];
    let mut chars = line.chars().peekable();
    let mut in_value = false;
    while let Some(c) = chars.next() {
        if c == '\\' {
            let out = &mut parts[in_value as usize];
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('r') => out.push('\r'),
                Some('u') => {
                    let hex: String = chars.by_ref().take(4).collect();
                    out.extend(u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32));
                }
                Some(o) => out.push(o),
                None => {}
            }
        } else if !in_value && matches!(c, '=' | ':' | ' ' | '\t') {
            let mut seen = matches!(c, '=' | ':');
            while let Some(&n) = chars.peek() {
                let sep = matches!(n, '=' | ':') && !seen;
                if !sep && !matches!(n, ' ' | '\t') {
                    break;
                }
                seen |= sep;
                chars.next();
            }
            in_value = true;
        } else {
            parts[in_value as usize].push(c);
        }
    }
    let [k, v] = parts;
    (k, v)
}

/// The `%s`, `%d`, `%1$s` and `%%` subset of Java's formatter that the language files use.
pub fn format_text(pattern: &str, args: &[&str]) -> String {
    let mut out = String::new();
    let mut next = 0;
    let mut rest = pattern;
    while let Some(i) = rest.find('%') {
        out.push_str(&rest[..i]);
        rest = &rest[i + 1..];
        let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        let mut index = None;
        if digits > 0 && rest[digits..].starts_with('$') {
            index = rest[..digits].parse::<usize>().ok();
            rest = &rest[digits + 1..];
        }
        match rest.chars().next() {
            Some('%') => out.push('%'),
            Some(_) => {
                let n = index.unwrap_or_else(|| {
                    next += 1;
                    next
                });
                out.push_str(args.get(n.wrapping_sub(1)).copied().unwrap_or("null"));
            }
            None => {}
        }
        rest = rest.chars().next().map_or("", |c| &rest[c.len_utf8()..]);
    }
    out + rest
}

/// Characters that can be typed and drawn, from `font.txt`.
pub fn allowed_chars(file: &str) -> Vec<char> {
    file.lines().filter(|l| !l.starts_with('#')).flat_map(str::chars).collect()
}

/// Java's `trim`: strips every character up to and including the space.
pub fn java_trim(s: &str) -> &str {
    s.trim_matches(|c| c <= ' ')
}

pub fn splashes(file: &str) -> Vec<String> {
    file.lines().map(java_trim).filter(|l| !l.is_empty()).map(str::to_string).collect()
}

/// `1,234`.
pub fn grouped(n: i32) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    if n < 0 {
        out.push('-');
    }
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// Java's number layout from Rust's shortest scientific form.
fn java_number(shortest: String, magnitude: f64) -> String {
    let (sign, body) = shortest.strip_prefix('-').map_or(("", shortest.as_str()), |b| ("-", b));
    let (mantissa, exp) = body.split_once('e').unwrap_or((body, "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    if magnitude == 0.0 {
        return format!("{sign}0.0");
    }
    if (1e-3..1e7).contains(&magnitude) {
        let point = exp + 1;
        return if point <= 0 {
            format!("{sign}0.{}{digits}", "0".repeat(-point as usize))
        } else if point as usize >= digits.len() {
            format!("{sign}{digits}{}.0", "0".repeat(point as usize - digits.len()))
        } else {
            format!("{sign}{}.{}", &digits[..point as usize], &digits[point as usize..])
        };
    }
    let tail = if digits.len() > 1 { &digits[1..] } else { "0" };
    format!("{sign}{}.{tail}E{exp}", &digits[..1])
}

/// `Double.toString`.
pub fn double_text(v: f64) -> String {
    java_number(format!("{v:e}"), v.abs())
}

/// `Float.toString`.
pub fn float_text(v: f32) -> String {
    java_number(format!("{v:e}"), v.abs() as f64)
}

/// Calendar fields of a local time in milliseconds: year, month 1..12, day, hour 0..23, minute.
pub fn civil(ms: i64) -> (i64, i64, i64, i64, i64) {
    let minutes = ms.div_euclid(60_000);
    let days = minutes.div_euclid(1440);
    let of_day = minutes.rem_euclid(1440);
    // Day count to civil date, with years starting in March.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + (month <= 2) as i64;
    (year, month, doy - (153 * mp + 2) / 5 + 1, of_day / 60, of_day % 60)
}

/// `M/d/yy h:mm a`, the short US form Beta shows in the world list.
pub fn short_date(ms: i64) -> String {
    let (y, mo, d, h, mi) = civil(ms);
    let (h12, half) = (if h % 12 == 0 { 12 } else { h % 12 }, if h < 12 { "AM" } else { "PM" });
    format!("{mo}/{d}/{:02} {h12}:{mi:02} {half}", y.rem_euclid(100))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn formatting() {
        assert_eq!(format_text("Requires '%1$s' %s%%", &["a"]), "Requires 'a' a%");
        assert_eq!(grouped(-1234567), "-1,234,567");
        assert_eq!(double_text(0.0), "0.0");
        assert_eq!(double_text(-12.5), "-12.5");
        assert_eq!(double_text(1.0e7), "1.0E7");
        assert_eq!(double_text(0.00012), "1.2E-4");
        assert_eq!(double_text(0.0125), "0.0125");
        assert_eq!(short_date(0), "1/1/70 12:00 AM");
    }
}
