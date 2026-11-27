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
}
impl<const N: usize> WindowManager<N> {
    pub const fn new(screen: Rect) -> Self {
        Self {
            windows: [None; N],
            next_z: 1,
            focused: None,
            damage: DamageSet::new(screen),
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
            bounds,
            state: WindowState::Normal,
            visible: true,
            z: self.next_z,
        };
        self.next_z = self.next_z.saturating_add(1);
        self.damage.add(bounds);
        self.windows[slot] = Some(w);
        self.focused = Some(id);
        Ok(())
    }
    pub fn close(&mut self, id: WindowId) -> Result<(), WindowError> {
        let i = self.index(id).ok_or(WindowError::NotFound)?;
        if let Some(w) = self.windows[i].take() {
            self.damage.add(w.bounds)
        }
        if self.focused == Some(id) {
            self.focused = self.top_visible()
        }
        Ok(())
    }
    pub fn focus(&mut self, id: WindowId) -> Result<(), WindowError> {
        let i = self.index(id).ok_or(WindowError::NotFound)?;
        let w = self.windows[i].as_mut().unwrap();
        if !w.visible {
            return Err(WindowError::NotFound);
        }
        let old = self.focused;
        self.focused = Some(id);
        w.z = self.next_z;
        self.next_z = self.next_z.saturating_add(1);
        self.damage.add(w.bounds);
        if let Some(old) = old {
            if let Some(i) = self.index(old) {
                self.damage.add(self.windows[i].unwrap().bounds)
            }
        }
        Ok(())
    }
    pub fn move_to(&mut self, id: WindowId, x: i32, y: i32) -> Result<(), WindowError> {
        let i = self.index(id).ok_or(WindowError::NotFound)?;
        let old = self.windows[i].unwrap();
        let w = self.windows[i].as_mut().unwrap();
        w.bounds.x = x;
        w.bounds.y = y;
        self.damage.add(old.bounds);
        self.damage.add(w.bounds);
        Ok(())
    }
    pub fn resize(&mut self, id: WindowId, width: u32, height: u32) -> Result<(), WindowError> {
        let i = self.index(id).ok_or(WindowError::NotFound)?;
        let old = self.windows[i].unwrap();
        let w = self.windows[i].as_mut().unwrap();
        w.bounds.width = width.max(1);
        w.bounds.height = height.max(1);
        self.damage.add(old.bounds);
        self.damage.add(w.bounds);
        Ok(())
    }
    pub fn set_state(&mut self, id: WindowId, state: WindowState) -> Result<(), WindowError> {
        let i = self.index(id).ok_or(WindowError::NotFound)?;
        let w = self.windows[i].as_mut().unwrap();
        w.state = state;
        w.visible = state != WindowState::Minimized;
        self.damage.add(w.bounds);
        Ok(())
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
        let stored = self
            .items
            .iter()
            .flatten()
            .find(|e| e.key == key)?
            .placement;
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
}
