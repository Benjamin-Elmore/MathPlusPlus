//! A mouse press on a line that will show its markers. The markers appear when
//! the button is let go, so nothing moves under a drag; the second press of a
//! double click then lands on the words as they were at the first.

use std::time::{Duration, Instant};

use egui::{Pos2, Vec2};

use super::{Page, Side};

/// How soon and how near a second press belongs to the first.
const AGAIN: Duration = Duration::from_millis(600);
const NEAR: f32 = 6.0;

/// Where the pointer was last pressed.
#[derive(Debug, Clone, Copy)]
pub struct Press {
    /// On screen.
    screen: Pos2,
    when: Instant,
    revision: u64,
    /// The place in the text under it, and where on the page that was drawn.
    place: (usize, Side),
    drawn: Pos2,
}

fn drawn(page: &Page, place: (usize, Side)) -> Pos2 {
    page.caret_stop_on(place.0, place.1)
        .map_or(Pos2::ZERO, |s| Pos2::new(s.x, s.top))
}

impl Press {
    /// The place pressed at `local` on `page` (`screen` on screen): the same as
    /// at the last press when this one follows it.
    pub fn at(
        last: Option<Press>,
        page: &Page,
        screen: Pos2,
        local: Pos2,
        revision: u64,
    ) -> Option<Press> {
        let again = last.filter(|p| {
            p.revision == revision && p.when.elapsed() < AGAIN && p.screen.distance(screen) < NEAR
        });
        if let Some(p) = again {
            return Some(Press {
                when: Instant::now(),
                ..p
            });
        }
        let place = page.side_at(local)?;
        Some(Press {
            screen,
            when: Instant::now(),
            revision,
            place,
            drawn: drawn(page, place),
        })
    }

    /// The offset pressed, and its side.
    pub fn place(&self) -> (usize, Side) {
        self.place
    }

    /// How far the pressed words have moved on `page` since.
    pub fn moved(&self, page: &Page) -> Vec2 {
        drawn(page, self.place) - self.drawn
    }
}
