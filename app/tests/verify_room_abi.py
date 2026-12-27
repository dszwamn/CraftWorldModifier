"""Offline contract of the room and catalog creature arguments. Only a synthetic map,
a mock game and a mock allocator are used. No game file/process is opened.
Run via pets::dispatch::whole::tests::emulate_rooms.
"""
import json
import struct
import sys

from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, UC_HOOK_CODE
from unicorn.x86_const import (
    UC_X86_REG_EAX, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDX,
    UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_ESP, UC_X86_REG_EBP,
    UC_X86_REG_EFLAGS, UC_X86_REG_EIP,
)


def check(case, mode):
    world, origin, slot, game, stack, heap = (
        0x12000000, 0x22000000, 0x32000000, 0x33000000, 0x42000000, 0x43000000)
    start = case['address']
    data, done = start + 0x800, origin + len(case['original'])
    name = case['file'].encode('ascii')
    animal = case.get('animal', False)
    big = len(name) > 15
    vm = Uc(UC_ARCH_X86, UC_MODE_32)
    guest = case.get('guest',False)
    for page in [start, origin, slot, game, stack, heap, world]:
        vm.mem_map(page, 4096)
    vm.mem_write(heap, b'\xcd' * 256)
    vm.mem_write(start, bytes(case['code']))
    vm.mem_write(data, bytes(case['payload']))
    vm.mem_write(slot, struct.pack('<I', world + int(mode == 'world')))
    words = case['script_words'][:]
    if isinstance(mode, int):
        words[mode] ^= 1
    vm.mem_write(slot+256, struct.pack('<6I', *words))
    manager = world+1024
    vm.mem_write(slot+512, struct.pack('<I', 0 if mode == 'absent' else manager + (4 if mode=='different' else 0)))
    vm.mem_write(manager+36,struct.pack('<I',world+(4 if mode=='new_world' else 0)))
    vm.mem_write(manager+72,bytes([int(mode=='already_all')]))
    original_manager=bytes(vm.mem_read(manager,120))
    vm.mem_write(game, b'\xc2' + struct.pack('<H', 36 if animal else 44))
    vm.mem_write(game+256, b'\xc3')
    regs = [UC_X86_REG_EAX, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDX,
            UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_ESP, UC_X86_REG_EBP, UC_X86_REG_EFLAGS]
    for k, v in zip(regs, [123, 456, 777, 888, 999, 0x15342345, stack+0x800, stack+0x940, 0x246]):
        vm.reg_write(k, v)
    initial = [vm.reg_read(r) for r in regs]
    seen = []
    def read(at, pattern):
        return struct.unpack(pattern, vm.mem_read(at, struct.calcsize(pattern)))
    def invoke(cpu, ip, _size, _data):
        args = cpu.reg_read(UC_X86_REG_ESP) + 4
        if ip == game + 256:
            assert not seen and big
            assert read(args, '<I') == (len(name)+1,)
            seen.append('allocate')
            result = heap if mode != 'oom' else 0
        else:
            assert ip == game and cpu.reg_read(UC_X86_REG_ECX) == (manager if animal else slot)
            if animal:
                point, a, b = read(args+24,'<3I')
                assert read(point, '<2I') == (114,39) and a == int(not guest)
                assert b == (data + 4 if row.get('scene') else 0)
                if b:
                    assert read(b, '<I') == (0,)
                    if mode == 'normal':
                        cpu.mem_write(b, struct.pack('<I', world))
                assert read(manager+72,'<B')==(int(guest),)
            else:
                assert read(args+24, '<4fI') == (114., 39., 1., 1., 0)
            n, cap = read(args+16, '<2I')
            assert (n, cap) == (len(name), len(name) if big else 15), (n, cap)
            if big:
                assert read(args, '<I') == (heap,)
                assert cpu.mem_read(heap+n+1, 1) == b'\xcd'
            assert bytes(cpu.mem_read(heap if big else args, n+1)) == name+b'\0'
            seen.append('animal' if animal else 'room')
            # A non-Creature GameObject fills only the fourth parameter.
            # Conversely, a non-null ordinary return cannot replace a missing receipt.
            if row.get('scene'):
                result = world if mode == 'null' else 0
            else:
                result = world if animal and mode == 'normal' else 0
        cpu.reg_write(UC_X86_REG_EAX, result)
        cpu.reg_write(UC_X86_REG_ECX, 0)
        cpu.reg_write(UC_X86_REG_EDX, 0)
    vm.hook_add(UC_HOOK_CODE, invoke, begin=game, end=game+256)
    def step():
        vm.emu_start(start, done, count=512)
        assert vm.reg_read(UC_X86_REG_EIP) == done
        assert [vm.reg_read(r) for r in regs] == initial
        assert bytes(vm.mem_read(manager,120)) == original_manager
        assert read(stack+0x940-0xa4, '<I') == (0x15342345,)
    step()
    assert not seen and read(data, '<3I') == (0, 0, 0)
    vm.mem_write(data, struct.pack('<I', 1))
    expected = ['allocate'] if big and mode in ('normal', 'oom', 'null') else []
    if mode in ('normal', 'null'):
        expected.append('animal' if animal else 'room')
    for _ in range(4):
        step()
        assert seen == expected, (seen, expected)
        assert read(data, '<3I') == (0, world if animal and mode == 'normal' else 0, 1 if mode == 'normal' else 2)


if __name__ == '__main__':
    tests = 0
    for row in json.load(sys.stdin):
        cases = ['normal']
        if row.get('animal'):
            cases.extend(['null', 'absent'])
        if row.get('guest'):
            cases.extend(['different','new_world','already_all'])
        if not row.get('animal') or len(row['file']) > 15:
            cases.extend(['world', *range(6)])
        if len(row['file']) > 15:
            cases.append('oom')
        for current in cases:
            try:
                check(row, current)
            except Exception:
                print(row['file'], current, file=sys.stderr)
                raise
            tests += 1
    print('Offline named argument contract:', tests, 'checks passed')
