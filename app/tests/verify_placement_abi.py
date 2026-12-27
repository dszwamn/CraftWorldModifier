"""Opt-in x86 emulation of the Rust placement, personal skills and pet dispatcher's fixed test cases.

Run via pets::dispatch::tests::emulated_dispatch_contract with Unicorn 2.1.4.
Only mock registers, a dummy game factory and an emulated stack are accessed.
"""
import json
import struct
import sys


def verify(code, payload, address, kind, world, result, original):
    from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, UC_HOOK_CODE
    from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDX,
        UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_ESP, UC_X86_REG_EBP, UC_X86_REG_EFLAGS, UC_X86_REG_EIP)
    vm=Uc(UC_ARCH_X86,UC_MODE_32)
    code_at=address
    origin=0x22000000
    binding=0x32000000
    factory=0x33000000
    stack=0x42000000
    data=code_at+0x800
    for base in (code_at,origin,binding,factory,stack):
        vm.mem_map(base,0x1000)
    vm.mem_write(code_at,bytes(code))
    vm.mem_write(data,bytes(payload))
    vm.mem_write(binding,struct.pack('<I',world))
    skills = int(kind[-1]) if kind.startswith('skills') else None
    if skills is not None:
        vm.mem_write(factory, b'\xc2\x08\x00' if skills else b'\xc3')
        vm.mem_write(factory + 0x100, b'\xc2\x04\x00')
    else:
        vm.mem_write(factory,b'\xc2'+struct.pack('<H',16 if kind=='item' else 36))
    regs=[UC_X86_REG_EAX,UC_X86_REG_EBX,UC_X86_REG_ECX,UC_X86_REG_EDX,
          UC_X86_REG_ESI,UC_X86_REG_EDI,UC_X86_REG_ESP,UC_X86_REG_EBP,UC_X86_REG_EFLAGS]
    for reg,value in zip(regs,[123,456,777,888,999,0x15342345,stack+0x800,stack+0x940,0x246]):
        vm.reg_write(reg,value)
    def words(addr,n=1):
        return struct.unpack('<'+'I'*n,vm.mem_read(addr,4*n))
    def registers():
        return [vm.reg_read(r) for r in regs]
    initial=registers()
    calls=[]
    def game_factory(emu,ip,size,_):
        if ip not in (factory, factory + 0x100):
            return
        calls.append(ip)
        assert emu.reg_read(UC_X86_REG_ECX)==(world if skills is None else 0x13001000)
        assert words(data,3)==(0,0,0), 'acknowledgement precedes completion'
        args=emu.reg_read(UC_X86_REG_ESP)+4
        if skills is not None:
            if not skills:
                assert calls == [factory]
            elif len(calls) == 1:
                assert ip == factory + 0x100 and words(args) == (3,)
            else:
                n = len(calls)-2
                name, amount = struct.unpack('<If', vm.mem_read(args, 8))
                assert ip == factory and n < skills and name == 0x13000000 + 0x88*n
                assert amount == (0., 75.25, 100000.)[n]
        elif kind=='item':
            item,pos,existing,value=words(args,4)
            assert (item,existing,value)==(0x13000000,0,0xffffffff)
            assert words(pos,2)==(114,39)
        else:
            assert bytes(vm.mem_read(args,11))==b'catowl_pet\0'
            assert words(args+16,2)==(10,15)
            pos,a,b=words(args+24,3)
            assert words(pos,2)==(114,39) and (a,b)==(1,0)
        emu.reg_write(UC_X86_REG_EAX,result)
        emu.reg_write(UC_X86_REG_ECX,0)
        emu.reg_write(UC_X86_REG_EDX,0)
    vm.hook_add(UC_HOOK_CODE,game_factory,begin=factory,end=factory+0x100)
    def step():
        vm.emu_start(code_at,origin+len(original),count=180)
        assert vm.reg_read(UC_X86_REG_EIP)==origin+len(original)
        assert registers()==initial
        assert words(stack+0x940-0xa4)==(0x15342345,)
    step()
    assert not calls and words(data,3)==(0,0,0)
    vm.mem_write(data,struct.pack('<I',1))
    step()
    should_run=world==0x12000000
    expected=(0,result,1) if should_run and result else (0,0,2)
    if skills is not None and should_run:
        expected=(0,0,1)
    count = (1 + (skills or 0)) if should_run else 0
    assert len(calls)==count and words(data,3)==expected
    # Check that an idle update cannot replay a committed list.
    for _ in range(5):
        step()
        assert len(calls)==count and words(data,3)==expected


def main():
    inputs=json.load(sys.stdin)
    assert len(inputs)==12
    count=0
    for item in inputs:
        worlds=(0x12000000,0,0x13010000) if item['kind']!='pet' else (0x12000000,0)
        for world in worlds:
            for result in (0x21567890,0):
                verify(**item,world=world,result=result)
                count+=1
    print('verified',count,'cases across',7*count,'simulated updates')


if __name__=='__main__':
    main()
