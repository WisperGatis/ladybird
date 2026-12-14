/*
 * Copyright (c) 2019-2020, Sergey Bugaev <bugaevc@serenityos.org>
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#include <LibThreading/Thread.h>
#include <LibThreadingRustFFI.h>

// The state machine transitions are computed by the Rust crate in Rust/src/thread_state.rs. These values must match.
static_assert(static_cast<u8>(Threading::ThreadState::Startable) == 0);
static_assert(static_cast<u8>(Threading::ThreadState::Running) == 1);
static_assert(static_cast<u8>(Threading::ThreadState::Exited) == 2);
static_assert(static_cast<u8>(Threading::ThreadState::Detached) == 3);
static_assert(static_cast<u8>(Threading::ThreadState::DetachedExited) == 4);
static_assert(static_cast<u8>(Threading::ThreadState::Joined) == 5);

namespace Threading {

Thread::Thread(Function<intptr_t()> action, StringView thread_name)
    : m_action(move(action))
    , m_thread_name(thread_name)
{
}

Thread::~Thread()
{
    if (needs_to_be_joined()) {
        dbgln("Destroying {} while it is still running undetached!", *this);
        [[maybe_unused]] auto res = join();
    }
}

ErrorOr<void> Thread::set_priority(int priority)
{
    // MacOS has an extra __opaque field, so list initialization will not compile on MacOS Lagom.
    sched_param scheduling_parameters {};
    scheduling_parameters.sched_priority = priority;
    int result = pthread_setschedparam(m_tid, 0, &scheduling_parameters);
    if (result != 0)
        return Error::from_errno(result);
    return {};
}

ErrorOr<int> Thread::get_priority() const
{
    sched_param scheduling_parameters {};
    int policy;
    int result = pthread_getschedparam(m_tid, &policy, &scheduling_parameters);
    if (result != 0)
        return Error::from_errno(result);
    return scheduling_parameters.sched_priority;
}

ByteString Thread::thread_name() const { return m_thread_name; }

pthread_t Thread::tid() const { return m_tid; }

ThreadState Thread::state() const { return m_state; }

bool Thread::is_started() const { return ladybird_threading_state_is_started(static_cast<u8>(m_state.load())); }

bool Threading::Thread::needs_to_be_joined() const
{
    return ladybird_threading_state_needs_to_be_joined(static_cast<u8>(m_state.load()));
}

bool Threading::Thread::has_exited() const
{
    return ladybird_threading_state_has_exited(static_cast<u8>(m_state.load()));
}

void Thread::start()
{
    VERIFY(!is_started());

    // Set this first so that the other thread starts out seeing m_state == Running.
    m_state = Threading::ThreadState::Running;

    pthread_attr_t attr;
    pthread_attr_init(&attr);
    if (m_stack_size > 0)
        pthread_attr_setstacksize(&attr, m_stack_size);
#if defined(AK_OS_MACOS)
    MUST(Core::Platform::apply_thread_qos_to_pthread_attributes(attr, m_qos));
#endif

    int rc = pthread_create(
        &m_tid,
        &attr,
        [](void* arg) -> void* {
            auto self = adopt_ref(*static_cast<Thread*>(arg));

            {
                // pthread_setname_np expects a 16-byte or shorter null-terminated C string.
                auto thread_name = self->thread_name().substring(0, min(self->thread_name().length(), 15));
#if defined(AK_OS_MACOS)
                pthread_setname_np(thread_name.characters());
#elif defined(AK_OS_OPENBSD)
                pthread_set_name_np(pthread_self(), thread_name.characters());
#elif defined(AK_OS_NETBSD)
                pthread_setname_np(pthread_self(), "%s", const_cast<char*>(thread_name.characters()));
#else
                pthread_setname_np(pthread_self(), thread_name.characters());
#endif
            }

            auto exit_code = self->m_action();

            // This code might race with a call to detach(), so retry the transition if the state changed under us.
            auto expected = self->m_state.load();
            while (true) {
                u8 next_state = 0;
                if (!ladybird_threading_state_after_exit(static_cast<u8>(expected), &next_state)) {
                    dbgln("Thread logic bug: Found thread state {} while trying to set Exited state!", expected);
                    VERIFY_NOT_REACHED();
                }
                if (self->m_state.compare_exchange_strong(expected, static_cast<Threading::ThreadState>(next_state)))
                    break;
            }

            return reinterpret_cast<void*>(exit_code);
        },
        &NonnullRefPtr(*this).leak_ref());

    pthread_attr_destroy(&attr);

    VERIFY(rc == 0);
}

void Thread::detach()
{
    // This code might race with the other thread exiting, so retry the transition if the state changed under us.
    auto expected = m_state.load();
    while (true) {
        u8 next_state = 0;
        if (!ladybird_threading_state_after_detach(static_cast<u8>(expected), &next_state)) {
            if (expected == ThreadState::Exited)
                return;

            // Always report a precise error before crashing. These kinds of bugs are hard to reproduce.
            dbgln("Thread logic bug: trying to detach {} in state {}, which is neither Started nor Exited", this, expected);
            VERIFY_NOT_REACHED();
        }
        if (m_state.compare_exchange_strong(expected, static_cast<Threading::ThreadState>(next_state)))
            break;
    }

    int rc = pthread_detach(m_tid);
    VERIFY(rc == 0);
}

}
