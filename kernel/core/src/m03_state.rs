//! Fixed two-task lifecycle state shared by the kernel and deterministic host tests.

pub const TASKS: usize = 2;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum State {
    New,
    Ready,
    Running,
    Blocked,
    Terminated,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    InvalidTask,
    InvalidTransition,
    DuplicateRunnable,
    QueueFull,
    NoCurrentTask,
    EventOverflow,
    WaiterConflict,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BlockResult {
    Blocked,
    AlreadySignaled,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Schedule {
    pub task: Option<usize>,
    pub switched: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Lifecycle {
    states: [State; TASKS],
    queue: [u8; TASKS],
    queue_len: u8,
    current: Option<u8>,
    waiter: Option<u8>,
    generation: u64,
    pub ticks: u64,
    pub dispatches: [u64; TASKS],
    pub service_ticks: [u64; TASKS],
    pub runnable_wait_ticks: [u64; TASKS],
    pub max_runnable_wait_ticks: [u64; TASKS],
    current_wait_ticks: [u64; TASKS],
    pub preemptions: u64,
    pub voluntary_yields: u64,
    pub blocks: u64,
    pub wakes: u64,
    pub context_switches: u64,
}

impl Lifecycle {
    pub const fn new() -> Self {
        Self {
            states: [State::New; TASKS],
            queue: [0; TASKS],
            queue_len: 0,
            current: None,
            waiter: None,
            generation: 0,
            ticks: 0,
            dispatches: [0; TASKS],
            service_ticks: [0; TASKS],
            runnable_wait_ticks: [0; TASKS],
            max_runnable_wait_ticks: [0; TASKS],
            current_wait_ticks: [0; TASKS],
            preemptions: 0,
            voluntary_yields: 0,
            blocks: 0,
            wakes: 0,
            context_switches: 0,
        }
    }

    pub fn initialize(&mut self) -> Result<(), Error> {
        if self.states != [State::New; TASKS]
            || self.queue_len != 0
            || self.current.is_some()
            || self.waiter.is_some()
        {
            return Err(Error::InvalidTransition);
        }
        for id in 0..TASKS {
            self.states[id] = State::Ready;
            self.enqueue(id)?;
        }
        Ok(())
    }

    pub fn state(&self, id: usize) -> Result<State, Error> {
        self.states.get(id).copied().ok_or(Error::InvalidTask)
    }

    pub fn current(&self) -> Option<usize> {
        self.current.map(usize::from)
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn waiter(&self) -> Option<usize> {
        self.waiter.map(usize::from)
    }

    pub fn ready_count(&self) -> usize {
        self.queue_len as usize
    }

    pub fn dispatch(&mut self) -> Result<Schedule, Error> {
        if self.current.is_some() {
            return Err(Error::InvalidTransition);
        }
        let Some(id) = self.dequeue()? else {
            return Ok(Schedule {
                task: None,
                switched: false,
            });
        };
        if self.states[id as usize] != State::Ready {
            return Err(Error::InvalidTransition);
        }
        self.states[id as usize] = State::Running;
        self.current_wait_ticks[id as usize] = 0;
        let prior = self.current.replace(id);
        self.dispatches[id as usize] += 1;
        if prior != Some(id) {
            self.context_switches += 1;
        }
        Ok(Schedule {
            task: Some(id as usize),
            switched: true,
        })
    }

    pub fn timer_tick(&mut self) -> Result<Schedule, Error> {
        self.ticks = self.ticks.checked_add(1).ok_or(Error::EventOverflow)?;
        for id in 0..TASKS {
            if self.states[id] == State::Ready {
                self.runnable_wait_ticks[id] = self.runnable_wait_ticks[id]
                    .checked_add(1)
                    .ok_or(Error::EventOverflow)?;
                self.current_wait_ticks[id] = self.current_wait_ticks[id]
                    .checked_add(1)
                    .ok_or(Error::EventOverflow)?;
                self.max_runnable_wait_ticks[id] =
                    self.max_runnable_wait_ticks[id].max(self.current_wait_ticks[id]);
            }
        }
        let Some(current) = self.current else {
            return Ok(Schedule {
                task: None,
                switched: false,
            });
        };
        self.service_ticks[current as usize] += 1;
        if self.queue_len == 0 {
            return Ok(Schedule {
                task: Some(current as usize),
                switched: false,
            });
        }
        self.states[current as usize] = State::Ready;
        self.current = None;
        self.enqueue(current as usize)?;
        self.preemptions += 1;
        self.dispatch()
    }

    pub fn yield_current(&mut self) -> Result<Schedule, Error> {
        let current = self.current.take().ok_or(Error::NoCurrentTask)?;
        if self.states[current as usize] != State::Running {
            return Err(Error::InvalidTransition);
        }
        self.states[current as usize] = State::Ready;
        self.enqueue(current as usize)?;
        self.voluntary_yields += 1;
        self.dispatch()
    }

    pub fn block_current(
        &mut self,
        expected_generation: u64,
    ) -> Result<(BlockResult, Schedule), Error> {
        let current = self.current.ok_or(Error::NoCurrentTask)?;
        if self.generation != expected_generation {
            return Ok((
                BlockResult::AlreadySignaled,
                Schedule {
                    task: Some(current as usize),
                    switched: false,
                },
            ));
        }
        if let Some(waiter) = self.waiter {
            if waiter != current {
                return Err(Error::WaiterConflict);
            }
        }
        if self.states[current as usize] != State::Running {
            return Err(Error::InvalidTransition);
        }
        self.states[current as usize] = State::Blocked;
        self.current = None;
        self.waiter = Some(current);
        self.blocks += 1;
        let schedule = self.dispatch()?;
        Ok((BlockResult::Blocked, schedule))
    }

    pub fn signal(&mut self) -> Result<(u64, Option<usize>), Error> {
        self.generation = self.generation.checked_add(1).ok_or(Error::EventOverflow)?;
        let Some(waiter) = self.waiter else {
            return Ok((self.generation, None));
        };
        if self.states[waiter as usize] != State::Blocked {
            return Err(Error::InvalidTransition);
        }
        self.waiter = None;
        self.states[waiter as usize] = State::Ready;
        self.enqueue(waiter as usize)?;
        self.wakes += 1;
        Ok((self.generation, Some(waiter as usize)))
    }

    pub fn terminate_current(&mut self) -> Result<Schedule, Error> {
        let current = self.current.take().ok_or(Error::NoCurrentTask)?;
        self.terminate(current as usize)?;
        self.dispatch()
    }

    pub fn terminate(&mut self, id: usize) -> Result<(), Error> {
        let state = self.states.get(id).copied().ok_or(Error::InvalidTask)?;
        if state == State::Terminated || state == State::New {
            return Err(Error::InvalidTransition);
        }
        if self.current == Some(id as u8) {
            self.current = None;
        }
        self.remove_runnable(id as u8)?;
        if self.waiter == Some(id as u8) {
            self.waiter = None;
        }
        self.states[id] = State::Terminated;
        Ok(())
    }

    pub fn queue_contains(&self, id: usize) -> bool {
        self.queue[..self.queue_len as usize].contains(&(id as u8))
    }

    pub fn validate(&self) -> Result<(), Error> {
        if self.queue_len as usize > TASKS {
            return Err(Error::QueueFull);
        }
        for i in 0..self.queue_len as usize {
            let id = self.queue[i] as usize;
            if id >= TASKS || self.states[id] != State::Ready {
                return Err(Error::InvalidTransition);
            }
            if self.queue[..i].contains(&(id as u8)) {
                return Err(Error::DuplicateRunnable);
            }
        }
        for id in 0..TASKS {
            if (self.states[id] == State::Ready) != self.queue_contains(id) {
                return Err(Error::InvalidTransition);
            }
            if (self.current == Some(id as u8)) != (self.states[id] == State::Running) {
                return Err(Error::InvalidTransition);
            }
            if (self.waiter == Some(id as u8)) != (self.states[id] == State::Blocked) {
                return Err(Error::InvalidTransition);
            }
            if self.states[id] == State::Terminated
                && (self.queue_contains(id)
                    || self.current == Some(id as u8)
                    || self.waiter == Some(id as u8))
            {
                return Err(Error::InvalidTransition);
            }
        }
        Ok(())
    }

    fn enqueue(&mut self, id: usize) -> Result<(), Error> {
        if id >= TASKS {
            return Err(Error::InvalidTask);
        }
        if self.states[id] != State::Ready {
            return Err(Error::InvalidTransition);
        }
        if self.queue_contains(id) {
            return Err(Error::DuplicateRunnable);
        }
        if self.queue_len as usize == TASKS {
            return Err(Error::QueueFull);
        }
        self.queue[self.queue_len as usize] = id as u8;
        self.queue_len += 1;
        Ok(())
    }

    fn dequeue(&mut self) -> Result<Option<u8>, Error> {
        if self.queue_len == 0 {
            return Ok(None);
        }
        let id = self.queue[0];
        for i in 1..self.queue_len as usize {
            self.queue[i - 1] = self.queue[i];
        }
        self.queue_len -= 1;
        Ok(Some(id))
    }

    fn remove_runnable(&mut self, id: u8) -> Result<(), Error> {
        if let Some(position) = self.queue[..self.queue_len as usize]
            .iter()
            .position(|entry| *entry == id)
        {
            for i in position + 1..self.queue_len as usize {
                self.queue[i - 1] = self.queue[i];
            }
            self.queue_len -= 1;
        }
        Ok(())
    }
}
