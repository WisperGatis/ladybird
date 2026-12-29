/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#pragma once

#include <AK/Atomic.h>
#include <AK/Function.h>
#include <LibCore/AnonymousBuffer.h>
#include <LibIPC/ConnectionToServer.h>
#include <WasmCompiler/WasmCompilerClientEndpoint.h>
#include <WasmCompiler/WasmCompilerServerEndpoint.h>

struct WasmCompilerRequests;

namespace WasmCompilerClient {

class Client final
    : public IPC::ConnectionToServer<WasmCompilerClientEndpoint, WasmCompilerServerEndpoint>
    , public WasmCompilerClientEndpoint {
    C_OBJECT_ABSTRACT(Client);

public:
    using InitTransport = Messages::WasmCompilerServer::InitTransport;

    explicit Client(NonnullOwnPtr<IPC::Transport>);
    ~Client();

    Core::AnonymousBuffer compile(Core::AnonymousBuffer const&);

    Function<void()> on_death;

private:
    virtual void die() override;
    virtual void did_compile(u64 request_id, Core::AnonymousBuffer output) override;

    Atomic<u64> m_next_request_id { 0 };

    // Pending request bookkeeping lives in Rust (Libraries/LibWasmCompilerClient/Rust). Results are boxed
    // Core::AnonymousBuffer objects owned by that table until a waiter takes them.
    WasmCompilerRequests* m_requests { nullptr };
};

}
