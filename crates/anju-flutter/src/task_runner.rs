//! Platform-thread task runner bridging Flutter's `FlutterTaskRunnerDescription`
//! onto Smithay's main `calloop` event loop.

use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::BinaryHeap;
use std::ffi::c_void;
use std::mem::size_of;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering as AtomicOrdering};
use std::thread::ThreadId;
use std::time::Duration;

use anju_flutter_sys as sys;
use calloop::channel::{self, Channel, Event as ChannelEvent, Sender};
use calloop::timer::{TimeoutAction, Timer};
use calloop::{LoopHandle, RegistrationToken};
use tracing::{error, trace, warn};

use crate::error::FlutterError;

/// Safe `Send` wrapper around `sys::FlutterTask` ready to be passed into
/// [`crate::FlutterEngine::run_task`].
#[derive(Debug, Clone, Copy)]
pub struct FlutterTask {
    raw: sys::FlutterTask,
}

// SAFETY: Per Flutter's `embedder.h`, a `FlutterTask` is an opaque token posted from any
// engine thread to be executed later on the designated platform thread via `FlutterEngineRunTask`.
unsafe impl Send for FlutterTask {}

impl FlutterTask {
    #[must_use]
    pub(crate) const fn from_sys(raw: sys::FlutterTask) -> Self {
        Self { raw }
    }

    #[must_use]
    pub(crate) const fn into_sys(self) -> sys::FlutterTask {
        self.raw
    }
}

/// A task scheduled to execute at `target_time_nanos` on Flutter's monotonic clock.
#[derive(Debug, Clone, Copy)]
pub struct ScheduledTask {
    pub task: FlutterTask,
    pub target_time_nanos: u64,
    sequence: u64,
}

impl PartialEq for ScheduledTask {
    fn eq(&self, other: &Self) -> bool {
        self.target_time_nanos == other.target_time_nanos && self.sequence == other.sequence
    }
}

impl Eq for ScheduledTask {}

impl PartialOrd for ScheduledTask {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for ScheduledTask {
    fn cmp(&self, other: &Self) -> Ordering {
        // Reverse ordering so `BinaryHeap` behaves as a min-heap ordered by earliest deadline,
        // breaking ties by FIFO arrival sequence.
        other
            .target_time_nanos
            .cmp(&self.target_time_nanos)
            .then_with(|| other.sequence.cmp(&self.sequence))
    }
}

/// Receiver end of Flutter's platform task queue, passed to [`register_task_runner`].
pub struct TaskReceiver {
    channel: Channel<ScheduledTask>,
}

/// Pure priority queue tracking pending delayed Flutter tasks.
#[derive(Debug, Default)]
pub struct TaskQueue {
    pending: BinaryHeap<ScheduledTask>,
}

impl TaskQueue {
    /// Push a newly posted task into the priority queue.
    pub fn push(&mut self, scheduled: ScheduledTask) {
        self.pending.push(scheduled);
    }

    /// Pop all tasks whose `target_time_nanos <= now_nanos` in execution order.
    pub fn drain_due(&mut self, now_nanos: u64) -> Vec<FlutterTask> {
        let mut due = Vec::new();
        while let Some(top) = self.pending.peek() {
            if top.target_time_nanos <= now_nanos {
                if let Some(item) = self.pending.pop() {
                    due.push(item.task);
                }
            } else {
                break;
            }
        }
        due
    }

    /// Return the remaining wait duration until the earliest pending task, if any.
    #[must_use]
    pub fn next_delay(&self, now_nanos: u64) -> Option<Duration> {
        self.pending
            .peek()
            .map(|top| Duration::from_nanos(top.target_time_nanos.saturating_sub(now_nanos)))
    }

    /// Earliest pending deadline in engine clock nanoseconds, if any.
    #[must_use]
    pub fn earliest_deadline_nanos(&self) -> Option<u64> {
        self.pending.peek().map(|top| top.target_time_nanos)
    }

    /// Number of queued tasks waiting to run.
    #[must_use]
    pub fn len(&self) -> usize {
        self.pending.len()
    }

    /// Returns `true` when no tasks are waiting.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.pending.is_empty()
    }
}

