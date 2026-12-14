/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

// Mirrors `Threading::ThreadState` in Libraries/LibThreading/Thread.h. The values must stay in sync, and Thread.cpp
// checks them with static_assert.

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThreadState {
    Startable = 0,
    Running = 1,
    Exited = 2,
    Detached = 3,
    DetachedExited = 4,
    Joined = 5,
}

impl ThreadState {
    pub fn from_raw(raw: u8) -> Option<Self> {
        match raw {
            0 => Some(Self::Startable),
            1 => Some(Self::Running),
            2 => Some(Self::Exited),
            3 => Some(Self::Detached),
            4 => Some(Self::DetachedExited),
            5 => Some(Self::Joined),
            _ => None,
        }
    }

    pub fn is_started(self) -> bool {
        self != Self::Startable
    }

    pub fn needs_to_be_joined(self) -> bool {
        matches!(self, Self::Running | Self::Exited)
    }

    pub fn has_exited(self) -> bool {
        matches!(self, Self::Joined | Self::Exited | Self::DetachedExited)
    }

    pub fn after_detach(self) -> Option<Self> {
        match self {
            Self::Running => Some(Self::Detached),
            _ => None,
        }
    }

    pub fn after_exit(self) -> Option<Self> {
        match self {
            Self::Running => Some(Self::Exited),
            Self::Detached => Some(Self::DetachedExited),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ThreadState::{self, *};

    const ALL: [ThreadState; 6] = [Startable, Running, Exited, Detached, DetachedExited, Joined];

    #[test]
    fn raw_values_round_trip() {
        for (raw, state) in ALL.into_iter().enumerate() {
            assert_eq!(ThreadState::from_raw(raw as u8), Some(state));
            assert_eq!(state as u8, raw as u8);
        }
        assert_eq!(ThreadState::from_raw(6), None);
        assert_eq!(ThreadState::from_raw(u8::MAX), None);
    }

    #[test]
    fn started_and_join_predicates() {
        for state in ALL {
            assert_eq!(state.is_started(), state != Startable);
            assert_eq!(state.needs_to_be_joined(), matches!(state, Running | Exited));
            assert_eq!(state.has_exited(), matches!(state, Exited | DetachedExited | Joined));
        }
    }

    #[test]
    fn detach_only_from_running() {
        for state in ALL {
            let expected = (state == Running).then_some(Detached);
            assert_eq!(state.after_detach(), expected, "{state:?}");
        }
    }

    #[test]
    fn exit_from_running_or_detached() {
        for state in ALL {
            let expected = match state {
                Running => Some(Exited),
                Detached => Some(DetachedExited),
                _ => None,
            };
            assert_eq!(state.after_exit(), expected, "{state:?}");
        }
    }

    #[test]
    fn detach_then_exit_reaches_detached_exited() {
        let detached = Running.after_detach().unwrap();
        assert_eq!(detached.after_exit(), Some(DetachedExited));
        assert!(DetachedExited.has_exited());
        assert!(!DetachedExited.needs_to_be_joined());
    }
}
