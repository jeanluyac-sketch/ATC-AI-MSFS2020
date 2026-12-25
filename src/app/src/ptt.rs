//! Push-to-talk by keyboard or joystick, read at 50 Hz even with the simulator in front.
//!
//! If the simulator runs as administrator and this app does not, Windows hides the keys from it.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use atc_contracts::ui::{PttBinding, PttKind};

const PERIOD: Duration = Duration::from_millis(20);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PttEvent {
    Down(PttKind),
    Up,
}

/// Where buttons are read from: Windows, or a script in the tests.
trait Buttons {
    fn pressed(&mut self, binding: PttBinding) -> bool;
    /// Everything pressed now, in the order of preference for a binding.
    fn all_pressed(&mut self) -> Vec<PttBinding>;
}

struct Capture {
    reply: Sender<Option<PttBinding>>,
    /// Pressed in the previous reading; `None` before the first one.
    before: Option<Vec<PttBinding>>,
}

struct Logic {
    radio: PttBinding,
    intercom: PttBinding,
    held: Option<PttKind>,
    /// Radio and intercom in the previous reading; `None` makes the next one the baseline.
    before: Option<[bool; 2]>,
    capture: Option<Capture>,
}

impl Logic {
    fn new(radio: PttBinding, intercom: PttBinding) -> Self {
        Self {
            radio,
            intercom,
            held: None,
            before: None,
            capture: None,
        }
    }

    /// Only a new press starts talking, and the first one keeps the turn until it is released.
    fn step(&mut self, buttons: &mut impl Buttons) -> Option<PttEvent> {
        if self.capture.is_some() {
            self.step_capture(buttons);
            self.before = None;
            return self.held.take().map(|_| PttEvent::Up);
        }
        let now = [buttons.pressed(self.radio), buttons.pressed(self.intercom)];
        let Some(before) = self.before.replace(now) else {
            return self.held.take().map(|_| PttEvent::Up);
        };
        if let Some(kind) = self.held {
            let still = now[usize::from(kind == PttKind::Intercom)];
            if !still {
                self.held = None;
                return Some(PttEvent::Up);
            }
            return None;
        }
        let kind = if now[0] && !before[0] {
            PttKind::Radio
        } else if now[1] && !before[1] {
            PttKind::Intercom
        } else {
            return None;
        };
        self.held = Some(kind);
        Some(PttEvent::Down(kind))
    }

    fn step_capture(&mut self, buttons: &mut impl Buttons) {
        let Some(capture) = &mut self.capture else {
            return;
        };
        let now = buttons.all_pressed();
        let new = capture
            .before
            .as_ref()
            .and_then(|before| now.iter().find(|b| !before.contains(b)).copied());
        capture.before = Some(now);
        if let Some(binding) = new {
            let _ = capture.reply.send((binding != ESCAPE).then_some(binding));
            self.capture = None;
        }
    }
}

const ESCAPE: PttBinding = PttBinding::Key(0x1B);

enum Order {
    Bind(PttBinding, PttBinding),
    Capture(Sender<Option<PttBinding>>),
}

/// The reading thread; it ends when this is dropped.
pub struct Ptt {
    orders: Option<Sender<Order>>,
    events: Receiver<PttEvent>,
    thread: Option<JoinHandle<()>>,
}

impl Ptt {
    pub fn start(radio: PttBinding, intercom: PttBinding) -> Self {
        let (orders, orders_rx) = channel();
        let (events_tx, events) = channel();
        let thread = thread::spawn(move || {
            let mut logic = Logic::new(radio, intercom);
            let mut buttons = windows_buttons::WindowsButtons::default();
            loop {
                use std::sync::mpsc::TryRecvError::{Disconnected, Empty};
                match orders_rx.try_recv() {
                    Ok(Order::Bind(radio, intercom)) => {
                        (logic.radio, logic.intercom) = (radio, intercom);
                        logic.before = None;
                    }
                    Ok(Order::Capture(reply)) => {
                        logic.capture = Some(Capture {
                            reply,
                            before: None,
                        });
                    }
                    Err(Empty) => {}
                    Err(Disconnected) => return,
                }
                if let Some(event) = logic.step(&mut buttons)
                    && events_tx.send(event).is_err()
                {
                    return;
                }
                thread::sleep(PERIOD);
            }
        });
        Self {
            orders: Some(orders),
            events,
            thread: Some(thread),
        }
    }

    pub fn poll(&self) -> Vec<PttEvent> {
        self.events.try_iter().collect()
    }

    pub fn bind(&self, radio: PttBinding, intercom: PttBinding) {
        self.order(Order::Bind(radio, intercom));
    }

    /// For the settings screen: receives the next key or button pressed, or `None` for Esc.
    /// Talking is off until then.
    pub fn capture_next(&self) -> Receiver<Option<PttBinding>> {
        let (reply, captured) = channel();
        self.order(Order::Capture(reply));
        captured
    }

    fn order(&self, order: Order) {
        if let Some(orders) = &self.orders {
            let _ = orders.send(order);
        }
    }
}

