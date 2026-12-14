/*
 * Copyright (c) 2018-2021, Andreas Kling <andreas@ladybird.org>
 * Copyright (c) 2023, Cameron Youell <cameronyouell@gmail.com>
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#pragma once

#include <AK/Assertions.h>
#include <AK/ByteString.h>
#include <AK/Error.h>
#include <AK/LexicalPath.h>
#include <AK/StringView.h>
#include <LibCore/File.h>
#include <LibCore/System.h>
#include <LibFileSystem/Generated/LibFileSystemRustFFI.h>
#include <sys/stat.h>

namespace FileSystem {

#define DEFAULT_PATH "/usr/local/sbin:/usr/local/bin:/usr/bin:/bin"
#define DEFAULT_PATH_SV "/usr/local/sbin:/usr/local/bin:/usr/bin:/bin"sv

enum class RecursionMode {
    Allowed,
    Disallowed
};

enum class LinkMode {
    Allowed,
    Disallowed
};

enum class AddDuplicateFileMarker {
    Yes,
    No,
};

enum class PreserveMode {
    Nothing = 0,
    Permissions = (1 << 0),
    Ownership = (1 << 1),
    Timestamps = (1 << 2),
};
AK_ENUM_BITWISE_OPERATORS(PreserveMode);

struct DiskSpace {
    u64 free_bytes { 0 };
    u64 total_bytes { 0 };
};

// The path operations are implemented in Rust (Libraries/LibFileSystem/Rust). The functions below only convert between
// StringView and ByteString, and between the C error codes and ErrorOr.
namespace Detail {

inline u8 const* path_bytes(StringView path)
{
    return reinterpret_cast<u8 const*>(path.characters_without_null_termination());
}

inline ErrorOr<void> check(int32_t code)
{
    if (code == 0)
        return {};
    return Error::from_errno(code);
}

inline ErrorOr<ByteString> take_string(int32_t code, FsBuffer buffer)
{
    if (code != 0)
        return Error::from_errno(code);
    ByteString result { reinterpret_cast<char const*>(buffer.data), buffer.len };
    fs_free_buffer(buffer);
    return result;
}

inline ErrorOr<FsStat> stat_path(StringView path, bool follow_links)
{
    FsStat stat {};
    TRY(check(fs_stat(path_bytes(path), path.length(), follow_links, &stat)));
    return stat;
}

}

inline ErrorOr<ByteString> real_path(StringView path)
{
    FsBuffer buffer {};
    auto code = fs_real_path(Detail::path_bytes(path), path.length(), &buffer);
    return Detail::take_string(code, buffer);
}

inline ErrorOr<ByteString> current_working_directory()
{
    FsBuffer buffer {};
    auto code = fs_current_working_directory(&buffer);
    return Detail::take_string(code, buffer);
}

inline bool exists(StringView path)
{
    return !Detail::stat_path(path, true).is_error();
}

inline bool exists(int fd)
{
    return !Core::File::fstat(fd).is_error();
}

inline ErrorOr<ByteString> absolute_path(StringView path)
{
#ifndef AK_OS_WINDOWS
    if (exists(path))
        return real_path(path);
#endif

    if (LexicalPath::is_absolute_path(path))
        return LexicalPath::canonicalized_path(path);

    auto working_directory = TRY(current_working_directory());
    return LexicalPath::absolute_path(working_directory, path);
}

inline bool is_regular_file(StringView path)
{
    auto stat = Detail::stat_path(path, true);
    return !stat.is_error() && stat.value().kind == FS_KIND_REGULAR;
}

inline bool is_regular_file(int fd)
{
    auto stat = Core::File::fstat(fd);
    return !stat.is_error() && S_ISREG(stat.value().st_mode);
}

inline bool is_directory(StringView path)
{
    auto stat = Detail::stat_path(path, true);
    return !stat.is_error() && stat.value().kind == FS_KIND_DIRECTORY;
}

inline bool is_directory(int fd)
{
    auto stat = Core::File::fstat(fd);
    return !stat.is_error() && S_ISDIR(stat.value().st_mode);
}

// NB: A symbolic link is reported as a link, not as the file it points to.
inline bool is_link(StringView path)
{
    auto stat = Detail::stat_path(path, false);
    return !stat.is_error() && stat.value().kind == FS_KIND_SYMLINK;
}

#ifndef AK_OS_WINDOWS
inline bool is_link(int fd)
{
    auto stat = Core::System::fstat(fd);
    return !stat.is_error() && S_ISLNK(stat.value().st_mode);
}
#endif

inline ErrorOr<void> copy_file_or_directory(StringView destination_path, StringView source_path, RecursionMode recursion_mode = RecursionMode::Allowed, LinkMode link_mode = LinkMode::Disallowed, AddDuplicateFileMarker add_duplicate_file_marker = AddDuplicateFileMarker::Yes, PreserveMode preserve_mode = PreserveMode::Nothing)
{
    return Detail::check(fs_copy_file_or_directory(
        Detail::path_bytes(destination_path), destination_path.length(),
        Detail::path_bytes(source_path), source_path.length(),
        recursion_mode == RecursionMode::Allowed,
        link_mode == LinkMode::Allowed,
        add_duplicate_file_marker == AddDuplicateFileMarker::Yes,
        static_cast<u32>(preserve_mode)));
}

inline ErrorOr<void> move_file(StringView destination_path, StringView source_path, PreserveMode preserve_mode = PreserveMode::Nothing)
{
    return Detail::check(fs_move(
        Detail::path_bytes(destination_path), destination_path.length(),
        Detail::path_bytes(source_path), source_path.length(),
        static_cast<u32>(preserve_mode)));
}

// Renames a file within one file system, failing with EEXIST instead of replacing an existing destination. A file system
// that cannot do that atomically gets a copy in a destination file created only if none exists. The file is at its
// destination when this succeeds, even if a source the copy could not remove is left behind.
inline ErrorOr<void> rename_without_replacing(StringView destination_path, StringView source_path)
{
    return Detail::check(fs_rename_without_replacing(
        Detail::path_bytes(destination_path), destination_path.length(),
        Detail::path_bytes(source_path), source_path.length()));
}

inline ErrorOr<void> remove(StringView path, RecursionMode mode)
{
    return Detail::check(fs_remove(Detail::path_bytes(path), path.length(), mode == RecursionMode::Allowed));
}

inline ErrorOr<off_t> size_from_stat(StringView path)
{
    auto stat = TRY(Detail::stat_path(path, true));
    return static_cast<off_t>(stat.size);
}

inline ErrorOr<off_t> size_from_fstat(int fd)
{
    auto stat = TRY(Core::File::fstat(fd));
    return stat.st_size;
}

inline bool can_delete_or_move(StringView path)
{
    VERIFY(!path.is_empty());
    return fs_can_delete_or_move(Detail::path_bytes(path), path.length());
}

inline ErrorOr<DiskSpace> compute_disk_space(LexicalPath const& path)
{
    auto string = path.string();
    FsDiskSpace space {};
    TRY(Detail::check(fs_compute_disk_space(reinterpret_cast<u8 const*>(string.characters()), string.length(), &space)));
    return DiskSpace { .free_bytes = space.free_bytes, .total_bytes = space.total_bytes };
}

}
