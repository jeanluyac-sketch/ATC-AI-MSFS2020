//! Size and position of the window on the monitors.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use atc_contracts::ui::{Settings, WindowPlace};
use slint::winit_030::{EventResult, WinitWindowAccessor, winit};
use slint::{ComponentHandle, LogicalSize, PhysicalPosition, PhysicalSize};
use winit::event::WindowEvent;

use crate::generated::{App, MainWindow};
use crate::{COMPACT, COMPACT_LAYOUT, FULL};

/// Ticks of 100 ms without moving before the new place is saved.
const SETTLED: u32 = 20;

/// Room for windows on a monitor, in physical pixels, without the frame of the window.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Area {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
}

/// Follows the window and remembers its last normal place.
pub struct Placer {
    normal: Cell<Option<WindowPlace>>,
    saved: Cell<Option<WindowPlace>>,
    still: Cell<u32>,
    ready: Cell<bool>,
}

impl Placer {
    pub fn new(window: &MainWindow, settings: &Rc<RefCell<Settings>>) -> Rc<Self> {
        let place = settings.borrow().window;
        let this = Rc::new(Self {
            normal: Cell::new(place),
            saved: Cell::new(place),
            still: Cell::new(0),
            ready: Cell::new(false),
        });
        let (weak, me, settings) = (window.as_weak(), this.clone(), settings.clone());
        window.window().on_winit_window_event(move |_, event| {
            if let Some(window) = weak.upgrade() {
                me.start(&window, &settings.borrow());
                // Windows does not keep what is drawn outside the screen, and the renderer only
                // sends what changed: without this the part that appears later stays white.
                if matches!(
                    event,
                    WindowEvent::Moved(_)
                        | WindowEvent::Resized(_)
                        | WindowEvent::Focused(_)
                        | WindowEvent::Occluded(_)
                        | WindowEvent::ScaleFactorChanged { .. }
                ) {
                    crate::fit_text(&window, &settings.borrow());
                    repaint(&window);
                }
            }
            EventResult::Propagate
        });
        this
    }

    /// Puts the window in its first place, as soon as the system window exists.
    pub fn start(&self, window: &MainWindow, settings: &Settings) {
        if self.ready.get() || !window.window().has_winit_window() {
            return;
        }
        self.ready.set(true);
        self.apply(window, settings);
    }

    /// Sizes the window for the compact or the full layout.
    pub fn apply(&self, window: &MainWindow, settings: &Settings) {
        let w = window.window();
        let areas = areas(window);
        let scale = w.scale_factor();
        let physical = |s: LogicalSize| s.to_physical(scale);
        let old = self.normal.get();
        // Expanding must always leave the compact layout, whatever was the last size.
        let old = old.filter(|p| {
            settings.compact
                || crate::layout(
                    (p.width as f32 / scale, p.height as f32 / scale),
                    1.0,
                    scale,
                )
                .0 != COMPACT_LAYOUT
        });
        let mut size = old.map_or(physical(FULL), |p| PhysicalSize::new(p.width, p.height));
        if settings.compact {
            let s = settings.ui_scale;
            size = physical(LogicalSize::new(COMPACT.width * s, COMPACT.height * s));
        }
        let place = fit(old, (size.width, size.height), &areas);
        let maximized = !settings.compact && (place.maximized || old.is_some_and(|p| p.maximized));
        if !settings.compact {
            // Where it goes back to when it leaves the maximised state.
            self.normal.set(Some(WindowPlace { maximized, ..place }));
        }
        w.set_maximized(false);
        w.set_size(PhysicalSize::new(place.width, place.height));
        w.set_position(PhysicalPosition::new(place.x, place.y));
        w.set_maximized(maximized);
        repaint(window);
    }

    /// Called every 100 ms; gives the place to save once the window has stopped somewhere new.
    pub fn moved(&self, window: &MainWindow, compact: bool) -> Option<WindowPlace> {
        let w = window.window();
        if !self.ready.get() || w.is_minimized() {
            return None;
        }
        let maximized = w.is_maximized();
        let (at, size) = (w.position(), w.size());
        let old = self.normal.get();
        let mut new = WindowPlace {
            x: at.x,
            y: at.y,
            width: size.width,
            height: size.height,
            maximized,
        };
        if maximized {
            // Keeps where it goes back to.
            new = WindowPlace {
                maximized,
                ..old.unwrap_or(new)
            };
        } else if compact {
            let full = FULL.to_physical(w.scale_factor());
            let kept = old.map_or((full.width, full.height), |p| (p.width, p.height));
            (new.width, new.height) = kept;
            new.maximized = old.is_some_and(|p| p.maximized);
        }
        if old != Some(new) {
            self.normal.set(Some(new));
            self.still.set(0);
            return None;
        }
        self.still.set(self.still.get().saturating_add(1));
        (self.still.get() >= SETTLED).then(|| self.unsaved())?
    }

