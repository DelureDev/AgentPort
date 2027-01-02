"""Owner QA: offline signed 0.8.1 SDK/Core compatibility with trusted local candidates.

Usage: python scripts/check_compat.py SIGNED_FIXTURE_ROOT --sdk LOCAL_CANDIDATES
Requires Python 3.11+, Node 22+, .NET SDK 8. No downloads, sign-in or inference.
"""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import stat
import subprocess
import sys
import tarfile
import tempfile
import zipfile

REPO = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(REPO / 'sdks'))
import package_release as packages
from verify_install import host_rid

HELPERS = REPO / 'scripts/compat'
LEGACY = '0.8.1'


def legacy_names(rid):
    return [f'agentport-{LEGACY}-py3-none-{packages.TARGETS[rid]}.whl',
            f'agentport-connector-{LEGACY}-{rid}.tgz', f'AgentPort.{rid}.{LEGACY}.nupkg']


def ordinary(path, limit=128 * 1024 * 1024):
    path = Path(path).absolute()
    for component in (path, *path.parents):
        info = component.lstat()
        if stat.S_ISLNK(info.st_mode) or getattr(info, 'st_file_attributes', 0) & 0x400:
            raise ValueError('Linked fixture path refused')
    if not path.is_file() or path.stat().st_size > limit:
        raise ValueError('Invalid fixture file')
    return path.read_bytes()


def zip_member(path, name):
    # Never extract archive paths. Select one fixed member, reject duplicate names,
    # oversized content and links, then write bytes to a destination we control.
    with zipfile.ZipFile(path) as archive:
        matches = [item for item in archive.infolist() if item.filename == name]
        if len(matches) != 1:
            raise ValueError('Missing or duplicate archive member')
        entry = matches[0]
        if entry.file_size > 128 * 1024 * 1024 or stat.S_ISLNK(entry.external_attr >> 16):
            raise ValueError('Unsafe archive member')
        return archive.read(entry)


def tar_member(path, name):
    with tarfile.open(path, 'r:gz') as archive:
        matches = [item for item in archive.getmembers() if item.name == name]
        if len(matches) != 1 or not matches[0].isfile() or matches[0].size > 128 * 1024 * 1024:
            raise ValueError('Unsafe npm member')
        return archive.extractfile(matches[0]).read()


def write(path, data, executable=False):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data if isinstance(data, bytes) else data.encode('utf8'))
    if executable:
        path.chmod(0o700)


def run(command, cwd, env):
    result = subprocess.run([str(x) for x in command], cwd=cwd, env=env, input=b'',
                            stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=180)
    if result.returncode:
        raise RuntimeError('Compatibility subprocess failed (exit %d)' % result.returncode)
    return result.stdout


def isolated_env(root):
    # Allow only runtime discovery/OS essentials. In particular, do not inherit
    # loaders, provider credentials, cloud tokens, proxy settings or user homes.
    allowed = {'PATH', 'PATHEXT', 'SYSTEMROOT', 'WINDIR', 'COMSPEC', 'SYSTEMDRIVE',
               'PROGRAMFILES', 'PROGRAMFILES(X86)', 'PROGRAMW6432',
               'PROCESSOR_ARCHITECTURE', 'NUMBER_OF_PROCESSORS',
               'DOTNET_ROOT', 'DOTNET_ROOT_X64', 'DOTNET_ROOT_ARM64'}
    env = {key: value for key, value in os.environ.items() if key.upper() in allowed}
    for key, leaf in {'HOME':'home','USERPROFILE':'home','APPDATA':'home/AppData/Roaming','LOCALAPPDATA':'home/AppData/Local',
                      'XDG_DATA_HOME':'data','XDG_CONFIG_HOME':'config','XDG_CACHE_HOME':'cache',
                      'DOTNET_CLI_HOME':'dotnet-home','NUGET_PACKAGES':'nuget','NUGET_HTTP_CACHE_PATH':'nuget-http',
                      'NUGET_SCRATCH':'nuget-scratch','TMP':'temp','TEMP':'temp','TMPDIR':'temp'}.items():
        directory = root / leaf
        directory.mkdir(parents=True, exist_ok=True)
        env[key] = str(directory)
    env.update(DOTNET_CLI_TELEMETRY_OPTOUT='1', DOTNET_NOLOGO='1', DOTNET_SKIP_FIRST_TIME_EXPERIENCE='1',
               DOTNET_CLI_WORKLOAD_UPDATE_NOTIFY_DISABLE='1')
    return env


