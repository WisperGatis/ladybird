/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#include <LibWasmCompilerClient/Client.h>
#include <LibWasmCompilerClient/Generated/LibWasmCompilerClientRustFFI.h>

namespace WasmCompilerClient {

static constexpr u64 COMPILE_TIMEOUT_MS = 70 * 1000;

// Frees a boxed result that the Rust table still holds when it is destroyed.
static void delete_result(void* result)
{
    delete static_cast<Core::AnonymousBuffer*>(result);
}

Client::Client(NonnullOwnPtr<IPC::Transport> transport)
    : IPC::ConnectionToServer<WasmCompilerClientEndpoint, WasmCompilerServerEndpoint>(*this, move(transport))
    , m_requests(ladybird_wasm_compiler_requests_create(delete_result))
{
}

Client::~Client()
{
    ladybird_wasm_compiler_requests_destroy(m_requests);
}

Core::AnonymousBuffer Client::compile(Core::AnonymousBuffer const& buffer)
{
    if (!is_open())
        return {};

    auto request_id = m_next_request_id.fetch_add(1, AK::MemoryOrder::memory_order_relaxed);
    if (!ladybird_wasm_compiler_requests_register(m_requests, request_id))
        return {};

    async_compile(buffer, request_id);

    auto* result = static_cast<Core::AnonymousBuffer*>(
        ladybird_wasm_compiler_requests_wait(m_requests, request_id, COMPILE_TIMEOUT_MS));
    if (!result)
        return {};

    auto output = move(*result);
    delete result;
    return output;
}

void Client::die()
{
    ladybird_wasm_compiler_requests_close(m_requests);
}

void Client::did_compile(u64 request_id, Core::AnonymousBuffer output)
{
    auto* boxed = new Core::AnonymousBuffer(move(output));
    if (!ladybird_wasm_compiler_requests_complete(m_requests, request_id, boxed))
        delete boxed;
}

}
