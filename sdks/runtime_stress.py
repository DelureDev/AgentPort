"""Opt-in installed Python/Core resource probe. Offline; never authenticates.

Four independent signed-out Cores each validate 250 synthetic PNG inputs. Samples
are observations, not universal leak thresholds. Local safety ceilings stop a
run above 512 MiB RSS or 4096 handles/fds per Core when observable.
"""
import asyncio
import base64
import json
import os
from pathlib import Path
import subprocess
import sys
import time
import uuid

PNG = base64.b64decode('iVBORw0KGgoAAAANSUhEUgAAAAQAAAAECAYAAACp8Z5+AAAAAXNSR0IArs4c6QAAAARnQU1BAACxjwv8YQUAAAAJcEhZcwAADsMAAA7DAcdvqGQAAAAMSURBVBhXY2CgHAAAAEQAAX05j8EAAAAASUVORK5CYII=')
RSS_LIMIT = 512 * 1024 * 1024
RESOURCE_LIMIT = 4096


def sample(pid):
    """Best-effort current RSS and handle/fd count; never emits identifiers."""
    rss = resources = None
    try:
        if os.name == 'nt':
            import ctypes
            from ctypes import wintypes
            class Counters(ctypes.Structure):
                _fields_ = [('cb', wintypes.DWORD), ('faults', wintypes.DWORD)] + [(name, ctypes.c_size_t) for name in ('peak', 'working', 'pool_peak', 'pool', 'nonpaged_peak', 'nonpaged', 'pagefile', 'pagefile_peak')]
            kernel = ctypes.WinDLL('kernel32', use_last_error=True)
            kernel.OpenProcess.argtypes = [wintypes.DWORD, wintypes.BOOL, wintypes.DWORD]
            kernel.OpenProcess.restype = wintypes.HANDLE
            kernel.CloseHandle.argtypes = [wintypes.HANDLE]
            kernel.GetProcessHandleCount.argtypes = [wintypes.HANDLE, ctypes.POINTER(wintypes.DWORD)]
            psapi = ctypes.WinDLL('psapi')
            psapi.GetProcessMemoryInfo.argtypes = [wintypes.HANDLE, ctypes.POINTER(Counters), wintypes.DWORD]
            handle = kernel.OpenProcess(0x1000 | 0x10, False, pid)
            if handle:
                try:
                    counters = Counters(); counters.cb = ctypes.sizeof(counters)
                    if psapi.GetProcessMemoryInfo(handle, ctypes.byref(counters), counters.cb): rss = counters.working
                    count = wintypes.DWORD()
                    if kernel.GetProcessHandleCount(handle, ctypes.byref(count)): resources = count.value
                finally: kernel.CloseHandle(handle)
        elif sys.platform.startswith('linux'):
            for line in Path(f'/proc/{pid}/status').read_text().splitlines():
                if line.startswith('VmRSS:'): rss = int(line.split()[1]) * 1024
            resources = len(list(Path(f'/proc/{pid}/fd').iterdir()))
        elif sys.platform == 'darwin':
            import ctypes
            result = subprocess.run(['/bin/ps', '-o', 'rss=', '-p', str(pid)], capture_output=True, check=True, timeout=5)
            rss = int(result.stdout.strip()) * 1024
            lib = ctypes.CDLL('/usr/lib/libproc.dylib')
            lib.proc_pidinfo.argtypes = [ctypes.c_int, ctypes.c_int, ctypes.c_uint64, ctypes.c_void_p, ctypes.c_int]
            size = lib.proc_pidinfo(pid, 1, 0, None, 0)
            if size > 0:
                buffer = ctypes.create_string_buffer(size)
                used = lib.proc_pidinfo(pid, 1, 0, buffer, size)
                if used > 0: resources = used // 8  # proc_fdinfo: uint32 fd + uint32 type
    except (OSError, ValueError, subprocess.SubprocessError):
        pass
    return {'rssBytes': rss, 'handlesOrFds': resources}


def check_sample(value):
    if value['rssBytes'] is not None and value['rssBytes'] > RSS_LIMIT:
        raise RuntimeError('RSS safety ceiling exceeded')
    if value['handlesOrFds'] is not None and value['handlesOrFds'] > RESOURCE_LIMIT:
        raise RuntimeError('Handle/fd safety ceiling exceeded')


