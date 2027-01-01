"""Stage deluredev-agentport wheels locally; no registry, download or upload route.

python sdks/stage_python.py PACKAGES OUTPUT [--local] [--smoke]
OUTPUT must not exist. Use only a fresh venv: import agentport and the agentport
CLI intentionally remain shared with the original GitHub distribution.
"""
import argparse
import base64
import copy
import csv
from email.parser import BytesParser
from hashlib import sha256
import io
import json
import os
from pathlib import Path
import stat
import subprocess
import sys
import tempfile
import zipfile

import package_release as release
from verify_install import host_rid

NAME = 'deluredev-agentport'
NORMALIZED = 'deluredev_agentport'
ENTRYPOINT = b'[console_scripts]\nagentport = agentport._doctor:main\n'


def require(value, message):
    if not value: raise ValueError(message)


def safe_path(path):
    path = Path(path).absolute()
    # Inspect the original spelling first: normalizing '..' must never hide
    # an existing symlink or Windows junction in a traversed ancestor.
    for component in (path, *path.parents):
        try:
            info = component.lstat()
        except FileNotFoundError:
            continue
        require(not stat.S_ISLNK(info.st_mode) and not getattr(info, 'st_file_attributes', 0) & 0x400, 'Linked path refused')
    # Containment is meaningful only on canonical paths, including missing leaves.
    return path.resolve(strict=False)


def record(entries, record_name):
    text = io.StringIO(newline='')
    writer = csv.writer(text, lineterminator='\n')
    for name, (_, data) in sorted(entries.items()):
        if name != record_name:
            digest = base64.urlsafe_b64encode(sha256(data).digest()).rstrip(b'=').decode()
            writer.writerow([name, 'sha256='+digest, str(len(data))])
    writer.writerow([record_name, '', ''])
    return text.getvalue().encode()


def read_wheel(path, rid):
    """Strict allowlist, source RECORD validation; never extract archive paths."""
    info = f'agentport-{release.PY_VER}.dist-info'
    expected = {'agentport/'+name for name in ['__init__.py','__main__.py','_doctor.py','bin/'+release.executable(rid)]}
    expected.update(info+'/'+name for name in ['METADATA','WHEEL','RECORD','entry_points.txt','licenses/LICENSE','licenses/'+release.NOTICES])
    entries = {}
    with zipfile.ZipFile(path) as archive:
        require(len(archive.infolist()) == len(expected) and set(archive.namelist()) == expected, 'Unexpected or duplicate wheel entries')
        for entry in archive.infolist():
            require(stat.S_IFMT(entry.external_attr >> 16) == stat.S_IFREG and not entry.flag_bits & 1 and entry.file_size <= 128*1024*1024, 'Unsafe wheel member')
            entries[entry.filename] = (copy.copy(entry), archive.read(entry))
    metadata = BytesParser().parsebytes(entries[info+'/METADATA'][1])
    require(metadata.get_all('Name') == ['agentport'] and metadata.get_all('Version') == [release.PY_VER], 'Unexpected wheel identity')
    require(not metadata.get_all('Requires-Dist'), 'Unexpected runtime dependency')
    require(metadata.get_all('License-File') == ['LICENSE', release.NOTICES], 'Unexpected license metadata')
    wheel = BytesParser().parsebytes(entries[info+'/WHEEL'][1])
    require(wheel.get_all('Tag') == ['py3-none-'+release.TARGETS[rid]] and wheel.get_all('Root-Is-Purelib') == ['false'], 'Unexpected wheel target')
    require(entries[info+'/entry_points.txt'][1] == ENTRYPOINT, 'Unexpected entry point')
    rows = list(csv.reader(io.StringIO(entries[info+'/RECORD'][1].decode('utf8'))))
    require(all(len(row)==3 for row in rows) and len(rows)==len(expected) and {row[0] for row in rows}==expected, 'Invalid RECORD inventory')
    for name, digest, size in rows:
        if name == info+'/RECORD':
            require(digest == size == '', 'Invalid RECORD self entry')
        else:
            data = entries[name][1]
            expected_hash = base64.urlsafe_b64encode(sha256(data).digest()).rstrip(b'=').decode()
            require(digest == 'sha256='+expected_hash and size == str(len(data)), 'Wheel RECORD mismatch')
    return entries


