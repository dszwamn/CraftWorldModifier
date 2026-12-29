//! Win32 process attachment and read/write helpers for CraftWorld.exe.

use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Diagnostics::Debug::{ReadProcessMemory, WriteProcessMemory};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Module32FirstW, Module32NextW, Process32FirstW, Process32NextW,
    MODULEENTRY32W, PROCESSENTRY32W, TH32CS_SNAPMODULE, TH32CS_SNAPMODULE32, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Memory::{
    VirtualAllocEx, VirtualFreeEx, VirtualProtectEx, MEM_COMMIT, MEM_RELEASE, MEM_RESERVE,
    PAGE_EXECUTE_READWRITE,
};
use windows_sys::Win32::System::Diagnostics::Debug::FlushInstructionCache;
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_SUSPEND_RESUME, PROCESS_VM_OPERATION,
    PROCESS_VM_READ, PROCESS_VM_WRITE,
};

#[link(name = "ntdll")]
extern "system" {
    fn NtSuspendProcess(process_handle: HANDLE) -> i32;
    fn NtResumeProcess(process_handle: HANDLE) -> i32;
}

const ACCESS_FLAGS: u32 =
    PROCESS_VM_READ | PROCESS_VM_WRITE | PROCESS_VM_OPERATION | PROCESS_QUERY_INFORMATION | PROCESS_SUSPEND_RESUME;

struct HandleGuard(HANDLE);
impl Drop for HandleGuard {
    fn drop(&mut self) {
        unsafe {
            if !self.0.is_null() && self.0 != INVALID_HANDLE_VALUE {
                CloseHandle(self.0);
            }
        }
    }
}

pub fn find_process_by_name(name: &str) -> Option<u32> {
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE || snap.is_null() {
            return None;
        }
        let _guard = HandleGuard(snap);
        let mut pe: PROCESSENTRY32W = std::mem::zeroed();
        pe.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        if Process32FirstW(snap, &mut pe) == 0 {
            return None;
        }
        loop {
            let len = pe.szExeFile.iter().position(|&c| c == 0).unwrap_or(pe.szExeFile.len());
            let cur = OsString::from_wide(&pe.szExeFile[..len]).to_string_lossy().into_owned();
            if cur.eq_ignore_ascii_case(name) {
                return Some(pe.th32ProcessID);
            }
            if Process32NextW(snap, &mut pe) == 0 {
                return None;
            }
        }
    }
}

fn module_base(pid: u32, module_name: &str) -> Option<u32> {
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPMODULE | TH32CS_SNAPMODULE32, pid);
        if snap == INVALID_HANDLE_VALUE || snap.is_null() {
            return None;
        }
        let _guard = HandleGuard(snap);
        let mut me: MODULEENTRY32W = std::mem::zeroed();
        me.dwSize = std::mem::size_of::<MODULEENTRY32W>() as u32;
        if Module32FirstW(snap, &mut me) == 0 {
            return None;
        }
        loop {
            let len = me.szModule.iter().position(|&c| c == 0).unwrap_or(me.szModule.len());
            let cur = OsString::from_wide(&me.szModule[..len]).to_string_lossy().into_owned();
            if cur.eq_ignore_ascii_case(module_name) {
                return Some(me.modBaseAddr as usize as u32);
            }
            if Module32NextW(snap, &mut me) == 0 {
                return None;
            }
        }
    }
}

pub struct LiveProcess {
    pub pid: u32,
    pub base: u32,
    pub handle: HANDLE,
}

impl LiveProcess {
    pub fn attach(pid: u32) -> Result<Self, String> {
        unsafe {
            let handle = OpenProcess(ACCESS_FLAGS, 0, pid);
            if handle.is_null() {
                return Err(format!("无法打开进程 PID={pid}（请与游戏保持相同权限级别运行）"));
            }
            let base = module_base(pid, "CraftWorld.exe").ok_or_else(|| {
                CloseHandle(handle);
                "找不到 CraftWorld.exe 模块基址".to_string()
            })?;
            Ok(Self { pid, base, handle })
        }
    }

    pub fn read_bytes(&self, address: u32, len: usize) -> Result<Vec<u8>, String> {
        if len == 0 {
            return Ok(Vec::new());
        }
        let mut buf = vec![0u8; len];
        let mut got: usize = 0;
        let ok = unsafe {
            ReadProcessMemory(
                self.handle,
                address as usize as *const std::ffi::c_void,
                buf.as_mut_ptr() as *mut std::ffi::c_void,
                len,
                &mut got,
            )
        };
        if ok == 0 || got != len {
            return Err(format!("读取内存失败 @ 0x{address:08X} ({got}/{len})"));
        }
        Ok(buf)
    }

