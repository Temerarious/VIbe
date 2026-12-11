//! The News page: buildwatch.online's progress to stable 30 fps play (its
//! leading build's score, and every build's beneath it on request), a card
//! that cycles through the newest articles of PortWatch VI and
//! buildwatch.online, and the whole list under it. Every item opens its own
//! page in the browser. The sites are read when the launcher starts and when
//! Refresh is pressed, never on a timer (`crate::news`). What was read last
//! time shows at once, so the page never waits: the new read replaces it
//! quietly when it comes. buildwatch.online's list read here is the Builds
//! tab's ranking too.

use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};

use eframe::egui;

use super::*;
use crate::news::{self, Article, Feed, Site};
use crate::theme::Theme;

/// How long each article stays in the cycling card, and how many it cycles through.
const TURN: Duration = Duration::from_secs(8);
const CYCLED: usize = 8;

#[derive(Default)]
pub(super) struct NewsState {
    feed: Option<Feed>,
    /// The sites' texts the feed was made of (kept between starts).
    raw: news::Raw,
    reading: Option<Receiver<(Feed, news::Raw)>>,
    /// The read under way was asked for (Refresh): only then is it shown.
    asked: bool,
    /// The PC's time when the feed was read.
    read_at: String,
    /// The article the cycling card shows, and since when.
    shown: usize,
    turned: Option<Instant>,
}

impl App {
    /// Shows what was read last time at once (the launcher's start): the
    /// News page and the Builds tab's ranking never wait for the sites.
    pub(super) fn news_from_cache(&mut self) {
        let raw = news::cached();
        if raw.portwatch.is_none() && raw.buildwatch.is_none() {
            return;
        }
        self.news.feed = Some(news::from_raw(&raw));
        self.ranking_from(&raw);
        self.news.raw = raw;
    }

    /// buildwatch.online's list, as the Builds tab's ranking, when that tab has
    /// none of its own yet.
    fn ranking_from(&mut self, raw: &news::Raw) {
        if self.outside.listing.is_none()
            && !matches!(self.outside.listed, Some(Ok(_)))
            && let Some(t) = &raw.buildwatch
        {
            let list = crate::builds::parse_buildwatch(t);
            if !list.is_empty() {
                self.outside.listed = Some(Ok(list));
            }
        }
    }

    /// Reads both sites on a thread of its own (the launcher's start, Refresh).
    pub(super) fn read_news(&mut self, ctx: &egui::Context) {
        if self.news.reading.is_some() {
            return;
        }
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        let cache = self.news.raw.clone();
        std::thread::spawn(move || {
            let (feed, raw) = news::fetch(&cache);
            news::keep(&raw);
            let _ = tx.send((feed, raw));
            ctx.request_repaint();
        });
        self.news.reading = Some(rx);
    }

