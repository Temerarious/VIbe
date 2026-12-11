//! The News page's feed: PortWatch VI's articles (its RSS feed) and
//! buildwatch.online's builds (their scores and their latest updates; that
//! site posts no articles of its own). Both are read with Windows' own curl
//! when the launcher starts and when Refresh is pressed, never on a timer.

use crate::builds::{self, Listed};

/// The sites, as the page links them.
pub const PORTWATCH: &str = "https://portwatch-vi.xyz/news/";
const PORTWATCH_FEED: &str = "https://portwatch-vi.xyz/news/feed.xml";

/// Which site an article came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Site {
    PortWatch,
    BuildWatch,
}

impl Site {
    pub fn label(self) -> &'static str {
        match self {
            Site::PortWatch => "PortWatch VI",
            Site::BuildWatch => "BuildWatch",
        }
    }
}

/// One item of the feed.
#[derive(Clone, Debug, PartialEq)]
pub struct Article {
    pub site: Site,
    pub title: String,
    /// Its page: an https link, or empty when the site gave none fit to open.
    pub link: String,
    /// When it was posted, as people read it (UTC).
    pub when: String,
    /// Seconds since 1970, for the order; 0 when the date was not readable.
    pub at: i64,
    pub category: String,
    pub summary: String,
}

/// What a read of both sites found.
#[derive(Clone, Debug, Default)]
pub struct Feed {
    /// Newest first, both sites together.
    pub articles: Vec<Article>,
    /// buildwatch.online's builds, highest score first.
    pub board: Vec<Listed>,
    /// What went wrong with a site, if anything.
    pub problems: Vec<String>,
}

impl Feed {
    /// The highest score on buildwatch.online, and its build.
    pub fn top(&self) -> Option<(&Listed, u32)> {
        self.board.iter().find_map(|l| l.score.map(|s| (l, s)))
    }
}

/// The sites' own texts as last read: PortWatch VI's feed and
/// buildwatch.online's list.
#[derive(Clone, Debug, Default)]
pub struct Raw {
    pub portwatch: Option<String>,
    pub buildwatch: Option<String>,
}

/// Reads both sites now, side by side (on a thread of the caller's). What a
/// site does not give now is taken from what it gave last time (`cache`), so
/// the page keeps its news; a site neither gives is named in the feed's problems.
pub fn fetch(cache: &Raw) -> (Feed, Raw) {
    let pw = std::thread::spawn(|| curl(PORTWATCH_FEED));
    let bw = std::thread::spawn(|| curl(builds::BUILDWATCH_DATA));
    let pw = pw.join().unwrap_or_else(|_| Err("stopped".into()));
    let bw = bw.join().unwrap_or_else(|_| Err("stopped".into()));
    let mut problems = Vec::new();
    // A text is kept only if it reads: a site's error page is not news.
    let portwatch = match pw {
        Ok(t) if !parse_rss(&t).is_empty() => Some(t),
        Ok(_) => {
            problems.push("PortWatch VI's feed was not readable".to_owned());
            None
        }
        Err(e) => {
            problems.push(format!("PortWatch VI: {e}"));
            None
        }
    };
    let buildwatch = match bw {
        Ok(t) if !builds::parse_buildwatch(&t).is_empty() => Some(t),
        Ok(_) => {
            problems.push("buildwatch.online's list was not readable".to_owned());
            None
        }
        Err(e) => {
            problems.push(format!("buildwatch.online: {e}"));
            None
        }
    };
    let raw = Raw { portwatch: portwatch.or_else(|| cache.portwatch.clone()), buildwatch: buildwatch.or_else(|| cache.buildwatch.clone()) };
    let mut feed = from_raw(&raw);
    // Only what is missing altogether is a problem to show.
    feed.problems = problems
        .into_iter()
        .filter(|p| (p.starts_with("PortWatch") && raw.portwatch.is_none()) || (p.starts_with("buildwatch") && raw.buildwatch.is_none()))
        .collect();
    (feed, raw)
}

/// The feed the sites' texts make.
pub fn from_raw(raw: &Raw) -> Feed {
    let mut feed = Feed::default();
    if let Some(t) = &raw.portwatch {
        feed.articles.extend(parse_rss(t));
    }
    if let Some(t) = &raw.buildwatch {
        let list = builds::parse_buildwatch(t);
        feed.articles.extend(build_updates(&list));
        feed.board = board(list);
    }
    feed.articles.sort_by_key(|a| std::cmp::Reverse(a.at));
    feed
}

