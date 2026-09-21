"""Client for the injected Craft The World runtime bridge.

The protocol is intentionally local and small: one tab-separated command per
pipe connection and one tab-separated reply.  Game operations themselves are
always executed by the injected DLL on the game render thread.
"""
from __future__ import annotations

import ctypes
from ctypes import wintypes
import os


PIPE_NAME = r"\\.\pipe\CTWRuntimeV1"
_MAX_REPLY = 1024
_INVALID_HANDLE_VALUE = ctypes.c_void_p(-1).value
_GENERIC_READ = 0x80000000
_GENERIC_WRITE = 0x40000000
_OPEN_EXISTING = 3


class RuntimeBridgeError(RuntimeError):
    """The injected runtime could not process a local bridge request."""


def _kernel32():
    if os.name != "nt":
        raise RuntimeBridgeError("运行时桥接仅支持 Windows")
    kernel = ctypes.WinDLL("kernel32", use_last_error=True)
    kernel.WaitNamedPipeW.argtypes = (wintypes.LPCWSTR, wintypes.DWORD)
    kernel.WaitNamedPipeW.restype = wintypes.BOOL
    kernel.CreateFileW.argtypes = (
        wintypes.LPCWSTR, wintypes.DWORD, wintypes.DWORD, wintypes.LPVOID,
        wintypes.DWORD, wintypes.DWORD, wintypes.HANDLE,
    )
    kernel.CreateFileW.restype = wintypes.HANDLE
    kernel.WriteFile.argtypes = (
        wintypes.HANDLE, wintypes.LPCVOID, wintypes.DWORD,
        ctypes.POINTER(wintypes.DWORD), wintypes.LPVOID,
    )
    kernel.WriteFile.restype = wintypes.BOOL
    kernel.ReadFile.argtypes = (
        wintypes.HANDLE, wintypes.LPVOID, wintypes.DWORD,
        ctypes.POINTER(wintypes.DWORD), wintypes.LPVOID,
    )
    kernel.ReadFile.restype = wintypes.BOOL
    kernel.CloseHandle.argtypes = (wintypes.HANDLE,)
    kernel.CloseHandle.restype = wintypes.BOOL
    return kernel


def request(command: str, *arguments: object, timeout_ms: int = 3000) -> dict:
    """Send one verified runtime command and return its game-thread result."""
    action = str(command or "").strip()
    if not action or any("\t" in str(value) or "\n" in str(value) for value in arguments):
        raise RuntimeBridgeError("运行时命令格式无效")

    kernel = _kernel32()
    if not kernel.WaitNamedPipeW(PIPE_NAME, int(timeout_ms)):
        raise RuntimeBridgeError("未检测到已注入的 Lua 运行时，请先连接游戏")

    handle = kernel.CreateFileW(
        PIPE_NAME, _GENERIC_READ | _GENERIC_WRITE, 0, None,
        _OPEN_EXISTING, 0, None,
    )
    if handle == _INVALID_HANDLE_VALUE:
        raise RuntimeBridgeError("无法连接游戏内运行时")

    try:
        payload = ("\t".join([action, *(str(value) for value in arguments)]) + "\n").encode("utf-8")
        written = wintypes.DWORD()
        buffer = ctypes.create_string_buffer(payload)
        if not kernel.WriteFile(handle, buffer, len(payload), ctypes.byref(written), None):
            raise RuntimeBridgeError("无法发送运行时命令")

        reply_buffer = ctypes.create_string_buffer(_MAX_REPLY)
        received = wintypes.DWORD()
        if not kernel.ReadFile(handle, reply_buffer, _MAX_REPLY - 1, ctypes.byref(received), None):
            raise RuntimeBridgeError("游戏内运行时未返回结果")
        pieces = reply_buffer.raw[:received.value].decode("utf-8", errors="replace").rstrip("\r\n").split("\t", 2)
        if len(pieces) != 3:
            raise RuntimeBridgeError("游戏内运行时返回了无效结果")
        ok, raw_value, message = pieces
        try:
            value = int(raw_value)
        except ValueError:
            value = None
        result = {"ok": ok == "OK", "value": value, "message": message, "source": "runtime_bridge"}
        if not result["ok"]:
            result["error"] = message
        return result
    finally:
        kernel.CloseHandle(handle)


def status() -> dict:
    return request("status")


def add_exp(amount: int) -> dict:
    return request("add_exp", int(amount))


def set_mana(value: float) -> dict:
    return request("set_mana", float(value))


def set_time(value: float) -> dict:
    return request("set_time", float(value))


def get_gold() -> dict:
    return request("get_gold")


def set_gold(value: int) -> dict:
    return request("set_gold", int(value))


def get_time() -> dict:
    return request("get_time")


def get_wave_countdown() -> dict:
    return request("get_wave_countdown")


def set_wave_countdown(seconds: int) -> dict:
    return request("set_wave_countdown", int(seconds))


def get_resource_count(resource_id: int) -> dict:
    return request("get_resource", int(resource_id))


def change_resource_count(resource_id: int, delta: int) -> dict:
    return request("change_resource", int(resource_id), int(delta))
