use crate::geometry::{Point, Rect};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Enter,
    Escape,
    Tab,
    Backspace,
    Delete,
    Shift,
    Control,
    Alt,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    Character(char),
    Unknown(u16),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Key {
        key: Key,
        pressed: bool,
    },
    PointerMove(Point),
    PointerButton {
        position: Point,
        pressed: bool,
    },
    /// Secondary-button press, used for bounded shell context menus.
    PointerContext {
        position: Point,
    },
    Resize {
        window: u16,
        bounds: Rect,
    },
    Close {
        window: u16,
    },
    Task(TaskNotice),
    /// The native producer overflowed and the consumer must clear held/captured state.
    InputReset,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskNotice {
    Started(u16),
    Progress {
        task: u16,
        completed: u32,
        total: u32,
    },
    Completed(u16),
    Failed(u16, u16),
    Cancelled(u16),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskState {
    Pending,
    Running,
    Completed,
    Failed(u16),
    Cancelled,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventError {
    QueueFull,
}

/// Fixed event queue for prototypes; producers do not mutate widget state.
pub struct EventQueue<const N: usize> {
    items: [Option<Event>; N],
    head: usize,
    len: usize,
}
impl<const N: usize> EventQueue<N> {
    pub const fn new() -> Self {
        Self {
            items: [None; N],
            head: 0,
            len: 0,
        }
    }
    pub fn push(&mut self, event: Event) -> Result<(), EventError> {
        if self.len == N {
            return Err(EventError::QueueFull);
        }
        let tail = (self.head + self.len) % N;
        self.items[tail] = Some(event);
        self.len += 1;
        Ok(())
    }
    pub fn pop(&mut self) -> Option<Event> {
        if self.len == 0 {
            return None;
        }
        let e = self.items[self.head].take();
        self.head = (self.head + 1) % N;
        self.len -= 1;
        e
    }
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}
impl<const N: usize> Default for EventQueue<N> {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskError {
    Duplicate,
    Unknown,
    AlreadyTerminal,
    Full,
}
#[derive(Clone, Copy)]
struct Tracked {
    id: u16,
    state: TaskState,
}
/// UI-side tracking only; workers report events and do not mutate widgets.
pub struct TaskTracker<const N: usize> {
    tasks: [Option<Tracked>; N],
}
impl<const N: usize> TaskTracker<N> {
    pub const fn new() -> Self {
        Self { tasks: [None; N] }
    }
    pub fn start(&mut self, id: u16) -> Result<TaskNotice, TaskError> {
        if self.tasks.iter().flatten().any(|t| t.id == id) {
            return Err(TaskError::Duplicate);
        }
        let i = self
            .tasks
            .iter()
            .position(Option::is_none)
            .ok_or(TaskError::Full)?;
        self.tasks[i] = Some(Tracked {
            id,
            state: TaskState::Running,
        });
        Ok(TaskNotice::Started(id))
    }
    pub fn progress(&self, id: u16, completed: u32, total: u32) -> Result<TaskNotice, TaskError> {
        let task = self.find(id)?;
        if task.state != TaskState::Running {
            return Err(TaskError::AlreadyTerminal);
        }
        Ok(TaskNotice::Progress {
            task: id,
            completed: completed.min(total),
            total,
        })
    }
    pub fn finish(&mut self, id: u16, result: Result<(), u16>) -> Result<TaskNotice, TaskError> {
        let i = self.index(id).ok_or(TaskError::Unknown)?;
        let task = self.tasks[i].unwrap();
        if task.state != TaskState::Running {
            return Err(TaskError::AlreadyTerminal);
        }
        let notice = match result {
            Ok(()) => {
                self.tasks[i] = Some(Tracked {
                    id,
                    state: TaskState::Completed,
                });
                TaskNotice::Completed(id)
            }
            Err(code) => {
                self.tasks[i] = Some(Tracked {
                    id,
                    state: TaskState::Failed(code),
                });
                TaskNotice::Failed(id, code)
            }
        };
        Ok(notice)
    }
    pub fn cancel(&mut self, id: u16) -> Result<TaskNotice, TaskError> {
        let i = self.index(id).ok_or(TaskError::Unknown)?;
        if self.tasks[i].unwrap().state != TaskState::Running {
            return Err(TaskError::AlreadyTerminal);
        }
        self.tasks[i] = Some(Tracked {
            id,
            state: TaskState::Cancelled,
        });
        Ok(TaskNotice::Cancelled(id))
    }
    pub fn state(&self, id: u16) -> Result<TaskState, TaskError> {
        Ok(self.find(id)?.state)
    }
    fn index(&self, id: u16) -> Option<usize> {
        self.tasks
            .iter()
            .position(|t| t.is_some_and(|t| t.id == id))
    }
    fn find(&self, id: u16) -> Result<Tracked, TaskError> {
        self.index(id)
            .map(|i| self.tasks[i].unwrap())
            .ok_or(TaskError::Unknown)
    }
}
impl<const N: usize> Default for TaskTracker<N> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_fifo_events_and_task_terminal_states() {
        let mut q = EventQueue::<2>::new();
        let e = Event::Key {
            key: Key::Enter,
            pressed: true,
        };
        q.push(e).unwrap();
        q.push(Event::Close { window: 1 }).unwrap();
        assert_eq!(q.push(e), Err(EventError::QueueFull));
        assert_eq!(q.pop(), Some(e));
        assert!(matches!(q.pop(), Some(Event::Close { window: 1 })));
        assert!(q.is_empty());
    }
    #[test]
    fn worker_task_completes_once_and_cancellation_is_terminal() {
        let mut tasks = TaskTracker::<2>::new();
        assert_eq!(tasks.start(7), Ok(TaskNotice::Started(7)));
        assert_eq!(
            tasks.progress(7, 20, 10),
            Ok(TaskNotice::Progress {
                task: 7,
                completed: 10,
                total: 10
            })
        );
        assert_eq!(tasks.finish(7, Err(9)), Ok(TaskNotice::Failed(7, 9)));
        assert_eq!(tasks.finish(7, Ok(())), Err(TaskError::AlreadyTerminal));
        assert_eq!(tasks.state(7), Ok(TaskState::Failed(9)));
        assert_eq!(tasks.start(8), Ok(TaskNotice::Started(8)));
        assert_eq!(tasks.cancel(8), Ok(TaskNotice::Cancelled(8)));
        assert_eq!(tasks.progress(8, 0, 0), Err(TaskError::AlreadyTerminal));
    }
}
