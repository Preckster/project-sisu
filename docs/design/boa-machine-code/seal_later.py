#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""The arena on Linux when the compiler starts late: sealed only after the content process has mapped it.

The probe seals the arena before the page's process maps it. In the design the compiler starts at the first hot
block, so the order is the other one. This tries that order, under `PR_SET_MDWE` as in the lockdown (Linux 6.3),
x86-64 only, with one process for each part. It prints PASS or FAIL for each line; the exit code is 1 after a FAIL.

Usage: seal_later.py
"""

import ctypes
import fcntl
import mmap
import os
import sys

LENGTH = 1 << 20
PR_SET_MDWE, PR_MDWE_REFUSE_EXEC_GAIN = 65, 1
MFD_NOEXEC_SEAL = 0x8
F_SEAL_FUTURE_WRITE = 0x10
READ, WRITE, EXECUTE = mmap.PROT_READ, mmap.PROT_WRITE, mmap.PROT_EXEC
FAILED = ctypes.c_void_p(-1).value
# mov eax, 42; ret
CODE = bytes([0xB8, 42, 0, 0, 0, 0xC3])

libc = ctypes.CDLL(None, use_errno=True)
libc.mmap.restype = ctypes.c_void_p
libc.mmap.argtypes = [ctypes.c_void_p, ctypes.c_size_t, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_long]
libc.mprotect.argtypes = [ctypes.c_void_p, ctypes.c_size_t, ctypes.c_int]
failed = False


def check(what: str, holds: bool) -> None:
    global failed
    failed |= not holds
    print("PASS" if holds else "FAIL", what, flush=True)


def map_shared(file: int, protection: int) -> int | None:
    place = libc.mmap(None, LENGTH, protection, mmap.MAP_SHARED, file, 0)
    return None if place == FAILED else place


def may_write(file: int) -> bool:
    """Whether the file can be written through this descriptor, or mapped to write."""
    try:
        os.pwrite(file, b"\xc3", 0)
        return True
    except OSError:
        return map_shared(file, READ | WRITE) is not None


def content_process(to_read: int, mapped: int, compiled: int) -> None:
    arena = map_shared(to_read, READ | EXECUTE)
    assert arena is not None
    assert libc.prctl(PR_SET_MDWE, PR_MDWE_REFUSE_EXEC_GAIN, 0, 0, 0) == 0, "PR_SET_MDWE needs Linux 6.3"
    check("before the seal: not written or mapped to write through the descriptor to read", not may_write(to_read))
    check("before the seal: the mapping cannot be made writable", libc.mprotect(arena, LENGTH, READ | WRITE) != 0)
    os.close(to_read)
    os.write(mapped, b"m")
    os.read(compiled, 1)
    check("after the seal: the code is there and runs", ctypes.CFUNCTYPE(ctypes.c_int)(arena)() == 42)
    check("after the seal: the mapping cannot be made writable", libc.mprotect(arena, LENGTH, READ | WRITE) != 0)
    sys.exit(failed)


def compiler(file: int, compiled: int) -> None:
    arena = map_shared(file, READ | WRITE)
    assert arena is not None
    fcntl.fcntl(file, fcntl.F_ADD_SEALS, F_SEAL_FUTURE_WRITE | fcntl.F_SEAL_SEAL)
    check("the seal is taken while the content process has the arena mapped", True)
    check("after the seal: no other way to write, also not for the compiler", not may_write(file))
    ctypes.memmove(arena, CODE, len(CODE))
    os.write(compiled, b"c")
    sys.exit(failed)


def main() -> None:
    # The first process: the size is sealed at once, writing is not.
    file = os.memfd_create("code", os.MFD_CLOEXEC | os.MFD_ALLOW_SEALING | MFD_NOEXEC_SEAL)
    os.ftruncate(file, LENGTH)
    fcntl.fcntl(file, fcntl.F_ADD_SEALS, fcntl.F_SEAL_GROW | fcntl.F_SEAL_SHRINK)
    to_read = os.open(f"/proc/self/fd/{file}", os.O_RDONLY | os.O_CLOEXEC)
    (mapped, mapped_end), (compiled, compiled_end) = os.pipe(), os.pipe()
    children = []
    if (child := os.fork()) == 0:
        os.close(file)
        content_process(to_read, mapped_end, compiled)
    children.append(child)
    os.close(to_read)
    os.close(mapped_end)
    # Only now is there a hot block, and the compiler starts.
    os.read(mapped, 1)
    if (child := os.fork()) == 0:
        compiler(file, compiled_end)
    children.append(child)
    os.close(compiled_end)
    codes = [os.waitstatus_to_exitcode(os.waitpid(child, 0)[1]) for child in children]
    seals = fcntl.fcntl(file, fcntl.F_GET_SEALS)
    check("the first process sees the seal on its own descriptor", bool(seals & F_SEAL_FUTURE_WRITE))
    check("a second compiler could not map the arena to write", map_shared(file, READ | WRITE) is None)
    check("both processes ended well", codes == [0, 0])
    sys.exit(failed)


if __name__ == "__main__":
    main()