/// Where the sites' texts are kept between starts, so the page shows the
/// last news at once while the sites are read again.
fn cache_dir() -> Option<std::path::PathBuf> {
    crate::settings::local_home().map(|h| h.join("launcher-next").join("news"))
}

/// The sites' texts as last kept.
pub fn cached() -> Raw {
    let read = |name: &str| cache_dir().and_then(|d| std::fs::read_to_string(d.join(name)).ok()).filter(|t| !t.trim().is_empty());
    Raw { portwatch: read("portwatch.xml"), buildwatch: read("buildwatch.js") }
}

/// Keeps the sites' texts for the next start.
pub fn keep(raw: &Raw) {
    let Some(dir) = cache_dir() else { return };
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    if let Some(t) = &raw.portwatch {
        let _ = std::fs::write(dir.join("portwatch.xml"), t);
    }
    if let Some(t) = &raw.buildwatch {
        let _ = std::fs::write(dir.join("buildwatch.js"), t);
    }
}

/// A page's text, with Windows' own curl: https only, 4 MB at most.
#[cfg(windows)]
fn curl(url: &str) -> Result<String, String> {
    use std::os::windows::process::CommandExt;
    let out = std::process::Command::new("curl.exe")
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .args(["-sfL", "--proto", "=https", "--max-time", "20", "--max-filesize", "4000000", url])
        .output()
        .map_err(|e| format!("curl: {e}"))?;
    if !out.status.success() {
        return Err(format!("did not answer (curl {})", out.status.code().unwrap_or(-1)));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

#[cfg(not(windows))]
fn curl(_url: &str) -> Result<String, String> {
    Err("reading sites is done on Windows only".into())
}

/// The builds by score, highest first; those without a score last.
pub fn board(mut list: Vec<Listed>) -> Vec<Listed> {
    list.sort_by(|a, b| b.score.unwrap_or(0).cmp(&a.score.unwrap_or(0)).then(b.score.is_some().cmp(&a.score.is_some())));
    list
}

/// buildwatch.online posts no articles: its builds' latest updates stand for
/// them in the feed, the ten newest.
pub fn build_updates(list: &[Listed]) -> Vec<Article> {
    let mut out: Vec<Article> = list
        .iter()
        .filter(|l| !l.updated.is_empty() && !l.name.is_empty())
        .map(|l| {
            let at = iso_time(&l.updated).unwrap_or(0);
            let mut title = format!("{} updated", l.name);
            if let Some(s) = l.score {
                title.push_str(&format!(": {s}%"));
                if !l.status.is_empty() {
                    title.push_str(&format!(", {}", l.status));
                }
            }
            Article {
                site: Site::BuildWatch,
                title,
                link: safe_link(&l.url).unwrap_or_else(|| builds::BUILDWATCH.to_owned()),
                when: if at > 0 { show_time(at) } else { String::new() },
                at,
                category: if l.verified { "Verified".into() } else { "Estimated".into() },
                summary: l.desc.clone(),
            }
        })
        .collect();
    out.sort_by_key(|a| std::cmp::Reverse(a.at));
    out.truncate(10);
    out
}

/// The items of an RSS 2.0 feed.
pub fn parse_rss(text: &str) -> Vec<Article> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find("<item") {
        let after = &rest[start..];
        let Some(end) = after.find("</item>") else { break };
        let item = &after[..end];
        rest = &after[end + "</item>".len()..];
        let title = tag(item, "title").unwrap_or_default();
        if title.is_empty() {
            continue;
        }
        let link = tag(item, "link").or_else(|| tag(item, "guid")).and_then(|l| safe_link(&l)).unwrap_or_default();
        let at = tag(item, "pubDate").and_then(|d| rss_time(&d)).unwrap_or(0);
        out.push(Article {
            site: Site::PortWatch,
            title,
            link,
            when: if at > 0 { show_time(at) } else { String::new() },
            at,
            category: tag(item, "category").unwrap_or_default(),
            summary: strip_markup(&tag(item, "description").unwrap_or_default()),
        });
    }
    out
}

/// The text of the first `<name ...>…</name>` in `xml`: CDATA kept as it is,
/// entities read, spaces made single.
fn tag(xml: &str, name: &str) -> Option<String> {
    let open = format!("<{name}");
    let mut from = 0;
    let start = loop {
        let at = from + xml[from..].find(&open)?;
        // `<title>` or `<title attr…>`, not `<titles>`.
        match xml[at + open.len()..].chars().next() {
            Some('>') | Some(' ') | Some('\t') | Some('\n') | Some('\r') | Some('/') => break at,
            _ => from = at + open.len(),
        }
    };
    let head_end = start + xml[start..].find('>')?;
    if xml[..head_end].ends_with('/') {
        return Some(String::new());
    }
    let body_start = head_end + 1;
    let close = format!("</{name}>");
    let body_end = body_start + xml[body_start..].find(&close)?;
    let body = xml[body_start..body_end].trim();
    let text = match body.strip_prefix("<![CDATA[").and_then(|b| b.strip_suffix("]]>")) {
        Some(raw) => raw.to_owned(),
        None => entities(body),
    };
    Some(text.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// XML's entities, named and numbered, read.
pub fn entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp..];
        let Some(semi) = after.find(';').filter(|&n| n <= 12) else {
            out.push('&');
            rest = &after[1..];
            continue;
        };
        let name = &after[1..semi];
        let c = match name {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some(' '),
            _ => {
                let n = if let Some(hex) = name.strip_prefix("#x").or_else(|| name.strip_prefix("#X")) {
                    u32::from_str_radix(hex, 16).ok()
                } else {
                    name.strip_prefix('#').and_then(|d| d.parse().ok())
                };
                n.and_then(char::from_u32)
            }
        };
        match c {
            Some(c) => {
                out.push(c);
                rest = &after[semi + 1..];
            }
            None => {
                out.push('&');
                rest = &after[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Text without HTML tags (a description may carry some).
fn strip_markup(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut inside = false;
    for c in s.chars() {
        match c {
            '<' => inside = true,
            '>' if inside => {
                inside = false;
                out.push(' ');
            }
            c if !inside => out.push(c),
            _ => {}
        }
    }
    entities(&out).split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A link the launcher may open: https only, no spaces or quotes (it goes to
/// Explorer, which would take a path or another scheme as well).
pub fn safe_link(url: &str) -> Option<String> {
    let u = url.trim();
    let ok = u.len() > "https://".len()
        && u.get(..8).is_some_and(|s| s.eq_ignore_ascii_case("https://"))
        && !u.chars().any(|c| c.is_whitespace() || c.is_control() || matches!(c, '"' | '<' | '>' | '`' | '^' | '|'));
    ok.then(|| u.to_owned())
}

/// Days from 1970-01-01 to a date of the proleptic Gregorian calendar.
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

fn hms(s: &str) -> Option<i64> {
    let mut it = s.split(':');
    let h: i64 = it.next()?.trim().parse().ok()?;
    let m: i64 = it.next()?.trim().parse().ok()?;
    let sec: i64 = it.next().map_or(Some(0), |v| v.trim().get(..2).unwrap_or(v.trim()).parse().ok())?;
    Some(h * 3600 + m * 60 + sec)
}

/// RSS's `Tue, 08 Dec 2026 12:12:00 GMT` (or `+0000`) as seconds since 1970.
pub fn rss_time(s: &str) -> Option<i64> {
    let s = s.trim();
    let s = s.split_once(',').map_or(s, |(_, r)| r.trim());
    let parts: Vec<&str> = s.split_whitespace().collect();
    let d: i64 = parts.first()?.parse().ok()?;
    let m = MONTHS.iter().position(|x| parts.get(1).is_some_and(|p| p.eq_ignore_ascii_case(x)))? as i64 + 1;
    let y: i64 = parts.get(2)?.parse().ok()?;
    let t = parts.get(3).and_then(|t| hms(t)).unwrap_or(0);
    let offset = match parts.get(4) {
        Some(z) if (z.starts_with('+') || z.starts_with('-')) && z.len() == 5 => {
            let sign = if z.starts_with('-') { -1 } else { 1 };
            let h: i64 = z[1..3].parse().ok()?;
            let mi: i64 = z[3..5].parse().ok()?;
            sign * (h * 3600 + mi * 60)
        }
        _ => 0,
    };
    Some(days_from_civil(y, m, d) * 86_400 + t - offset)
}

/// ISO 8601's `2026-12-10T17:52:00Z` (a date alone too) as seconds since 1970, UTC.
pub fn iso_time(s: &str) -> Option<i64> {
    let s = s.trim();
    let y: i64 = s.get(0..4)?.parse().ok()?;
    let m: i64 = s.get(5..7)?.parse().ok()?;
    let d: i64 = s.get(8..10)?.parse().ok()?;
    let t = s.get(11..).and_then(hms).unwrap_or(0);
    Some(days_from_civil(y, m, d) * 86_400 + t)
}

/// `8 Dec 2026, 12:12 UTC`.
pub fn show_time(at: i64) -> String {
    let (y, m, d) = civil_from_days(at.div_euclid(86_400));
    let s = at.rem_euclid(86_400);
    format!("{d} {} {y}, {:02}:{:02} UTC", MONTHS[(m - 1) as usize], s / 3600, (s / 60) % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FEED: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0" xmlns:atom="http://www.w3.org/2005/Atom">
<channel>
  <title>PortWatch VI news</title>
  <link>https://portwatch-vi.xyz/news/</link>
  <item>
    <title>New on PortWatch: a catalogue of mods &amp; more</title>
    <link>https://portwatch-vi.xyz/news/2026-12-08-mods-catalogue</link>
    <guid isPermaLink="true">https://portwatch-vi.xyz/news/2026-12-08-mods-catalogue</guid>
    <pubDate>Tue, 08 Dec 2026 12:12:00 GMT</pubDate>
    <category>Mods</category>
    <description>Testers say which builds it&#39;s known to work on.</description>
  </item>
  <item>
    <title><![CDATA[An fps estimator & redrawn stats]]></title>
    <link>javascript:alert(1)</link>
    <pubDate>Sun, 06 Dec 2026 21:21:22 +0100</pubDate>
    <description><![CDATA[<p>Lets readers <b>estimate</b> fps.</p>]]></description>
  </item>
</channel>
</rss>"#;

    #[test]
    fn the_feeds_items_are_read() {
        let a = parse_rss(FEED);
        assert_eq!(a.len(), 2);
        assert_eq!(a[0].title, "New on PortWatch: a catalogue of mods & more");
        assert_eq!(a[0].link, "https://portwatch-vi.xyz/news/2026-12-08-mods-catalogue");
        assert_eq!(a[0].category, "Mods");
        assert_eq!(a[0].summary, "Testers say which builds it's known to work on.");
        assert_eq!(a[0].when, "8 Dec 2026, 12:12 UTC");
        assert_eq!(a[1].title, "An fps estimator & redrawn stats");
        assert_eq!(a[1].link, "", "only https links are opened");
        assert_eq!(a[1].summary, "Lets readers estimate fps.");
        assert_eq!(a[1].when, "6 Dec 2026, 20:21 UTC");
    }

    #[test]
    fn times_are_read_both_ways() {
        assert_eq!(iso_time("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(rss_time("Thu, 01 Jan 1970 00:00:00 GMT"), Some(0));
        assert_eq!(iso_time("2026-12-10T17:52:00Z"), rss_time("Thu, 10 Dec 2026 17:52:00 GMT"));
        assert_eq!(show_time(iso_time("2024-02-29T23:05:00Z").unwrap()), "29 Feb 2024, 23:05 UTC");
        assert_eq!(iso_time("2026-11-23").map(show_time).as_deref(), Some("23 Nov 2026, 00:00 UTC"));
    }

    #[test]
    fn only_plain_https_links_are_opened() {
        assert!(safe_link("https://buildwatch.online/").is_some());
        assert!(safe_link("http://example.com").is_none());
        assert!(safe_link("C:\\Windows\\system32\\calc.exe").is_none());
        assert!(safe_link("https://a.b/x\" & calc").is_none());
    }

    #[test]
    fn builds_stand_for_articles_and_rank_by_score() {
        let l = |name: &str, score: Option<u32>, updated: &str| Listed {
            name: name.into(),
            score,
            updated: updated.into(),
            url: format!("https://github.com/x/{name}"),
            status: "Playable".into(),
            verified: true,
            ..Default::default()
        };
        let list = vec![l("b", Some(90), "2026-12-07T18:53:00Z"), l("a", Some(94), "2026-12-10T17:52:00Z"), l("c", None, "")];
        let u = build_updates(&list);
        assert_eq!(u.len(), 2);
        assert_eq!(u[0].title, "a updated: 94%, Playable");
        assert_eq!(u[0].link, "https://github.com/x/a");
        let b = board(list);
        assert_eq!(b.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["a", "b", "c"]);
        let feed = Feed { board: b, ..Default::default() };
        assert_eq!(feed.top().map(|(l, s)| (l.name.as_str(), s)), Some(("a", 94)));
    }

    #[test]
    fn entities_and_ampersands_alone() {
        assert_eq!(entities("a &amp; b &#x2013; c &#8217; &bogus; & d"), "a & b \u{2013} c \u{2019} &bogus; & d");
    }
}
