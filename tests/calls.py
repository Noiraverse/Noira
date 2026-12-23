"""Calls the functions of a library that `noira build --library` made from tests/library/calls.na: calls.py LIBRARY

What it hands over is written down in `compiler/exported.na`.
"""

import ctypes
import mmap
import struct
import sys


class Library:
    def __init__(self, path, size):
        self.code = ctypes.CDLL(path)
        self.memory = mmap.mmap(-1, size)
        self.start = ctypes.addressof(ctypes.c_char.from_buffer(self.memory))
        self.size = size
        self.stack = 0
        if sys.platform != "win32":
            # Windows wants to know about every stack, so only the others get one.
            self.room = mmap.mmap(-1, 16 << 20)
            self.stack = ctypes.addressof(ctypes.c_char.from_buffer(self.room)) + len(self.room)

    def call(self, name, *given):
        words = []
        for value in given:
            if isinstance(value, float):
                words.append(struct.unpack("<q", struct.pack("<fi", value, -1))[0])
            elif isinstance(value, int):
                words.append(value)
            else:
                words += [ctypes.addressof(value), len(value)]
        table = (ctypes.c_int64 * (6 + len(words)))(self.start, self.start + self.size, self.stack, 7, 7, 7, *words)
        code = getattr(self.code, name)(ctypes.byref(table))
        if code == 0:
            return table[3]
        if table[5] == 0:
            return f"ended with {code}"
        size = ctypes.c_int64.from_address(table[5]).value
        return ctypes.string_at(table[5] + 8, size).decode()


library = Library(sys.argv[1], 1 << 20)
walls = (ctypes.c_uint8 * 25)(*[int(c) for c in "00000" "11110" "00000" "01111" "00000"])
path = (ctypes.c_uint8 * 100)()
# Often enough that the memory would run out if a call didn't start with all of it.
for i in range(2000):
    far = library.call("find", walls, 5, 0, 24, path)
print(far, struct.unpack("<16i", bytes(path)[:64]))
short = (ctypes.c_uint8 * 8)()
print(library.call("find", walls, 5, 0, 24, short), bytes(short))
print(library.call("find", walls, 5, 0, 99, path), library.call("find_nothing"))
half = library.call("half", 5.0, -3)
print(struct.unpack("<fi", struct.pack("<q", half))[0], library.call("is_not", 0), library.call("is_not", 1))
print(library.call("too_large", -5), library.call("too_large", 1 << 40))
print(library.call("grow", 1000), library.call("grow", 1000000), library.call("grow", 1000))
print(library.call("deep", 0))
print(library.call("stops", 3), library.call("stops", 0), library.call("reads"))
