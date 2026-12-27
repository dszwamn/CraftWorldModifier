//! 真实进程的 `MemorySource` 实现。
//!
//! 只做进程内存读写，不含任何游戏知识 —— 游戏语义在 `ctw-game` 里。
//! 这样同一份读取代码既能跑真进程，也能跑 `MockMemory` 做离线差分。
//!
//! 两个跨 WOW64 的坑：
//!   * 枚举 32 位目标的模块必须带 `TH32CS_SNAPMODULE32`，否则快照为空。
//!   * 地址一律按 `u32` 传，但 Windows API 收 `*const c_void`；32 位地址在
//!     64 位进程里是有效地址，直接 `as usize` 即可，不要做符号扩展。

use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Diagnostics::Debug::{
    FlushInstructionCache, ReadProcessMemory, WriteProcessMemory,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Module32FirstW, Module32NextW, Process32FirstW, Process32NextW,
    MODULEENTRY32W, PROCESSENTRY32W, TH32CS_SNAPMODULE, TH32CS_SNAPMODULE32, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Memory::{
    VirtualAllocEx, VirtualFreeEx, VirtualProtectEx, VirtualQueryEx, MEMORY_BASIC_INFORMATION,
    MEM_COMMIT, MEM_PRIVATE, MEM_RELEASE, MEM_RESERVE, PAGE_EXECUTE_READWRITE, PAGE_GUARD,
    PAGE_PROTECTION_FLAGS, PAGE_READWRITE,
};
use windows_sys::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_INFORMATION,
    PROCESS_VM_OPERATION, PROCESS_VM_READ, PROCESS_VM_WRITE,
};

use crate::{MemError, MemorySource, Result};

// ntdll 的整进程挂起/恢复。windows-sys 没有导出这两个，手动声明。
#[link(name = "ntdll")]
extern "system" {
    fn NtSuspendProcess(process_handle: HANDLE) -> i32;
    fn NtResumeProcess(process_handle: HANDLE) -> i32;
}

/// `PROCESS_SUSPEND_RESUME`
const PROCESS_SUSPEND_RESUME: u32 = 0x0800;

/// 挂起目标进程所有线程的守卫。
///
/// 原实现是手工 `_suspend` / `_resume` 配对；这里用 RAII，
/// 中途 panic 或提前 return 也不会把游戏一直挂着。
pub struct ProcessPause {
    handle: HANDLE,
}

impl Drop for ProcessPause {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            unsafe {
                NtResumeProcess(self.handle);
                CloseHandle(self.handle);
            }
        }
    }
}

fn wide_to_string(buffer: &[u16]) -> String {
    let end = buffer.iter().position(|c| *c == 0).unwrap_or(buffer.len());
    OsString::from_wide(&buffer[..end])
        .to_string_lossy()
        .into_owned()
}

/// 一个可写私有内存区域。
#[derive(Debug, Clone, Copy)]
pub struct Region {
    pub base: u32,
    pub size: u32,
}

fn find_u32_offsets(buffer: &[u8], needle: [u8; 4]) -> impl Iterator<Item = usize> + '_ {
    memchr::memchr_iter(needle[0], buffer)
        .filter(move |&index| buffer.get(index..index + needle.len()) == Some(needle.as_slice()))
}

#[cfg(test)]
mod scan_tests {
    use super::find_u32_offsets;

    #[test]
    fn optimized_scan_matches_naive_including_overlaps_and_partial_tail() {
        let buffers = [
            vec![],
            vec![1, 2, 3],
            vec![1, 1, 1, 1, 1, 1],
            vec![7, 1, 2, 3, 4, 8, 1, 2, 3, 4, 1, 2, 3],
        ];
        for bytes in buffers {
            for needle in [[1, 1, 1, 1], [1, 2, 3, 4], [0, 0, 0, 0], [7, 1, 2, 3]] {
                let expected: Vec<_> = bytes
                    .windows(4)
                    .enumerate()
                    .filter_map(|(index, value)| (value == needle).then_some(index))
                    .collect();
                assert_eq!(
                    find_u32_offsets(&bytes, needle).collect::<Vec<_>>(),
                    expected
                );
            }
        }
    }
}