def renamed(entries):
    old = f'agentport-{release.PY_VER}.dist-info/'
    new = f'{NORMALIZED}-{release.PY_VER}.dist-info/'
    result = {}
    for name, (entry, data) in entries.items():
        target = new+name[len(old):] if name.startswith(old) else name
        entry = copy.copy(entry); entry.filename = target
        if name == old+'METADATA':
            header, separator, body = data.partition(b'\n\n')
            require(separator and header.split(b'\n').count(b'Name: agentport') == 1, 'Unexpected METADATA serialization')
            data = b'\n'.join(b'Name: '+NAME.encode() if line == b'Name: agentport' else line for line in header.split(b'\n'))+separator+body
        result[target] = (entry, data)
    record_name = new+'RECORD'
    result[record_name] = (result[record_name][0], record(result, record_name))
    return result


def stage(packages, output, *, local=False):
    packages, output = safe_path(packages), safe_path(output)
    require(not output.exists(), 'Choose a new staging directory')
    require(packages not in output.parents, 'Output must be outside input packages')
    # Ordinary verified inputs only. Verification remains the project authority.
    require(packages.is_dir() and all(safe_path(p).is_file() for p in packages.iterdir()), 'Expected ordinary input files')
    rids = [host_rid()] if local else list(release.TARGETS)
    if local: release.verify_local(packages, rids[0])
    else: release.verify(packages)
    staged = {}
    for rid in rids:
        staged[f'{NORMALIZED}-{release.PY_VER}-py3-none-{release.TARGETS[rid]}.whl'] = renamed(read_wheel(packages/release.wheel(rid), rid))
    output.mkdir(parents=True, exist_ok=False)
    for name, entries in staged.items():
        with zipfile.ZipFile(output/name, 'x') as archive:
            for entry, data in entries.values(): archive.writestr(entry, data)
    (output/'SHA256SUMS').write_text(release.checksums(output), encoding='ascii', newline='\n')
    return output


def smoke(output):
    """Fresh venv only; no coexistence with the original agentport distribution."""
    rid = host_rid()
    wheel = output/f'{NORMALIZED}-{release.PY_VER}-py3-none-{release.TARGETS[rid]}.whl'
    require(wheel.is_file(), 'Matching staged wheel required')
    with tempfile.TemporaryDirectory(prefix='agentport-python-stage-') as temporary:
        root = Path(temporary).resolve()
        allowed = {'PATH','PATHEXT','SYSTEMROOT','WINDIR','SYSTEMDRIVE','COMSPEC'}
        env = {k:v for k,v in os.environ.items() if k.upper() in allowed}
        for key, leaf in {'HOME':'home','USERPROFILE':'home','APPDATA':'home/AppData/Roaming','LOCALAPPDATA':'home/AppData/Local',
                          'XDG_CONFIG_HOME':'home/.config','XDG_DATA_HOME':'home/.local/share','XDG_CACHE_HOME':'home/.cache',
                          'TEMP':'temp','TMP':'temp','TMPDIR':'temp'}.items():
            path = root/leaf; path.mkdir(parents=True, exist_ok=True); env[key] = str(path)
        env.update(PIP_CONFIG_FILE=os.devnull, PIP_DISABLE_PIP_VERSION_CHECK='1')
        def run(command):
            completed = subprocess.run([str(x) for x in command], cwd=root, env=env, input=b'', capture_output=True, timeout=60)
            require(completed.returncode == 0, 'Staged wheel smoke failed')
            return completed.stdout
        run([sys.executable,'-I','-m','venv',root/'venv'])
        python = root/'venv'/('Scripts/python.exe' if os.name=='nt' else 'bin/python')
        run([python,'-I','-m','pip','install','--no-index','--no-deps','--disable-pip-version-check',wheel.resolve()])
        script = "from importlib.metadata import distribution; import agentport; d=distribution('deluredev-agentport'); assert d.metadata['Name']=='deluredev-agentport'; assert d.version=="+repr(release.PY_VER)+"; assert agentport.__version__==d.version"
        run([python,'-I','-c',script])
        cli = python.parent/('agentport.exe' if os.name=='nt' else 'agentport')
        for command in [[python,'-I','-m','agentport','doctor'],[cli,'doctor']]:
            result = json.loads(run(command))
            require(result.get('status')=='passed' and result.get('session')=='signed-out', 'Doctor must remain signed out')
    print('PASS local staged Python identity, import and signed-out CLI/module doctor; nothing uploaded')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('packages', type=Path); parser.add_argument('output', type=Path)
    parser.add_argument('--local', action='store_true'); parser.add_argument('--smoke', action='store_true')
    args = parser.parse_args()
    output = stage(args.packages, args.output, local=args.local)
    if args.smoke: smoke(output)
    print('Prepared local deluredev-agentport wheels; nothing uploaded')


if __name__ == '__main__': main()
