//! Cross-platform Liquid Glass toggle switch with a spring-animated refracting thumb lens.

use std::fmt;
use std::rc::Rc;

use rune::{Color, Direction, Drag, DragHandler, El, IntoPressHandler, Phase, Tx, TxHandler};

use crate::Stage;
use crate::grip::Grip;
use crate::material3::Scheme;

const TRACK_W: f32 = 56.0;
const TRACK_H: f32 = 32.0;
const THUMB_W: f32 = 28.0;
const THUMB_H: f32 = 26.0;
const INSET: f32 = (TRACK_H - THUMB_H) * 0.5;
const WAY: f32 = TRACK_W - 2.0 * INSET - THUMB_W;
const FLING: f32 = 125.0;

/// A cross-platform Liquid Glass toggle switch whose thumb is a refracting glass lens that glides
/// on spring physics between off and on. Supports both click/tap anywhere and hold-and-drag.
pub struct LiquidToggle<'a, S: 'static> {
    scheme: &'a Scheme,
    key: String,
    label: String,
    on: bool,
    press: Option<Rc<dyn Fn(&mut S, &mut Tx)>>,
}

impl<S: 'static> fmt::Debug for LiquidToggle<'_, S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LiquidToggle")
            .field("key", &self.key)
            .field("on", &self.on)
            .finish_non_exhaustive()
    }
}

impl<'a, S: 'static> LiquidToggle<'a, S> {
    /// Creates a new `LiquidToggle` named `label` in state `on`.
    pub fn new(scheme: &'a Scheme, key: &str, label: impl Into<String>, on: bool) -> Self {
        Self {
            scheme,
            key: key.to_owned(),
            label: label.into(),
            on,
            press: None,
        }
    }

    /// Sets the handler invoked when toggled via click, drag, or keyboard.
    #[must_use]
    pub fn on_press(mut self, handler: impl Fn(&mut S) + 'static) -> Self {
        self.press = Some(Rc::new(move |state: &mut S, _| handler(state)));
        self
    }

    /// Builds the toggle on `stage`.
    #[must_use = "an element is there only where the view lays it out"]
    pub fn el(self, stage: &Stage) -> El {
        let mut thumb_group = stage.group(&format!("{}-thumb", self.key));
        let thumb_glass = self.scheme.glass_prominent();
        let known = format!("glass {}/{}", self.key, self.key);
        let at = if self.on { WAY } else { 0.0 };
        let calm = stage.env().reduced_motion;
        let (lives, alive) =
            stage.grip(&known, |grip| grip.hold(at, [THUMB_H, THUMB_H + 2.0], calm));

        let track_fill = if self.on {
            self.scheme.primary.alpha(0.82)
        } else {
            Color::WHITE.alpha(0.12)
        };
        let track_border = if self.on {
            self.scheme.primary
        } else {
            Color::WHITE.alpha(0.20)
        };

        let track_bg = rune::el()
            .size(TRACK_W, TRACK_H)
            .radius(TRACK_H * 0.5)
            .fill(track_fill)
            .border(1.0, track_border);

        let thumb_piece = thumb_group
            .piece(&format!("{}-thumb", self.key), thumb_glass)
            .size(THUMB_W, THUMB_H)
            .pill()
            .el()
            .pixel_snap(false)
            .live_scale(&lives.scale);
        let thumb_el = thumb_group.el(rune::row().child(thumb_piece));

        let before = rune::el().shrink_by(0.0).live_width(&lives.at);
        let thumb_track = rune::row()
            .absolute(INSET, INSET)
            .w(TRACK_W - 2.0 * INSET)
            .h(THUMB_H)
            .instant_changes()
            .items_center()
            .child(before)
            .child(thumb_el);

        let pill = rune::el()
            .size(TRACK_W, TRACK_H)
            .child(track_bg)
            .child(thumb_track);

        let toggle = rune::row()
            .key(&*self.key)
            .size(TRACK_W, super::TARGET)
            .center()
            .role("switch")
            .label(self.label)
            .checked(self.on)
            .focusable(true)
            .press_on_return()
            .child(pill);

        let hand = Hand {
            stage: stage.clone(),
            key: known,
            on: self.on,
        };
        let holder = hand.clone();
        let toggle = toggle
            .pressing_tracks_bounds()
            .on_pressing_change_any(move |down, _| {
                let _: &Rc<()> = &alive;
                holder.grip(|grip| grip.press(down));
            });

        let Some(press) = self.press else {
            return toggle;
        };
        let tx_handler = (move |state: &mut S, tx: &mut Tx| {
            press(state, tx);
        })
        .into_tx_handler();
        hand.on(toggle, tx_handler)
    }
}

#[derive(Clone)]
struct Hand {
    stage: Stage,
    key: String,
    on: bool,
}

impl Hand {
    fn grip<T>(&self, f: impl FnOnce(&mut Grip) -> T) -> T {
        self.stage.grip(&self.key, f)
    }

    fn on(self, switch: El, press: TxHandler) -> El {
        let (presses, dragged) = (self.clone(), press.clone());
        switch
            .touch_drag_axis(true)
            .on_drag_handler(DragHandler::from_erased(move |state, drag, tx| {
                if self.drag(drag) {
                    dragged.call(state, tx);
                }
            }))
            .on_press(TxHandler::from_erased(move |state, tx| {
                if tx.press_clicks() == 0 || !presses.grip(|grip| grip.answered()) {
                    press.call(state, tx);
                }
            }))
    }

    fn drag(&self, drag: &mut Drag) -> bool {
        let onward = |points: f32| match drag.direction() {
            Direction::Rtl => -points,
            _ => points,
        };
        let (x, speed) = (onward(drag.x), onward(drag.velocity()[0]));
        let inside = (0.0..=drag.w).contains(&drag.x) && (0.0..=drag.h).contains(&drag.y);
        self.grip(|grip| match drag.phase {
            Phase::Down => {
                drag.data = x;
                false
            }
            Phase::Move => {
                grip.take();
                grip.lead(x - drag.data, WAY);
                false
            }
            Phase::Up => {
                let on = match grip.let_go(speed, WAY) {
                    _ if drag.cancelled() => self.on,
                    None => self.on != inside,
                    Some(_) if speed.abs() >= FLING => speed > 0.0,
                    Some(at) => at > WAY * 0.5,
                };
                on != self.on
            }
        })
    }
}
