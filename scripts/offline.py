"""Socket denial for the Linux x86-64 demonstrations."""
import ctypes as c


def isolate():
    # Classic BPF on Linux x86_64. Kill on socket/connect/send (including x32).
    class Op(c.Structure):
        _fields_ = [('code', c.c_ushort), ('jt', c.c_ubyte),
                    ('jf', c.c_ubyte), ('k', c.c_uint)]

    class Program(c.Structure):
        _fields_ = [('length', c.c_ushort), ('ops', c.POINTER(Op))]

    ops = [Op(32, 0, 0, 0), Op(84, 0, 0, 0x3fffffff)]
    for number in (41, 42, 44, 46, 53, 307, 425):
        ops.extend([Op(21, 0, 1, number), Op(6, 0, 0, 0x80000000)])
    ops.append(Op(6, 0, 0, 0x7fff0000))
    program = Program(len(ops), (Op * len(ops))(*ops))
    prctl = c.CDLL(None).prctl
    assert prctl(38, 1, 0, 0, 0) == 0
    assert prctl(22, 2, c.byref(program), 0, 0) == 0
