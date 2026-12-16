//! Das Hauptfenster.

mod fields;
mod guide;
mod stage;
mod style;

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime};

use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{Theme, TitleBar};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use pitwindow_core::config::{Anchor, Config, GameProfile, Mask, Shape};
use pitwindow_core::lang::{Lang, Language, tr};
use pitwindow_core::paths;

use fields::Field;
use stage::{Scene, ShapeDraw, WorldRect, Xf};
use style::icons as ic;
use style::*;

pub fn apply_theme(cx: &mut App) {
    Theme::update(cx, |t| {
        t.colors.background = c(BG);
        t.colors.foreground = c(TEXT);
        t.colors.border = c(BORDER);
        t.colors.input = c(BORDER_HI);
        t.colors.primary = c(ACCENT);
        t.colors.primary_hover = c(0xe879f9);
        t.colors.primary_foreground = c(0xffffff);
        t.colors.ring = c(ACCENT);
        t.colors.muted_foreground = c(MUTED);
        t.colors.switch = c(BORDER_HI);
        t.colors.title_bar = c(SIDEBAR);
        t.colors.title_bar_border = c(BORDER);
        t.colors.selection = ca(ACCENT, 0.35);
        t.radius = px(8.0);
    });
}

fn mtime() -> Option<SystemTime> {
    std::fs::metadata(paths::config_path()).and_then(|m| m.modified()).ok()
}

/// Spiele, die schon einmal mit PitWindow liefen (aus den Log-Dateien).
fn seen_games() -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(paths::log_dir())
        .map(|d| d.flatten().filter_map(|e| e.file_name().to_string_lossy().strip_suffix(".log").map(|s| format!("{s}.exe"))).collect())
        .unwrap_or_default();
    v.sort();
    v
}

fn open_in_explorer(path: &std::path::Path, select: bool) {
    let mut cmd = std::process::Command::new("explorer.exe");
    if select {
        cmd.arg(format!("/select,{}", path.display()));
    } else {
        cmd.arg(path);
    }
    let _ = cmd.spawn();
}

fn shape_icon(s: Shape) -> &'static [u8] {
    match s {
        Shape::Ellipse => ic::CIRCLE,
        Shape::Rectangle => ic::SQUARE,
        Shape::RoundedRectangle => ic::SQUARE_ROUND,
        Shape::Ring => ic::RING,
        Shape::Polygon => ic::POLYGON,
    }
}

/// Wandelt die aktuelle Form in Freiform-Punkte um, damit sie gleich aussieht.
fn to_polygon(m: &mut Mask) {
    let (hw, hh) = (m.width * 0.5, m.height * 0.5);
    let ellipse = |n: usize| -> Vec<[f32; 2]> {
        (0..n)
            .map(|i| {
                let a = i as f32 / n as f32 * std::f32::consts::TAU;
                [a.cos() * hw, a.sin() * hh]
            })
            .collect()
    };
    let (pts, smooth) = match m.shape {
        Shape::Polygon => return,
        Shape::Ellipse | Shape::Ring => (ellipse(12), true),
        Shape::Rectangle | Shape::RoundedRectangle => (vec![[-hw, -hh], [hw, -hh], [hw, hh], [-hw, hh]], false),
    };
    m.smooth = smooth;
    m.set_polygon_local(&pts, false);
}

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Game,
    Guide,
    Hotkeys,
    Settings,
    System,
}

enum Drag {
    Scrub { field: Field, start_x: f32, start: f32 },
    Mask { idx: usize, grab: [f32; 2] },
    Point { idx: usize },
}

struct ShapeEdit {
    game: usize,
    mask: usize,
    points: Vec<[f32; 2]>,
    view_half: f32,
}

pub struct PitApp {
    cfg: Config,
    saved: Config,
    mtime: Option<SystemTime>,
    last_poll: Instant,
    dirty_at: Option<Instant>,
    save_error: Option<String>,
    page: Page,
    game: usize,
    mask: usize,
    status: pitwindow::Status,
    status_at: Instant,
    seen: Vec<String>,
    toasts: Vec<(SharedString, bool, Instant)>,
    confirm: Option<(String, Instant)>,
    drag: Option<Drag>,
    stage_bounds: Rc<Cell<Bounds<Pixels>>>,
    frozen_rect: Option<WorldRect>,
    last_rect: WorldRect,
    shape_edit: Option<ShapeEdit>,
    game_name: Entity<InputState>,
    game_exe: Entity<InputState>,
    mask_name: Entity<InputState>,
    inputs_for: Option<(usize, usize)>,
    inputs_lang: Option<Lang>,
    _subs: Vec<Subscription>,
    _tick: Task<()>,
}