impl Drop for Ptt {
    fn drop(&mut self) {
        self.orders = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[allow(unsafe_code)]
mod windows_buttons {
    use std::time::{Duration, Instant};

    use atc_contracts::ui::PttBinding;
    use windows::Win32::Media::Multimedia::{JOY_RETURNBUTTONS, JOYINFOEX, joyGetPosEx};
    use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;

    const JOYSTICKS: usize = 16;
    /// Asking for a missing joystick is slow, so it is not asked again before this.
    const RETRY: Duration = Duration::from_secs(2);

    #[derive(Default)]
    pub struct WindowsButtons {
        missing_since: [Option<Instant>; JOYSTICKS],
    }

    impl WindowsButtons {
        /// One bit per button; 0 when the joystick is missing.
        fn joystick(&mut self, device: u8) -> u32 {
            let Some(missing) = self.missing_since.get_mut(usize::from(device)) else {
                return 0;
            };
            if missing.is_some_and(|t| t.elapsed() < RETRY) {
                return 0;
            }
            let mut info = JOYINFOEX {
                dwSize: size_of::<JOYINFOEX>() as u32,
                dwFlags: JOY_RETURNBUTTONS as u32,
                ..Default::default()
            };
            // SAFETY: `info` is writable, lives through the call and carries its own size.
            let found = unsafe { joyGetPosEx(u32::from(device), &mut info) } == 0;
            *missing = (!found).then(Instant::now);
            if found { info.dwButtons } else { 0 }
        }
    }

    fn key(code: u16) -> bool {
        // SAFETY: takes a number and returns a number; the top bit means "down now".
        unsafe { GetAsyncKeyState(i32::from(code)) < 0 }
    }

    impl super::Buttons for WindowsButtons {
        fn pressed(&mut self, binding: PttBinding) -> bool {
            match binding {
                PttBinding::Key(code) => key(code),
                PttBinding::Joy { device, button } => {
                    self.joystick(device)
                        .checked_shr(u32::from(button))
                        .unwrap_or(0)
                        & 1
                        == 1
                }
            }
        }

        fn all_pressed(&mut self) -> Vec<PttBinding> {
            // AltGr also reports left Ctrl: right Alt goes first. Left and right mouse buttons
            // operate the window, and 0x10 to 0x12 repeat the Shift, Ctrl and Alt of each side.
            let keys = std::iter::once(0xA5)
                .chain(0x04..=0x0F)
                .chain(0x13..=0xA4)
                .chain(0xA6..=0xFE);
            let mut found: Vec<_> = keys.filter(|c| key(*c)).map(PttBinding::Key).collect();
            for device in 0..JOYSTICKS as u8 {
                let bits = self.joystick(device);
                found.extend(
                    (0..32u8)
                        .filter(|b| bits >> b & 1 == 1)
                        .map(|button| PttBinding::Joy { device, button }),
                );
            }
            found
        }
    }
}

#[cfg(test)]
mod tests {
    use super::PttEvent::{Down, Up};
    use super::PttKind::{Intercom, Radio};
    use super::*;

    const R: PttBinding = PttBinding::Key(0xA3);
    const I: PttBinding = PttBinding::Joy {
        device: 0,
        button: 5,
    };
    const OTHER: PttBinding = PttBinding::Key(0x41);

    struct Script(Vec<PttBinding>);

    impl Buttons for Script {
        fn pressed(&mut self, b: PttBinding) -> bool {
            self.0.contains(&b)
        }
        fn all_pressed(&mut self) -> Vec<PttBinding> {
            self.0.clone()
        }
    }

    fn run(logic: &mut Logic, readings: &[&[PttBinding]]) -> Vec<Option<PttEvent>> {
        readings
            .iter()
            .map(|r| logic.step(&mut Script(r.to_vec())))
            .collect()
    }

    #[test]
    fn first_pressed_keeps_the_turn() {
        let mut l = Logic::new(R, I);
        let got = run(&mut l, &[&[], &[I], &[I, R], &[R], &[R], &[], &[R], &[]]);
        let want = [
            None,
            Some(Down(Intercom)),
            None,
            Some(Up),
            None,
            None,
            Some(Down(Radio)),
            Some(Up),
        ];
        assert_eq!(got, want);
        assert_eq!(run(&mut l, &[&[I, R]]), [Some(Down(Radio))]);
    }

    #[test]
    fn already_pressed_at_the_start_does_not_talk() {
        let mut l = Logic::new(R, I);
        assert_eq!(run(&mut l, &[&[R], &[R], &[], &[R]])[..3], [None; 3]);
        assert_eq!(l.held, Some(Radio));
    }

    #[test]
    fn capture_takes_the_next_new_press() {
        let mut l = Logic::new(R, I);
        run(&mut l, &[&[], &[R]]);
        let (reply, captured) = channel();
        let before = None;
        l.capture = Some(Capture { reply, before });
        // Talking ends; what was already down is not a choice.
        assert_eq!(run(&mut l, &[&[R], &[R]]), [Some(Up), None]);
        assert!(captured.try_recv().is_err());
        assert_eq!(run(&mut l, &[&[R, OTHER]]), [None]);
        assert_eq!(captured.try_recv(), Ok(Some(OTHER)));
        // The captured key, still down, does not start talking.
        l.radio = OTHER;
        assert_eq!(run(&mut l, &[&[OTHER], &[OTHER]]), [None, None]);
        assert_eq!(run(&mut l, &[&[], &[OTHER]]), [None, Some(Down(Radio))]);
    }

    #[test]
    fn escape_cancels_the_capture() {
        let mut l = Logic::new(R, I);
        let (reply, captured) = channel();
        let before = Some(vec![]);
        l.capture = Some(Capture { reply, before });
        run(&mut l, &[&[ESCAPE]]);
        assert_eq!(captured.try_recv(), Ok(None));
    }

    #[test]
    fn thread_starts_and_ends() {
        let missing = PttBinding::Joy {
            device: 200,
            button: 99,
        };
        let ptt = Ptt::start(missing, missing);
        ptt.bind(missing, missing);
        thread::sleep(PERIOD * 3);
        assert_eq!(ptt.poll(), []);
    }
}