/// 一个已附加的 32 位游戏进程。
pub struct LiveProcess {
    handle: HANDLE,
    pub pid: u32,
    pub base: u32,
    read_build: Option<u32>,
    write_override: bool,
}

// 句柄在 Drop 里关闭；进程间没有共享可变状态，Send 是安全的。
unsafe impl Send for LiveProcess {}

impl LiveProcess {
    /// 按 exe 名附加，并读出主模块基址。
    pub fn attach(exe: &str) -> Result<Self> {
        let pid = find_pid(exe).ok_or_else(|| MemError::Io(format!("未找到进程 {exe}")))?;
        let base = module_base(pid, exe)
            .ok_or_else(|| MemError::Io(format!("PID {pid} 存在，但读不到主模块基址")))?;

        let read_access = PROCESS_QUERY_INFORMATION | PROCESS_VM_READ;
        let handle = unsafe { OpenProcess(read_access, 0, pid) };
        if handle.is_null() {
            let error = std::io::Error::last_os_error();
            return Err(MemError::Io(format!("OpenProcess 读取失败（PID {pid}）：{error}")));
        }
        let mut process = Self {
            handle,
            pid,
            base,
            read_build: None,
            write_override: false,
        };
        // Match the loaded image, even if Steam has already replaced the on-disk file.
        if exe.eq_ignore_ascii_case("CraftWorld.exe") {
            process.read_build = crate::read_build::loaded_build(|rva| {
                process
                    .read_bytes(base.checked_add(rva)?, 24)
                    .ok()?
                    .try_into()
                    .ok()
            });
            if process.read_build.is_some() && !crate::supports_steam_write(process.read_build) {
                return Ok(process);
            }
        }
        let access = read_access | PROCESS_VM_WRITE | PROCESS_VM_OPERATION;
        let full = unsafe { OpenProcess(access, 0, pid) };
        if full.is_null() {
            let error = std::io::Error::last_os_error();
            return Err(MemError::Io(format!("OpenProcess 编辑失败（PID {pid}）：{error}")));
        }
        unsafe {
            CloseHandle(process.handle);
        }
        process.handle = full;
        Ok(process)
    }

    pub fn read_only_build(&self) -> Option<u32> {
        self.read_build
    }

    /// Enable a narrowly reviewed write path without changing the global
    /// Steam write policy. Callers must supply the exact build they reviewed.
    pub fn allow_write_for_build(&mut self, build: u32) -> Result<()> {
        if self.read_build != Some(build) {
            return Err(MemError::Io("当前进程版本与专用写入通道不符".into()));
        }
        let access = PROCESS_QUERY_INFORMATION | PROCESS_VM_READ | PROCESS_VM_WRITE | PROCESS_VM_OPERATION;
        let full = unsafe { OpenProcess(access, 0, self.pid) };
        if full.is_null() {
            return Err(MemError::Io(format!(
                "OpenProcess 写入权限失败（PID {}）",
                self.pid
            )));
        }
        unsafe { CloseHandle(self.handle) };
        self.handle = full;
        self.write_override = true;
        Ok(())
    }

    fn require_write_support(&self) -> Result<()> {
        if !self.write_override && !crate::supports_steam_write(self.read_build) {
            return Err(MemError::Io(match self.read_build {
                Some(build) => format!("Steam 构建 {build} 尚未开放写入"),
                None => "无法确认游戏构建，已阻止写入".to_string(),
            }));
        }
        Ok(())
    }

    /// 进程可执行文件全路径，用于版本判别。
    pub fn image_path(&self) -> Option<String> {
        let mut buffer = vec![0u16; 1024];
        let mut size = buffer.len() as u32;
        let ok = unsafe {
            QueryFullProcessImageNameW(
                self.handle,
                PROCESS_NAME_WIN32,
                buffer.as_mut_ptr(),
                &mut size,
            )
        };
        if ok == 0 {
            return None;
        }
        Some(wide_to_string(&buffer[..size as usize]))
    }