impl PitApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> PitApp {
        let mut toasts = Vec::new();
        let cfg = match Config::load(&paths::config_path()) {
            Ok(c) => c,
            Err(e) => {
                toasts.push((tr(format!("Settings file is broken, defaults loaded: {e}"), format!("Einstellungsdatei fehlerhaft, Standardwerte geladen: {e}")).into(), true, Instant::now()));
                Config::default()
            }
        };
        let game_name = cx.new(|cx| InputState::new(window, cx).placeholder(tr("Game name", "Name des Spiels")));
        let game_exe = cx.new(|cx| InputState::new(window, cx).placeholder(tr("e.g. Le Mans Ultimate.exe", "z. B. Le Mans Ultimate.exe")));
        let mask_name = cx.new(|cx| InputState::new(window, cx).placeholder(tr("Mask name", "Name der Maske")));
        let subs = vec![
            cx.subscribe_in(&game_name, window, |this, s, e: &InputEvent, _, cx| {
                if matches!(e, InputEvent::Change) {
                    let v = s.read(cx).value().to_string();
                    if let Some(g) = this.cfg.games.get_mut(this.game) {
                        g.name = v;
                        cx.notify();
                    }
                }
            }),
            cx.subscribe_in(&game_exe, window, |this, s, e: &InputEvent, _, cx| {
                if matches!(e, InputEvent::Change) {
                    let v = s.read(cx).value().trim().to_string();
                    if let Some(g) = this.cfg.games.get_mut(this.game) {
                        g.exe = v;
                        cx.notify();
                    }
                }
            }),
            cx.subscribe_in(&mask_name, window, |this, s, e: &InputEvent, _, cx| {
                if matches!(e, InputEvent::Change) {
                    let v = s.read(cx).value().to_string();
                    if let Some(m) = this.cfg.games.get_mut(this.game).and_then(|g| g.masks.get_mut(this.mask)) {
                        m.name = v;
                        cx.notify();
                    }
                }
            }),
        ];
        let tick = cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(200)).await;
                if this.update_in(cx, |this, window, cx| this.tick(window, cx)).is_err() {
                    break;
                }
            }
        });
        let weak = cx.entity().downgrade();
        window.on_window_should_close(cx, move |_, cx| {
            if let Some(e) = weak.upgrade() {
                e.update(cx, |this, _| this.save_now());
            }
            true
        });
        let mut app = PitApp {
            saved: cfg.clone(),
            cfg,
            mtime: mtime(),
            last_poll: Instant::now(),
            dirty_at: None,
            save_error: None,
            page: Page::Game,
            game: 0,
            mask: 0,
            status: pitwindow::status(),
            status_at: Instant::now(),
            seen: seen_games(),
            toasts,
            confirm: None,
            drag: None,
            stage_bounds: Rc::new(Cell::new(Bounds::default())),
            frozen_rect: None,
            last_rect: WorldRect { cx: 0.0, cy: 1.0, hw: 0.5, hh: 0.4 },
            shape_edit: None,
            game_name,
            game_exe,
            mask_name,
            inputs_for: None,
            inputs_lang: None,
            _subs: subs,
            _tick: tick,
        };
        // Startansicht (fuer Bildschirmfotos und Tests).
        // "mask2" waehlt die dritte Maske, "shape2" oeffnet zusaetzlich den Freiform-Editor.
        let start = std::env::var("PITWINDOW_GUI_START").unwrap_or_default();
        let index = |prefix: &str| start.strip_prefix(prefix).and_then(|n| n.parse::<usize>().ok().or(Some(0)));
        match start.as_str() {
            "guide" => app.page = Page::Guide,
            "keys" => app.page = Page::Hotkeys,
            "settings" => app.page = Page::Settings,
            "system" => app.page = Page::System,
            _ => {
                if let Some(i) = index("shape") {
                    app.mask = i;
                    app.clamp_selection();
                    app.open_shape_editor();
                } else if let Some(i) = index("mask") {
                    app.mask = i;
                    app.clamp_selection();
                }
            }
        }
        app
    }

    // ---------------------------------------------------------------- Zustand

    fn toast(&mut self, text: impl Into<SharedString>, error: bool) {
        self.toasts.push((text.into(), error, Instant::now()));
        if self.toasts.len() > 4 {
            self.toasts.remove(0);
        }
    }

    fn save_now(&mut self) {
        if self.cfg == self.saved {
            return;
        }
        self.cfg.sanitize();
        match self.cfg.save(&paths::config_path()) {
            Ok(()) => {
                self.saved = self.cfg.clone();
                self.mtime = mtime();
                self.save_error = None;
            }
            Err(e) => self.save_error = Some(e.to_string()),
        }
        self.dirty_at = None;
    }

    fn tick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let now = Instant::now();
        let mut changed = false;
        if self.cfg != self.saved {
            let t = *self.dirty_at.get_or_insert(now);
            if self.drag.is_none() && now.duration_since(t) > Duration::from_millis(400) {
                let had_error = self.save_error.is_some();
                self.save_now();
                if self.save_error.is_some() && !had_error {
                    let e = self.save_error.clone().unwrap_or_default();
                    self.toast(tr(format!("Saving failed: {e}"), format!("Speichern fehlgeschlagen: {e}")), true);
                }
                changed = true;
            }
        } else if self.drag.is_none() && now.duration_since(self.last_poll) > Duration::from_secs(1) {
            // Im Spiel geaenderte Masken uebernehmen.
            self.last_poll = now;
            let m = mtime();
            if m.is_some() && m != self.mtime {
                if let Ok(c) = Config::load(&paths::config_path()) {
                    self.mtime = m;
                    if c != self.cfg {
                        self.cfg = c.clone();
                        self.saved = c;
                        self.clamp_selection();
                        self.shape_edit = None;
                        self.inputs_for = None;
                        changed = true;
                    }
                }
            }
        }
        if now.duration_since(self.status_at) > Duration::from_secs(3) {
            self.status = pitwindow::status();
            self.seen = seen_games();
            self.status_at = now;
            changed = true;
        }
        let before = self.toasts.len();
        self.toasts.retain(|(_, err, t)| now.duration_since(*t) < Duration::from_secs(if *err { 8 } else { 4 }));
        if self.confirm.as_ref().is_some_and(|(_, t)| now.duration_since(*t) > Duration::from_secs(3)) {
            self.confirm = None;
            changed = true;
        }
        if before != self.toasts.len() {
            changed = true;
        }
        let _ = window;
        if changed {
            cx.notify();
        }
    }

    fn clamp_selection(&mut self) {
        self.game = self.game.min(self.cfg.games.len().saturating_sub(1));
        let n = self.cfg.games.get(self.game).map(|g| g.masks.len()).unwrap_or(0);
        self.mask = self.mask.min(n.saturating_sub(1));
    }

    fn lang(&self) -> Lang {
        self.cfg.lang()
    }

    fn sync_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let lang = self.lang();
        if self.inputs_lang != Some(lang) {
            self.inputs_lang = Some(lang);
            self.game_name.update(cx, |s, cx| s.set_placeholder(lang.t("Game name", "Name des Spiels"), window, cx));
            self.game_exe.update(cx, |s, cx| s.set_placeholder(lang.t("e.g. Le Mans Ultimate.exe", "z. B. Le Mans Ultimate.exe"), window, cx));
            self.mask_name.update(cx, |s, cx| s.set_placeholder(lang.t("Mask name", "Name der Maske"), window, cx));
        }
        if self.inputs_for == Some((self.game, self.mask)) {
            return;
        }
        self.inputs_for = Some((self.game, self.mask));
        let g = self.cfg.games.get(self.game);
        let (name, exe) = g.map(|g| (g.name.clone(), g.exe.clone())).unwrap_or_default();
        let mname = g.and_then(|g| g.masks.get(self.mask)).map(|m| m.name.clone()).unwrap_or_default();
        self.game_name.update(cx, |s, cx| s.set_value(name, window, cx));
        self.game_exe.update(cx, |s, cx| s.set_value(exe, window, cx));
        self.mask_name.update(cx, |s, cx| s.set_value(mname, window, cx));
    }

    fn select_game(&mut self, i: usize) {
        self.game = i;
        self.mask = 0;
        self.page = Page::Game;
        self.shape_edit = None;
        self.frozen_rect = None;
        self.clamp_selection();
    }

    fn select_mask(&mut self, i: usize) {
        if self.mask != i {
            self.shape_edit = None;
        }
        self.mask = i;
    }

    fn current_mask(&mut self) -> Option<&mut Mask> {
        self.cfg.games.get_mut(self.game).and_then(|g| g.masks.get_mut(self.mask))
    }

    /// Zweistufiges Loeschen: erster Klick fragt nach.
    fn confirmed(&mut self, key: &str) -> bool {
        if self.confirm.as_ref().is_some_and(|(k, t)| k == key && t.elapsed() < Duration::from_secs(3)) {
            self.confirm = None;
            true
        } else {
            self.confirm = Some((key.to_string(), Instant::now()));
            false
        }
    }

    fn armed(&self, key: &str) -> bool {
        self.confirm.as_ref().is_some_and(|(k, _)| k == key)
    }

    // ------------------------------------------------------------ Zahlenfelder

    fn start_scrub(&mut self, field: Field, x: f32) {
        if let Some(v) = field.display(&self.cfg, self.game, self.mask) {
            self.drag = Some(Drag::Scrub { field, start_x: x, start: v });
        }
    }

    fn step_field(&mut self, field: Field, dir: f32, fine: bool) {
        let mt = field.meta(&self.cfg, self.game, self.mask);
        if let Some(v) = field.display(&self.cfg, self.game, self.mask) {
            let step = if fine { mt.step * 0.2 } else { mt.step };
            field.set_display(&mut self.cfg, self.game, self.mask, v + dir * step);
        }
    }

    // ------------------------------------------------------------------ Maus

    fn on_mouse_move(&mut self, ev: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        let Some(drag) = &self.drag else { return };
        if ev.pressed_button != Some(MouseButton::Left) {
            self.end_drag();
            cx.notify();
            return;
        }
        let pos = ev.position;
        match *drag {
            Drag::Scrub { field, start_x, start } => {
                let mt = field.meta(&self.cfg, self.game, self.mask);
                let per_px = if ev.modifiers.shift { 0.05 } else { 0.25 };
                let v = start + (pos.x.as_f32() - start_x) * per_px * mt.step;
                field.set_display(&mut self.cfg, self.game, self.mask, v);
            }
            Drag::Mask { idx, grab } => {
                let xf = Xf::fit(self.stage_bounds.get(), &self.frozen_rect.unwrap_or(self.last_rect));
                let w = xf.to_world(pos);
                if let Some(m) = self.cfg.games.get_mut(self.game).and_then(|g| g.masks.get_mut(idx)) {
                    m.position[0] = ((w[0] - grab[0]) * 1000.0).round() / 1000.0;
                    m.position[1] = ((w[1] - grab[1]) * 1000.0).round() / 1000.0;
                }
            }
            Drag::Point { idx } => {
                let xf = Xf::fit(self.stage_bounds.get(), &self.last_rect);
                let w = xf.to_world(pos);
                if let Some(se) = self.shape_edit.as_mut() {
                    if let Some(p) = se.points.get_mut(idx) {
                        *p = [(w[0] * 1000.0).round() / 1000.0, (w[1] * 1000.0).round() / 1000.0];
                    }
                }
                self.commit_shape();
            }
        }
        cx.notify();
    }

    fn end_drag(&mut self) {
        self.drag = None;
        self.frozen_rect = None;
        if let Some(se) = self.shape_edit.as_mut() {
            // Ansicht an die Form anpassen, wenn sie hinausragt.
            let need = se.points.iter().fold(0.0f32, |a, p| a.max(p[0].abs()).max(p[1].abs())) * 1.25;
            if need > se.view_half {
                se.view_half = need;
            }
        }
    }

    fn stage_mouse_down(&mut self, ev: &MouseDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let bounds = self.stage_bounds.get();
        let xf = Xf::fit(bounds, &self.last_rect);
        let w = xf.to_world(ev.position);
        if let Some(se) = self.shape_edit.as_mut() {
            let tol = 10.0 / xf.scale;
            if let Some(i) = se.points.iter().position(|p| ((p[0] - w[0]).powi(2) + (p[1] - w[1]).powi(2)).sqrt() <= tol) {
                self.drag = Some(Drag::Point { idx: i });
            } else {
                let n = se.points.len();
                let edge = if n >= 3 {
                    (0..n)
                        .map(|i| (i, stage::dist_to_segment(w, se.points[i], se.points[(i + 1) % n]).0))
                        .filter(|(_, d)| *d * xf.scale <= 8.0)
                        .min_by(|a, b| a.1.total_cmp(&b.1))
                        .map(|(i, _)| i)
                } else {
                    None
                };
                let p = [(w[0] * 1000.0).round() / 1000.0, (w[1] * 1000.0).round() / 1000.0];
                let idx = match edge {
                    Some(i) => {
                        se.points.insert(i + 1, p);
                        i + 1
                    }
                    None => {
                        se.points.push(p);
                        se.points.len() - 1
                    }
                };
                if se.points.len() > pitwindow_core::config::MAX_POINTS {
                    se.points.remove(idx);
                    self.toast(tr(format!("At most {} points", pitwindow_core::config::MAX_POINTS), format!("Höchstens {} Punkte", pitwindow_core::config::MAX_POINTS)), true);
                } else {
                    self.drag = Some(Drag::Point { idx });
                    self.commit_shape();
                }
            }
            cx.notify();
            return;
        }
        // Vorschau: oberste getroffene Maske auswaehlen und ziehen.
        let Some(g) = self.cfg.games.get(self.game) else { return };
        let hit = g.masks.iter().enumerate().rev().find(|(_, m)| stage::point_in_loops(&stage::outline_world(m), w)).map(|(i, m)| (i, m.position));
        if let Some((i, pos)) = hit {
            self.select_mask(i);
            self.frozen_rect = Some(self.last_rect);
            self.drag = Some(Drag::Mask { idx: i, grab: [w[0] - pos[0], w[1] - pos[1]] });
            cx.notify();
        }
    }

    fn stage_right_down(&mut self, ev: &MouseDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let xf = Xf::fit(self.stage_bounds.get(), &self.last_rect);
        let w = xf.to_world(ev.position);
        if let Some(se) = self.shape_edit.as_mut() {
            let tol = 10.0 / xf.scale;
            if let Some(i) = se.points.iter().position(|p| ((p[0] - w[0]).powi(2) + (p[1] - w[1]).powi(2)).sqrt() <= tol) {
                se.points.remove(i);
                self.commit_shape();
                cx.notify();
            }
        }
    }

    fn stage_scroll(&mut self, ev: &ScrollEvent, _: &mut Window, cx: &mut Context<Self>) {
        let dy = ev.delta.pixel_delta(px(20.0)).y.as_f32();
        if dy == 0.0 {
            return;
        }
        if let Some(se) = self.shape_edit.as_mut() {
            se.view_half = (se.view_half * if dy > 0.0 { 1.0 / 1.12 } else { 1.12 }).clamp(0.03, 3.0);
            cx.notify();
            return;
        }
        let xf = Xf::fit(self.stage_bounds.get(), &self.last_rect);
        let w = xf.to_world(ev.position);
        let over = self.current_mask().is_some_and(|m| stage::point_in_loops(&stage::outline_world(m), w));
        if over {
            let d = if dy > 0.0 { 1.0 } else { -1.0 };
            let step = self.cfg.hotkeys.size_step_cm.max(0.5);
            for f in [Field::Width, Field::Height] {
                if let Some(v) = f.display(&self.cfg, self.game, self.mask) {
                    f.set_display(&mut self.cfg, self.game, self.mask, v + d * step);
                }
            }
            cx.notify();
        }
    }

    // ------------------------------------------------------------- Freiform

    fn open_shape_editor(&mut self) {
        let (g, mi) = (self.game, self.mask);
        let Some(m) = self.current_mask() else { return };
        if m.shape != Shape::Polygon {
            to_polygon(m);
        }
        let points = m.local_points();
        let view_half = m.width.max(m.height) * 0.5 * 1.5 + 0.04;
        self.shape_edit = Some(ShapeEdit { game: g, mask: mi, points, view_half });
    }

    fn commit_shape(&mut self) {
        let Some(se) = &self.shape_edit else { return };
        if se.points.len() < 3 {
            return;
        }
        let pts = se.points.clone();
        let (g, mi) = (se.game, se.mask);
        if let Some(m) = self.cfg.games.get_mut(g).and_then(|g| g.masks.get_mut(mi)) {
            m.set_polygon_local(&pts, false);
        }
    }

    // ---------------------------------------------------------------- Ansicht

    fn titlebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let saving = self.cfg != self.saved;
        let save_state = match (&self.save_error, saving) {
            (Some(_), _) => div().flex().items_center().gap_1p5().text_xs().text_color(c(RED)).child(icon_sm(ic::ALERT, RED)).child(tr("Not saved", "Nicht gespeichert")),
            (None, true) => div().text_xs().text_color(c(SUBTLE)).child(tr("Saving …", "Speichert …")),
            (None, false) => div().flex().items_center().gap_1p5().text_xs().text_color(c(SUBTLE)).child(icon_sm(ic::CHECK, SUBTLE)).child(tr("Saved", "Gespeichert")),
        };
        let ok = self.status.ok();
        TitleBar::new().child(
            div()
                .flex()
                .w_full()
                .items_center()
                .justify_between()
                .pr_3()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2p5()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_center()
                                .size_6()
                                .rounded_md()
                                .bg(accent_gradient())
                                .child(icon_sm(ic::SCAN, 0xffffff)),
                        )
                        .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child("PitWindow"))
                        .child(div().text_xs().text_color(c(SUBTLE)).child(tr("Passthrough masks for Virtual Desktop", "Passthrough-Masken für Virtual Desktop"))),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_4()
                        .child(save_state)
                        .child(self.lang_switch(cx))
                        .child(
                            div()
                                .id("status-pill")
                                .occlude()
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                    this.page = Page::System;
                                    cx.notify();
                                }))
                                .child(status_pill(ok, if ok { tr("Layer active", "Layer aktiv") } else { tr("Layer not installed", "Layer nicht installiert") })),
                        )
                        .child(div().id("master-wrap").occlude().child(
                            Switch::new("master")
                                .checked(self.cfg.enabled)
                                .label(tr("Masks on", "Masken an"))
                                .on_click(cx.listener(|this, v: &bool, _, cx| {
                                    this.cfg.enabled = *v;
                                    cx.notify();
                                })),
                        )),
                ),
        )
    }

    /// Kleiner Umschalter EN | DE in der Titelleiste.
    fn lang_switch(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let cur = self.lang();
        div().id("lang-switch").occlude().flex().p_0p5().rounded_lg().bg(c(FIELD)).border_1().border_color(c(BORDER)).children(
            [(Lang::En, Language::En, "EN"), (Lang::De, Language::De, "DE")].map(|(l, setting, label)| {
                let on = cur == l;
                div()
                    .id(label)
                    .px_2()
                    .h_6()
                    .flex()
                    .items_center()
                    .rounded_md()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .cursor_pointer()
                    .text_color(c(if on { TEXT } else { SUBTLE }))
                    .when(on, |d| d.bg(c(BORDER_HI)))
                    .hover(|s| s.text_color(c(TEXT)))
                    .child(label)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.cfg.language = setting;
                        cx.notify();
                    }))
            }),
        )
    }

    fn nav_item(&self, id: &'static str, icon_data: &'static [u8], label: &'static str, page: Page, cx: &mut Context<Self>) -> impl IntoElement {
        let active = self.page == page;
        div()
            .id(id)
            .flex()
            .items_center()
            .gap_2p5()
            .mx_2()
            .px_2p5()
            .h_9()
            .rounded_lg()
            .cursor_pointer()
            .text_sm()
            .text_color(c(if active { TEXT } else { MUTED }))
            .when(active, |d| d.bg(ca(TEXT, 0.07)))
            .hover(|s| s.bg(ca(TEXT, 0.05)))
            .child(icon(icon_data, if active { ACCENT } else { SUBTLE }))
            .child(label)
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.page = page;
                this.shape_edit = None;
                cx.notify();
            }))
    }

    fn sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let key = self.cfg.key_color;
        let games = self.cfg.games.iter().enumerate().map(|(i, g)| {
            let selected = self.page == Page::Game && i == self.game;
            let active = g.enabled && !g.masks.is_empty();
            let n = g.masks.len();
            let exe = if g.exe.is_empty() { tr("no .exe", "keine .exe") } else { g.exe.as_str() };
            let sub = match (self.lang(), n) {
                (Lang::En, 1) => format!("1 mask · {exe}"),
                (Lang::En, _) => format!("{n} masks · {exe}"),
                (Lang::De, 1) => format!("1 Maske · {exe}"),
                (Lang::De, _) => format!("{n} Masken · {exe}"),
            };
            div()
                .id(("game", i))
                .relative()
                .flex()
                .items_center()
                .gap_2p5()
                .mx_2()
                .px_2()
                .py_1p5()
                .rounded_lg()
                .cursor_pointer()
                .when(selected, |d| d.bg(ca(TEXT, 0.07)))
                .hover(|s| s.bg(ca(TEXT, 0.05)))
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .size_8()
                        .rounded_lg()
                        .when(selected, |d| d.bg(accent_gradient()))
                        .when(!selected, |d| d.bg(c(FIELD)).border_1().border_color(c(BORDER)))
                        .child(icon(ic::GAMEPAD, if selected { 0xffffff } else { MUTED })),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w(px(0.0))
                        .child(div().text_sm().font_weight(FontWeight::MEDIUM).text_color(c(if g.enabled { TEXT } else { MUTED })).truncate().child(g.name.clone()))
                        .child(div().text_xs().text_color(c(SUBTLE)).truncate().child(sub)),
                )
                .child(div().flex_none().size_2().rounded_full().bg(if active { rgb(((key[0] as u32) << 16) | ((key[1] as u32) << 8) | key[2] as u32).into() } else { c(BORDER_HI) }))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.select_game(i);
                    cx.notify();
                }))
        });
        let missing: Vec<String> = self.seen.iter().filter(|e| self.cfg.profile_index(e).is_none()).cloned().collect();
        div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(256.0))
            .h_full()
            .bg(c(SIDEBAR))
            .border_r_1()
            .border_color(c(BORDER))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .pr_2()
                    .child(section_label(tr("Games", "Spiele")))
                    .child(icon_button("add-game", ic::PLUS, MUTED).mt_2().on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.cfg.games.push(GameProfile::default());
                        let i = this.cfg.games.len() - 1;
                        this.select_game(i);
                        cx.notify();
                    }))),
            )
            .child(
                div()
                    .id("games")
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .flex_1()
                    .overflow_y_scroll()
                    .children(games)
                    .when(!missing.is_empty(), |d| {
                        d.child(section_label(tr("Already started in VR", "Schon mit VR gestartet"))).children(missing.into_iter().enumerate().map(|(i, exe)| {
                            let name = exe.trim_end_matches(".exe").to_string();
                            div()
                                .id(("seen", i))
                                .flex()
                                .items_center()
                                .gap_2()
                                .mx_2()
                                .px_2p5()
                                .h_8()
                                .rounded_lg()
                                .cursor_pointer()
                                .text_sm()
                                .text_color(c(MUTED))
                                .hover(|s| s.bg(ca(TEXT, 0.05)).text_color(c(TEXT)))
                                .child(icon_sm(ic::PLUS, SUBTLE))
                                .child(div().truncate().child(name.clone()))
                                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                    this.cfg.games.push(GameProfile { name: name.clone(), exe: exe.clone(), ..GameProfile::default() });
                                    let i = this.cfg.games.len() - 1;
                                    this.select_game(i);
                                    cx.notify();
                                }))
                        }))
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .py_2()
                    .border_t_1()
                    .border_color(c(BORDER))
                    .child(self.nav_item("nav-guide", ic::BOOK, tr("Guide", "Anleitung"), Page::Guide, cx))
                    .child(self.nav_item("nav-keys", ic::KEYBOARD, tr("Hotkeys", "Tastenkürzel"), Page::Hotkeys, cx))
                    .child(self.nav_item("nav-settings", ic::PALETTE, tr("Key color & settings", "Key-Farbe & Technik"), Page::Settings, cx))
                    .child(self.nav_item("nav-system", ic::MONITOR, "System", Page::System, cx)),
            )
    }

    /// Zahlenfeld: ziehen (Umschalt = fein), Mausrad oder -/+.
    fn scrub(&self, field: Field, buttons: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let (g, m) = (self.game, self.mask);
        let mt = field.meta(&self.cfg, g, m);
        let value = field.format(&self.cfg, g, m);
        let active = matches!(self.drag, Some(Drag::Scrub { field: f, .. }) if f == field);
        let step_btn = |id: &'static str, icon_data: &'static [u8], dir: f32| {
            div()
                .id((id, field.id()))
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .w_7()
                .h_full()
                .cursor_pointer()
                .hover(|s| s.bg(ca(TEXT, 0.07)))
                .child(icon_sm(icon_data, SUBTLE))
                .on_click(cx.listener(move |this, ev: &ClickEvent, _, cx| {
                    this.step_field(field, dir, ev.modifiers().shift);
                    cx.notify();
                }))
        };
        div()
            .flex()
            .flex_1()
            .min_w(px(0.0))
            .h_11()
            .rounded_lg()
            .overflow_hidden()
            .bg(c(FIELD))
            .border_1()
            .border_color(if active { c(ACCENT) } else { c(BORDER) })
            .hover(|s| s.border_color(c(BORDER_HI)))
            .when(buttons, |d| d.child(step_btn("minus", ic::MINUS, -1.0)))
            .child(
                div()
                    .id(("scrub", field.id()))
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w(px(0.0))
                    .justify_center()
                    .px_2p5()
                    .cursor(CursorStyle::ResizeLeftRight)
                    .child(div().text_size(px(10.5)).text_color(c(SUBTLE)).truncate().child(mt.label))
                    .child(div().text_sm().font_weight(FontWeight::MEDIUM).text_color(c(TEXT)).truncate().child(value))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                            this.start_scrub(field, ev.position.x.as_f32());
                            cx.notify();
                        }),
                    )
                    .on_scroll(cx.listener(move |this, ev: &ScrollEvent, _, cx| {
                        let dy = ev.delta.pixel_delta(px(20.0)).y.as_f32();
                        if dy != 0.0 {
                            this.step_field(field, if dy > 0.0 { 1.0 } else { -1.0 }, ev.modifiers.shift);
                            cx.notify();
                        }
                    })),
            )
            .when(buttons, |d| d.child(step_btn("plus", ic::PLUS, 1.0)))
    }

    fn field_group(title: &'static str, children: impl IntoIterator<Item = AnyElement>) -> Div {
        div()
            .flex()
            .flex_col()
            .gap_1p5()
            .child(div().text_xs().font_weight(FontWeight::MEDIUM).text_color(c(MUTED)).child(title))
            .child(div().flex().gap_2().children(children))
    }

    fn game_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        if self.cfg.games.is_empty() {
            return div()
                .flex()
                .flex_col()
                .size_full()
                .items_center()
                .justify_center()
                .gap_3()
                .child(icon(ic::GAMEPAD, SUBTLE).size_10())
                .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child(tr("No game yet", "Noch kein Spiel")))
                .child(div().text_sm().text_color(c(MUTED)).child(tr("Create a profile – the game is recognised by the name of its .exe.", "Lege ein Profil an – erkannt wird das Spiel am Namen seiner .exe.")))
                .child(button("empty-add", Some(ic::PLUS), tr("Add game", "Spiel hinzufügen"), Btn::Primary).on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.cfg.games.push(GameProfile::default());
                    this.select_game(0);
                    cx.notify();
                })))
                .into_any_element();
        }
        self.clamp_selection();
        self.sync_inputs(window, cx);
        let g = &self.cfg.games[self.game];
        let anchor = g.anchor;
        let enabled = g.enabled;
        let del_key = format!("game-{}", self.game);
        let armed = self.armed(&del_key);

        let header = div()
            .flex()
            .items_end()
            .justify_between()
            .gap_4()
            .child(
                div()
                    .flex()
                    .gap_3()
                    .items_end()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .w(px(260.0))
                            .child(div().text_xs().text_color(c(SUBTLE)).child(tr("Game", "Spiel")))
                            .child(Input::new(&self.game_name)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .w(px(260.0))
                            .child(div().text_xs().text_color(c(SUBTLE)).child(tr("Program file (.exe)", "Programmdatei (.exe)")))
                            .child(Input::new(&self.game_exe)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .p_0p5()
                            .rounded_lg()
                            .bg(c(FIELD))
                            .border_1()
                            .border_color(c(BORDER))
                            .children([(Anchor::Stage, tr("Room-fixed", "Raumfest")), (Anchor::Local, tr("Seated", "Sitzposition"))].map(|(a, label)| {
                                let on = anchor == a;
                                div()
                                    .id(label)
                                    .px_3()
                                    .h_7()
                                    .flex()
                                    .items_center()
                                    .rounded_md()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .cursor_pointer()
                                    .text_color(c(if on { TEXT } else { MUTED }))
                                    .when(on, |d| d.bg(c(BORDER_HI)))
                                    .child(label)
                                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                        if let Some(g) = this.cfg.games.get_mut(this.game) {
                                            g.anchor = a;
                                        }
                                        cx.notify();
                                    }))
                            })),
                    )
                    .child(Switch::new("game-enabled").checked(enabled).label(tr("Active", "Aktiv")).on_click(cx.listener(|this, v: &bool, _, cx| {
                        if let Some(g) = this.cfg.games.get_mut(this.game) {
                            g.enabled = *v;
                        }
                        cx.notify();
                    })))
                    .child(
                        button("del-game", Some(ic::TRASH), if armed { tr("Really delete?", "Wirklich löschen?") } else { "" }, if armed { Btn::Danger } else { Btn::Ghost })
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                let key = format!("game-{}", this.game);
                                if this.confirmed(&key) && this.game < this.cfg.games.len() {
                                    let name = this.cfg.games.remove(this.game).name;
                                    this.select_game(this.game.saturating_sub(1));
                                    this.toast(tr(format!("\"{name}\" removed"), format!("„{name}“ entfernt")), false);
                                }
                                cx.notify();
                            })),
                    ),
            );

        div()
            .flex()
            .flex_col()
            .size_full()
            .p_5()
            .gap_4()
            .child(header)
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h(px(0.0))
                    .gap_4()
                    .child(self.stage_card(cx))
                    .child(
                        div()
                            .id("inspector")
                            .flex()
                            .flex_col()
                            .flex_none()
                            .w(px(360.0))
                            .h_full()
                            .gap_4()
                            .overflow_y_scroll()
                            .child(self.masks_card(cx))
                            .child(self.inspector_card(cx)),
                    ),
            )
            .into_any_element()
    }

    fn stage_card(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let key: Hsla = rgb(((self.cfg.key_color[0] as u32) << 16) | ((self.cfg.key_color[1] as u32) << 8) | self.cfg.key_color[2] as u32).into();
        let editing = self.shape_edit.is_some();
        let (scene, rect) = if let Some(se) = &self.shape_edit {
            let m = self.cfg.games.get(se.game).and_then(|g| g.masks.get(se.mask));
            let (box_wh, smooth) = m.map(|m| ([m.width, m.height], m.smooth)).unwrap_or(([0.1, 0.1], false));
            let rect = WorldRect { cx: 0.0, cy: 0.0, hw: se.view_half, hh: se.view_half };
            let active_point = match self.drag {
                Some(Drag::Point { idx }) => Some(idx),
                _ => None,
            };
            (Scene::Shape { shape: ShapeDraw { points: se.points.clone(), smooth, box_wh, active_point }, rect, key }, rect)
        } else {
            let g = &self.cfg.games[self.game];
            let rect = self.frozen_rect.unwrap_or_else(|| stage::fit_masks(&g.masks));
            let masks = g
                .masks
                .iter()
                .enumerate()
                .map(|(i, m)| stage::MaskDraw {
                    loops: stage::outline_world(m),
                    center: [m.position[0], m.position[1]],
                    name: m.name.clone().into(),
                    enabled: m.enabled,
                    selected: i == self.mask,
                })
                .collect();
            (Scene::Front { masks, rect, key }, rect)
        };
        self.last_rect = rect;
        let bounds_cell = self.stage_bounds.clone();
        let grid_cm = {
            let b = self.stage_bounds.get();
            let s = if b.size.width.as_f32() > 1.0 { stage::grid_step(Xf::fit(b, &rect).scale) } else { 0.1 };
            format!("{} {} cm", tr("Grid", "Raster"), (s * 100.0).round())
        };

        let info = match &self.shape_edit {
            Some(se) => {
                let n = se.points.len();
                div()
                    .text_xs()
                    .text_color(c(if n < 3 { AMBER } else { SUBTLE }))
                    .child(if n < 3 { tr(format!("{n} points – at least 3 · {grid_cm}"), format!("{n} Punkte – mindestens 3 · {grid_cm}")) } else { format!("{n} {} · {grid_cm}", tr("points", "Punkte")) })
            }
            None => div().text_xs().text_color(c(SUBTLE)).child(format!("{} · {grid_cm}", tr("Front view", "Ansicht von vorne"))),
        };

        let floating = self.shape_edit.as_ref().map(|se| {
            let smooth = self.cfg.games.get(se.game).and_then(|g| g.masks.get(se.mask)).is_some_and(|m| m.smooth);
            div()
                .flex()
                .items_center()
                .gap_1()
                .p_1()
                .pl_3()
                .rounded_xl()
                .bg(c(CARD_HI))
                .border_1()
                .border_color(c(BORDER_HI))
                .shadow_lg()
                .cursor(CursorStyle::Arrow)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
                .child(Switch::new("smooth-edit").checked(smooth).label(tr("Smooth", "Glätten")).on_click(cx.listener(|this, v: &bool, _, cx| {
                    if let Some(se) = &this.shape_edit {
                        let (g, mi) = (se.game, se.mask);
                        if let Some(m) = this.cfg.games.get_mut(g).and_then(|g| g.masks.get_mut(mi)) {
                            m.smooth = *v;
                        }
                    }
                    this.commit_shape();
                    cx.notify();
                })))
                .child(div().w(px(1.0)).h_5().mx_1().bg(c(BORDER_HI)))
                .child(button("shape-clear", Some(ic::UNDO), tr("Redraw", "Neu zeichnen"), Btn::Ghost).on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    if let Some(se) = this.shape_edit.as_mut() {
                        se.points.clear();
                    }
                    this.toast(tr("Click the outline points one after another", "Klicke die Umrisspunkte nacheinander an"), false);
                    cx.notify();
                })))
                .child(button("shape-center", Some(ic::CENTER), tr("Center", "Zentrieren"), Btn::Ghost).on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    if let Some(se) = this.shape_edit.as_mut() {
                        let pts = se.points.clone();
                        let (g, mi) = (se.game, se.mask);
                        if pts.len() >= 3 {
                            if let Some(m) = this.cfg.games.get_mut(g).and_then(|g| g.masks.get_mut(mi)) {
                                m.set_polygon_local(&pts, true);
                                se.points = m.local_points();
                                se.view_half = m.width.max(m.height) * 0.5 * 1.5 + 0.04;
                            }
                        }
                    }
                    cx.notify();
                })))
                .child(button("shape-done", Some(ic::CHECK), tr("Done", "Fertig"), Btn::Primary).on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    if this.shape_edit.as_ref().is_some_and(|s| s.points.len() < 3) {
                        this.toast(tr("Too few points – the previous shape stays", "Zu wenige Punkte – die bisherige Form bleibt"), true);
                    }
                    this.shape_edit = None;
                    cx.notify();
                })))
        });

        let hint = if editing {
            tr("Click sets a point · click on an edge inserts one · drag points · right-click deletes · wheel zooms", "Klick setzt einen Punkt · Klick auf eine Kante fügt ein · Punkte ziehen · Rechtsklick löscht · Mausrad zoomt")
        } else {
            tr("Click and drag a mask to move it · mouse wheel over a mask changes its size", "Maske anklicken und ziehen verschiebt sie · Mausrad über der Maske ändert die Größe")
        };

        card()
            .flex_1()
            .h_full()
            .min_w(px(0.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .pr_3()
                    .child(card_header(if editing { tr("Edit freeform", "Freiform bearbeiten") } else { tr("Preview", "Vorschau") }, if editing { ic::PEN } else { ic::LAYERS }))
                    .child(div().pt_2().child(info)),
            )
            .child(
                div()
                    .id("stage")
                    .relative()
                    .flex_1()
                    .min_h(px(0.0))
                    .mx_3()
                    .mb_3()
                    .rounded_lg()
                    .overflow_hidden()
                    .bg(c(0x0b0b0e))
                    .border_1()
                    .border_color(c(if editing { 0x3b2a46 } else { BORDER }))
                    .cursor(if editing { CursorStyle::Crosshair } else { CursorStyle::Arrow })
                    .child(
                        canvas(move |bounds, _, _| bounds_cell.set(bounds), move |bounds, _, window, cx| stage::paint(bounds, scene, window, cx))
                            .absolute()
                            .size_full(),
                    )
                    .child(
                        div()
                            .absolute()
                            .left_3()
                            .bottom_3()
                            .px_2p5()
                            .py_1()
                            .rounded_md()
                            .bg(ca(0x000000, 0.5))
                            .text_xs()
                            .text_color(c(MUTED))
                            .child(hint),
                    )
                    .when_some(floating, |d, f| d.child(div().absolute().top_3().left_0().right_0().flex().justify_center().child(f)))
                    .on_mouse_down(MouseButton::Left, cx.listener(Self::stage_mouse_down))
                    .on_mouse_down(MouseButton::Right, cx.listener(Self::stage_right_down))
                    .on_scroll(cx.listener(Self::stage_scroll)),
            )
    }

    fn masks_card(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let g = &self.cfg.games[self.game];
        let key = self.cfg.key_color;
        let key_hex = ((key[0] as u32) << 16) | ((key[1] as u32) << 8) | key[2] as u32;
        let rows = g.masks.iter().enumerate().map(|(i, m)| {
            let selected = i == self.mask;
            let del_key = format!("mask-{}-{i}", self.game);
            let armed = self.armed(&del_key);
            div()
                .id(("mask", i))
                .flex()
                .items_center()
                .gap_2p5()
                .px_2()
                .h_10()
                .rounded_lg()
                .cursor_pointer()
                .border_1()
                .border_color(if selected { ca(CYAN, 0.45) } else { ca(0x000000, 0.0) })
                .when(selected, |d| d.bg(ca(CYAN, 0.06)))
                .hover(|s| s.bg(ca(TEXT, 0.05)))
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .size_7()
                        .rounded_md()
                        .bg(if m.enabled { ca(key_hex, 0.16) } else { c(FIELD) })
                        .child(icon_sm(shape_icon(m.shape), if m.enabled { key_hex } else { SUBTLE })),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w(px(0.0))
                        .child(div().text_sm().font_weight(FontWeight::MEDIUM).text_color(c(if m.enabled { TEXT } else { MUTED })).truncate().child(m.name.clone()))
                        .child(div().text_xs().text_color(c(SUBTLE)).child(format!(
                            "{} · {:.0} × {:.0} cm",
                            m.shape.short_label(self.lang()),
                            m.width * 100.0,
                            m.height * 100.0
                        ))),
                )
                .child(icon_button(("mask-eye", i), if m.enabled { ic::EYE } else { ic::EYE_OFF }, if m.enabled { MUTED } else { SUBTLE }).on_click(cx.listener(
                    move |this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        if let Some(m) = this.cfg.games.get_mut(this.game).and_then(|g| g.masks.get_mut(i)) {
                            m.enabled = !m.enabled;
                        }
                        cx.notify();
                    },
                )))
                .child(icon_button(("mask-copy", i), ic::COPY, MUTED).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    if let Some(g) = this.cfg.games.get_mut(this.game) {
                        if let Some(m) = g.masks.get(i) {
                            let mut m = m.clone();
                            m.name = format!("{} {}", m.name, tr("copy", "Kopie"));
                            m.position[0] += 0.05;
                            g.masks.insert(i + 1, m);
                            this.select_mask(i + 1);
                        }
                    }
                    cx.notify();
                })))
                .child(
                    icon_button(("mask-del", i), ic::TRASH, if armed { RED } else { MUTED })
                        .when(armed, |d| d.bg(ca(RED, 0.15)))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            cx.stop_propagation();
                            let key = format!("mask-{}-{i}", this.game);
                            if this.confirmed(&key) {
                                if let Some(g) = this.cfg.games.get_mut(this.game) {
                                    if i < g.masks.len() {
                                        let name = g.masks.remove(i).name;
                                        this.shape_edit = None;
                                        this.clamp_selection();
                                        this.toast(tr(format!("\"{name}\" deleted"), format!("„{name}“ gelöscht")), false);
                                    }
                                }
                            } else {
                                this.toast(tr("Click again to delete", "Zum Löschen nochmal klicken"), false);
                            }
                            cx.notify();
                        })),
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.select_mask(i);
                    cx.notify();
                }))
        });
        card()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .pr_3()
                    .child(card_header(format!("{} · {}", tr("Masks", "Masken"), g.masks.len()), ic::LAYERS))
                    .child(div().pt_2().child(button("add-mask", Some(ic::PLUS), tr("New", "Neu"), Btn::Secondary).on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        if let Some(g) = this.cfg.games.get_mut(this.game) {
                            let n = g.masks.len() + 1;
                            let mut m = Mask { name: format!("{} {n}", tr("Mask", "Maske")), ..Mask::default() };
                            if let Some(last) = g.masks.last() {
                                m.position = last.position;
                                m.position[0] += 0.1;
                                m.rotation = last.rotation;
                            }
                            g.masks.push(m);
                            let i = g.masks.len() - 1;
                            this.select_mask(i);
                        }
                        cx.notify();
                    })))),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .px_2()
                    .pb_2()
                    .children(rows)
                    .when(g.masks.is_empty(), |d| {
                        d.child(div().px_2().py_4().text_sm().text_color(c(SUBTLE)).child(tr("No mask. \"New\" creates one – or Ctrl+Shift+N in the headset.", "Keine Maske. „Neu“ legt eine an – oder im Headset Strg+Umschalt+N.")))
                    }),
            )
    }

    fn inspector_card(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(m) = self.cfg.games.get(self.game).and_then(|g| g.masks.get(self.mask)) else {
            return div().into_any_element();
        };
        let shape = m.shape;
        let smooth = m.smooth;
        let npoints = m.points.len();
        let shapes = Shape::ALL.map(|s| {
            let on = s == shape;
            div()
                .id(("shape", s as usize))
                .flex()
                .flex_col()
                .flex_1()
                .items_center()
                .justify_center()
                .gap_1()
                .h(px(56.0))
                .rounded_lg()
                .cursor_pointer()
                .border_1()
                .border_color(if on { ca(ACCENT, 0.6) } else { c(BORDER) })
                .bg(if on { ca(ACCENT, 0.12) } else { c(FIELD) })
                .hover(|st| st.border_color(c(BORDER_HI)))
                .child(icon(shape_icon(s), if on { 0xf0abfc } else { MUTED }))
                .child(div().text_size(px(10.5)).text_color(c(if on { TEXT } else { MUTED })).child(s.short_label(self.lang())))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    if let Some(m) = this.current_mask() {
                        if m.shape != s {
                            if s == Shape::Polygon {
                                to_polygon(m);
                            } else {
                                m.shape = s;
                            }
                        }
                    }
                    if s != Shape::Polygon {
                        this.shape_edit = None;
                    }
                    cx.notify();
                }))
        });

        let mut body = div()
            .flex()
            .flex_col()
            .gap_4()
            .px_4()
            .pb_4()
            .child(Input::new(&self.mask_name))
            .child(div().flex().gap_1p5().children(shapes));

        if shape == Shape::Polygon {
            body = body.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .p_3()
                    .rounded_lg()
                    .bg(ca(ACCENT, 0.06))
                    .border_1()
                    .border_color(ca(ACCENT, 0.25))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(tr(format!("Freeform · {npoints} points"), format!("Freiform · {npoints} Punkte"))))
                            .child(Switch::new("smooth").checked(smooth).label(tr("Smooth edges", "Kanten glätten")).on_click(cx.listener(|this, v: &bool, _, cx| {
                                if let Some(m) = this.current_mask() {
                                    m.smooth = *v;
                                    let pts = m.local_points();
                                    m.set_polygon_local(&pts, false);
                                }
                                if let Some(se) = this.shape_edit.as_mut() {
                                    se.points = this
                                        .cfg
                                        .games
                                        .get(se.game)
                                        .and_then(|g| g.masks.get(se.mask))
                                        .map(|m| m.local_points())
                                        .unwrap_or_default();
                                }
                                cx.notify();
                            }))),
                    )
                    .child(button("edit-shape", Some(ic::PEN), if self.shape_edit.is_some() { tr("Editing", "Bearbeitung läuft") } else { tr("Draw shape", "Form zeichnen") }, Btn::Primary).on_click(
                        cx.listener(|this, _: &ClickEvent, _, cx| {
                            if this.shape_edit.is_none() {
                                this.open_shape_editor();
                            }
                            cx.notify();
                        }),
                    )),
            );
        }

        // Mit drittem Feld (Ringbreite/Ecken) ist kein Platz fuer die -/+ Knoepfe.
        let has_param = matches!(shape, Shape::Ring | Shape::RoundedRectangle);
        let mut size_fields: Vec<AnyElement> = vec![
            self.scrub(Field::Width, !has_param, cx).into_any_element(),
            self.scrub(Field::Height, !has_param, cx).into_any_element(),
        ];
        if has_param {
            size_fields.push(self.scrub(Field::Param, false, cx).into_any_element());
        }
        body = body
            .child(Self::field_group(tr("Size", "Größe"), size_fields))
            .child(Self::field_group("Position", [Field::PosX, Field::PosY, Field::PosZ].map(|f| self.scrub(f, false, cx).into_any_element())))
            .child(Self::field_group(tr("Rotation", "Drehung"), [Field::Yaw, Field::Pitch, Field::Roll].map(|f| self.scrub(f, false, cx).into_any_element())))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .p_3()
                    .rounded_lg()
                    .bg(c(FIELD))
                    .text_xs()
                    .text_color(c(MUTED))
                    .child(icon_sm(ic::INFO, SUBTLE).flex_none())
                    .child(div().flex_1().min_w(px(0.0)).child(tr(
                        "Drag values, turn the mouse wheel or click −/+, hold Shift for finer steps. Position in meters in the play area: \
                         x right, y up, z backwards. Masks are placed most precisely in the headset with Ctrl+Shift+E.",
                        "Werte ziehen, Mausrad drehen oder −/+ klicken, mit Umschalt feiner. Position in Metern im Spielbereich: x rechts, y oben, z nach hinten. \
                         Am genauesten platzierst du Masken im Headset mit Strg+Umschalt+E.",
                    ))),
            );

        card().child(card_header(tr("Properties", "Eigenschaften"), ic::SETTINGS)).child(body).into_any_element()
    }

    fn page_frame(title: &'static str, subtitle: &'static str, content: impl IntoElement) -> AnyElement {
        div()
            .id("page")
            .size_full()
            .overflow_y_scroll()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_5()
                    .p_8()
                    .max_w(px(980.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(div().text_2xl().font_weight(FontWeight::SEMIBOLD).child(title))
                            .child(div().text_sm().text_color(c(MUTED)).child(subtitle)),
                    )
                    .child(content),
            )
            .into_any_element()
    }

    fn hotkeys_page(&self, cx: &mut Context<Self>) -> AnyElement {
        let row = |keys: &[&'static str], what: &'static str| {
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_4()
                .px_4()
                .py_2()
                .border_t_1()
                .border_color(c(BORDER))
                .child(div().text_sm().text_color(c(TEXT)).child(what))
                .child(div().flex().gap_1().children(keys.iter().map(|k| kbd(*k))))
        };
        let group = |title: &'static str, icon_data: &'static [u8], rows: Vec<Div>| card().child(card_header(title, icon_data)).child(div().flex().flex_col().children(rows));
        let content = div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .p_4()
                    .rounded_xl()
                    .bg(ca(ACCENT, 0.07))
                    .border_1()
                    .border_color(ca(ACCENT, 0.25))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_sm()
                            .child(tr("Press all shortcuts together with", "Alle Kürzel zusammen mit"))
                            .child(kbd(tr("Ctrl", "Strg")))
                            .child("+")
                            .child(kbd(tr("Shift", "Umschalt")))
                            .child(tr("– also while the game is running.", "drücken – auch während das Spiel läuft.")),
                    )
                    .child(Switch::new("hotkeys").checked(self.cfg.hotkeys.enabled).label(tr("Active", "Aktiv")).on_click(cx.listener(|this, v: &bool, _, cx| {
                        this.cfg.hotkeys.enabled = *v;
                        cx.notify();
                    }))),
            )
            .child(
                div()
                    .flex()
                    .gap_4()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .gap_4()
                            .child(group(
                                tr("General", "Allgemein"),
                                ic::KEYBOARD,
                                vec![row(&["E"], tr("Edit mode on/off", "Bearbeiten an/aus")), row(&["P"], tr("Show/hide masks", "Masken ein-/ausblenden")), row(&["H"], tr("Help in the headset", "Hilfe im Headset"))],
                            ))
                            .child(group(
                                tr("Select masks", "Masken wählen"),
                                ic::LAYERS,
                                vec![
                                    row(&["Tab"], tr("Next mask", "Nächste Maske")),
                                    row(&["N"], tr("New mask in front of you", "Neue Maske vor dir")),
                                    row(&[tr("Space", "Leertaste")], tr("Bring mask in front of you", "Maske vor den Kopf holen")),
                                    row(&["X"], tr("Mask on/off", "Maske an/aus")),
                                    row(&[tr("Del", "Entf"), tr("Del", "Entf")], tr("Delete mask", "Maske löschen")),
                                ],
                            ))
                            .child(group(
                                tr("Draw freeform", "Freiform zeichnen"),
                                ic::PEN,
                                vec![
                                    row(&["D"], tr("Start / finish drawing", "Zeichnen starten / fertig")),
                                    row(&["Enter"], tr("Set point at the crosshair", "Punkt am Fadenkreuz setzen")),
                                    row(&[tr("Backspace", "Rück")], tr("Remove last point", "Letzten Punkt löschen")),
                                    row(&["R"], tr("Smooth edges on/off", "Kanten glätten an/aus")),
                                ],
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .gap_4()
                            .child(group(
                                tr("Move", "Bewegen"),
                                ic::MOVE,
                                vec![
                                    row(&["←", "→", "↑", "↓"], tr("Move", "Verschieben")),
                                    row(&[tr("PgUp", "Bild↑"), tr("PgDn", "Bild↓")], tr("Farther / closer", "Weiter weg / näher")),
                                    row(&["Alt", tr("Arrows", "Pfeile")], tr("Rotate", "Drehen")),
                                    row(&["Alt", tr("PgUp/PgDn", "Bild↑/↓")], tr("Roll", "Rollen")),
                                ],
                            ))
                            .child(group(
                                tr("Size & shape", "Größe & Form"),
                                ic::FIT,
                                vec![
                                    row(&["+", "−"], tr("Larger / smaller", "Größer / kleiner")),
                                    row(&["J", "L"], tr("Narrower / wider", "Schmaler / breiter")),
                                    row(&["K", "I"], tr("Lower / taller", "Niedriger / höher")),
                                    row(&["F"], tr("Change shape", "Form wechseln")),
                                    row(&["T", "G"], tr("Ring width / corners", "Ringbreite / Ecken")),
                                ],
                            ))
                            .child(
                                card().child(card_header(tr("Step sizes", "Schrittweiten"), ic::SETTINGS)).child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_2()
                                        .px_4()
                                        .pb_4()
                                        .child(div().flex().gap_2().child(self.scrub(Field::MoveStep, true, cx)).child(self.scrub(Field::RotStep, true, cx)))
                                        .child(div().flex().gap_2().child(self.scrub(Field::SizeStep, true, cx)).child(self.scrub(Field::PlaceDist, true, cx))),
                                ),
                            ),
                    ),
            );
        Self::page_frame(tr("Hotkeys", "Tastenkürzel"), tr("Adjust masks in the headset without leaving the game.", "Masken im Headset einstellen, ohne das Spiel zu verlassen."), content)
    }

    fn settings_page(&self, cx: &mut Context<Self>) -> AnyElement {
        let k = self.cfg.key_color;
        let key_hex = ((k[0] as u32) << 16) | ((k[1] as u32) << 8) | k[2] as u32;
        let presets = [("Magenta", [255u8, 0, 255]), (tr("Green", "Grün"), [0, 255, 0]), (tr("Blue", "Blau"), [0, 0, 255])].map(|(name, col)| {
            let on = col == k;
            let hex = ((col[0] as u32) << 16) | ((col[1] as u32) << 8) | col[2] as u32;
            div()
                .id(name)
                .flex()
                .items_center()
                .gap_2()
                .px_3()
                .h_8()
                .rounded_lg()
                .cursor_pointer()
                .border_1()
                .border_color(if on { c(hex) } else { c(BORDER) })
                .bg(if on { ca(hex, 0.12) } else { c(FIELD) })
                .text_sm()
                .child(div().size_3().rounded_full().bg(c(hex)))
                .child(name)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.cfg.key_color = col;
                    cx.notify();
                }))
        });
        let step = |n: &'static str, text: String| {
            div()
                .flex()
                .gap_3()
                .items_start()
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .size_6()
                        .rounded_full()
                        .bg(c(BORDER_HI))
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(n),
                )
                .child(div().text_sm().text_color(c(MUTED)).pt_0p5().child(text))
        };
        let content = div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                card().child(card_header(tr("Key color", "Key-Farbe"), ic::PALETTE)).child(
                    div()
                        .flex()
                        .gap_6()
                        .px_4()
                        .pb_5()
                        .child(
                            div()
                                .flex_none()
                                .size(px(132.0))
                                .rounded_2xl()
                                .bg(c(key_hex))
                                .border_1()
                                .border_color(ca(TEXT, 0.15))
                                .shadow_lg(),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_1()
                                .min_w(px(0.0))
                                .gap_3()
                                .child(div().text_sm().text_color(c(MUTED)).child(
                                    tr("PitWindow draws the masks into the game image in this color. Virtual Desktop replaces exactly this color with the Quest camera image.", "In dieser Farbe zeichnet PitWindow die Masken ins Spielbild. Virtual Desktop ersetzt genau diese Farbe durch das Kamerabild der Quest."),
                                ))
                                .child(div().flex().gap_2().children(presets))
                                .child(div().flex().gap_2().child(self.scrub(Field::KeyR, true, cx)).child(self.scrub(Field::KeyG, true, cx)).child(self.scrub(Field::KeyB, true, cx))),
                        ),
                ),
            )
            .child(
                card().child(card_header(tr("How to set up Virtual Desktop", "So stellst du Virtual Desktop ein"), ic::BOOK)).child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .px_4()
                        .pb_5()
                        .child(step("1", tr("In the Quest, open Virtual Desktop: Settings › Streaming › VR Passthrough.", "In der Quest Virtual Desktop öffnen: Einstellungen › Streaming › VR Passthrough.").to_string()))
                        .child(step("2", tr(format!("Turn on Chroma Key and set the color to R {} · G {} · B {}.", k[0], k[1], k[2]), format!("Chroma Key einschalten und die Farbe auf R {} · G {} · B {} stellen.", k[0], k[1], k[2]))))
                        .child(step("3", tr("Keep similarity and smoothness low, otherwise similar colors in the game turn see-through too.", "Ähnlichkeit und Glättung klein halten, sonst färben sich ähnliche Farben im Spiel mit durch.").into()))
                        .child(step("4", tr("Start the game through Virtual Desktop (Wi-Fi or USB cable) – Meta Link has no chroma key.", "Spiel per Virtual Desktop starten (WLAN oder USB-Kabel) – Meta Link kennt keinen Chroma Key.").into())),
                ),
            )
            .child(
                card().child(card_header(tr("Technical", "Technik"), ic::SETTINGS)).child(
                    div()
                        .flex()
                        .items_center()
                        .gap_4()
                        .px_4()
                        .pb_4()
                        .child(div().w(px(260.0)).flex().child(self.scrub(Field::Ppm, true, cx)))
                        .child(div().text_sm().text_color(c(MUTED)).child(tr("Mask resolution. More pixels = smoother edges, a little more memory. 800 fits almost always.", "Auflösung der Masken. Mehr Pixel = glattere Kanten, etwas mehr Speicher. 800 passt fast immer."))),
                ),
            )
            .child(self.language_card(cx));
        Self::page_frame(tr("Key color & settings", "Key-Farbe & Technik"), tr("The color must be exactly the same in PitWindow and Virtual Desktop.", "Die Farbe muss in PitWindow und Virtual Desktop exakt gleich sein."), content)
    }

    fn language_card(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let cur = self.cfg.language;
        let system = pitwindow_core::lang::system().t("English", "Deutsch");
        let options = [
            (Language::Auto, format!("{} ({system})", tr("Like Windows", "Wie Windows"))),
            (Language::En, "English".to_string()),
            (Language::De, "Deutsch".to_string()),
        ];
        card().child(card_header(tr("Language", "Sprache"), ic::INFO)).child(
            div()
                .flex()
                .items_center()
                .gap_4()
                .px_4()
                .pb_4()
                .child(
                    div().flex().p_0p5().rounded_lg().bg(c(FIELD)).border_1().border_color(c(BORDER)).children(options.into_iter().enumerate().map(
                        |(i, (setting, label))| {
                            let on = cur == setting;
                            div()
                                .id(("lang", i))
                                .px_3()
                                .h_8()
                                .flex()
                                .items_center()
                                .rounded_md()
                                .text_sm()
                                .cursor_pointer()
                                .text_color(c(if on { TEXT } else { MUTED }))
                                .when(on, |d| d.bg(c(BORDER_HI)))
                                .child(label)
                                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                    this.cfg.language = setting;
                                    cx.notify();
                                }))
                        },
                    )),
                )
                .child(div().text_sm().text_color(c(MUTED)).child(tr(
                    "Applies to this program and to the texts in the headset (from the next frame on).",
                    "Gilt für dieses Programm und die Texte im Headset (ab dem nächsten Bild).",
                ))),
        )
    }

    fn guide_page(&self) -> AnyElement {
        Self::page_frame(
            tr("Guide", "Anleitung"),
            tr("Everything you need to get your wheel into VR.", "Alles, was du brauchst, um dein Lenkrad in VR zu sehen."),
            guide::content(self.lang(), self.cfg.key_color),
        )
    }

    fn system_page(&self, cx: &mut Context<Self>) -> AnyElement {
        let s = &self.status;
        let check = |ok: bool, text: &'static str| {
            div()
                .flex()
                .items_center()
                .gap_2p5()
                .text_sm()
                .child(icon(if ok { ic::OK } else { ic::ALERT }, if ok { GREEN } else { AMBER }))
                .child(div().text_color(c(if ok { TEXT } else { MUTED })).child(text))
        };
        let layers = s.layers.iter().map(|l| {
            let name = std::path::Path::new(&l.manifest).file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_else(|| l.manifest.clone());
            div()
                .flex()
                .items_center()
                .gap_3()
                .px_4()
                .py_2()
                .border_t_1()
                .border_color(c(BORDER))
                .child(div().size_2().rounded_full().bg(c(if l.enabled { GREEN } else { SUBTLE })))
                .child(div().flex_1().text_sm().truncate().child(name))
                .child(div().text_xs().text_color(c(SUBTLE)).child(if l.machine_wide { tr("all users", "alle Benutzer") } else { tr("your user", "dein Benutzer") }))
        });
        let content = div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                card().child(card_header("OpenXR-Layer", ic::SCAN)).child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_4()
                        .px_4()
                        .pb_4()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_2()
                                .child(check(s.registered, tr("Registered for your user", "Für deinen Benutzer eingetragen")))
                                .child(check(s.dll_present, tr("Layer DLL present", "Layer-DLL vorhanden")))
                                .child(check(s.manifest_present, tr("Manifest present", "Manifest vorhanden"))),
                        )
                        .child(
                            div()
                                .flex()
                                .gap_2()
                                .child(
                                    button("install", Some(ic::REFRESH), if s.ok() { tr("Reinstall", "Neu installieren") } else { tr("Install", "Installieren") }, Btn::Primary).on_click(cx.listener(
                                        |this, _: &ClickEvent, _, cx| {
                                            match pitwindow::install() {
                                                Ok(_) => this.toast(tr("PitWindow is installed and registered", "PitWindow ist installiert und eingetragen"), false),
                                                Err(e) => this.toast(e, true),
                                            }
                                            this.status = pitwindow::status();
                                            cx.notify();
                                        },
                                    )),
                                )
                                .child(button("uninstall", Some(ic::POWER), tr("Unregister", "Austragen"), Btn::Danger).on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                    if this.confirmed("uninstall") {
                                        match pitwindow::uninstall() {
                                            Ok(_) => this.toast(tr("Layer unregistered – games no longer load PitWindow", "Layer ausgetragen – Spiele laden PitWindow nicht mehr"), false),
                                            Err(e) => this.toast(e, true),
                                        }
                                        this.status = pitwindow::status();
                                    } else {
                                        this.toast(tr("Click again to unregister", "Zum Austragen nochmal klicken"), false);
                                    }
                                    cx.notify();
                                }))),
                        ),
                ),
            )
            .child(
                card()
                    .child(card_header(tr("Active OpenXR runtime", "Aktive OpenXR-Runtime"), ic::MONITOR))
                    .child(div().px_4().pb_4().text_sm().text_color(c(MUTED)).child(s.active_runtime.clone().unwrap_or_else(|| tr("not found", "nicht gefunden").into()))),
            )
            .child(card().child(card_header(tr("Implicit layers (run in every VR game)", "Implizite Layer (laufen in jedem VR-Spiel mit)"), ic::LAYERS)).child(div().flex().flex_col().pb_1().children(layers)))
            .child(
                card().child(card_header(tr("Files", "Dateien"), ic::FOLDER)).child(
                    div()
                        .flex()
                        .gap_2()
                        .px_4()
                        .pb_4()
                        .child(button("open-config", Some(ic::FILE), tr("Show settings file", "Einstellungsdatei zeigen"), Btn::Secondary).on_click(cx.listener(|_, _: &ClickEvent, _, _| {
                            open_in_explorer(&paths::config_path(), true)
                        })))
                        .child(button("open-logs", Some(ic::FOLDER), tr("Open logs", "Protokolle öffnen"), Btn::Secondary).on_click(cx.listener(|_, _: &ClickEvent, _, _| {
                            let _ = std::fs::create_dir_all(paths::log_dir());
                            open_in_explorer(&paths::log_dir(), false)
                        })))
                        .child(button("open-guide", Some(ic::BOOK), tr("Guide", "Anleitung"), Btn::Secondary).on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.page = Page::Guide;
                            cx.notify();
                        }))),
                ),
            );
        Self::page_frame("System", tr("Installation, runtime and logs.", "Installation, Runtime und Protokolle."), content)
    }

    fn toasts(&self) -> impl IntoElement {
        div().absolute().right_5().bottom_5().flex().flex_col().gap_2().children(self.toasts.iter().map(|(t, err, _)| {
            div()
                .flex()
                .items_center()
                .gap_2p5()
                .max_w(px(460.0))
                .px_4()
                .py_3()
                .rounded_xl()
                .bg(c(CARD_HI))
                .border_1()
                .border_color(if *err { ca(RED, 0.45) } else { c(BORDER_HI) })
                .shadow_lg()
                .text_sm()
                .child(icon(if *err { ic::ALERT } else { ic::OK }, if *err { RED } else { GREEN }).flex_none())
                .child(t.clone())
        }))
    }
}

impl Render for PitApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        pitwindow_core::lang::set_current(self.lang());
        let main = match self.page {
            Page::Game => self.game_page(window, cx),
            Page::Guide => self.guide_page(),
            Page::Hotkeys => self.hotkeys_page(cx),
            Page::Settings => self.settings_page(cx),
            Page::System => self.system_page(cx),
        };
        div()
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .bg(c(BG))
            .text_color(c(TEXT))
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, cx| {
                    if this.drag.is_some() {
                        this.end_drag();
                        cx.notify();
                    }
                }),
            )
            .child(self.titlebar(cx))
            .child(div().flex().flex_1().min_h(px(0.0)).child(self.sidebar(cx)).child(div().flex_1().min_w(px(0.0)).h_full().child(main)))
            .child(self.toasts())
    }
}