def check(legacy_root, candidates):
    rid = host_rid()
    node, dotnet = shutil.which('node'), shutil.which('dotnet')
    if not node or not dotnet:
        raise ValueError('Node and .NET 8 are required')
    # Candidate naming comes from the packaging authority, never a new-version glob.
    names = [packages.wheel(rid), packages.npm_archive(rid), packages.nuget_archive(rid)]
    old_names = legacy_names(rid)
    for leaf in ['proofs/agentport-release.json','proofs/agentport-release.sig', *['packages/'+n for n in ['SHA256SUMS', *old_names]]]:
        ordinary(legacy_root / leaf)
    with tempfile.TemporaryDirectory(prefix='agentport-compat-') as temporary:
        root = Path(temporary).resolve()
        if REPO == root or REPO in root.parents:
            raise ValueError('Temporary root must be outside checkout')
        env = isolated_env(root)
        # Authentication is the FIRST subprocess and already uses the scrubbed
        # environment. No inherited Node loader runs before signature checking.
        manifest = json.loads(run([node, HELPERS/'authenticate.mjs', legacy_root, *old_names], REPO, env))
        packages.verify_local(candidates, rid)
        staged = {}
        for label, source, leaves in [('old',legacy_root/'packages',old_names),('new',candidates,names)]:
            target = root / label
            target.mkdir()
            for leaf in leaves:
                data = ordinary(source / leaf)
                if label == 'old' and sha256(data).hexdigest() != manifest['files'][leaf]:
                    raise ValueError('Legacy artifact changed after authentication')
                write(target / leaf, data)
            if label == 'new':
                for leaf in ['SHA256SUMS', 'LICENSE', packages.NOTICES]:
                    write(target / leaf, ordinary(source / leaf))
                packages.verify_local(target, rid)
            staged[label] = [target / leaf for leaf in leaves]
        binary = packages.executable(rid)
        cores, assemblies = {}, {}
        for label, (wheel, npm, nuget) in staged.items():
            core = zip_member(nuget, f'runtimes/{rid}/native/{binary}')
            if core != zip_member(wheel, 'agentport/bin/'+binary) or core != tar_member(npm, f'package/native/{rid}/{binary}'):
                raise ValueError('SDK Core bytes disagree')
            if label == 'old' and sha256(core).hexdigest() != manifest['cores'][rid]:
                raise ValueError('Legacy Core hash mismatch')
            cores[label] = core
            assemblies[label] = zip_member(nuget, 'lib/net8.0/AgentPort.dll')
        # Both runtime directions, with old and candidate SDKs in distinct trees.
        for sdk, runtime in [('old','new'),('new','old')]:
            case = root / ('python-'+sdk); case.mkdir()
            core = case / binary; write(core, cores[runtime], executable=True)
            run([sys.executable,'-I',HELPERS/'python_probe.py','client',staged[sdk][0],core,sdk],case,env)
            js = root / ('node-'+sdk); js.mkdir()
            for leaf in ['package.json','dist/index.js','dist/index.d.ts']:
                write(js/leaf,tar_member(staged[sdk][1], 'package/'+leaf))
            write(js/f'native/{rid}/{binary}',cores[runtime],executable=True)
            shutil.copyfile(HELPERS/'probe.mjs',js/'probe.mjs')
            run([node,'probe.mjs','guard' if sdk=='new' else 'basic'],js,env)
            print('PASS Python/JavaScript '+sdk+' SDK + '+runtime+' Core')
        # Compile once against the old assembly, then execute that unchanged binary
        # before and after swapping in the candidate assembly, in both Core directions.
        for consumer, source in [('legacy','legacy.cs'),('guards','guards.cs')]:
            cs = root/consumer; cs.mkdir()
            write(cs/'global.json',json.dumps({'sdk':{'version':'8.0.100','rollForward':'latestFeature','allowPrerelease':False}}))
            write(cs/'NuGet.Config','<configuration><packageSources><clear/></packageSources></configuration>')
            write(cs/'Probe.csproj','<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><OutputType>Exe</OutputType><TargetFramework>net8.0</TargetFramework><ImplicitUsings>enable</ImplicitUsings><Nullable>enable</Nullable><NuGetAudit>false</NuGetAudit></PropertyGroup><ItemGroup><Reference Include="AgentPort"><HintPath>AgentPort.dll</HintPath></Reference></ItemGroup></Project>')
            write(cs/'AgentPort.dll',assemblies['old' if consumer=='legacy' else 'new'])
            shutil.copyfile(HELPERS/source,cs/'Program.cs')
            run([dotnet,'build','-c','Release','--nologo','-v:q'],cs,env)
            output = cs/'bin/Release/net8.0'
            consumer_hash = sha256((output/'Probe.dll').read_bytes()).digest()
            cases = [('old','old'),('old','new'),('new','new'),('new','old')] if consumer=='legacy' else [('new','old')]
            for assembly,runtime in cases:
                write(output/'AgentPort.dll',assemblies[assembly])
                write(output/binary,cores[runtime],executable=True)
                run([dotnet,'Probe.dll'],output,env)
                if sha256((output/'Probe.dll').read_bytes()).digest() != consumer_hash:
                    raise ValueError('Compiled consumer changed during assembly swap')
                print(f'PASS compiled C# {consumer} consumer + {assembly} assembly + {runtime} Core')
    print('PASS offline compatibility; no sign-in, model requests or external actions')


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('fixture', type=Path, help='fully signed 0.8.1 root with proofs/ and packages/')
    parser.add_argument('--sdk', required=True, type=Path, help='trusted complete local candidate package directory')
    args = parser.parse_args(argv)
    try:
        check(args.fixture.resolve(), args.sdk.resolve())
    except (OSError, ValueError, RuntimeError, subprocess.TimeoutExpired, KeyError, zipfile.BadZipFile, tarfile.TarError):
        print('STOP offline compatibility failed; check trusted fixtures, prerequisites and candidate packages', file=sys.stderr)
        return 1
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
