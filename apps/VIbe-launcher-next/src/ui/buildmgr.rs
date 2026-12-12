//! The Build Manager: VIbe first, in a box of its own (it is not listed on
//! buildwatch.online, but it is the build this launcher is made for), with
//! its updates, builds and tools; then the builds buildwatch.online ranks,
//! as store cards (picture, name, developer, description, Add To Launcher).
//! A card opens its page: what it needs, its version, how it is built and
//! started. Every download, build and start is shown first with the warning.

use std::path::Path;

use eframe::egui;

use super::*;
use crate::theme::Theme;

const STORE_W: f32 = 300.0;
const STORE_H: f32 = 330.0;

impl App {
    pub(super) fn build_manager(&mut self, ui: &mut egui::Ui) {
        self.outside_poll(ui.ctx());
        if self.outside.listed.is_none() && self.outside.listing.is_none() {
            self.outside_list(ui.ctx());
        }
        let rows = match &self.outside.listed {
            Some(Ok(l)) => builds::ranked(Some(l)),
            _ => builds::ranked(None),
        };
        if let Some(key) = self.outside.selected.clone()
            && let Some(r) = rows.iter().find(|r| r.key() == key)
        {
            self.build_page(ui, r);
            return;
        }
        let t = self.theme();
        egui::ScrollArea::vertical().id_salt("build-manager").show(ui, |ui| {
            self.vibe_box(ui);
            ui.add_space(18.0);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Ranked on buildwatch").size(22.0).strong().color(t.text));
                ui.add_space(10.0);
                if self.outside.listing.is_some() {
                    ui.spinner();
                    ui.label(egui::RichText::new("reading its ranking").color(t.weak));
                } else {
                    match &self.outside.listed {
                        Some(Ok(l)) => ui.label(egui::RichText::new(format!("{} projects", l.len())).color(t.weak)),
                        Some(Err(e)) => ui.label(egui::RichText::new(format!("{e}: shown in its order of 7 December")).color(t.weak)),
                        None => ui.label(""),
                    };
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if action_enabled(ui, t, Some(Icon::Refresh), "Read again", egui::vec2(140.0, 34.0), t.panel_hi, self.outside.listing.is_none()).clicked() {
                        self.outside_list(ui.ctx());
                    }
                    if action(ui, t, None, "buildwatch.online", egui::vec2(170.0, 34.0), t.panel_hi).on_hover_text(builds::BUILDWATCH).clicked() {
                        open_page(builds::BUILDWATCH);
                    }
                });
            });
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
                crate::icons::paint(ui.painter(), r, Icon::Warning, WARN);
                ui.label(egui::RichText::new(builds::WARNING).color(WARN));
            });
            ui.add_space(10.0);
            let gap = 16.0;
            let full = ui.available_width();
            let columns = ((full + gap) / (STORE_W + gap)).floor().max(1.0) as usize;
            let width = ((full - gap * (columns as f32 - 1.0)) / columns as f32).min(STORE_W + 80.0);
            for row in rows.chunks(columns) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for r in row {
                        self.store_card(ui, r, width);
                    }
                });
                ui.add_space(gap);
            }
        });
    }

    /// VIbe's own box: what it is, where it is, its updates, builds and tools.
    fn vibe_box(&mut self, ui: &mut egui::Ui) {
        let t = self.theme();
        let root = self.s.root();
        egui::Frame::new()
            .fill(t.panel)
            .stroke(egui::Stroke::new(2.0_f32, t.accent))
            .corner_radius(18.0)
            .inner_margin(20.0)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    if let Some((_, mark)) = &self.mark {
                        let h = 64.0;
                        let size = egui::vec2(h * mark.size()[0] as f32 / mark.size()[1] as f32, h);
                        let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                        ui.painter().image(mark.id(), rect, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
                    }
                    ui.add_space(14.0);
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("VIbe").size(28.0).strong().color(t.text));
                            badge(ui, "This launcher's build", t.accent);
                            badge(ui, "Not listed on buildwatch", t.panel_hi);
                        });
                        ui.label(egui::RichText::new("Developer: Temerarious").color(t.weak));
                        ui.label(
                            egui::RichText::new(
                                "VIbe is not listed on buildwatch.online, but it is the build this launcher is made for: every title \
                                 starts with it unless its options choose another build.",
                            )
                            .color(t.text),
                        );
                    });
                });
                ui.add_space(10.0);
                // Where it is, and what is built.
                match &root {
                    Some(r) => {
                        let built = |b: Build| b.exe(r).is_file();
                        ui.horizontal_wrapped(|ui| {
                            ui.label(egui::RichText::new(r.display().to_string()).monospace().color(t.weak));
                            badge(ui, if built(Build::Release) { "Release built" } else { "Release not built" }, if built(Build::Release) { t.good } else { t.panel_hi });
                            badge(ui, if built(Build::Diag) { "Diagnostics built" } else { "Diagnostics not built" }, if built(Build::Diag) { t.good } else { t.panel_hi });
                            if let Some(c) = &self.check {
                                ui.label(egui::RichText::new(c.summary()).color(t.weak).small());
                            }
                        });
                    }
                    None => {
                        ui.label(egui::RichText::new("The VIbe folder is not chosen yet (Settings, Paths).").color(WARN));
                    }
                }
                ui.add_space(10.0);
                let Some(root) = root else { return };
                let mut plans = Vec::new();
                let one = |title: &str, root: &Path, name: &str, w: Work| Plan { title: title.into(), root: root.to_path_buf(), steps: vec![(name.into(), w)], capture_dir: None };
                let game = jobs::GAME.load(std::sync::atomic::Ordering::Relaxed);
                let (mut check, mut update, mut restart) = (false, false, false);
                ui.horizontal_wrapped(|ui| {
                    let can = self.check.as_ref().is_some_and(Check::can_update) && self.updating.is_none() && !game;
                    update = action_enabled(ui, t, Some(Icon::Download), "Update", egui::vec2(140.0, 40.0), t.good, can)
                        .on_hover_text("git pull --ff-only, then the release build.")
                        .clicked();
                    check = action_enabled(ui, t, Some(Icon::Refresh), "Check for updates", egui::vec2(200.0, 40.0), t.panel_hi, self.looking.is_none()).clicked();
                    for b in [Build::Release, Build::Diag] {
                        if action(ui, t, Some(Icon::Build), b.label(), egui::vec2(200.0, 40.0), t.panel_hi).on_hover_text(format!("cargo {}", b.cargo_args().join(" "))).clicked() {
                            plans.push(one(b.label(), &root, b.label(), self.build_work(b)));
                        }
                    }
                    if self.updated {
                        restart = action(ui, t, Some(Icon::Refresh), "Restart the launcher", egui::vec2(210.0, 40.0), t.accent).clicked();
                    }
                });
                let mut on = !self.s.no_update_check;
                if toggle(ui, &mut on, "Check for updates when the launcher starts").changed() {
                    self.s.no_update_check = !on;
                    self.changed();
                }
                egui::CollapsingHeader::new(egui::RichText::new("VIbe's tools").color(t.text)).id_salt("vibe-tools").show(ui, |ui| {
                    let title = self.selected.filter(|&i| i < self.s.titles.len());
                    ui.label(egui::RichText::new(match title {
                        Some(i) => format!("For the title on the wheel: {}", self.s.titles[i].name),
                        None => "Choose a title on the wheel for the title's tools.".into(),
                    }).color(t.weak));
                    let exe = |s: &Settings, i: usize| s.options_for(i).build.exe(&root);
                    let tool = |ui: &mut egui::Ui, label: &str, about: &str, enabled: bool| {
                        let mut pressed = false;
                        ui.horizontal(|ui| {
                            pressed = action_enabled(ui, t, None, label, egui::vec2(220.0, 34.0), t.panel_hi, enabled).clicked();
                            ui.label(egui::RichText::new(about).color(t.weak));
                        });
                        pressed
                    };
                    if tool(ui, "Translator tests", "The shader translator's own tests.", true) {
                        let args = ["test", "--release", "--locked", "-p", "VIbe-shader"].map(str::to_owned).to_vec();
                        plans.push(one("Translator tests", &root, "cargo test -p VIbe-shader", Work::Test { args }));
                    }
                    if tool(ui, "Warm the shader cache", "Every shader of the title translated ahead of a run.", title.is_some())
                        && let Some(i) = title
                    {
                        let w = self.warm_work(&root, i, self.s.options_for(i).build, true);
                        plans.push(one(&format!("Warm-up: {}", self.s.titles[i].name), &root, "Shader cache warm-up", w));
                    }
                    if tool(ui, "Make the pipelines ahead", "VIbe warm: the pipelines earlier runs wrote down, made ahead.", title.is_some())
                        && let Some(i) = title
                    {
                        match self.pipelines_work(&root, i) {
                            Ok(w) => plans.push(one(&format!("Pipelines: {}", self.s.titles[i].name), &root, "VIbe warm", w)),
                            Err(e) => self.message = e,
                        }
                    }
                    if tool(ui, "Translator report", "VIbe translate: what the translator cannot handle yet.", title.is_some())
                        && let Some(i) = title
                    {
                        let (env, _) = self.run_env(i, &root, "", true);
                        let args = vec!["translate".to_owned(), self.s.titles[i].folder.display().to_string()];
                        plans.push(one(&format!("Translator report: {}", self.s.titles[i].name), &root, "VIbe translate", Work::Tool { exe: exe(&self.s, i), args, env, log: "translate".into() }));
                    }
                    if tool(ui, "Import census", "VIbe census: the title's imports VIbe covers, and the missing ones.", title.is_some())
                        && let Some(i) = title
                    {
                        let env = self.path_env(&self.s.titles[i].folder).into_iter().collect();
                        let args = vec!["census".to_owned(), self.s.titles[i].folder.display().to_string(), "--missing".into()];
                        plans.push(one(&format!("Import census: {}", self.s.titles[i].name), &root, "VIbe census --missing", Work::Tool { exe: exe(&self.s, i), args, env, log: "census".into() }));
                    }
                    if tool(ui, "Configuration check", "VIbe config: the folders VIbe uses and whether they are right.", true) {
                        let w = Work::Tool { exe: Build::Release.exe(&root), args: vec!["config".into()], env: self.plain_env(), log: "config".into() };
                        plans.push(one("Configuration check", &root, "VIbe config", w));
                    }
                    if tool(ui, "Upscaler check", "Whether NVIDIA's files load and what this card supports.", true) {
                        let o = self.s.launch.clone();
                        let (nvidia, _) = switches::nvidia_dir(&o, Some(&root));
                        let mut env = self.plain_env();
                        env.insert("VIbe_STREAMLINE_DIR".into(), nvidia.display().to_string());
                        if o.dlss != DlssMode::Off {
                            env.insert("VIbe_DLSS_MODE".into(), o.dlss.arg().into());
                        }
                        let w = Work::Tool { exe: Build::Release.exe(&root), args: vec!["upscaler-check".into()], env, log: "upscaler".into() };
                        plans.push(one("Upscaler check", &root, "VIbe upscaler-check", w));
                    }
                    if tool(ui, "Copy crash symbols", "The diagnostics build and its symbols beside the logs, to read crash stacks.", true) {
                        let d = root.join("target").join("diag");
                        let s = settings::runs_dir().join("sym");
                        let files = vec![(d.join("VIbe.exe"), s.join("VIbe.exe")), (d.join("VIbe.pdb"), s.join("VIbe.pdb"))];
                        plans.push(one("Crash symbols", &root, "Copying the diagnostics build", Work::Copy { files }));
                    }
                    if let Some(Check::Known { news, .. }) = &self.check
                        && !news.is_empty()
                    {
                        ui.add_space(6.0);
                        ui.label(egui::RichText::new(format!("New commits ({})", news.len())).strong().color(t.text));
                        for line in news {
                            ui.label(egui::RichText::new(line).monospace().small().color(t.weak));
                        }
                    }
                });
                for p in plans {
                    self.start(p);
                }
                if check {
                    self.look(ui.ctx(), true, true);
                }
                if update {
                    self.take_update(&root);
                }
                if restart {
                    self.restart(ui.ctx(), &root);
                }
            });
    }

    /// One build as a store card: its picture across the top with its place,
    /// its name, developer and description, its figures, and Add To Launcher.
    fn store_card(&mut self, ui: &mut egui::Ui, r: &builds::Ranked, width: f32) {
        let t = self.theme();
        let key = r.key();
        let (rect, card) = ui.allocate_exact_size(egui::vec2(width, STORE_H), egui::Sense::click());
        let card = card.on_hover_cursor(egui::CursorIcon::PointingHand);
        card.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, r.name()));
        let p = ui.painter().clone();
        let lit = card.hovered() || card.has_focus();
        p.rect_filled(rect, 16.0, if lit { t.panel_hi } else { t.panel });
        focus_ring(ui, &card, rect, t);
        // The picture across the top: the build's own, on its colours.
        let art = egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), 132.0));
        crate::modart::paint(&p, art, r.name(), "build engine");
        if let Some(tex) = r.picture().and_then(|url| self.picture(ui.ctx(), &url)) {
            let side = 92.0;
            let at = egui::Rect::from_center_size(art.center(), egui::vec2(side, side));
            p.rect_filled(at.expand(4.0), 22.0, egui::Color32::from_black_alpha(120));
            p.add(egui::epaint::RectShape::filled(at, 20.0, egui::Color32::WHITE).with_texture(tex.id(), egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0))));
        }
        if let Some(n) = r.rank {
            let b = egui::Rect::from_min_size(art.min + egui::vec2(12.0, 12.0), egui::vec2(46.0, 26.0));
            p.rect_filled(b, 13.0, t.accent);
            p.text(b.center(), egui::Align2::CENTER_CENTER, format!("#{n}"), egui::FontId::proportional(14.0), egui::Color32::WHITE);
        }
        let added = r.project.is_some_and(|pr| self.s.builds.get(pr.id).is_some_and(|c| c.added));
        if added {
            let b = egui::Rect::from_min_size(egui::pos2(art.right() - 82.0, art.top() + 12.0), egui::vec2(70.0, 26.0));
            p.rect_filled(b, 13.0, t.good);
            p.text(b.center(), egui::Align2::CENTER_CENTER, "Added", egui::FontId::proportional(13.0), egui::Color32::WHITE);
        }
        // The words.
        let body = egui::Rect::from_min_max(egui::pos2(rect.left() + 16.0, art.bottom() + 12.0), egui::pos2(rect.right() - 16.0, rect.bottom() - 62.0));
        let mut c = ui.new_child(egui::UiBuilder::new().max_rect(body).layout(egui::Layout::top_down(egui::Align::Min)));
        c.style_mut().interaction.selectable_labels = false;
        c.spacing_mut().item_spacing.y = 3.0;
        c.label(egui::RichText::new(r.name()).size(19.0).strong().color(t.text));
        c.label(egui::RichText::new(format!("Developer: {}", r.author())).color(t.weak));
        let desc = r.listed.as_ref().map(|l| l.desc.clone()).filter(|d| !d.is_empty()).or_else(|| r.project.map(|p| p.note.to_owned())).unwrap_or_default();
        c.add(egui::Label::new(egui::RichText::new(short(&desc, 120)).color(t.text).size(13.5)).wrap());
        if let Some(l) = &r.listed {
            c.horizontal_wrapped(|ui| {
                if let Some(score) = l.score {
                    badge(ui, &format!("{score}%"), t.good.gamma_multiply(0.8));
                }
                for w in [l.status.as_str(), l.vendor.as_str(), l.os.as_str()].into_iter().filter(|s| !s.is_empty()) {
                    badge(ui, w, t.panel_hi);
                }
                if l.verified {
                    badge(ui, "Verified", t.accent_soft);
                }
            });
        }
        // The button along the bottom.
        let b = egui::Rect::from_min_max(egui::pos2(rect.left() + 16.0, rect.bottom() - 54.0), egui::pos2(rect.right() - 16.0, rect.bottom() - 14.0));
        let mut bu = ui.new_child(egui::UiBuilder::new().max_rect(b));
        let label = if added { "Open" } else if r.source().is_some() { "Add To Launcher" } else { "How to get it" };
        let fill = if added { t.panel_hi } else { t.good };
        let icon = if added { Icon::Info } else { Icon::Download };
        let pressed = action(&mut bu, t, Some(icon), label, b.size(), fill).clicked();
        if pressed && !added {
            self.add_to_launcher(r);
        } else if pressed || card.clicked() {
            self.outside.selected = Some(key);
        }
    }

    /// Add To Launcher: for a build with public source, its download and
    /// build in one go (shown first with the warning), and it is offered as
    /// a title's build; for one that ships its own programs, how to get it.
    fn add_to_launcher(&mut self, r: &builds::Ranked) {
        let Some(root) = self.s.data_root.clone() else {
            self.message = "Make Vibe-Data first (Settings, Paths): each build gets a folder of its own there.".into();
            return;
        };
        match (r.project, r.source()) {
            (Some(project), Some(url)) => {
                let dir = builds::folder(&root, project.id);
                let fetched = dir.join("source").join(".git").is_dir();
                let version = self.s.builds.get(project.id).map(|c| c.version.clone()).unwrap_or_default();
                let git = self.git();
                let mut runs: Vec<Vec<String>> = Vec::new();
                if fetched {
                    runs.push(["-C", "source", "fetch", "--tags", "--force", "--prune", "origin"].map(str::to_owned).to_vec());
                } else {
                    runs.push(["clone", "--no-checkout", url, "source"].map(str::to_owned).to_vec());
                }
                runs.push(["-C", "source", "checkout", "--detach", "--force", &builds::rev_of(&version)].map(str::to_owned).to_vec());
                runs.push(["-C", "source", "submodule", "update", "--init", "--recursive"].map(str::to_owned).to_vec());
                let mut lines: Vec<String> = runs.iter().map(|a| format!("git {}", a.join(" "))).collect();
                let mut steps: Vec<(String, Work)> = runs
                    .into_iter()
                    .zip(lines.clone())
                    .map(|(args, l)| (l, Work::Program { program: git.clone(), args, log: format!("outside-{}-fetch", project.id), alone: true }))
                    .collect();
                // Its build, in the source folder: `cd source` is said, the
                // plan's root is the build's folder.
                for line in project.build {
                    let Some((program, args)) = builds::program_line(line, &dir.join("source"), None) else { continue };
                    let mut args_in = vec![];
                    args_in.extend(args);
                    lines.push(format!("(in source) {line}"));
                    steps.push(((*line).to_owned(), Work::Program { program, args: args_in, log: format!("outside-{}-build", project.id), alone: true }));
                }
                let missing: Vec<&str> = project.needs.iter().filter(|n| !builds::have(n)).map(|n| n.name).collect();
                if !missing.is_empty() {
                    lines.push(format!("Not found on this PC yet: {} (its page in the Build Manager links them).", missing.join(", ")));
                }
                let plan = Plan { title: format!("{}: add to the launcher", project.name), root: dir.clone(), steps, capture_dir: None };
                self.outside.pending = Some(Pending {
                    what: format!("Add {} to the launcher", project.name),
                    intro: "It downloads its source with git into Vibe-Data\\Builds, then builds it as its creators say:",
                    lines,
                    act: Act::Run(plan),
                    adds: Some(project.id.to_owned()),
                    trusts: None,
                });
            }
            _ => {
                let page = r.page().map(str::to_owned);
                let mut lines = vec![
                    "It ships its own programs (or its own installer): VIbe downloads no programs.".to_owned(),
                    "1. Open its page and follow its creators' download and install steps.".to_owned(),
                    "2. Keep it in its own folder, e.g. Vibe-Data\\Builds\\<its name>.".to_owned(),
                    "3. Start it as its page says; its titles can still sit in your library.".to_owned(),
                ];
                if let Some(p) = &page {
                    lines.push(p.clone());
                }
                self.outside.pending = Some(Pending {
                    what: format!("How to get {}", r.name()),
                    intro: "Steps to follow:",
                    lines,
                    act: page.map_or(Act::Note, Act::Open),
                    adds: None,
                    trusts: None,
                });
            }
        }
    }

    /// A build's own page: what buildwatch.online says, what it needs, its
    /// version, its folder, how it is built and started, and its mods folder.
    fn build_page(&mut self, ui: &mut egui::Ui, r: &builds::Ranked) {
        let t = self.theme();
        let mut back = false;
        ui.horizontal(|ui| {
            back = action(ui, t, Some(Icon::Back), "Build Manager", egui::vec2(180.0, 40.0), t.panel_hi).clicked();
            ui.add_space(12.0);
            if let Some(tex) = r.picture().and_then(|url| self.picture(ui.ctx(), &url)) {
                ui.add(egui::Image::new(&tex).fit_to_exact_size(egui::vec2(48.0, 48.0)).corner_radius(10.0));
            }
            ui.vertical(|ui| {
                let place = r.rank.map_or(String::new(), |n| format!("#{n}  "));
                ui.label(egui::RichText::new(format!("{place}{}", r.name())).size(26.0).strong().color(t.text));
                ui.label(egui::RichText::new(format!("Developer: {}", r.author())).color(t.weak));
            });
        });
        ui.add_space(10.0);
        let data_root = self.s.data_root.clone().filter(|d| d.is_dir());
        egui::ScrollArea::vertical().id_salt("build-page").show(ui, |ui| {
            sheet(t).show(ui, |ui| {
                ui.set_width(ui.available_width());
                if let Some(l) = &r.listed {
                    if !l.desc.is_empty() {
                        ui.label(egui::RichText::new(&l.desc).color(t.text).size(15.0));
                    }
                    let when = l.updated.replace('T', " ");
                    ui.label(egui::RichText::new(format!("On buildwatch.online: {}updated {}", if l.verified { "verified, " } else { "" }, when.trim_end_matches('Z'))).color(t.weak));
                }
                let Some(project) = r.project else {
                    if let Some(page) = r.page()
                        && action(ui, t, None, "Its page", egui::vec2(140.0, 36.0), t.panel_hi).on_hover_text(page).clicked()
                    {
                        open_page(page);
                    }
                    return;
                };
                if !project.note.is_empty() {
                    ui.label(egui::RichText::new(project.note).color(t.text));
                }
                ui.add_space(8.0);
                let added = self.s.builds.get(project.id).is_some_and(|c| c.added);
                ui.horizontal_wrapped(|ui| {
                    if !added {
                        if action(ui, t, Some(Icon::Download), "Add To Launcher", egui::vec2(200.0, 42.0), t.good).clicked() {
                            self.add_to_launcher(r);
                        }
                    } else if action(ui, t, Some(Icon::Trash), "Take out of the launcher", egui::vec2(240.0, 42.0), t.panel_hi)
                        .on_hover_text("No title is offered it any more; its folder stays.")
                        .clicked()
                    {
                        self.s.builds.entry(project.id.into()).or_default().added = false;
                        for title in &mut self.s.titles {
                            if title.engine == project.id {
                                title.engine.clear();
                            }
                        }
                        self.changed();
                    }
                    if let Some(page) = r.page()
                        && action(ui, t, None, "Its page", egui::vec2(140.0, 42.0), t.panel_hi).on_hover_text(page).clicked()
                    {
                        open_page(page);
                    }
                });
                let Some(url) = project.git else { return };
                ui.add_space(10.0);
                heading(ui, t, "What it needs", "");
                for need in project.needs {
                    let have = builds::have(need);
                    option_row(ui, t, need.name, "", |ui| {
                        found_label(ui, have);
                        if !have && ui.button("Download page").on_hover_text(need.page).clicked() {
                            open_page(need.page);
                        }
                        false
                    });
                }
                let Some(root) = data_root else {
                    ui.label(egui::RichText::new("Make Vibe-Data first (Settings, Paths).").color(WARN));
                    return;
                };
                let dir = builds::folder(&root, project.id);
                let source = dir.join("source");
                let fetched = source.join(".git").is_dir();
                ui.add_space(10.0);
                heading(ui, t, "Its source", "");
                option_row(ui, t, "Folder", "", |ui| {
                    if ui.link(dir.display().to_string()).clicked() {
                        let _ = std::fs::create_dir_all(&dir);
                        open(&dir);
                    }
                    false
                });
                self.versions_row(ui, t, project, url);
                let choice = self.s.builds.get(project.id).cloned().unwrap_or_default();
                let (mut fetch, mut build, mut update) = (false, false, false);
                ui.horizontal(|ui| {
                    if fetched && !project.build.is_empty() {
                        update = action(ui, t, Some(Icon::Download), "Update and build", egui::vec2(210.0, 38.0), t.good)
                            .on_hover_text("In one go: its newest source at the version chosen above, then its build as its creators give it")
                            .clicked();
                    }
                    fetch = action(ui, t, Some(Icon::Download), if fetched { "Download again" } else { "Download its source" }, egui::vec2(220.0, 38.0), t.panel_hi).clicked();
                    if !project.build.is_empty() {
                        build = action_enabled(ui, t, Some(Icon::Build), "Build", egui::vec2(140.0, 38.0), t.panel_hi, fetched).on_hover_text(project.build.join("\n")).clicked();
                    }
                    if action_enabled(ui, t, Some(Icon::Refresh), "Read its options", egui::vec2(190.0, 38.0), t.panel_hi, fetched).clicked() {
                        self.read_help(ui.ctx(), project);
                    }
                });
                ui.add_space(6.0);
                let mut line = if choice.run.is_empty() { project.run.to_owned() } else { choice.run.clone() };
                if option_row(ui, t, "Start line", "The command its docs give; {game} is the title's program. Run from its source folder.", |ui| {
                    ui.add(egui::TextEdit::singleline(&mut line).desired_width(420.0).hint_text("e.g. target\\release\\x.exe play \"{game}\"")).changed()
                }) {
                    self.s.builds.entry(project.id.into()).or_default().run = if line == project.run { String::new() } else { line.clone() };
                    self.changed();
                }
                if !project.mods.is_empty() {
                    let mods = builds::expand(project.mods);
                    option_row(ui, t, "Its mods folder", "Where it loads mods from, as its README says.", |ui| {
                        if ui.link(mods.display().to_string()).clicked() {
                            let _ = std::fs::create_dir_all(&mods);
                            open(&mods);
                        }
                        false
                    });
                }
                if update {
                    self.add_to_launcher(r);
                    if let Some(p) = &mut self.outside.pending {
                        p.what = format!("Update {}", project.name);
                        p.intro = "It downloads its newest source with git (at the version chosen), then builds it as its creators say:";
                        p.adds = None;
                    }
                }
                if fetch {
                    self.outside_fetch(project, url, &dir, fetched, &choice.version);
                }
                if build {
                    self.outside_build(project, &source);
                }
            });
        });
        if back {
            self.outside.selected = None;
        }
    }

    /// The version a build is fetched at, and its branches and tags once
    /// looked up.
    fn versions_row(&mut self, ui: &mut egui::Ui, t: &Theme, project: &'static builds::Project, url: &'static str) {
        let chosen = self.s.builds.get(project.id).map(|c| c.version.clone()).unwrap_or_default();
        let mut picked = None;
        option_row(ui, t, "Version", "", |ui| {
            ui.label(if chosen.is_empty() { "its default branch" } else { &chosen });
            if self.outside.asking.iter().any(|(id, _)| *id == project.id) {
                ui.spinner();
            } else if ui.button(if self.outside.versions.contains_key(project.id) { "Look again" } else { "Look up versions" }).clicked() {
                self.outside_versions(ui.ctx(), project.id, url);
            }
            if !chosen.is_empty() && ui.button("Default branch").clicked() {
                picked = Some(String::new());
            }
            false
        });
        if let Some(Ok((list, head))) = self.outside.versions.get(project.id) {
            let search = self.outside.search.entry(project.id).or_default();
            ui.add(egui::TextEdit::singleline(search).desired_width(260.0).hint_text("Search a branch or tag"));
            let needle = search.to_lowercase();
            egui::ScrollArea::vertical().id_salt(("versions", project.id)).max_height(160.0).show(ui, |ui| {
                for v in list.iter().filter(|v| needle.is_empty() || v.name.to_lowercase().contains(&needle)).take(300) {
                    let default = !v.tag && head.as_deref() == Some(v.name.as_str());
                    if ui.selectable_label(chosen == v.key(), format!("{}{}   {}", v.key(), if default { " (default)" } else { "" }, v.commit)).clicked() {
                        picked = Some(v.key());
                    }
                }
            });
        } else if let Some(Err(e)) = self.outside.versions.get(project.id) {
            ui.label(egui::RichText::new(e).color(t.weak));
        }
        if let Some(key) = picked {
            self.s.builds.entry(project.id.into()).or_default().version = key;
            self.changed();
        }
    }
}

/// At most `n` characters, with an ellipsis when cut.
pub(super) fn short(s: &str, n: usize) -> String {
    if s.chars().count() <= n { s.to_owned() } else { format!("{}…", s.chars().take(n).collect::<String>().trim_end()) }
}
