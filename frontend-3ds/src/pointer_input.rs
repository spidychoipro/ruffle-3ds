//! Platform-independent pointer state: touch enters cursor mode, SELECT leaves it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Movement,
    Cursor,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Move(f64, f64),
    Down(f64, f64),
    Up(f64, f64),
    Leave,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Sample {
    /// Native 320x240 touch coordinates, or None when released.
    pub touch: Option<(u16, u16)>,
    /// Normalized stick coordinates; positive Y means down on the screen.
    pub stick: (f64, f64),
    pub click: bool,
    pub click_down: bool,
    pub click_up: bool,
    pub movement: bool,
}

#[derive(Debug)]
pub struct Update {
    pub events: [Option<Event>; 4],
    pub visible: Option<(f32, f32)>,
    pub dirty: bool,
    pub mode_changed: bool,
}

#[derive(Debug)]
pub struct Pointer {
    pub mode: Mode,
    position: (f64, f64),
    down: bool,
    touch_down: bool,
    block_click: bool,
    block_touch: bool,
}

impl Default for Pointer {
    fn default() -> Self {
        Self {
            mode: Mode::Movement,
            position: (200.0, 120.0),
            down: false,
            touch_down: false,
            block_click: false,
            block_touch: false,
        }
    }
}

impl Pointer {
    pub fn seed(&mut self, click: bool, touch: bool) {
        // Ignore buttons/touch that were already held when the game started.
        self.block_click = click;
        self.block_touch = touch;
    }

    pub fn update(&mut self, mut sample: Sample, seconds: f64) -> Update {
        let old_mode = self.mode;
        let old_position = self.position;
        let was_down = self.down;
        if self.block_click {
            self.block_click = sample.click;
            sample.click = false;
            sample.click_down = false;
            sample.click_up = false;
        }
        if self.block_touch {
            self.block_touch = sample.touch.is_some();
            sample.touch = None;
        }

        let mut events = [None; 4];
        let mut n = 0usize;
        let mut push = |e: Event, events: &mut [Option<Event>; 4], n: &mut usize| {
            if *n < events.len() {
                events[*n] = Some(e);
                *n += 1;
            }
        };

        if sample.movement {
            self.mode = Mode::Movement;
            self.block_click = sample.click;
            self.block_touch = sample.touch.is_some();
            if self.down {
                push(
                    Event::Up(self.position.0, self.position.1),
                    &mut events,
                    &mut n,
                );
            }
            if old_mode == Mode::Cursor {
                push(Event::Leave, &mut events, &mut n);
            }
            self.down = false;
            self.touch_down = false;
        } else {
            if let Some((x, y)) = sample.touch {
                self.mode = Mode::Cursor;
                self.position = (f64::from(x.min(319)) * 399.0 / 319.0, f64::from(y.min(239)));
            } else if self.mode == Mode::Cursor {
                let (x, y) = sample.stick;
                let length = x.hypot(y);
                if length > 0.18 {
                    let speed = ((length.min(1.0) - 0.18) / 0.82) * 260.0;
                    let dt = seconds.clamp(0.0, 0.05);
                    self.position.0 = (self.position.0 + x / length * speed * dt).clamp(0.0, 399.0);
                    self.position.1 = (self.position.1 + y / length * speed * dt).clamp(0.0, 239.0);
                }
            }

            if self.mode == Mode::Cursor {
                let moved = old_mode != self.mode || self.position != old_position;
                if moved {
                    push(
                        Event::Move(self.position.0, self.position.1),
                        &mut events,
                        &mut n,
                    );
                }
                // A touch press is a real mouse press, and releasing the
                // touch is the release. Flash buttons fire on(release),
                // so aim-only touch could never activate the start
                // button without a second, undiscoverable A/R press.
                // A/R remains available for stick-aimed clicks/drags.
                if sample.touch.is_some() && !self.touch_down && !self.down {
                    if !moved {
                        push(
                            Event::Move(self.position.0, self.position.1),
                            &mut events,
                            &mut n,
                        );
                    }
                    push(
                        Event::Down(self.position.0, self.position.1),
                        &mut events,
                        &mut n,
                    );
                    self.down = true;
                    self.touch_down = true;
                }
                if sample.touch.is_none() && self.touch_down && self.down {
                    push(
                        Event::Up(self.position.0, self.position.1),
                        &mut events,
                        &mut n,
                    );
                    self.down = false;
                    self.touch_down = false;
                }
                if sample.click_down && !self.down {
                    // Make sure hit-test sees the current position before the press.
                    if !moved {
                        push(
                            Event::Move(self.position.0, self.position.1),
                            &mut events,
                            &mut n,
                        );
                    }
                    push(
                        Event::Down(self.position.0, self.position.1),
                        &mut events,
                        &mut n,
                    );
                    self.down = true;
                }
                if (sample.click_up || (!sample.click && self.down)) && self.down && !self.touch_down {
                    push(
                        Event::Up(self.position.0, self.position.1),
                        &mut events,
                        &mut n,
                    );
                    self.down = false;
                }
            }
        }

        let mode_changed = self.mode != old_mode;
        Update {
            events,
            mode_changed,
            visible: (self.mode == Mode::Cursor)
                .then_some((self.position.0 as f32, self.position.1 as f32)),
            dirty: mode_changed || self.position != old_position || self.down != was_down || n > 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn touch(x: u16, y: u16) -> Sample {
        Sample { touch: Some((x, y)), ..Default::default() }
    }

    #[test]
    fn touch_press_and_release_is_a_click() {
        // Flash on(release) buttons (e.g. a start button) need Down+Up.
        let mut p = Pointer::default();
        let down = p.update(touch(252, 195), 0.016);
        assert_eq!(p.mode, Mode::Cursor);
        assert!(down.events.iter().flatten().any(|e| matches!(e, Event::Down(..))));
        let up = p.update(Sample::default(), 0.016);
        assert!(up.events.iter().flatten().any(|e| matches!(e, Event::Up(..))));
    }

    #[test]
    fn touch_position_maps_to_top_screen() {
        let mut p = Pointer::default();
        let u = p.update(touch(319, 239), 0.016);
        assert_eq!(u.visible, Some((399.0, 239.0)));
    }

    #[test]
    fn movement_mode_click_does_not_press() {
        let mut p = Pointer::default();
        let u = p.update(Sample { click: true, click_down: true, ..Default::default() }, 0.016);
        assert!(u.events.iter().flatten().all(|e| !matches!(e, Event::Down(..))));
    }
}