    /// The place, when it is not in the settings yet.
    pub fn unsaved(&self) -> Option<WindowPlace> {
        let new = self.normal.get();
        (self.saved.replace(new) != new).then_some(new)?
    }
}

fn repaint(window: &MainWindow) {
    let app = window.global::<App>();
    app.set_repaint(!app.get_repaint());
}

/// shortcut: the task bar is taken as 48 px at the bottom, because winit does not tell the work
/// area; read it from Windows if someone uses the bar elsewhere.
fn areas(window: &MainWindow) -> Vec<Area> {
    window
        .window()
        .with_winit_window(|w| {
            let first = w.primary_monitor();
            let mut all: Vec<_> = w.available_monitors().collect();
            all.sort_by_key(|m| Some(m) != first.as_ref());
            all.iter()
                .map(|m| {
                    let px = |logical: f64| (logical * m.scale_factor()).round() as u32;
                    let (at, size) = (m.position(), m.size());
                    Area {
                        x: at.x,
                        y: at.y,
                        width: size.width.saturating_sub(px(16.0)),
                        height: size.height.saturating_sub(px(48.0 + 39.0)),
                    }
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Where a window of `size` goes: the old place moved into the monitor it was on, or the centre of
/// the first monitor. `maximized` when a window without an old place
/// does not fit; a size chosen by the person only shrinks.
fn fit(old: Option<WindowPlace>, size: (u32, u32), areas: &[Area]) -> WindowPlace {
    let overlap = |a: &Area, p: &WindowPlace| {
        let along = |a0: i32, a1: u32, p0: i32, p1: u32| {
            let end = (i64::from(a0) + i64::from(a1)).min(i64::from(p0) + i64::from(p1));
            (end - i64::from(a0.max(p0))).max(0)
        };
        along(a.x, a.width, p.x, p.width) * along(a.y, a.height, p.y, p.height)
    };
    let kept = old.and_then(|p| {
        let best = areas.iter().max_by_key(|a| overlap(a, &p))?;
        (overlap(best, &p) > 0).then_some((*best, p))
    });
    let Some(area) = kept.map(|k| k.0).or(areas.first().copied()) else {
        return WindowPlace {
            x: 0,
            y: 0,
            width: size.0,
            height: size.1,
            maximized: false,
        };
    };
    let (width, height) = (size.0.min(area.width), size.1.min(area.height));
    let (free_x, free_y) = ((area.width - width) as i32, (area.height - height) as i32);
    let (x, y) = match kept {
        Some((_, p)) => (
            p.x.clamp(area.x, area.x + free_x),
            p.y.clamp(area.y, area.y + free_y),
        ),
        None => (area.x + free_x / 2, area.y + free_y / 2),
    };
    WindowPlace {
        x,
        y,
        width,
        height,
        maximized: old.is_none() && (width, height) != size,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SMALL: Area = Area {
        x: 0,
        y: 0,
        width: 1350,
        height: 681,
    };
    const RIGHT: Area = Area {
        x: 1366,
        y: 0,
        width: 1904,
        height: 993,
    };

    fn at(x: i32, y: i32, width: u32, height: u32, maximized: bool) -> WindowPlace {
        WindowPlace {
            x,
            y,
            width,
            height,
            maximized,
        }
    }

    #[test]
    fn window_never_starts_outside_the_monitor() {
        // Too tall for 1366x768: maximised.
        assert_eq!(fit(None, (1180, 740), &[SMALL]), at(85, 0, 1180, 681, true));
        assert_eq!(
            fit(None, (1180, 740), &[RIGHT]),
            at(1728, 126, 1180, 740, false)
        );
        let old = at(1800, 200, 1000, 640, false);
        assert_eq!(fit(Some(old), (1000, 640), &[SMALL, RIGHT]), old);
        // The second monitor is gone.
        assert_eq!(
            fit(Some(old), (1000, 640), &[SMALL]),
            at(175, 20, 1000, 640, false)
        );
        let tall = at(0, 0, 700, 740, false);
        assert_eq!(
            fit(Some(tall), (700, 740), &[SMALL]),
            at(0, 0, 700, 681, false)
        );
        // Partly outside.
        let low = at(600, 500, 1000, 640, false);
        assert_eq!(
            fit(Some(low), (1000, 640), &[SMALL]),
            at(350, 41, 1000, 640, false)
        );
    }
}
