/*
 * Copyright (c) 2020, Ali Mohammad Pur <mpfard@serenityos.org>
 * Copyright (c) 2025, Altomani Gianluca <altomanigianluca@gmail.com>
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#include <AK/Format.h>
#include <LibCore/ElapsedTimer.h>
#include <LibCore/Promise.h>
#include <LibTLS/TLSv12.h>
#include <RustFFI.h>
#include <string.h>

#ifdef AK_OS_WINDOWS
#    include <AK/Windows.h>
#    define FD_SET_(fd, set) FD_SET(static_cast<SOCKET>(fd), set)
#else
#    define FD_SET_ FD_SET
#endif

namespace TLS {

static ErrorOr<void> validate_host(ByteString const& host)
{
    if (host.contains('\0'))
        return Error::from_string_literal("TLS host contains an embedded NUL");
    return {};
}

// Prints the OpenSSL errors captured by the Rust side, one line per error, as the former ERR_print_errors_cb did.
static void print_openssl_errors(LibTlsConnection const* connection)
{
    size_t length = 0;
    auto const* errors = libtls_connection_openssl_errors(connection, &length);
    for (auto line : StringView { reinterpret_cast<char const*>(errors), length }.split_view('\n')) {
        if (!line.is_empty())
            dbgln("{}", line);
    }
}

ErrorOr<NonnullOwnPtr<TLSv12>> TLSv12::connect(ByteString const& host, u16 port, Options options)
{
    TRY(validate_host(host));
    auto tcp_socket = TRY(Core::TCPSocket::connect(host, port));
    return connect_internal(move(tcp_socket), host, move(options));
}

ErrorOr<NonnullOwnPtr<TLSv12>> TLSv12::connect(Core::SocketAddress const& address, ByteString const& host, Options options)
{
    TRY(validate_host(host));
    auto tcp_socket = TRY(Core::TCPSocket::connect(address));
    return connect_internal(move(tcp_socket), host, move(options));
}

static void wait_for_activity(int sock, bool read)
{
    fd_set fds;
    FD_ZERO(&fds);
    FD_SET_(sock, &fds);

    if (read)
        select(sock + 1, &fds, nullptr, nullptr, nullptr);
    else
        select(sock + 1, nullptr, &fds, nullptr, nullptr);
}

void TLSv12::handle_fatal_error()
{
    // If this error occurs then no further I/O operations should be performed
    // on the connection and SSL_shutdown() must not be called.
    libtls_connection_free_ssl(m_connection);

    m_socket->close();
}

ErrorOr<Bytes> TLSv12::read_some(Bytes bytes)
{
    if (!libtls_connection_has_ssl(m_connection))
        return Error::from_string_literal("SSL connection is closed");

    size_t read = 0;
    switch (libtls_connection_read(m_connection, bytes.data(), bytes.size(), &read)) {
    case LibTlsStatus::LibTlsStatus_Ok:
        return Bytes { bytes.data(), read };
    case LibTlsStatus::LibTlsStatus_ZeroReturn:
        if (auto const pending = TRY(pending_bytes()); pending > 0)
            return Error::from_errno(EAGAIN);
        close();
        return Bytes { bytes.data(), 0 };
    case LibTlsStatus::LibTlsStatus_WantRead:
    case LibTlsStatus::LibTlsStatus_WantWrite:
        return Error::from_errno(EAGAIN);
    case LibTlsStatus::LibTlsStatus_FatalSsl:
        handle_fatal_error();
        print_openssl_errors(m_connection);
        return Error::from_string_literal("Fatal SSL error reading from SSL connection");
    case LibTlsStatus::LibTlsStatus_Syscall:
        handle_fatal_error();
        return Error::from_errno(libtls_connection_errno(m_connection));
    default:
        return Error::from_string_literal("Failed reading from SSL connection");
    }
}

ErrorOr<size_t> TLSv12::write_some(ReadonlyBytes bytes)
{
    if (!libtls_connection_has_ssl(m_connection))
        return Error::from_string_literal("SSL connection is closed");

    size_t written = 0;
    switch (libtls_connection_write(m_connection, bytes.data(), bytes.size(), &written)) {
    case LibTlsStatus::LibTlsStatus_Ok:
        return written;
    case LibTlsStatus::LibTlsStatus_WantRead:
    case LibTlsStatus::LibTlsStatus_WantWrite:
        return Error::from_errno(EAGAIN);
    case LibTlsStatus::LibTlsStatus_FatalSsl:
        handle_fatal_error();
        print_openssl_errors(m_connection);
        return Error::from_string_literal("Fatal SSL error writing to SSL connection");
    case LibTlsStatus::LibTlsStatus_Syscall:
        handle_fatal_error();
        return Error::from_errno(libtls_connection_errno(m_connection));
    default:
        return Error::from_string_literal("Failed writing to SSL connection");
    }
}

bool TLSv12::is_eof() const
{
    return m_socket->is_eof();
}

bool TLSv12::is_open() const
{
    return m_socket->is_open();
}

void TLSv12::close()
{
    libtls_connection_shutdown(m_connection);

    m_socket->close();
}

ErrorOr<size_t> TLSv12::pending_bytes() const
{
    size_t pending = 0;
    if (!libtls_connection_pending(m_connection, &pending))
        return Error::from_string_literal("SSL connection is closed");

    return pending;
}

ErrorOr<bool> TLSv12::can_read_without_blocking(int timeout) const
{
    if (!libtls_connection_has_ssl(m_connection))
        return Error::from_string_literal("SSL connection is closed");

    auto has_pending = [this] {
        bool pending = false;
        libtls_connection_has_pending(m_connection, &pending);
        return pending;
    };

    if (has_pending())
        return true;

    auto timer = Core::ElapsedTimer();
    while (timeout > 0) {
        auto elapsed = timer.elapsed_milliseconds();
        if (elapsed >= timeout)
            break;

        if (!TRY(m_socket->can_read_without_blocking(timeout - elapsed)))
            return has_pending();
        if (has_pending())
            return true;
    }

    return false;
}

ErrorOr<void> TLSv12::set_blocking(bool)
{
    return Error::from_string_literal("Blocking mode cannot be changed after the SSL connection is established");
}

ErrorOr<void> TLSv12::set_close_on_exec(bool enabled)
{
    return m_socket->set_close_on_exec(enabled);
}

TLSv12::TLSv12(NonnullOwnPtr<Core::TCPSocket> socket, LibTlsConnection* connection)
    : m_connection(connection)
    , m_socket(move(socket))
{
    m_socket->on_ready_to_read = [this] {
        // There is something to read on the underlying TCP connection. This doesn't mean there is actual data to read from the SSL connection.
        // For example, we might have received an alert or a connection reset.

        auto status = libtls_connection_peek(m_connection);
        if (status == LibTlsStatus::LibTlsStatus_FatalSsl || status == LibTlsStatus::LibTlsStatus_Syscall)
            handle_fatal_error();

        // Now that we handled possible fatal errors, we can notify the user that there is data to read.
        if (on_ready_to_read)
            on_ready_to_read();
    };
}

TLSv12::~TLSv12()
{
    libtls_connection_destroy(m_connection);
}

ErrorOr<NonnullOwnPtr<TLSv12>> TLSv12::connect_internal(NonnullOwnPtr<Core::TCPSocket> socket, ByteString const& host, Options options)
{
    TRY(socket->set_blocking(false));

    char const* root_certificates_path = options.root_certificates_path.has_value() ? options.root_certificates_path->characters() : nullptr;
    auto* connection = libtls_connection_create(socket->fd(), host.characters(), root_certificates_path);
    ArmedScopeGuard destroy_connection = [&] { libtls_connection_destroy(connection); };

    if (auto const* setup_error = libtls_connection_setup_error(connection); setup_error) {
        print_openssl_errors(connection);
        return Error::from_string_view(StringView { setup_error, strlen(setup_error) });
    }

    while (true) {
        auto status = libtls_connection_handshake(connection);
        switch (status) {
        case LibTlsStatus::LibTlsStatus_Ok:
            break;
        case LibTlsStatus::LibTlsStatus_WantRead:
            wait_for_activity(socket->fd(), true);
            continue;
        case LibTlsStatus::LibTlsStatus_WantWrite:
            wait_for_activity(socket->fd(), false);
            continue;
        case LibTlsStatus::LibTlsStatus_FatalSsl:
            print_openssl_errors(connection);
            return Error::from_string_literal("Fatal SSL error connecting to SSL server");
        case LibTlsStatus::LibTlsStatus_Syscall:
            return Error::from_errno(libtls_connection_errno(connection));
        default:
            return Error::from_string_literal("Failed connecting to SSL server");
        }
        break;
    }

    destroy_connection.disarm();

    return adopt_own(*new TLSv12(move(socket), connection));
}

}