    /// 枚举**可写的私有已提交**区域。
    ///
    /// 游戏的时间/速度对象只在堆上，扫描这些区域就够了；跳过只读、镜像和
    /// 有 PAGE_GUARD 的区域，能省掉大部分遍历。
    pub fn writable_private_regions(&self) -> Vec<Region> {
        let mut regions = Vec::new();
        let mut address: usize = 0x1_0000;
        let limit: usize = 0x8000_0000;
        while address < limit {
            let mut info: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
            let queried = unsafe {
                VirtualQueryEx(
                    self.handle,
                    address as *const core::ffi::c_void,
                    &mut info,
                    std::mem::size_of::<MEMORY_BASIC_INFORMATION>(),
                )
            };
            if queried == 0 {
                address += 0x1_0000;
                continue;
            }
            let base = info.BaseAddress as usize;
            let size = info.RegionSize;
            let next = base.saturating_add(size);
            if next <= address {
                address += 0x1000;
                continue;
            }
            let protect = info.Protect as u32;
            let writable = matches!(protect & 0xFF, 0x04 | 0x08 | 0x40 | 0x80);
            if info.State == MEM_COMMIT
                && info.Type == MEM_PRIVATE
                && (protect & PAGE_GUARD) == 0
                && writable
                && size >= 4
            {
                regions.push(Region {
                    base: base as u32,
                    size: size as u32,
                });
            }
            address = next;
        }
        regions
    }

    /// 在可写私有区域里搜索一个 u32 值（虚表指针就是这么找的）。
    ///
    /// 分块读，块之间留 3 字节重叠，避免签名正好跨在块边界上被漏掉。
    pub fn scan_u32(&self, value: u32) -> Vec<u32> {
        let needle = value.to_le_bytes();
        let mut hits = Vec::new();
        const CHUNK: u32 = 1 << 20;
        for region in self.writable_private_regions() {
            let mut offset: u32 = 0;
            while offset < region.size {
                let remaining = region.size - offset;
                let len = CHUNK.min(remaining);
                let read_len = (len + 3).min(remaining);
                let addr = region.base.wrapping_add(offset);
                if let Ok(buffer) = self.read(addr, read_len as usize) {
                    for index in find_u32_offsets(&buffer, needle) {
                        hits.push(addr.wrapping_add(index as u32));
                    }
                }
                offset = offset.saturating_add(len);
            }
        }
        hits
    }
    /// 直接读写目标进程（不经过 Memory 的日志层）。
    pub fn read_bytes(&self, address: u32, len: usize) -> Result<Vec<u8>> {
        MemorySource::read(self, address, len)
    }

    /// 直接写目标进程（不经过 Memory 的日志层）。
    pub fn write_bytes(&mut self, address: u32, bytes: &[u8]) -> Result<()> {
        MemorySource::write(self, address, bytes)
    }

    /// 在目标进程里分配一块可读写可执行的内存（code cave）。
    /// 挂起目标进程所有线程，返回的守卫在 Drop 时自动恢复。
    ///
    /// 改游戏指令前必须先挂起：5 字节的跳转如果被 CPU 取到一半，
    /// 会执行到拼接出来的垃圾指令上。
    pub fn suspend(&self) -> Result<ProcessPause> {
        self.require_write_support()?;
        let handle = unsafe {
            OpenProcess(
                PROCESS_SUSPEND_RESUME | PROCESS_QUERY_INFORMATION,
                0,
                self.pid,
            )
        };
        if handle.is_null() {
            return Err(MemError::Io(
                "OpenProcess(PROCESS_SUSPEND_RESUME) 失败".to_string(),
            ));
        }
        let status = unsafe { NtSuspendProcess(handle) };
        if status != 0 {
            unsafe { CloseHandle(handle) };
            return Err(MemError::Io(format!("NtSuspendProcess 返回 {status}")));
        }
        Ok(ProcessPause { handle })
    }