    /// Takes in what a read found, once it has.
    pub(super) fn news_arrived(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.news.reading else { return };
        match rx.try_recv() {
            Ok((feed, raw)) => {
                // Quietly in place of what showed: the cycling card stays where it was.
                if self.news.feed.is_none() {
                    self.news.shown = 0;
                    self.news.turned = Some(Instant::now());
                }
                self.news.feed = Some(feed);
                self.news.reading = None;
                self.news.asked = false;
                self.news.read_at = super::shell::local_clock();
                // The fresh list is the Builds tab's ranking now.
                if let Some(t) = &raw.buildwatch
                    && self.outside.listing.is_none()
                {
                    let list = crate::builds::parse_buildwatch(t);
                    if !list.is_empty() {
                        self.outside.listed = Some(Ok(list));
                    }
                }
                self.news.raw = raw;
            }
            Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(300)),
            Err(TryRecvError::Disconnected) => self.news.reading = None,
        }
    }

    pub(super) fn news_page(&mut self, ui: &mut egui::Ui) {
        let t = self.theme();
        let reading = self.news.reading.is_some();
        ui.horizontal(|ui| {
            heading(ui, t, "News", "PortWatch VI and buildwatch.online, read when the launcher started and when refreshed.");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if action_enabled(ui, t, Some(Icon::Refresh), "Refresh", egui::vec2(140.0, 36.0), t.panel_hi, !reading).clicked() {
                    self.read_news(ui.ctx());
                    self.news.asked = true;
                }
                if reading && self.news.asked {
                    ui.spinner();
                } else if !self.news.read_at.is_empty() {
                    ui.label(egui::RichText::new(format!("Read at {}", self.news.read_at)).color(t.weak));
                }
            });
        });
        ui.add_space(6.0);
        let Some(feed) = self.news.feed.clone() else {
            ui.label(egui::RichText::new(if reading { "Reading the sites…" } else { "Not read yet: press Refresh." }).color(t.weak));
            return;
        };
        egui::ScrollArea::vertical().id_salt("news").show(ui, |ui| {
            for p in &feed.problems {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
                    crate::icons::paint(ui.painter(), r, Icon::Warning, WARN);
                    ui.label(egui::RichText::new(format!("Not read: {p}")).color(t.weak));
                });
            }
            progress_card(ui, t, &feed);
            ui.add_space(10.0);
            self.cycling_card(ui, t, &feed.articles);
            ui.add_space(10.0);
            card(t).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Latest").size(17.0).strong().color(t.text));
                    if ui.link("portwatch-vi.xyz/news").clicked() {
                        open_page(news::PORTWATCH);
                    }
                });
                ui.add_space(4.0);
                if feed.articles.is_empty() {
                    ui.label(egui::RichText::new("No articles were read.").color(t.weak));
                }
                for a in &feed.articles {
                    article_row(ui, t, a);
                }
            });
        });
    }

    /// The card that cycles through the newest articles, one every few
    /// seconds; it holds still while the pointer is over it. Its arrows and
    /// dots go straight to one.
    fn cycling_card(&mut self, ui: &mut egui::Ui, t: &Theme, articles: &[Article]) {
        let cycled = &articles[..articles.len().min(CYCLED)];
        if cycled.is_empty() {
            return;
        }
        let n = cycled.len();
        let shown = self.news.shown % n;
        let turned = *self.news.turned.get_or_insert_with(Instant::now);
        let a = &cycled[shown];
        let mut go: Option<usize> = None;
        let inner = card(t).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                site_badge(ui, t, a.site);
                if !a.category.is_empty() {
                    ui.label(egui::RichText::new(&a.category).color(t.text));
                }
                if !a.when.is_empty() {
                    ui.label(egui::RichText::new(&a.when).color(t.weak));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("›").on_hover_text("Next").clicked() {
                        go = Some((shown + 1) % n);
                    }
                    ui.label(egui::RichText::new(format!("{} of {n}", shown + 1)).color(t.weak));
                    if ui.small_button("‹").on_hover_text("Before").clicked() {
                        go = Some((shown + n - 1) % n);
                    }
                });
            });
            ui.add_space(4.0);
            ui.add(egui::Label::new(egui::RichText::new(&a.title).size(21.0).strong().color(t.text)).wrap());
            if !a.summary.is_empty() {
                let summary: String = if a.summary.chars().count() > 320 {
                    format!("{}…", a.summary.chars().take(320).collect::<String>().trim_end())
                } else {
                    a.summary.clone()
                };
                ui.add(egui::Label::new(egui::RichText::new(summary).color(t.weak)).wrap());
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if !a.link.is_empty() && action(ui, t, Some(Icon::Export), "Read more", egui::vec2(150.0, 34.0), t.accent).on_hover_text(&a.link).clicked() {
                    open_page(&a.link);
                }
                // The dots: one an article, the one shown lit.
                ui.add_space(12.0);
                for k in 0..n {
                    let (r, resp) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::click());
                    let lit = k == shown;
                    ui.painter().circle_filled(r.center(), if lit { 4.5 } else { 3.5 }, if lit { t.accent } else { egui::Color32::from_white_alpha(60) });
                    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        go = Some(k);
                    }
                }
            });
        });
        let held = inner.response.contains_pointer();
        // A thin line under the card: the time until the next article.
        let rect = inner.response.rect;
        let share = (turned.elapsed().as_secs_f32() / TURN.as_secs_f32()).clamp(0.0, 1.0);
        let line = egui::Rect::from_min_size(egui::pos2(rect.left() + 14.0, rect.bottom() - 4.0), egui::vec2((rect.width() - 28.0) * share, 2.0));
        ui.painter().rect_filled(line, 1.0, t.accent.gamma_multiply(if held { 0.3 } else { 0.7 }));
        if let Some(k) = go {
            self.news.shown = k;
            self.news.turned = Some(Instant::now());
        } else if held {
            // Held still: the time starts again when the pointer leaves.
            self.news.turned = Some(Instant::now());
        } else if turned.elapsed() >= TURN {
            self.news.shown = (shown + 1) % n;
            self.news.turned = Some(Instant::now());
        }
        if n > 1 {
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }
    }
}