/// Shared callback context backing `FlutterTaskRunnerDescription`.
pub(crate) struct PlatformTaskRunner {
    platform_thread_id: ThreadId,
    sender: Sender<ScheduledTask>,
    next_sequence: AtomicU64,
}

impl PlatformTaskRunner {
    /// Create a platform task runner bound to the current thread as the platform thread.
    pub(crate) fn new_on_current_thread() -> (Self, TaskReceiver) {
        let (sender, channel) = channel::channel();
        let runner = Self {
            platform_thread_id: std::thread::current().id(),
            sender,
            next_sequence: AtomicU64::new(0),
        };
        (runner, TaskReceiver { channel })
    }

    /// Build the `FlutterTaskRunnerDescription` pointing at `user_data`.
    ///
    /// # Safety
    /// `user_data` must be a valid `*const PlatformTaskRunner` that remains alive until
    /// `FlutterEngineShutdown` completes.
    pub(crate) unsafe fn to_sys_description(
        user_data: *mut c_void,
    ) -> sys::FlutterTaskRunnerDescription {
        sys::FlutterTaskRunnerDescription {
            struct_size: size_of::<sys::FlutterTaskRunnerDescription>(),
            user_data,
            runs_task_on_current_thread_callback: Some(runs_task_on_current_thread_cb),
            post_task_callback: Some(post_task_cb),
            identifier: 1,
            ..Default::default()
        }
    }

    fn is_current_thread(&self) -> bool {
        std::thread::current().id() == self.platform_thread_id
    }

    fn post_task(&self, task: sys::FlutterTask, target_time_nanos: u64) {
        let sequence = self.next_sequence.fetch_add(1, AtomicOrdering::Relaxed);
        let scheduled = ScheduledTask {
            task: FlutterTask::from_sys(task),
            target_time_nanos,
            sequence,
        };
        if let Err(err) = self.sender.send(scheduled) {
            warn!(
                target_time_nanos,
                error = %err,
                "dropping Flutter platform task because calloop receiver closed"
            );
        }
    }
}

/// Returns `true` iff Flutter is querying from the compositor's main `calloop` thread.
///
/// # Safety
/// `user_data` must point to a live `PlatformTaskRunner`.
unsafe extern "C" fn runs_task_on_current_thread_cb(user_data: *mut c_void) -> bool {
    if user_data.is_null() {
        return false;
    }
    // SAFETY: Guaranteed valid until after `FlutterEngineShutdown`.
    let runner = unsafe { &*user_data.cast::<PlatformTaskRunner>() };
    runner.is_current_thread()
}

/// Enqueues a Flutter platform task into the main `calloop` channel.
///
/// # Safety
/// `user_data` must point to a live `PlatformTaskRunner`.
unsafe extern "C" fn post_task_cb(
    task: sys::FlutterTask,
    target_time_nanos: u64,
    user_data: *mut c_void,
) {
    if user_data.is_null() {
        error!("Flutter post_task_callback called with null user_data");
        return;
    }
    // SAFETY: Guaranteed valid until after `FlutterEngineShutdown`.
    let runner = unsafe { &*user_data.cast::<PlatformTaskRunner>() };
    runner.post_task(task, target_time_nanos);
}

#[derive(Default)]
struct SharedTimerState {
    queue: TaskQueue,
    active_timer: Option<(RegistrationToken, u64)>,
}

/// Read Flutter Engine's monotonic clock in nanoseconds.
#[must_use]
pub fn engine_current_time_nanos() -> u64 {
    // SAFETY: `FlutterEngineGetCurrentTime` is thread-safe and has no preconditions.
    unsafe { sys::FlutterEngineGetCurrentTime() }
}

type TaskCallback<D> = Rc<dyn Fn(&mut D, FlutterTask)>;

