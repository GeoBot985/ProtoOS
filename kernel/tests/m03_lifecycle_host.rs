#[path = "../core/src/m03_state.rs"]
mod m03_state;

use m03_state::{BlockResult, Error, Lifecycle, State};

fn running_pair() -> Lifecycle {
    let mut state = Lifecycle::new();
    state.initialize().unwrap();
    assert_eq!(state.dispatch().unwrap().task, Some(0));
    state
}

#[test]
fn initializes_two_unique_ready_tasks() {
    let mut state = Lifecycle::new();
    state.initialize().unwrap();
    assert_eq!(state.state(0), Ok(State::Ready));
    assert_eq!(state.state(1), Ok(State::Ready));
    assert_eq!(state.ready_count(), 2);
    assert_eq!(state.validate(), Ok(()));
}

#[test]
fn rejects_reinitialization_and_invalid_identity() {
    let mut state = running_pair();
    assert_eq!(state.initialize(), Err(Error::InvalidTransition));
    assert_eq!(state.state(2), Err(Error::InvalidTask));
    assert_eq!(state.terminate(2), Err(Error::InvalidTask));
}

#[test]
fn timer_preempts_cpu_bound_task_and_rotates_fifo() {
    let mut state = running_pair();
    let next = state.timer_tick().unwrap();
    assert_eq!(next.task, Some(1));
    assert_eq!(state.state(0), Ok(State::Ready));
    assert_eq!(state.state(1), Ok(State::Running));
    assert_eq!(state.preemptions, 1);
    assert_eq!(state.max_runnable_wait_ticks[1], 1);
    assert_eq!(state.validate(), Ok(()));
}

#[test]
fn continuously_runnable_peer_is_served_within_one_tick() {
    let mut state = running_pair();
    for _ in 0..8 {
        let next = state.timer_tick().unwrap();
        assert!(next.switched);
        assert!(state.max_runnable_wait_ticks.iter().all(|wait| *wait <= 1));
        assert_eq!(state.validate(), Ok(()));
    }
    assert_eq!(state.dispatches, [5, 4]);
    assert_eq!(state.service_ticks, [4, 4]);
}

#[test]
fn a_sole_runnable_task_is_not_needlessly_rotated() {
    let mut state = Lifecycle::new();
    state.initialize().unwrap();
    state.terminate(1).unwrap();
    state.dispatch().unwrap();
    assert_eq!(state.current(), Some(0));
    let tick = state.timer_tick().unwrap();
    assert_eq!(tick.task, Some(0));
    assert_eq!(tick.switched, false);
}

#[test]
fn wake_before_block_returns_without_blocking() {
    let mut state = running_pair();
    state.signal().unwrap();
    let (result, schedule) = state.block_current(0).unwrap();
    assert_eq!(result, BlockResult::AlreadySignaled);
    assert_eq!(schedule.task, Some(0));
    assert_eq!(state.state(0), Ok(State::Running));
    assert_eq!(state.waiter(), None);
    assert_eq!(state.blocks, 0);
    assert_eq!(state.generation(), 1);
    assert_eq!(state.validate(), Ok(()));
}

#[test]
fn block_then_signal_wakes_exactly_once() {
    let mut state = running_pair();
    let (result, schedule) = state.block_current(0).unwrap();
    assert_eq!(result, BlockResult::Blocked);
    assert_eq!(schedule.task, Some(1));
    assert_eq!(state.state(0), Ok(State::Blocked));
    assert!(!state.queue_contains(0));
    let (generation, woken) = state.signal().unwrap();
    assert_eq!((generation, woken), (1, Some(0)));
    assert_eq!(state.state(0), Ok(State::Ready));
    assert_eq!(state.ready_count(), 1);
    assert_eq!(state.validate(), Ok(()));
    assert_eq!(state.signal().unwrap(), (2, None));
    assert_eq!(state.wakes, 1);
    assert_eq!(state.validate(), Ok(()));
}

#[test]
fn duplicate_signal_does_not_duplicate_runnable_entry() {
    let mut state = running_pair();
    state.block_current(0).unwrap();
    state.signal().unwrap();
    assert_eq!(state.signal().unwrap(), (2, None));
    assert_eq!(state.ready_count(), 1);
    assert_eq!(state.validate(), Ok(()));
}

#[test]
fn signal_with_runnable_peer_only_advances_generation() {
    let mut state = running_pair();
    assert_eq!(state.signal().unwrap(), (1, None));
    assert_eq!(state.state(1), Ok(State::Ready));
    assert!(state.queue_contains(1));
    assert_eq!(state.validate(), Ok(()));
}

#[test]
fn terminated_waiter_is_detached_and_never_woken() {
    let mut state = running_pair();
    state.block_current(0).unwrap();
    assert_eq!(state.waiter(), Some(0));
    state.terminate(0).unwrap();
    assert_eq!(state.state(0), Ok(State::Terminated));
    assert_eq!(state.waiter(), None);
    assert_eq!(state.signal().unwrap(), (1, None));
    assert_eq!(state.validate(), Ok(()));
}

#[test]
fn termination_removes_ready_task_and_rejects_rescheduling() {
    let mut state = running_pair();
    state.terminate(1).unwrap();
    assert_eq!(state.state(1), Ok(State::Terminated));
    assert!(!state.queue_contains(1));
    let (result, schedule) = state.block_current(0).unwrap();
    assert_eq!(result, BlockResult::Blocked);
    assert_eq!(schedule.task, None);
    assert_eq!(state.dispatch().unwrap().task, None);
    assert_eq!(state.validate(), Ok(()));
}

#[test]
fn yield_and_termination_account_for_dispatches() {
    let mut state = running_pair();
    assert_eq!(state.yield_current().unwrap().task, Some(1));
    assert_eq!(state.yield_current().unwrap().task, Some(0));
    assert_eq!(state.state(0), Ok(State::Running));
    assert_eq!(state.state(1), Ok(State::Ready));
    let next = state.terminate_current().unwrap();
    assert_eq!(next.task, Some(1));
    assert_eq!(state.state(0), Ok(State::Terminated));
    assert_eq!(state.validate(), Ok(()));
}
