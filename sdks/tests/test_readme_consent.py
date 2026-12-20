"""Offline checks for the installed README opening examples; no native core starts."""
import builtins
import io
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import types
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]


def sample(language):
    text = (ROOT / 'sdks' / language / 'README.md').read_text(encoding='utf-8')
    return text.split('```', 2)[1].split('\n', 1)[1]


class ReadmeConsentTests(unittest.TestCase):
    def test_python_consent(self):
        code = compile(sample('python'), 'README.py', 'exec')
        for connected, tty, answers, expected in [
            (False, False, [], []), (False, True, [''], []),
            (False, True, ['n'], []), (False, True, ['y', ''], ['login']),
            (True, True, ['n'], []), (True, False, [], []),
            (False, True, ['y', 'y'], ['login', 'chat']),
        ]:
            with self.subTest(connected=connected, tty=tty, answers=answers):
                calls = []
                class Client:
                    def __init__(self, *args): pass
                    async def __aenter__(self): return self
                    async def __aexit__(self, *args): pass
                    async def get_session(self):
                        return {'state': 'connected' if connected else 'signed-out', 'warning': 'initial warning'}
                    async def sign_in(self):
                        calls.append('login')
                        return {'state': 'connected', 'warning': 'login warning'}
                    async def chat(self, prompt):
                        assert prompt == "Hello!"
                        calls.append('chat')
                        return 'offline reply'
                output = io.StringIO()
                output.isatty = lambda: tty
                stdin = io.StringIO()
                stdin.isatty = lambda: tty
                module = types.ModuleType('agentport')
                module.AgentPort = Client
                with patch.dict(sys.modules, agentport=module), patch.object(sys, 'stdin', stdin), patch.object(sys, 'stdout', output), patch.object(builtins, 'input', side_effect=answers):
                    exec(code, {'__name__': '__main__'})
                self.assertEqual(calls, expected)
                self.assertIn('initial warning', output.getvalue())
                if 'login' in expected:
                    self.assertIn('login warning', output.getvalue())

    @unittest.skipUnless(shutil.which('node'), 'Node.js unavailable')
    def test_javascript_consent(self):
        code = sample('typescript')
        # Substitute only imports; run the documented consent and request logic verbatim.
        code = '\n'.join(line for line in code.splitlines() if not line.startswith('import '))
        stub = '''
const calls = [];
const config = JSON.parse(process.argv[2]);
Object.defineProperty(process.stdin, 'isTTY', { value: config.tty });
Object.defineProperty(process.stdout, 'isTTY', { value: config.tty });
function createInterface() { return {
  question: async () => { if (!config.answers.length) throw Error('EOF'); return config.answers.shift(); },
  close() {}
}; }
class AgentPort {
  async getSession() { return { state: config.connected ? 'connected' : 'signed-out', warning: 'initial warning' }; }
  async signIn() { calls.push('login'); return { state: 'connected', warning: 'login warning' }; }
  async chat(prompt) { if (prompt !== 'Hello!') throw Error('wrong prompt'); calls.push('chat'); return 'offline reply'; }
  async close() { calls.push('close'); }
}
'''
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / 'sample.mjs'
            path.write_text(stub + code + '\nconsole.log(JSON.stringify(calls));', encoding='utf-8')
            for connected, tty, answers, expected in [
                (False, False, [], []), (False, True, [''], []),
                (False, True, ['n'], []), (False, True, ['y', ''], ['login']),
                (True, True, ['n'], []), (True, False, [], []),
                (False, True, ['y', 'y'], ['login', 'chat']),
                (False, True, [], []),
            ]:
                with self.subTest(connected=connected, tty=tty, answers=answers):
                    result = subprocess.run(['node', str(path), json.dumps(dict(connected=connected, tty=tty, answers=answers))], capture_output=True, text=True, encoding="utf-8", errors="replace", check=True)
                    self.assertEqual(json.loads(result.stdout.splitlines()[-1]), expected + ['close'])
                    self.assertIn('initial warning', result.stdout)
                    if 'login' in expected:
                        self.assertIn('login warning', result.stdout)

    @unittest.skipUnless(shutil.which('node') and (ROOT / 'sdks/typescript/node_modules/typescript/bin/tsc').is_file(), 'Run npm ci in sdks/typescript for the TypeScript compiler')
    def test_strict_typescript_compiles(self):
        sdk = ROOT / 'sdks/typescript'
        with tempfile.TemporaryDirectory(dir=sdk) as folder:
            path = Path(folder) / 'sample.mts'
            code = sample('typescript').replace("'@agentport/connector'", "'../src/index.js'").replace('consent(prompt)', 'consent(prompt: string)')
            path.write_text(code, encoding='utf-8')
            result = subprocess.run(['node', str(sdk / 'node_modules/typescript/bin/tsc'), '--noEmit', '--strict', '--target', 'ES2022', '--module', 'NodeNext', '--typeRoots', str(sdk / 'node_modules/@types'), '--types', 'node', str(path)], capture_output=True, text=True, encoding='utf-8', errors='replace')
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)

    @unittest.skipUnless(shutil.which('dotnet'), '.NET SDK unavailable')
    def test_csharp_compiles_and_refuses_redirected_input(self):
        with tempfile.TemporaryDirectory() as folder:
            folder = Path(folder)
            # Compile against the real public API. The runtime check below uses a stub.
            reference = ROOT / 'sdks/dotnet/AgentPort/AgentPort.csproj'
            project = '<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><OutputType>Exe</OutputType><TargetFramework>net8.0</TargetFramework><ImplicitUsings>enable</ImplicitUsings><Nullable>enable</Nullable></PropertyGroup>{}</Project>'
            path = folder / 'Sample.csproj'
            path.write_text(project.format(f'<ItemGroup><ProjectReference Include="{reference}" /></ItemGroup>'), encoding='utf-8')
            (folder / 'Program.cs').write_text(sample('dotnet'), encoding='utf-8')
            result = subprocess.run(['dotnet', 'build', str(path), '--nologo'], capture_output=True, text=True, encoding="utf-8", errors="replace")
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            path.write_text(project.format(''), encoding='utf-8')
            (folder / 'Stub.cs').write_text('''
using System.Text.Json.Nodes;
namespace AgentPort;
public sealed class AgentPortClient(string name) : IAsyncDisposable {
    public Task<JsonNode?> GetSessionAsync() => Task.FromResult<JsonNode?>(new JsonObject { ["state"] = Environment.GetEnvironmentVariable("README_CONNECTED") == "1" ? "connected" : "signed-out", ["warning"] = "initial warning" });
    public Task<JsonNode?> SignInAsync() => throw new Exception("Unexpected login");
    public Task<string> ChatAsync(string text) => throw new Exception("Unexpected inference");
    public ValueTask DisposeAsync() => ValueTask.CompletedTask;
}
''', encoding='utf-8')
            result = subprocess.run(['dotnet', 'build', str(path), '--nologo'], capture_output=True, text=True, encoding="utf-8", errors="replace")
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            import os
            for connected in ('0', '1'):
                result = subprocess.run(['dotnet', str(folder / 'bin/Debug/net8.0/Sample.dll')], input='y\ny\n', capture_output=True, text=True, encoding="utf-8", errors="replace", env={**os.environ, 'README_CONNECTED': connected})
                self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
                self.assertIn('initial warning', result.stdout)


if __name__ == '__main__':
    unittest.main()
