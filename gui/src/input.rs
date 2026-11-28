use crate::{
    event::{Event, Key},
    geometry::{Point, Rect},
};
use core::{
    cell::UnsafeCell,
    mem::MaybeUninit,
    sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputDevice {
    Keyboard,
    Mouse,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RawInput {
    pub device: InputDevice,
    pub byte: u8,
}

/// Single-vCPU single-producer interrupt queue. IRQ1 and IRQ12 cannot nest on
/// the same CPU because the interrupt gates clear IF; the main loop is its only consumer.
pub struct InterruptQueue<const N: usize> {
    slots: [UnsafeCell<MaybeUninit<RawInput>>; N],
    head: AtomicUsize,
    tail: AtomicUsize,
    overflow: AtomicBool,
    dropped: AtomicU32,
    high_water: AtomicUsize,
}

// Safety: the producer is serialized by same-CPU interrupt-gate semantics;
// head/tail acquire-release ordering transfers slot ownership to the consumer.
unsafe impl<const N: usize> Sync for InterruptQueue<N> {}

impl<const N: usize> InterruptQueue<N> {
    pub const fn new() -> Self {
        Self {
            slots: [const { UnsafeCell::new(MaybeUninit::uninit()) }; N],
            head: AtomicUsize::new(0),
            tail: AtomicUsize::new(0),
            overflow: AtomicBool::new(false),
            dropped: AtomicU32::new(0),
            high_water: AtomicUsize::new(0),
        }
    }
    /// Bounded, allocation-free producer operation for an interrupt handler.
    pub fn push_from_irq(&self, value: RawInput) -> bool {
        if N < 2 {
            self.note_overflow();
            return false;
        }
        let tail = self.tail.load(Ordering::Relaxed);
        let next = (tail + 1) % N;
        if next == self.head.load(Ordering::Acquire) {
            self.note_overflow();
            return false;
        }
        // SAFETY: this slot is not published until the release store below and
        // the consumer cannot claim it while tail still has its previous value.
        unsafe { (*self.slots[tail].get()).write(value) };
        self.tail.store(next, Ordering::Release);
        let depth = (next + N - self.head.load(Ordering::Acquire)) % N;
        self.high_water.fetch_max(depth, Ordering::Relaxed);
        true
    }
    pub fn pop(&self) -> Option<RawInput> {
        if N < 2 {
            return None;
        }
        let head = self.head.load(Ordering::Relaxed);
        if head == self.tail.load(Ordering::Acquire) {
            return None;
        }
        // SAFETY: the acquire load observed the producer's release publication;
        // only this consumer advances head and the producer cannot reuse this slot yet.
        let value = unsafe { (*self.slots[head].get()).assume_init_read() };
        self.head.store((head + 1) % N, Ordering::Release);
        Some(value)
    }
    pub fn is_empty(&self) -> bool {
        self.head.load(Ordering::Acquire) == self.tail.load(Ordering::Acquire)
    }
    pub fn take_overflow(&self) -> bool {
        self.overflow.swap(false, Ordering::AcqRel)
    }
    pub fn overflow_pending(&self) -> bool {
        self.overflow.load(Ordering::Acquire)
    }
    /// Caller masks device interrupts while discarding a corrupt sequence.
    pub fn discard_pending(&self) {
        let tail = self.tail.load(Ordering::Acquire);
        self.head.store(tail, Ordering::Release);
    }
    pub fn dropped(&self) -> u32 {
        self.dropped.load(Ordering::Relaxed)
    }
    pub fn high_water(&self) -> usize {
        self.high_water.load(Ordering::Relaxed)
    }
    fn note_overflow(&self) {
        self.overflow.store(true, Ordering::Release);
        self.dropped.fetch_add(1, Ordering::Relaxed);
    }
}
impl<const N: usize> Default for InterruptQueue<N> {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct KeyboardState {
    extended: bool,
    shift_left: bool,
    shift_right: bool,
    control: bool,
    alt: bool,
    caps: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EventBatch {
    pub events: [Option<Event>; 2],
    pub len: usize,
}
impl EventBatch {
    fn empty() -> Self {
        Self {
            events: [None; 2],
            len: 0,
        }
    }
    fn one(event: Event) -> Self {
        Self {
            events: [Some(event), None],
            len: 1,
        }
    }
    fn push(&mut self, event: Event) {
        if self.len < self.events.len() {
            self.events[self.len] = Some(event);
            self.len += 1;
        }
    }
}

/// Temporary QEMU adapter for Set-1 keyboard bytes and three-byte PS/2 mouse packets.
pub struct Ps2Decoder {
    screen: Rect,
    pointer: Point,
    keyboard: KeyboardState,
    mouse_packet: [u8; 3],
    mouse_len: usize,
    left_down: bool,
}
impl Ps2Decoder {
    pub fn new(screen: Rect) -> Self {
        Self {
            screen,
            pointer: Point {
                x: screen
                    .x
                    .saturating_add((screen.width / 2).min(i32::MAX as u32) as i32),
                y: screen
                    .y
                    .saturating_add((screen.height / 2).min(i32::MAX as u32) as i32),
            },
            keyboard: KeyboardState::default(),
            mouse_packet: [0; 3],
            mouse_len: 0,
            left_down: false,
        }
    }
    pub fn pointer(&self) -> Point {
        self.pointer
    }
    pub fn reset(&mut self) -> EventBatch {
        self.keyboard = KeyboardState::default();
        self.mouse_len = 0;
        let mut result = EventBatch::empty();
        if self.left_down {
            self.left_down = false;
            result.push(Event::PointerButton {
                position: self.pointer,
                pressed: false,
            });
        }
        result.push(Event::InputReset);
        result
    }
    pub fn feed(&mut self, raw: RawInput) -> EventBatch {
        match raw.device {
            InputDevice::Keyboard => self.decode_key(raw.byte),
            InputDevice::Mouse => self.decode_mouse(raw.byte),
        }
    }
    fn decode_key(&mut self, byte: u8) -> EventBatch {
        if byte == 0xe0 {
            self.keyboard.extended = true;
            return EventBatch::empty();
        }
        if byte == 0xe1 {
            self.keyboard.extended = false;
            return EventBatch::empty();
        }
        let extended = core::mem::replace(&mut self.keyboard.extended, false);
        let released = byte & 0x80 != 0;
        let scan = byte & 0x7f;
        let key = match (extended, scan) {
            (false, 0x2a) => {
                self.keyboard.shift_left = !released;
                Key::Shift
            }
            (false, 0x36) => {
                self.keyboard.shift_right = !released;
                Key::Shift
            }
            (_, 0x1d) if extended || !extended => {
                self.keyboard.control = !released;
                Key::Control
            }
            (true, 0x38) | (false, 0x38) => {
                self.keyboard.alt = !released;
                Key::Alt
            }
            (false, 0x3a) if !released => {
                self.keyboard.caps = !self.keyboard.caps;
                return EventBatch::empty();
            }
            (false, 0x01) => Key::Escape,
            (false, 0x0e) => Key::Backspace,
            (false, 0x0f) => Key::Tab,
            (false, 0x1c) => Key::Enter,
            (true, 0x48) => Key::Up,
            (true, 0x50) => Key::Down,
            (true, 0x4b) => Key::Left,
            (true, 0x4d) => Key::Right,
            _ => match set1_character(scan) {
                Some((lower, upper, letter)) => {
                    let shifted = self.keyboard.shift_left || self.keyboard.shift_right;
                    let uppercase = if letter {
                        shifted ^ self.keyboard.caps
                    } else {
                        shifted
                    };
                    Key::Character(if uppercase { upper } else { lower })
                }
                None => Key::Unknown(((extended as u16) << 8) | scan as u16),
            },
        };
        EventBatch::one(Event::Key {
            key,
            pressed: !released,
        })
    }
    fn decode_mouse(&mut self, byte: u8) -> EventBatch {
        if self.mouse_len == 0 && byte & 0x08 == 0 {
            return EventBatch::empty();
        }
        self.mouse_packet[self.mouse_len] = byte;
        self.mouse_len += 1;
        if self.mouse_len < 3 {
            return EventBatch::empty();
        }
        self.mouse_len = 0;
        let [flags, dx_byte, dy_byte] = self.mouse_packet;
        let mut result = EventBatch::empty();
        if flags & 0xc0 == 0 {
            let dx = dx_byte as i8 as i64;
            let dy = -(dy_byte as i8 as i64);
            let min_x = self.screen.x as i64;
            let min_y = self.screen.y as i64;
            let max_x = (min_x + self.screen.width.saturating_sub(1) as i64).max(min_x);
            let max_y = (min_y + self.screen.height.saturating_sub(1) as i64).max(min_y);
            let x = (self.pointer.x as i64 + dx).clamp(min_x, max_x) as i32;
            let y = (self.pointer.y as i64 + dy).clamp(min_y, max_y) as i32;
            if x != self.pointer.x || y != self.pointer.y {
                self.pointer = Point { x, y };
                result.push(Event::PointerMove(self.pointer));
            }
        }
        let left = flags & 1 != 0;
        if left != self.left_down {
            self.left_down = left;
            result.push(Event::PointerButton {
                position: self.pointer,
                pressed: left,
            });
        }
        result
    }
}

fn set1_character(scan: u8) -> Option<(char, char, bool)> {
    let letter = match scan {
        0x1e => 'a',
        0x30 => 'b',
        0x2e => 'c',
        0x20 => 'd',
        0x12 => 'e',
        0x21 => 'f',
        0x22 => 'g',
        0x23 => 'h',
        0x17 => 'i',
        0x24 => 'j',
        0x25 => 'k',
        0x26 => 'l',
        0x32 => 'm',
        0x31 => 'n',
        0x18 => 'o',
        0x19 => 'p',
        0x10 => 'q',
        0x13 => 'r',
        0x1f => 's',
        0x14 => 't',
        0x16 => 'u',
        0x2f => 'v',
        0x11 => 'w',
        0x2d => 'x',
        0x15 => 'y',
        0x2c => 'z',
        _ => '\0',
    };
    if letter != '\0' {
        return Some((letter, letter.to_ascii_uppercase(), true));
    }
    let pair = match scan {
        0x02 => ('1', '!'),
        0x03 => ('2', '@'),
        0x04 => ('3', '#'),
        0x05 => ('4', '$'),
        0x06 => ('5', '%'),
        0x07 => ('6', '^'),
        0x08 => ('7', '&'),
        0x09 => ('8', '*'),
        0x0a => ('9', '('),
        0x0b => ('0', ')'),
        0x0c => ('-', '_'),
        0x0d => ('=', '+'),
        0x1a => ('[', '{'),
        0x1b => (']', '}'),
        0x27 => (';', ':'),
        0x28 => ('\'', '"'),
        0x29 => ('`', '~'),
        0x2b => ('\\', '|'),
        0x33 => (',', '<'),
        0x34 => ('.', '>'),
        0x35 => ('/', '?'),
        0x39 => (' ', ' '),
        _ => return None,
    };
    Some((pair.0, pair.1, false))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn set1_shift_keyup_enter_arrows_and_ascii_are_decoded() {
        let mut d = Ps2Decoder::new(Rect::new(0, 0, 640, 480));
        assert_eq!(
            d.feed(RawInput {
                device: InputDevice::Keyboard,
                byte: 0x2a
            })
            .events[0],
            Some(Event::Key {
                key: Key::Shift,
                pressed: true
            })
        );
        assert_eq!(
            d.feed(RawInput {
                device: InputDevice::Keyboard,
                byte: 0x1e
            })
            .events[0],
            Some(Event::Key {
                key: Key::Character('A'),
                pressed: true
            })
        );
        d.feed(RawInput {
            device: InputDevice::Keyboard,
            byte: 0x9e,
        });
        d.feed(RawInput {
            device: InputDevice::Keyboard,
            byte: 0xaa,
        });
        assert_eq!(
            d.feed(RawInput {
                device: InputDevice::Keyboard,
                byte: 0x1e
            })
            .events[0],
            Some(Event::Key {
                key: Key::Character('a'),
                pressed: true
            })
        );
        d.feed(RawInput {
            device: InputDevice::Keyboard,
            byte: 0xe0,
        });
        assert_eq!(
            d.feed(RawInput {
                device: InputDevice::Keyboard,
                byte: 0xc8
            })
            .events[0],
            Some(Event::Key {
                key: Key::Up,
                pressed: false
            })
        );
    }
    #[test]
    fn mouse_sync_sign_extension_bounds_and_button_edges_are_correct() {
        let mut d = Ps2Decoder::new(Rect::new(0, 0, 10, 8));
        assert_eq!(
            d.feed(RawInput {
                device: InputDevice::Mouse,
                byte: 0x01
            })
            .len,
            0
        );
        d.feed(RawInput {
            device: InputDevice::Mouse,
            byte: 0x09,
        });
        d.feed(RawInput {
            device: InputDevice::Mouse,
            byte: 0xfe,
        });
        let events = d.feed(RawInput {
            device: InputDevice::Mouse,
            byte: 0x01,
        });
        assert_eq!(
            events.events[0],
            Some(Event::PointerMove(Point { x: 3, y: 3 }))
        );
        assert_eq!(
            events.events[1],
            Some(Event::PointerButton {
                position: Point { x: 3, y: 3 },
                pressed: true
            })
        );
        d.feed(RawInput {
            device: InputDevice::Mouse,
            byte: 0x08,
        });
        d.feed(RawInput {
            device: InputDevice::Mouse,
            byte: 0,
        });
        let release = d.feed(RawInput {
            device: InputDevice::Mouse,
            byte: 0,
        });
        assert_eq!(
            release.events[0],
            Some(Event::PointerButton {
                position: Point { x: 3, y: 3 },
                pressed: false
            })
        );
    }
    #[test]
    fn queue_overflow_is_counted_and_recoverable() {
        let q = InterruptQueue::<3>::new();
        let a = RawInput {
            device: InputDevice::Keyboard,
            byte: 1,
        };
        assert!(q.push_from_irq(a));
        assert!(q.push_from_irq(a));
        assert!(!q.push_from_irq(a));
        assert!(q.take_overflow());
        assert_eq!(q.dropped(), 1);
        assert_eq!(q.high_water(), 2);
        q.discard_pending();
        assert!(q.is_empty());
        assert!(q.push_from_irq(a));
        assert_eq!(q.pop(), Some(a));
    }
}
