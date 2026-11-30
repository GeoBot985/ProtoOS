use crate::geometry::Rect;

/// Bounded invalidation list. Overflow falls back to one full-screen repaint.
pub struct DamageSet<const N: usize> {
    screen: Rect,
    rects: [Rect; N],
    len: usize,
    full: bool,
}

impl<const N: usize> DamageSet<N> {
    pub const fn new(screen: Rect) -> Self {
        Self {
            screen,
            rects: [Rect::new(0, 0, 0, 0); N],
            len: 0,
            full: false,
        }
    }
    pub fn add(&mut self, rect: Rect) {
        let Some(rect) = rect.intersection(self.screen) else {
            return;
        };
        if self.full {
            return;
        }
        if self.len == N {
            self.full = true;
            self.len = 0;
            return;
        }
        self.rects[self.len] = rect;
        self.len += 1;
    }
    pub fn full_screen(&mut self) {
        self.full = true;
        self.len = 0;
    }
    pub fn is_empty(&self) -> bool {
        !self.full && self.len == 0
    }
    pub fn is_full(&self) -> bool {
        self.full
    }
    pub fn regions(&self) -> &[Rect] {
        if self.full {
            core::slice::from_ref(&self.screen)
        } else {
            &self.rects[..self.len]
        }
    }
    pub fn clear(&mut self) {
        self.full = false;
        self.len = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clips_damage_and_falls_back_when_capacity_exhausted() {
        let screen = Rect::new(0, 0, 20, 20);
        let mut d = DamageSet::<2>::new(screen);
        d.add(Rect::new(-5, 1, 10, 4));
        assert_eq!(d.regions()[0], Rect::new(0, 1, 5, 4));
        d.add(Rect::new(4, 4, 1, 1));
        d.add(Rect::new(8, 8, 1, 1));
        assert!(d.is_full());
        assert_eq!(d.regions(), &[screen]);
        d.clear();
        assert!(d.is_empty());
    }
}