    ///
    /// 这是 hook 子系统的第一步：先要有一块能放 shellcode 的地方。
    /// 返回的地址是目标进程内的虚拟地址。
    pub fn allocate_executable(&self, size: usize) -> Result<u32> {
        self.allocate_region(size, PAGE_EXECUTE_READWRITE)
    }

    /// Non-executable storage for short-lived game data such as map coordinates.
    pub fn allocate_data(&self, size: usize) -> Result<u32> {
        self.require_write_support()?;
        self.allocate_region(size, PAGE_READWRITE)
    }

    fn allocate_region(&self, size: usize, access: PAGE_PROTECTION_FLAGS) -> Result<u32> {
        if size == 0 || size > 0x10_0000 {
            return Err(MemError::Io(format!("分配大小不合理: {size}")));
        }
        let pointer = unsafe {
            VirtualAllocEx(
                self.handle,
                core::ptr::null(),
                size,
                MEM_COMMIT | MEM_RESERVE,
                access,
            )
        };
        if pointer.is_null() {
            return Err(MemError::Io("VirtualAllocEx 失败".to_string()));
        }
        Ok(pointer as usize as u32)
    }
    /// 释放由当前连接分配的临时内存。
    pub fn free(&self, address: u32) -> Result<()> {
        let ok = unsafe {
            VirtualFreeEx(
                self.handle,
                address as usize as *mut core::ffi::c_void,
                0,
                MEM_RELEASE,
            )
        };
        if ok == 0 {
            return Err(MemError::Io(format!("VirtualFreeEx 失败: 0x{address:X}")));
        }
        Ok(())
    }
    /// 改一段内存的保护属性，返回原来的属性。
    pub fn protect(&self, address: u32, size: usize, new_protect: u32) -> Result<u32> {
        let mut old: PAGE_PROTECTION_FLAGS = 0;
        let ok = unsafe {
            VirtualProtectEx(
                self.handle,
                address as usize as *const core::ffi::c_void,
                size,
                new_protect,
                &mut old,
            )
        };
        if ok == 0 {
            return Err(MemError::Io(format!(
                "VirtualProtectEx 失败: 0x{address:X}"
            )));
        }
        Ok(old)
    }

    /// Flush the target process instruction cache after changing executable bytes.
    pub fn flush_instruction_cache(&self, address: u32, size: usize) -> Result<()> {
        let ok = unsafe {
            FlushInstructionCache(
                self.handle,
                address as usize as *const core::ffi::c_void,
                size,
            )
        };
        if ok == 0 {
            return Err(MemError::Io(format!(
                "FlushInstructionCache 失败: 0x{address:X}"
            )));
        }
        Ok(())
    }
}
impl Drop for LiveProcess {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            unsafe { CloseHandle(self.handle) };
        }
    }
}

impl MemorySource for LiveProcess {
    fn read_build(&self) -> Option<u32> {
        self.read_build
    }

    fn write_override_enabled(&self) -> bool {
        self.write_override
    }

    fn writable_private_regions(&self) -> Vec<Region> {
        LiveProcess::writable_private_regions(self)
    }

    fn read(&self, addr: u32, len: usize) -> Result<Vec<u8>> {
        let mut buffer = vec![0u8; len];
        let mut read: usize = 0;
        let ok = unsafe {
            ReadProcessMemory(
                self.handle,
                addr as usize as *const core::ffi::c_void,
                buffer.as_mut_ptr() as *mut core::ffi::c_void,
                len,
                &mut read,
            )
        };
        if ok == 0 || read != len {
            return Err(MemError::Unmapped { addr, len });
        }
        Ok(buffer)
    }