    pub fn write_bytes(&self, address: u32, bytes: &[u8]) -> Result<(), String> {
        if bytes.is_empty() {
            return Ok(());
        }
        let mut written: usize = 0;
        let ok = unsafe {
            WriteProcessMemory(
                self.handle,
                address as usize as *mut std::ffi::c_void,
                bytes.as_ptr() as *const std::ffi::c_void,
                bytes.len(),
                &mut written,
            )
        };
        if ok == 0 || written != bytes.len() {
            return Err(format!("写入内存失败 @ 0x{address:08X} ({written}/{})", bytes.len()));
        }
        Ok(())
    }

    pub fn read_u32(&self, address: u32) -> Result<u32, String> {
        let b = self.read_bytes(address, 4)?;
        Ok(u32::from_le_bytes(b[..4].try_into().unwrap()))
    }

    pub fn read_i32(&self, address: u32) -> Result<i32, String> {
        Ok(self.read_u32(address)? as i32)
    }

    pub fn read_f32(&self, address: u32) -> Result<f32, String> {
        let b = self.read_bytes(address, 4)?;
        Ok(f32::from_le_bytes(b[..4].try_into().unwrap()))
    }

    pub fn write_u32(&self, address: u32, value: u32) -> Result<(), String> {
        self.write_bytes(address, &value.to_le_bytes())
    }

    pub fn write_i32(&self, address: u32, value: i32) -> Result<(), String> {
        self.write_u32(address, value as u32)
    }

    pub fn write_f32(&self, address: u32, value: f32) -> Result<(), String> {
        self.write_bytes(address, &value.to_le_bytes())
    }

    pub fn allocate_executable(&self, size: usize) -> Result<u32, String> {
        let p = unsafe { VirtualAllocEx(self.handle, std::ptr::null(), size, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE) };
        if p.is_null() {
            return Err("VirtualAllocEx 失败".into());
        }
        Ok(p as usize as u32)
    }

    pub fn free(&self, address: u32) -> Result<(), String> {
        let ok = unsafe { VirtualFreeEx(self.handle, address as usize as *mut std::ffi::c_void, 0, MEM_RELEASE) };
        if ok == 0 {
            return Err(format!("VirtualFreeEx 失败 @ {address:#X}"));
        }
        Ok(())
    }

    pub fn protect(&self, address: u32, size: usize, new_protect: u32) -> Result<u32, String> {
        let mut old: u32 = 0;
        let ok = unsafe { VirtualProtectEx(self.handle, address as usize as *const std::ffi::c_void, size, new_protect, &mut old) };
        if ok == 0 {
            return Err(format!("VirtualProtectEx 失败 @ {address:#X}"));
        }
        Ok(old)
    }

    pub fn flush(&self, address: u32) -> Result<(), String> {
        let ok = unsafe { FlushInstructionCache(self.handle, address as usize as *const std::ffi::c_void, 64) };
        if ok == 0 {
            return Err("FlushInstructionCache 失败".into());
        }
        Ok(())
    }

    pub fn write_protected_bytes(&self, address: u32, bytes: &[u8]) -> Result<(), String> {
        let old = self.protect(address, bytes.len(), PAGE_EXECUTE_READWRITE)?;
        let w = self.write_bytes(address, bytes);
        let _ = self.protect(address, bytes.len(), old);
        w?;
        self.flush(address)?;
        if self.read_bytes(address, bytes.len())? != bytes {
            return Err("写入后读回字节不一致".into());
        }
        Ok(())
    }

    pub fn pause(&self) -> Result<ProcessPause, String> {
        let h = unsafe { OpenProcess(PROCESS_SUSPEND_RESUME | PROCESS_QUERY_INFORMATION, 0, self.pid) };
        if h.is_null() {
            return Err("无法获取挂起权限".into());
        }
        let st = unsafe { NtSuspendProcess(h) };
        if st != 0 {
            unsafe { CloseHandle(h) };
            return Err(format!("NtSuspendProcess 失败 {st}"));
        }
        Ok(ProcessPause { handle: h })
    }
}

pub struct ProcessPause {
    handle: HANDLE,
}
impl Drop for ProcessPause {
    fn drop(&mut self) {
        unsafe {
            if !self.handle.is_null() {
                NtResumeProcess(self.handle);
                CloseHandle(self.handle);
            }
        }
    }
}

impl Drop for LiveProcess {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.handle);
        }
    }
}
