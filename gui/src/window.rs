use crate::{
    damage::DamageSet,
    geometry::{Point, Rect},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WindowId(pub u16);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowState {
    Normal,
    Maximized,
    Minimized,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window {
    pub id: WindowId,
    pub title: &'static str,
    pub bounds: Rect,
    pub state: WindowState,
    pub visible: bool,
    pub z: u32,
    pub(crate) restore_bounds: Rect,
    pub(crate) state_before_minimize: WindowState,
}
impl Window {
    pub(crate) const EMPTY: Self = Self {
        id: WindowId(0),
        title: "",
        bounds: Rect::new(0, 0, 0, 0),
        state: WindowState::Minimized,
        visible: false,
        z: 0,
        restore_bounds: Rect::new(0, 0, 0, 0),
        state_before_minimize: WindowState::Normal,
    };
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowError {
    Full,
    Duplicate,
    NotFound,
}
pub struct WindowManager<const N: usize> {
    windows: [Option<Window>; N],
    next_z: u32,
    focused: Option<WindowId>,
    damage: DamageSet<16>,
    screen: Rect,
}
impl<const N: usize> WindowManager<N> {
    pub const fn new(screen: Rect) -> Self {
        Self {
            windows: [None; N],
            next_z: 1,
            focused: None,
            damage: DamageSet::new(screen),
            screen,
        }
    }
    pub fn open(
        &mut self,
        id: WindowId,
        title: &'static str,
        bounds: Rect,
    ) -> Result<(), WindowError> {
        if self.find(id).is_some() {
            return Err(WindowError::Duplicate);
        }
        let Some(slot) = self.windows.iter().position(Option::is_none) else {
            return Err(WindowError::Full);
        };
        let w = Window {
            id,
            title,
            bounds: self.clamp_bounds(bounds, 120, 80),
            state: WindowState::Normal,
            visible: true,
            z: self.allocate_z(),
            restore_bounds: self.clamp_bounds(bounds, 120, 80),
            state_before_minimize: WindowState::Normal,
        };
        self.damage.add(w.bounds);
        if let Some(old) = self.focused.and_then(|id| self.find(id)) {
            self.damage.add(old.bounds);
        }
        self.windows[slot] = Some(w);
        self.focused = Some(id);
        Ok(())
    }
    pub fn close(&mut self, id: WindowId) -> Result<(), WindowError> {
        let i = self.index(id).ok_or(WindowError::NotFound)?;
        let was_focused = self.focused == Some(id);
        if let Some(w) = self.windows[i].take() {
            self.damage.add(w.bounds)
        }
        if was_focused {
            self.focused = self.top_visible();
            if let Some(bounds) = self
                .focused
                .and_then(|next| self.find(next).map(|w| w.bounds))
            {
                self.damage.add(bounds);
            }
        }
        Ok(())
    }
    pub fn focus(&mut self, id: WindowId) -> Result<(), WindowError> {
        let i = self.index(id).ok_or(WindowError::NotFound)?;
        let window = self.windows[i].unwrap();
        if !window.visible {
            return Err(WindowError::NotFound);
        }
        let old = self.focused;
        let old_bounds = old
            .filter(|old_id| *old_id != id)
            .and_then(|old_id| self.find(old_id).map(|window| window.bounds));
        self.focused = Some(id);
        let z = self.allocate_z();
        self.windows[i].as_mut().unwrap().z = z;
        self.damage.add(window.bounds);
        if let Some(bounds) = old_bounds {
            self.damage.add(bounds);
        }
        Ok(())
    }
    pub fn move_to(&mut self, id: WindowId, x: i32, y: i32) -> Result<(), WindowError> {
        let i = self.index(id).ok_or(WindowError::NotFound)?;
        let old = self.windows[i].unwrap();
        let moved = self.clamp_bounds(
            Rect::new(x, y, old.bounds.width, old.bounds.height),
            120,
            80,
        );
        let w = self.windows[i].as_mut().unwrap();
        w.bounds.x = moved.x;
        w.bounds.y = moved.y;
        w.restore_bounds.x = moved.x;
        w.restore_bounds.y = moved.y;
        self.damage.add(old.bounds);
        self.damage.add(w.bounds);
        Ok(())
    }
    pub fn resize(&mut self, id: WindowId, width: u32, height: u32) -> Result<(), WindowError> {
        let i = self.index(id).ok_or(WindowError::NotFound)?;
        let old = self.windows[i].unwrap();
        let resized = self.clamp_bounds(
            Rect::new(old.bounds.x, old.bounds.y, width, height),
            160,
            96,
        );
        let w = self.windows[i].as_mut().unwrap();
        w.bounds = resized;
        w.restore_bounds.width = resized.width;
        w.restore_bounds.height = resized.height;
        self.damage.add(old.bounds);
        self.damage.add(w.bounds);
        Ok(())
    }
    pub fn set_state(&mut self, id: WindowId, state: WindowState) -> Result<(), WindowError> {
        let i = self.index(id).ok_or(WindowError::NotFound)?;
        let old = self.windows[i].unwrap();
        let (current, visible) = {
            let w = self.windows[i].as_mut().unwrap();
            let target = if state == WindowState::Normal && old.state == WindowState::Minimized {
                old.state_before_minimize
            } else {
                state
            };
            if state == WindowState::Minimized && old.state != WindowState::Minimized {
                w.state_before_minimize = if old.state == WindowState::Maximized {
                    WindowState::Maximized
                } else {
                    WindowState::Normal
                };
            }
            match (old.state, target) {
                (WindowState::Normal, WindowState::Maximized) => {
                    w.restore_bounds = old.bounds;
                    w.bounds = self.screen;
                }
                (WindowState::Minimized, WindowState::Maximized) => w.bounds = self.screen,
                (WindowState::Maximized, WindowState::Normal) => w.bounds = old.restore_bounds,
                _ => {}
            }
            w.state = target;
            w.visible = target != WindowState::Minimized;
            (w.bounds, w.visible)
        };
        self.damage.add(old.bounds);
        self.damage.add(current);
        if !visible && self.focused == Some(id) {
            self.focused = self.top_visible();
            if let Some(next) = self.focused.and_then(|next| self.index(next)) {
                self.damage.add(self.windows[next].unwrap().bounds);
            }
        }
        if visible {
            self.focus(id)?;
        }
        Ok(())
    }
    pub fn get(&self, id: WindowId) -> Option<Window> {
        self.find(id)
    }
    pub fn minimize(&mut self, id: WindowId) -> Result<(), WindowError> {
        self.set_state(id, WindowState::Minimized)
    }
    pub fn maximize(&mut self, id: WindowId) -> Result<(), WindowError> {
        self.set_state(id, WindowState::Maximized)
    }
    pub fn restore(&mut self, id: WindowId) -> Result<(), WindowError> {
        self.set_state(id, WindowState::Normal)
    }
    pub fn hit_test(&self, p: Point) -> Option<WindowId> {
        let mut best: Option<Window> = None;
        for w in self.windows.iter().flatten().copied() {
            if w.visible && w.bounds.contains(p) && best.is_none_or(|b| w.z > b.z) {
                best = Some(w)
            }
        }
        best.map(|w| w.id)
    }
    pub fn focused(&self) -> Option<WindowId> {
        self.focused
    }
    pub fn windows(&self) -> impl Iterator<Item = Window> + '_ {
        self.windows.iter().flatten().copied()
    }
    pub fn screen(&self) -> Rect {
        self.screen
    }
    pub fn ordered_visible(&self, output: &mut [Window]) -> usize {
        let mut len = 0;
        for window in self.windows.iter().flatten().copied().filter(|w| w.visible) {
            if len == output.len() {
                break;
            }
            let mut at = len;
            while at > 0 && output[at - 1].z > window.z {
                output[at] = output[at - 1];
                at -= 1;
            }
            output[at] = window;
            len += 1;
        }
        len
    }
    pub fn take_damage(&mut self) -> &mut DamageSet<16> {
        &mut self.damage
    }
    fn index(&self, id: WindowId) -> Option<usize> {
        self.windows
            .iter()
            .position(|w| w.is_some_and(|w| w.id == id))
    }
    fn find(&self, id: WindowId) -> Option<Window> {
        self.windows.iter().flatten().find(|w| w.id == id).copied()
    }
    fn top_visible(&self) -> Option<WindowId> {
        self.windows
            .iter()
            .flatten()
            .filter(|w| w.visible)
            .max_by_key(|w| w.z)
            .map(|w| w.id)
    }
    fn allocate_z(&mut self) -> u32 {
        if self.next_z == u32::MAX {
            self.renumber_z();
        }
        let z = self.next_z;
        self.next_z += 1;
        z
    }
    fn renumber_z(&mut self) {
        let mut order = [usize::MAX; N];
        let mut len = 0;
        for index in 0..N {
            let Some(window) = self.windows[index] else {
                continue;
            };
            let mut at = len;
            while at > 0 {
                let before = self.windows[order[at - 1]].unwrap();
                if before.z <= window.z {
                    break;
                }
                order[at] = order[at - 1];
                at -= 1;
            }
            order[at] = index;
            len += 1;
        }
        for (rank, index) in order[..len].iter().copied().enumerate() {
            self.windows[index].as_mut().unwrap().z = (rank as u32).saturating_add(1);
        }
        self.next_z = (len as u32).saturating_add(1);
    }
    fn clamp_bounds(&self, mut bounds: Rect, min_width: u32, min_height: u32) -> Rect {
        bounds.width = bounds
            .width
            .max(min_width)
            .min(self.screen.width.max(min_width));
        bounds.height = bounds
            .height
            .max(min_height)
            .min(self.screen.height.max(min_height));
        let visible = 24i64.min(bounds.width as i64);
        let screen_left = self.screen.x as i64;
        let screen_top = self.screen.y as i64;
        let left = screen_left + visible - bounds.width as i64;
        let right = screen_left + self.screen.width as i64 - visible;
        let top = screen_top;
        let bottom = (screen_top + self.screen.height as i64 - 24).max(top);
        bounds.x = (bounds.x as i64).clamp(left.min(right), left.max(right)) as i32;
        bounds.y = (bounds.y as i64).clamp(top, bottom) as i32;
        bounds
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindowKey {
    pub application: &'static str,
    pub role: &'static str,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DisplayBounds {
    pub id: u32,
    pub bounds: Rect,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindowPlacement {
    pub bounds: Rect,
    pub state: WindowState,
    pub display_id: u32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GeometryPolicy {
    RememberPositionAndSize,
    RememberSizeOnly,
    Disabled,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GeometryError {
    Full,
}
#[derive(Clone, Copy)]
struct StoredGeometry {
    key: WindowKey,
    placement: WindowPlacement,
}

/// In-memory prototype for window-manager-owned geometry persistence.
pub struct GeometryStore<const N: usize> {
    items: [Option<StoredGeometry>; N],
}
impl<const N: usize> GeometryStore<N> {
    pub const fn new() -> Self {
        Self { items: [None; N] }
    }
    pub fn save(
        &mut self,
        key: WindowKey,
        placement: WindowPlacement,
        policy: GeometryPolicy,
    ) -> Result<(), GeometryError> {
        if policy == GeometryPolicy::Disabled {
            return Ok(());
        }
        let placement = WindowPlacement {
            bounds: placement.bounds,
            state: if placement.state == WindowState::Minimized {
                WindowState::Normal
            } else {
                placement.state
            },
            display_id: placement.display_id,
        };
        let index = self
            .items
            .iter()
            .position(|e| e.is_some_and(|e| e.key == key))
            .or_else(|| self.items.iter().position(Option::is_none))
            .ok_or(GeometryError::Full)?;
        self.items[index] = Some(StoredGeometry { key, placement });
        Ok(())
    }
    pub fn restore(
        &self,
        key: WindowKey,
        default: WindowPlacement,
        display: DisplayBounds,
        policy: GeometryPolicy,
        title_height: u32,
    ) -> Option<WindowPlacement> {
        if policy == GeometryPolicy::Disabled {
            return Some(correct(default, display, title_height));
        }
        let Some(stored) = self
            .items
            .iter()
            .flatten()
            .find(|e| e.key == key)
            .map(|item| item.placement)
        else {
            return Some(correct(default, display, title_height));
        };
        let mut result = correct(stored, display, title_height);
        if policy == GeometryPolicy::RememberSizeOnly {
            result.bounds.x = default.bounds.x;
            result.bounds.y = default.bounds.y;
            result = correct(result, display, title_height)
        }
        Some(result)
    }
}
impl<const N: usize> Default for GeometryStore<N> {
    fn default() -> Self {
        Self::new()
    }
}
fn correct(mut p: WindowPlacement, display: DisplayBounds, title_height: u32) -> WindowPlacement {
    let d = display.bounds;
    let w = p.bounds.width.min(d.width).max(1);
    let h = p.bounds.height.min(d.height).max(1);
    let visible = 24i64.min(w as i64);
    let left = d.x as i64 + visible - w as i64;
    let right = d.x as i64 + d.width as i64 - visible;
    let top = d.y as i64;
    let bottom = (d.y as i64 + d.height as i64 - title_height.min(h) as i64).max(top);
    p.bounds.width = w;
    p.bounds.height = h;
    p.bounds.x = (p.bounds.x as i64).clamp(left.min(right), left.max(right)) as i32;
    p.bounds.y = (p.bounds.y as i64).clamp(top, bottom) as i32;
    p.display_id = display.id;
    if p.state == WindowState::Minimized {
        p.state = WindowState::Normal
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn geometry_save_restore_handles_missing_display_and_size_changes() {
        let key = WindowKey {
            application: "org.protoos.editor",
            role: "main",
        };
        let mut store = GeometryStore::<2>::new();
        store
            .save(
                key,
                WindowPlacement {
                    bounds: Rect::new(900, 700, 500, 400),
                    state: WindowState::Maximized,
                    display_id: 1,
                },
                GeometryPolicy::RememberPositionAndSize,
            )
            .unwrap();
        let restored = store
            .restore(
                key,
                WindowPlacement {
                    bounds: Rect::new(10, 10, 200, 120),
                    state: WindowState::Normal,
                    display_id: 2,
                },
                DisplayBounds {
                    id: 2,
                    bounds: Rect::new(0, 0, 640, 480),
                },
                GeometryPolicy::RememberPositionAndSize,
                32,
            )
            .unwrap();
        assert_eq!(restored.bounds, Rect::new(616, 448, 500, 400));
        assert_eq!(restored.state, WindowState::Maximized);
        let min_key = WindowKey {
            application: "org.protoos.min",
            role: "main",
        };
        store
            .save(
                min_key,
                WindowPlacement {
                    bounds: Rect::new(5, 5, 100, 80),
                    state: WindowState::Minimized,
                    display_id: 2,
                },
                GeometryPolicy::RememberPositionAndSize,
            )
            .unwrap();
        assert_eq!(
            store
                .restore(
                    min_key,
                    restored,
                    DisplayBounds {
                        id: 2,
                        bounds: Rect::new(0, 0, 640, 480)
                    },
                    GeometryPolicy::RememberPositionAndSize,
                    24
                )
                .unwrap()
                .state,
            WindowState::Normal
        );
    }
    #[test]
    fn size_only_and_disabled_policies() {
        let key = WindowKey {
            application: "a",
            role: "b",
        };
        let mut store = GeometryStore::<1>::new();
        let saved = WindowPlacement {
            bounds: Rect::new(300, 250, 200, 100),
            state: WindowState::Normal,
            display_id: 1,
        };
        store
            .save(key, saved, GeometryPolicy::RememberSizeOnly)
            .unwrap();
        let default = WindowPlacement {
            bounds: Rect::new(20, 30, 10, 10),
            state: WindowState::Normal,
            display_id: 2,
        };
        let out = store
            .restore(
                key,
                default,
                DisplayBounds {
                    id: 2,
                    bounds: Rect::new(0, 0, 640, 480),
                },
                GeometryPolicy::RememberSizeOnly,
                24,
            )
            .unwrap();
        assert_eq!(
            (
                out.bounds.x,
                out.bounds.y,
                out.bounds.width,
                out.bounds.height
            ),
            (20, 30, 200, 100)
        );
        assert_eq!(
            store.restore(
                key,
                default,
                DisplayBounds {
                    id: 2,
                    bounds: Rect::new(0, 0, 640, 480)
                },
                GeometryPolicy::Disabled,
                24
            ),
            Some(default)
        );
    }
    #[test]
    fn focus_stack_hit_testing_visibility_and_damage() {
        let mut m = WindowManager::<2>::new(Rect::new(0, 0, 100, 100));
        m.open(WindowId(1), "one", Rect::new(5, 5, 40, 40)).unwrap();
        m.open(WindowId(2), "two", Rect::new(10, 10, 40, 40))
            .unwrap();
        assert_eq!(m.hit_test(Point { x: 20, y: 20 }), Some(WindowId(2)));
        m.focus(WindowId(1)).unwrap();
        assert_eq!(m.hit_test(Point { x: 20, y: 20 }), Some(WindowId(1)));
        assert_eq!(m.focused(), Some(WindowId(1)));
        m.set_state(WindowId(1), WindowState::Minimized).unwrap();
        assert_ne!(m.hit_test(Point { x: 20, y: 20 }), Some(WindowId(1)));
        assert!(!m.take_damage().is_empty());
        m.close(WindowId(1)).unwrap();
        assert_eq!(m.focused(), Some(WindowId(2)));
    }

    #[test]
    fn closing_focused_damages_closed_and_promoted_windows_without_full_repaint() {
        let screen = Rect::new(0, 0, 800, 600);
        let mut wm = WindowManager::<4>::new(screen);
        let first = Rect::new(30, 40, 220, 160);
        let second = Rect::new(300, 40, 220, 160);
        let third = Rect::new(570, 40, 220, 160);
        wm.open(WindowId(1), "First", first).unwrap();
        wm.open(WindowId(2), "Second", second).unwrap();
        wm.open(WindowId(3), "Third", third).unwrap();
        wm.take_damage().clear();

        wm.close(WindowId(3)).unwrap();

        assert_eq!(wm.focused(), Some(WindowId(2)));
        assert_eq!(wm.take_damage().regions(), &[third, second]);
        assert!(!wm.take_damage().is_full());
    }

    #[test]
    fn closing_unfocused_damages_only_closed_window_and_preserves_focus() {
        let screen = Rect::new(0, 0, 800, 600);
        let mut wm = WindowManager::<2>::new(screen);
        let first = Rect::new(30, 40, 220, 160);
        let second = Rect::new(300, 40, 220, 160);
        wm.open(WindowId(1), "First", first).unwrap();
        wm.open(WindowId(2), "Second", second).unwrap();
        wm.take_damage().clear();

        wm.close(WindowId(1)).unwrap();

        assert_eq!(wm.focused(), Some(WindowId(2)));
        assert_eq!(wm.take_damage().regions(), &[first]);
        assert!(!wm.take_damage().is_full());
    }

    #[test]
    fn repeated_focus_close_minimize_restore_keeps_lifecycle_consistent() {
        let mut wm = WindowManager::<3>::new(Rect::new(0, 0, 800, 600));
        for raw in 1..=3 {
            wm.open(
                WindowId(raw),
                "Window",
                Rect::new(raw as i32 * 30, 50, 220, 160),
            )
            .unwrap();
        }
        wm.focus(WindowId(1)).unwrap();
        wm.close(WindowId(2)).unwrap();
        assert_eq!(wm.focused(), Some(WindowId(1)));
        wm.minimize(WindowId(1)).unwrap();
        assert_eq!(wm.focused(), Some(WindowId(3)));
        wm.restore(WindowId(1)).unwrap();
        assert_eq!(wm.focused(), Some(WindowId(1)));
        wm.close(WindowId(1)).unwrap();
        assert_eq!(wm.focused(), Some(WindowId(3)));
        assert_eq!(wm.windows().count(), 1);
        assert_eq!(wm.get(WindowId(2)), None);
        assert_eq!(wm.get(WindowId(3)).unwrap().visible, true);
    }
    #[test]
    fn default_geometry_and_window_state_transitions_stay_bounded() {
        let screen = Rect::new(0, 0, 640, 480);
        let store = GeometryStore::<2>::new();
        let key = WindowKey {
            application: "demo",
            role: "main",
        };
        let default = WindowPlacement {
            bounds: Rect::new(i32::MAX, i32::MAX, 900, 700),
            state: WindowState::Minimized,
            display_id: 1,
        };
        let restored = store
            .restore(
                key,
                default,
                DisplayBounds {
                    id: 2,
                    bounds: screen,
                },
                GeometryPolicy::RememberPositionAndSize,
                30,
            )
            .unwrap();
        assert_eq!(restored.bounds, Rect::new(616, 450, 640, 480));
        assert_eq!(restored.state, WindowState::Normal);
        assert_eq!(restored.display_id, 2);

        let mut wm = WindowManager::<2>::new(screen);
        wm.open(WindowId(1), "One", Rect::new(40, 50, 300, 200))
            .unwrap();
        wm.open(WindowId(2), "Two", Rect::new(80, 90, 250, 180))
            .unwrap();
        wm.maximize(WindowId(1)).unwrap();
        assert_eq!(wm.get(WindowId(1)).unwrap().bounds, screen);
        wm.minimize(WindowId(1)).unwrap();
        assert_eq!(wm.focused(), Some(WindowId(2)));
        wm.restore(WindowId(1)).unwrap();
        assert_eq!(wm.get(WindowId(1)).unwrap().state, WindowState::Maximized);
        wm.restore(WindowId(1)).unwrap();
        assert_eq!(
            wm.get(WindowId(1)).unwrap().bounds,
            Rect::new(40, 50, 300, 200)
        );
        wm.move_to(WindowId(1), i32::MIN, i32::MAX).unwrap();
        let moved = wm.get(WindowId(1)).unwrap().bounds;
        assert_eq!(moved.x, -276);
        assert_eq!(moved.y, 456);
        wm.resize(WindowId(1), 1, 1).unwrap();
        let resized = wm.get(WindowId(1)).unwrap().bounds;
        assert!(resized.width >= 160 && resized.height >= 96);
        assert!(wm.take_damage().is_full());
    }

    #[test]
    fn z_order_compacts_before_saturation_and_twenty_windows_keep_lifecycle_consistent() {
        let mut wm = WindowManager::<24>::new(Rect::new(0, 0, 800, 600));
        for raw in 1..=20 {
            let id = WindowId(raw);
            wm.open(id, "Managed window", Rect::new(80, 70, 360, 260))
                .unwrap();
            assert_eq!(wm.focused(), Some(id));
            assert_eq!(wm.hit_test(Point { x: 100, y: 100 }), Some(id));
        }
        wm.next_z = u32::MAX;
        wm.focus(WindowId(3)).unwrap();
        assert_eq!(wm.hit_test(Point { x: 100, y: 100 }), Some(WindowId(3)));
        assert_eq!(wm.focused(), Some(WindowId(3)));
        let mut z: [u32; 20] = core::array::from_fn(|_| 0);
        for (index, window) in wm.windows().enumerate() {
            z[index] = window.z;
        }
        z.sort_unstable();
        assert!(z.windows(2).all(|pair| pair[0] < pair[1]));

        wm.move_to(WindowId(3), 120, 110).unwrap();
        wm.resize(WindowId(3), 240, 180).unwrap();
        wm.minimize(WindowId(3)).unwrap();
        assert_eq!(wm.focused(), Some(WindowId(20)));
        assert_ne!(wm.hit_test(Point { x: 130, y: 120 }), Some(WindowId(3)));
        wm.restore(WindowId(3)).unwrap();
        assert_eq!(wm.focused(), Some(WindowId(3)));
        assert_eq!(
            wm.get(WindowId(3)).unwrap().bounds,
            Rect::new(120, 110, 240, 180)
        );
        wm.maximize(WindowId(3)).unwrap();
        wm.restore(WindowId(3)).unwrap();
        assert_eq!(
            wm.get(WindowId(3)).unwrap().bounds,
            Rect::new(120, 110, 240, 180)
        );
        wm.close(WindowId(3)).unwrap();
        assert_eq!(wm.focused(), Some(WindowId(20)));
        wm.open(WindowId(3), "Reopened", Rect::new(30, 40, 280, 200))
            .unwrap();
        assert_eq!(wm.focused(), Some(WindowId(3)));
        for raw in 1..=20 {
            wm.close(WindowId(raw)).unwrap();
        }
        assert_eq!(wm.windows().count(), 0);
        assert_eq!(wm.focused(), None);
    }
}