/// buildwatch.online's progress: its leading build's score as the bar (the
/// site's own measure of the way to stable 30 fps play), then every build.
fn progress_card(ui: &mut egui::Ui, t: &Theme, feed: &Feed) {
    card(t).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Progress to stable 30 fps play").size(17.0).strong().color(t.text));
            if ui.link("buildwatch.online").clicked() {
                open_page(crate::builds::BUILDWATCH);
            }
        });
        let Some((top, score)) = feed.top() else {
            ui.label(egui::RichText::new("buildwatch.online's scores were not read.").color(t.weak));
            return;
        };
        ui.add_space(4.0);
        // The bar, with the share written on it.
        let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 22.0), egui::Sense::hover());
        let p = ui.painter();
        p.rect_filled(rect, 11.0, egui::Color32::from_white_alpha(22));
        let mut fill = rect;
        fill.set_width(rect.width() * (score as f32 / 100.0).clamp(0.0, 1.0));
        p.rect_filled(fill, 11.0, t.accent);
        p.text(rect.center(), egui::Align2::CENTER_CENTER, format!("{score}%"), egui::FontId::proportional(14.0), egui::Color32::WHITE);
        ui.add_space(4.0);
        let mut line = format!("{} leads", top.name);
        if !top.status.is_empty() {
            line.push_str(&format!(": {}", top.status));
        }
        line.push_str(if top.verified { ", verified" } else { ", estimated" });
        line.push_str(&format!(". {}% to go.", 100u32.saturating_sub(score)));
        let measured = figures(top);
        if !measured.is_empty() {
            line.push_str(&format!("  {measured}"));
        }
        ui.label(egui::RichText::new(line).color(t.text));
        let verified = feed.board.iter().filter(|l| l.verified).count();
        ui.label(
            egui::RichText::new(format!(
                "{} builds ranked, {verified} verified. The scores are buildwatch.online's, from its own test PCs, as read at the start.",
                feed.board.len()
            ))
            .color(t.weak),
        );
        egui::CollapsingHeader::new(egui::RichText::new("Every build").color(t.text)).id_salt("news-every-build").show(ui, |ui| {
            egui::Grid::new("news-board").num_columns(7).spacing([14.0, 6.0]).striped(true).show(ui, |ui| {
                for (k, l) in feed.board.iter().enumerate() {
                    ui.label(egui::RichText::new(format!("#{}", k + 1)).color(t.weak));
                    match news::safe_link(&l.url) {
                        Some(url) => {
                            if ui.link(&l.name).on_hover_text(&url).clicked() {
                                open_page(&url);
                            }
                        }
                        None => {
                            ui.label(egui::RichText::new(&l.name).color(t.text));
                        }
                    }
                    meter(ui, l.score.unwrap_or(0) as f32 / 100.0, 180.0, if l.verified { t.accent } else { t.weak });
                    ui.label(egui::RichText::new(l.score.map_or("-".into(), |s| format!("{s}%"))).color(t.text));
                    if l.verified {
                        badge(ui, "Verified", t.good.gamma_multiply(0.8));
                    } else {
                        badge(ui, "Estimated", t.panel_hi);
                    }
                    ui.label(egui::RichText::new(if l.status.is_empty() { "-".to_owned() } else { l.status.clone() }).color(t.weak));
                    let mut more = figures(l);
                    if let Some(at) = news::iso_time(&l.updated) {
                        if !more.is_empty() {
                            more.push_str("  ·  ");
                        }
                        more.push_str(&format!("updated {}", news::show_time(at)));
                    }
                    let tip = if l.desc.is_empty() { None } else { Some(l.desc.clone()) };
                    let r = ui.label(egui::RichText::new(more).color(t.weak).small());
                    if let Some(tip) = tip {
                        r.on_hover_text(tip);
                    }
                    ui.end_row();
                }
            });
        });
    });
}

/// A build's measured figures, those given.
fn figures(l: &crate::builds::Listed) -> String {
    let mut v = Vec::new();
    for (name, value) in [("fps", &l.fps), ("stability", &l.stability), ("graphics", &l.graphics)] {
        if !value.is_empty() && !value.eq_ignore_ascii_case("n/a") {
            v.push(format!("{name} {value}"));
        }
    }
    v.join(" · ")
}

/// Which site an article is from, as a coloured word.
fn site_badge(ui: &mut egui::Ui, t: &Theme, site: Site) {
    let fill = match site {
        Site::PortWatch => t.accent,
        Site::BuildWatch => t.good.gamma_multiply(0.8),
    };
    badge(ui, site.label(), fill);
}

/// One line of the list: the site, the date, the title (opening its page),
/// its summary on hover.
fn article_row(ui: &mut egui::Ui, t: &Theme, a: &Article) {
    ui.horizontal_wrapped(|ui| {
        site_badge(ui, t, a.site);
        if !a.when.is_empty() {
            ui.label(egui::RichText::new(&a.when).color(t.weak).small());
        }
        let r = if a.link.is_empty() {
            ui.label(egui::RichText::new(&a.title).color(t.text))
        } else {
            let r = ui.link(egui::RichText::new(&a.title).color(t.text));
            if r.clicked() {
                open_page(&a.link);
            }
            r
        };
        if !a.summary.is_empty() {
            r.on_hover_text(&a.summary);
        }
    });
    ui.add_space(2.0);
}