    fn write(&mut self, addr: u32, bytes: &[u8]) -> Result<()> {
        self.require_write_support()?;
        let mut written: usize = 0;
        let ok = unsafe {
            WriteProcessMemory(
                self.handle,
                addr as usize as *const core::ffi::c_void,
                bytes.as_ptr() as *const core::ffi::c_void,
                bytes.len(),
                &mut written,
            )
        };
        if ok == 0 || written != bytes.len() {
            return Err(MemError::Unmapped {
                addr,
                len: bytes.len(),
            });
        }
        Ok(())
    }
}

/// 按进程名找 PID（大小写不敏感）。
pub fn find_pid(name: &str) -> Option<u32> {
    checked_pid(name).ok().flatten()
}

/// Offline file operations must distinguish enumeration failure from a closed game.
pub fn checked_pid(name: &str) -> std::io::Result<Option<u32>> {
    use windows_sys::Win32::Foundation::ERROR_NO_MORE_FILES;
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return Err(std::io::Error::last_os_error());
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut success = Process32FirstW(snapshot, &mut entry);
        let result = loop {
            if success == 0 {
                let error = std::io::Error::last_os_error();
                break if error.raw_os_error() == Some(ERROR_NO_MORE_FILES as i32) {
                    Ok(None)
                } else {
                    Err(error)
                };
            }
            if wide_to_string(&entry.szExeFile).eq_ignore_ascii_case(name) {
                break Ok(Some(entry.th32ProcessID));
            }
            success = Process32NextW(snapshot, &mut entry);
        };
        CloseHandle(snapshot);
        result
    }
}

/// 主模块基址。32 位目标 + 64 位调用方：两个标志都要。
/// 模块基址缓存：`CreateToolhelp32Snapshot(TH32CS_SNAPMODULE)` 对 WOW64
/// 目标要 ~2 秒（64 位调用方枚举 32 位模块列表），而基址在进程生命周期内不变。
/// 缓存后每条命令省掉约 2 秒。
static MODULE_BASE_CACHE: std::sync::OnceLock<
    std::sync::Mutex<std::collections::HashMap<(u32, String), u32>>,
> = std::sync::OnceLock::new();

fn module_base_cache() -> &'static std::sync::Mutex<std::collections::HashMap<(u32, String), u32>> {
    MODULE_BASE_CACHE.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}

/// 模块的基址与映像大小。用来区分「模块内的数据」和「堆上的对象」。
pub fn module_extent(pid: u32, module: &str) -> Option<(u32, u32)> {
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPMODULE | TH32CS_SNAPMODULE32, pid);
        if snapshot == INVALID_HANDLE_VALUE {
            return None;
        }
        let mut entry: MODULEENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<MODULEENTRY32W>() as u32;
        let mut found = None;
        if Module32FirstW(snapshot, &mut entry) != 0 {
            loop {
                if wide_to_string(&entry.szModule).eq_ignore_ascii_case(module) {
                    found = Some((entry.modBaseAddr as usize as u32, entry.modBaseSize));
                    break;
                }
                if Module32NextW(snapshot, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snapshot);
        found
    }
}

pub fn module_base(pid: u32, module: &str) -> Option<u32> {
    let key = (pid, module.to_ascii_lowercase());
    if let Ok(cache) = module_base_cache().lock() {
        if let Some(base) = cache.get(&key) {
            return Some(*base);
        }
    }
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPMODULE | TH32CS_SNAPMODULE32, pid);
        if snapshot == INVALID_HANDLE_VALUE {
            return None;
        }
        let mut entry: MODULEENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<MODULEENTRY32W>() as u32;

        let mut found = None;
        if Module32FirstW(snapshot, &mut entry) != 0 {
            loop {
                if wide_to_string(&entry.szModule).eq_ignore_ascii_case(module) {
                    found = Some(entry.modBaseAddr as usize as u32);
                    break;
                }
                if Module32NextW(snapshot, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snapshot);
        if let Some(base) = found {
            if let Ok(mut cache) = module_base_cache().lock() {
                cache.insert(key, base);
            }
        }
        found
    }
}
