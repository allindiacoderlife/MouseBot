//! Floating Liquid Glass tab bar with a spring-animated refracting lens.

use std::fmt;

use rune::{Color, El, Icon, Tx};

use super::{Ground, TARGET};
use crate::material3::{Scheme, type_scale};
use crate::piece::length;
use crate::{Selection, Stage};

const HEIGHT: f32 = 40.0;
const ICON: f32 = 18.0;
const GAP: f32 = 6.0;
const ENDS: f32 = 10.0;

struct TabItem {
    icon: Option<&'static Icon>,
    label: String,
}

/// A cross-platform Liquid Glass tab bar whose active selection is a refracting glass lens that
/// glides on spring physics between tabs.
pub struct LiquidTabs<'a> {
    scheme: &'a Scheme,
    key: String,
    label: String,
    selected: usize,
    item_width: f32,
    items: Vec<TabItem>,
}

impl fmt::Debug for LiquidTabs<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LiquidTabs")
            .field("key", &self.key)
            .field("selected", &self.selected)
            .field("items", &self.items.len())
            .finish_non_exhaustive()
    }
}

impl<'a> LiquidTabs<'a> {
    /// Creates a new `LiquidTabs` bar with `selected` (0-indexed) and screen-reader `label`.
    pub fn new(scheme: &'a Scheme, key: &str, label: impl Into<String>, selected: usize) -> Self {
        Self {
            scheme,
            key: key.to_owned(),
            label: label.into(),
            selected,
            item_width: 96.0,
            items: Vec::new(),
        }
    }

    /// Adds a tab with text `label`.
    #[must_use]
    pub fn item(mut self, label: impl Into<String>) -> Self {
        self.items.push(TabItem {
            icon: None,
            label: label.into(),
        });
        self
    }

    /// Adds a tab with an icon and text `label`.
    #[must_use]
    pub fn icon_item(mut self, icon: &'static Icon, label: impl Into<String>) -> Self {
        self.items.push(TabItem {
            icon: Some(icon),
            label: label.into(),
        });
        self
    }

    /// Sets the preferred width of each tab in points (clamped to at least `TARGET`).
    #[must_use]
    pub fn item_width(mut self, points: f32) -> Self {
        self.item_width = length(points).max(TARGET);
        self
    }

    /// Builds the bar on `stage`, calling `choose` when a tab is clicked, dragged to, or selected
    /// with arrow keys.
    #[must_use = "an element is there only where the view lays it out"]
    pub fn on_choose<S: 'static>(
        self,
        stage: &Stage,
        choose: impl Fn(&mut S, usize, &mut Tx) + 'static,
    ) -> El {
        let count = self.items.len();
        #[expect(clippy::cast_precision_loss, reason = "a handful of tabs")]
        let width = self.item_width * count as f32 + (TARGET - HEIGHT);
        #[expect(clippy::cast_precision_loss, reason = "a handful of tabs")]
        let least = TARGET * count as f32 + (TARGET - HEIGHT);

        let lens_group = stage.group(&format!("{}-lens", self.key));
        let track_glass = self.scheme.glass();
        let lens_glass = self.scheme.glass_prominent();
        let known = format!("glass {}/{}", self.key, self.key);

        let ground = Ground::new(
            self.scheme,
            stage,
            track_glass,
            &rune::Live::new(self.scheme.on_surface),
        );
        let selected = Some(self.selected).filter(|index| *index < count);

        let mut marks = Selection::new(stage, &self.key, selected, ground.ink())
            .known_as(known)
            .yields()
            .follows_direction()
            .label(self.label)
            .thickness(HEIGHT)
            .target(TARGET)
            .marker(self.scheme.secondary_container, self.scheme.on_surface)
            .hover(ground.hovered())
            .ring(ground.line());

        for item in self.items {
            let name = item.label.clone();
            marks = marks.cell(self.item_width, item.label, move |ink| {
                rune::row()
                    .w_full()
                    .px(ENDS)
                    .items_center()
                    .justify_center()
                    .gap(GAP)
                    .children(
                        item.icon
                            .map(|icon| rune::icon(icon, ICON).live_text_color(ink)),
                    )
                    .child(
                        rune::text(name.clone())
                            .font(type_scale::LABEL_LARGE)
                            .truncate()
                            .shrink()
                            .live_text_color(ink),
                    )
            });
        }

        let marks = rune::row()
            .w_full()
            .px((TARGET - HEIGHT) * 0.5)
            .child(marks.on_choose_lens(lens_group, lens_glass, choose));

        rune::row()
            .w(width)
            .max_w_full()
            .min_w(least)
            .h(TARGET)
            .items_center()
            .radius(TARGET * 0.5)
            .fill(Color::WHITE.alpha(0.08))
            .border(1.0, Color::WHITE.alpha(0.16))
            .child(marks)
    }
}