def aggregate(rows):
    result = {}
    for key in ('rssBytes', 'handlesOrFds'):
        values = [row[key] for row in rows if row[key] is not None]
        result[key] = {'observedProcesses': len(values), 'sum': sum(values) if values else None,
                       'min': min(values) if values else None, 'max': max(values) if values else None}
    return result


async def together(operations):
    """Cancel and drain siblings before closing their shared client resources."""
    tasks = [asyncio.create_task(operation) for operation in operations]
    try:
        return await asyncio.gather(*tasks)
    finally:
        for task in tasks:
            if not task.done(): task.cancel()
        await asyncio.gather(*tasks, return_exceptions=True)


async def exercise(*, _timeout=120):
    from agentport import AgentPort, AgentPortError
    clients = []
    async def expect(operation, code):
        try: await operation
        except AgentPortError as error:
            if error.code == code: return
            raise RuntimeError('Unexpected safe error code') from None
        raise RuntimeError('Expected operation refusal')
    async def body():
        profiles = ['resources-' + uuid.uuid4().hex for _ in range(4)]
        clients.extend(AgentPort('AgentPort offline resource QA', profile=name) for name in profiles)
        states = await together(client.get_session() for client in clients)
        if any(state['state'] != 'signed-out' for state in states): raise RuntimeError('Expected fresh signed-out profile')
        if len({client._process.pid for client in clients}) != 4: raise RuntimeError('Expected independent Cores')
        # Probe each lock while all four independent profiles remain open.
        for profile in profiles:
            other = AgentPort('AgentPort offline resource QA', profile=profile)
            clients.append(other)
            try: await expect(other.get_session(), 'profile_locked')
            finally: await other.close()
        primary = clients[:4]
        samples = {key: [] for key in ('warm', 'mid', 'end')}
        async def worker(client):
            for n in range(250):
                await expect(client.inspect_image(PNG, 'synthetic offline validation'), 'reauth_required')
                if n % 10 == 0:
                    await expect(client.inspect_image(bytes([255,216,255]), 'invalid synthetic input'), 'invalid_image')
                if (await client.get_session())['state'] != 'signed-out': raise RuntimeError('Session changed')
                if n + 1 in (20, 125, 250):
                    value = sample(client._process.pid)
                    check_sample(value)
                    samples[{20:'warm',125:'mid',250:'end'}[n+1]].append(value)
        await together(worker(client) for client in primary)
        for client, profile in zip(primary, profiles):
            await client.close()
            reopened = AgentPort('AgentPort offline resource QA', profile=profile)
            clients.append(reopened)
            if (await reopened.get_session())['state'] != 'signed-out': raise RuntimeError('Reopen failed')
            await reopened.close()
        return {'processes':4, 'validImageRefusals':1000, 'invalidImageRefusals':100, 'loopSessionReads':1000,
                'lockRefusals':4, 'reopens':4, 'samples':{key:aggregate(rows) for key,rows in samples.items()},
                'safetyCeilings':{'rssBytesPerCore':RSS_LIMIT,'handlesOrFdsPerCore':RESOURCE_LIMIT}}
    try:
        return await asyncio.wait_for(body(), _timeout)
    finally:
        # Includes initialization/lock/reopen failures; reap every owned subprocess.
        try: await asyncio.wait_for(asyncio.gather(*(client.close() for client in clients), return_exceptions=True), 12)
        finally:
            processes = [client._process for client in clients if client._process is not None]
            for process in processes:
                if process.returncode is None:
                    try: process.kill()
                    except ProcessLookupError: pass
            if processes: await asyncio.wait_for(asyncio.gather(*(process.wait() for process in processes)), 5)


def main():
    start = time.monotonic()
    try:
        result = asyncio.run(exercise())
    except Exception:
        print(json.dumps({'status':'failed','error':'offline_runtime_stress_failed'}))
        return 1
    result.update(status='passed', elapsedMs=round((time.monotonic()-start)*1000), offline=True,
                  interpretation='Observed samples only; no universal memory or leak threshold established')
    print(json.dumps(result, sort_keys=True))
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
