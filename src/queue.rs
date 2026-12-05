//! The tasks a person lines up for a session while a run works in it: each
//! starts when the run before it is done, in the order they were queued.
//! A run that did not finish its task, failed or cancelled, holds what
//! waits, since what follows was written for the work it would have left;
//! the person starts the next, or takes the tasks away. The window keeps
//! them for as long as it is open, and rumbo knows nothing of them until
//! each starts.

use std::collections::VecDeque;

use crate::protocol;

/// What waits for a session, the next first.
#[derive(Debug)]
pub struct Queue<T> {
    waiting: VecDeque<T>,
    /// Whether a run that did not finish holds what waits.
    held: bool,
}

impl<T> Default for Queue<T> {
    fn default() -> Self {
        Queue {
            waiting: VecDeque::new(),
            held: false,
        }
    }
}

impl<T> Queue<T> {
    pub fn is_empty(&self) -> bool {
        self.waiting.is_empty()
    }

    pub fn len(&self) -> usize {
        self.waiting.len()
    }

    /// Whether what waits is held until the person starts it.
    pub fn is_held(&self) -> bool {
        self.held && !self.waiting.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.waiting.iter()
    }

    /// Lines a task up after those that wait.
    pub fn push(&mut self, task: T) {
        self.waiting.push_back(task);
    }

    /// Puts back, first, a task that could not start, and holds the rest
    /// with it.
    pub fn put_back(&mut self, task: T) {
        self.waiting.push_front(task);
        self.held = true;
    }

    /// Takes a task out, as when the person changes their mind about it.
    pub fn remove(&mut self, index: usize) -> Option<T> {
        let removed = self.waiting.remove(index);

        self.settle();
        removed
    }

    pub fn clear(&mut self) {
        self.waiting.clear();
        self.settle();
    }

    /// A run of the session ended with `status`: the task that starts
    /// now, when the run is done; else what waits is held.
    pub fn ended(&mut self, status: &str) -> Option<T> {
        if status != protocol::RUN_DONE {
            self.held = !self.waiting.is_empty();

            return None;
        }

        self.next()
    }

    /// The task that starts now because the person asked for it, which
    /// lets the rest follow again.
    pub fn next(&mut self) -> Option<T> {
        let next = self.waiting.pop_front();

        self.held = false;
        next
    }

    /// Nothing is held once nothing waits.
    fn settle(&mut self) {
        if self.waiting.is_empty() {
            self.held = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_the_next_when_a_run_is_done_in_the_order_queued() {
        let mut queue = Queue::default();

        queue.push("test");
        queue.push("commit");

        assert_eq!(queue.ended(protocol::RUN_DONE), Some("test"));
        assert_eq!(queue.ended(protocol::RUN_DONE), Some("commit"));
        assert_eq!(queue.ended(protocol::RUN_DONE), None);
        assert!(!queue.is_held());
    }

    #[test]
    fn holds_what_waits_when_a_run_does_not_finish() {
        let mut queue = Queue::default();

        queue.push("test");
        queue.push("commit");

        assert_eq!(queue.ended(protocol::RUN_CANCELLED), None);
        assert!(queue.is_held());
        assert_eq!(queue.len(), 2);

        // The person starts the next, and the rest follows again.
        assert_eq!(queue.next(), Some("test"));
        assert!(!queue.is_held());
        assert_eq!(queue.ended(protocol::RUN_DONE), Some("commit"));
    }

    #[test]
    fn holds_nothing_once_nothing_waits() {
        let mut queue = Queue::default();

        assert_eq!(queue.ended(protocol::RUN_FAILED), None);
        assert!(!queue.is_held());

        queue.push("test");
        queue.ended(protocol::RUN_FAILED);

        assert_eq!(queue.remove(0), Some("test"));
        assert!(!queue.is_held());
    }

    #[test]
    fn a_task_that_could_not_start_goes_back_first_and_waits() {
        let mut queue = Queue::default();

        queue.push("commit");
        queue.put_back("test");

        assert!(queue.is_held());
        assert_eq!(
            queue.iter().copied().collect::<Vec<_>>(),
            ["test", "commit"]
        );
    }
}