/// Register Flutter's platform task runner with a Smithay `calloop` event loop.
///
/// Immediate tasks run right away on the main loop thread; delayed tasks arm an exact
/// `calloop::timer::Timer` without busy-polling.
pub fn register_task_runner<D, F>(
    loop_handle: &LoopHandle<'static, D>,
    receiver: TaskReceiver,
    run_task: F,
) -> Result<(), FlutterError>
where
    D: 'static,
    F: Fn(&mut D, FlutterTask) + 'static,
{
    let state = Rc::new(RefCell::new(SharedTimerState::default()));
    let runner_fn: TaskCallback<D> = Rc::new(run_task);
    let handle_for_channel = loop_handle.clone();
    let state_for_channel = Rc::clone(&state);
    let runner_for_channel = Rc::clone(&runner_fn);

    loop_handle
        .insert_source(receiver.channel, move |event, _, data| {
            let ChannelEvent::Msg(scheduled) = event else {
                trace!("Flutter task channel closed");
                return;
            };

            let due = {
                let mut st = state_for_channel.borrow_mut();
                st.queue.push(scheduled);
                st.queue.drain_due(engine_current_time_nanos())
            };

            // Release the RefCell borrow before running Flutter tasks to allow re-entrant posting.
            for task in due {
                runner_for_channel(data, task);
            }

            arm_timer_if_needed(&handle_for_channel, &state_for_channel, &runner_for_channel);
        })
        .map_err(|err| FlutterError::Calloop(format!("insert task channel failed: {err}")))?;

    Ok(())
}

fn arm_timer_if_needed<D: 'static>(
    loop_handle: &LoopHandle<'static, D>,
    state: &Rc<RefCell<SharedTimerState>>,
    runner_fn: &TaskCallback<D>,
) {
    let now = engine_current_time_nanos();
    let (next_deadline, old_token) = {
        let mut st = state.borrow_mut();
        let Some(earliest) = st.queue.earliest_deadline_nanos() else {
            return;
        };

        if let Some((_, armed_deadline)) = st.active_timer {
            if armed_deadline <= earliest {
                return;
            }
        }

        let old = st.active_timer.take().map(|(tok, _)| tok);
        (earliest, old)
    };

    if let Some(token) = old_token {
        loop_handle.remove(token);
    }

    let delay = Duration::from_nanos(next_deadline.saturating_sub(now));
    let timer = Timer::from_duration(delay);
    let state_for_timer = Rc::clone(state);
    let runner_for_timer = Rc::clone(runner_fn);

    match loop_handle.insert_source(timer, move |_, _, data| {
        let due = {
            let mut st = state_for_timer.borrow_mut();
            st.queue.drain_due(engine_current_time_nanos())
        };

        for task in due {
            runner_for_timer(data, task);
        }

        let mut st = state_for_timer.borrow_mut();
        let now_after = engine_current_time_nanos();
        if let Some(earliest) = st.queue.earliest_deadline_nanos() {
            if let Some((tok, _)) = st.active_timer {
                st.active_timer = Some((tok, earliest));
            }
            TimeoutAction::ToDuration(Duration::from_nanos(earliest.saturating_sub(now_after)))
        } else {
            st.active_timer = None;
            TimeoutAction::Drop
        }
    }) {
        Ok(token) => {
            state.borrow_mut().active_timer = Some((token, next_deadline));
        }
        Err(err) => {
            error!(error = %err, "failed to arm calloop timer for delayed Flutter task");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_task(id: u64) -> FlutterTask {
        FlutterTask::from_sys(sys::FlutterTask {
            runner: std::ptr::null_mut(),
            task: id,
        })
    }

    #[test]
    fn task_queue_drains_in_deadline_then_fifo_order() {
        let mut q = TaskQueue::default();
        q.push(ScheduledTask {
            task: fake_task(3),
            target_time_nanos: 200,
            sequence: 0,
        });
        q.push(ScheduledTask {
            task: fake_task(1),
            target_time_nanos: 100,
            sequence: 1,
        });
        q.push(ScheduledTask {
            task: fake_task(2),
            target_time_nanos: 100,
            sequence: 2,
        });

        let due = q.drain_due(100);
        let ids: Vec<u64> = due.into_iter().map(|t| t.into_sys().task).collect();
        assert_eq!(ids, vec![1, 2]);
        assert_eq!(q.next_delay(120), Some(Duration::from_nanos(80)));

        let remaining = q.drain_due(250);
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].into_sys().task, 3);
        assert!(q.is_empty());
    }
}
