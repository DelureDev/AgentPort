"""Offline diagnostics. Only initialize/getSession are sent to a fresh profile."""
import argparse
import asyncio
import base64
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import stat
import uuid

from . import AgentPort, AgentPortError, __version__

_FEATURES = ('activity', 'vision', 'webSearch', 'agentSessions', 'agentRuns', 'agentTeams',
             'agentTeamControls', 'reasoningEffort', 'longRuns', 'ultra',
             'tokenUsage', 'chatStorage', 'mcp', 'memory')
_ERRORS = {'core_unavailable', 'protocol_error', 'protocol_mismatch', 'storage',
           'profile_locked', 'unsupported_platform', 'client_closed'}


def _profile_path(app, profile):
    # Match dirs::data_local_dir. A missing/redirected location only prevents
    # cleanup; it never broadens the deletion scope or scans other profiles.
    if os.name == 'nt':
        root = os.environ.get('LOCALAPPDATA')
        if not root:
            return None
        root = Path(root)
    elif platform.system() == 'Darwin':
        root = Path.home() / 'Library' / 'Application Support'
    else:
        value = os.environ.get('XDG_DATA_HOME')
        root = Path(value) if value and Path(value).is_absolute() else Path.home() / '.local' / 'share'
    account = base64.urlsafe_b64encode(hashlib.sha256((app + '\0' + profile).encode()).digest()).decode().rstrip('=')
    return root / 'AgentPort' / 'oauth' / account


def _cleanup(path):
    if path is None:
        return 'unavailable'
    try:
        # Never traverse symlinks, Windows junctions or other reparse points.
        for parent in (path, *path.parents):
            info = parent.lstat()
            if stat.S_ISLNK(info.st_mode) or getattr(info, 'st_file_attributes', 0) & 0x400:
                return 'retained'
        entries = list(path.iterdir())
        if any(entry.name != 'session.lock' for entry in entries):
            return 'retained'
        for entry in entries:
            info = entry.lstat()
            if not stat.S_ISREG(info.st_mode) or info.st_size or getattr(info, 'st_file_attributes', 0) & 0x400:
                return 'retained'
        for entry in entries:
            entry.unlink()
        path.rmdir()
        return 'removed'
    except FileNotFoundError:
        return 'absent'
    except OSError:
        return 'retained'


async def diagnose(*, _factory=AgentPort, _timeout=10):
    app, profile = 'AgentPortDoctor', 'doctor-' + uuid.uuid4().hex
    path = _profile_path(app, profile)
    client = _factory(app, profile=profile)
    system = platform.system()
    machine = platform.machine().lower()
    report = {'sdkVersion': __version__, 'pythonVersion': platform.python_version(),
              'platform': system if system in ('Windows', 'Darwin', 'Linux') else 'other',
              'architecture': {'amd64': 'x64', 'x86_64': 'x64', 'arm64': 'arm64', 'aarch64': 'arm64'}.get(machine, 'other'),
              'status': 'failed', 'offline': True}
    try:
        async def probe():
            await client._start()
            # A fresh unique profile is signed out. Never sign in, list models,
            # configure providers/tools, refresh credentials or invoke a model.
            session = await client.get_session()
            if not isinstance(session, dict) or session.get('state') != 'signed-out':
                raise AgentPortError('unexpected_session')
        await asyncio.wait_for(probe(), _timeout)
        version = client._core_version
        report.update(status='passed', protocol=1,
                      coreVersion=version if isinstance(version, str) and re.fullmatch(r'[0-9]+\.[0-9]+\.[0-9]+(?:[-+][A-Za-z0-9.-]+)?', version) and len(version) <= 64 else 'unknown',
                      session='signed-out',
                      capabilities={key: isinstance(client._capabilities, dict) and client._capabilities.get(key) is True for key in _FEATURES})
    except asyncio.TimeoutError:
        report['error'] = 'timeout'
    except AgentPortError as error:
        report['error'] = error.code if error.code in _ERRORS else 'diagnostic_failed'
    except Exception:
        report['error'] = 'diagnostic_failed'
    finally:
        try:
            await client.close()
        except Exception:
            report['status'] = 'failed'
            report['error'] = 'shutdown_failed'
        report['profileCleanup'] = _cleanup(path)
    return report


def main(argv=None):
    parser = argparse.ArgumentParser(prog='agentport', description='Local AgentPort diagnostics; no account or model requests.')
    parser.add_argument('command', choices=['doctor'])
    parser.parse_args(argv)
    try:
        report = asyncio.run(diagnose())
    except KeyboardInterrupt:
        return 130
    except Exception:
        report = {'status': 'failed', 'error': 'diagnostic_failed'}
    print(json.dumps(report, sort_keys=True))
    return 0 if report['status'] == 'passed' else 1
