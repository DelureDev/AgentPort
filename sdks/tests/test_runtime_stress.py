"""Resource probe contract and cleanup tests; no account or native subprocesses."""
import asyncio
import importlib.util
import os
from pathlib import Path
import sys
import types
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location('runtime_stress', Path(__file__).parents[1] / 'runtime_stress.py')
stress = importlib.util.module_from_spec(spec)
spec.loader.exec_module(stress)


class ResourceTests(unittest.TestCase):
    def test_partial_measurements_and_local_safety_ceilings(self):
        rows = [{'rssBytes':10,'handlesOrFds':None},{'rssBytes':20,'handlesOrFds':4}]
        report = stress.aggregate(rows)
        self.assertEqual(report['rssBytes'], {'observedProcesses':2,'sum':30,'min':10,'max':20})
        self.assertEqual(report['handlesOrFds']['observedProcesses'], 1)
        self.assertIsNone(stress.aggregate([{'rssBytes':None,'handlesOrFds':None}])['rssBytes']['sum'])
        with self.assertRaisesRegex(RuntimeError,'RSS'):
            stress.check_sample({'rssBytes':stress.RSS_LIMIT+1,'handlesOrFds':0})
        with self.assertRaisesRegex(RuntimeError,'Handle'):
            stress.check_sample({'rssBytes':0,'handlesOrFds':stress.RESOURCE_LIMIT+1})

    def test_current_process_measurement_contains_no_identifiers(self):
        value = stress.sample(os.getpid())
        self.assertEqual(set(value), {'rssBytes','handlesOrFds'})
        for measure in value.values():
            self.assertTrue(measure is None or isinstance(measure,int) and measure>0)


class RuntimeCleanupTests(unittest.IsolatedAsyncioTestCase):
    async def probe(self, fail=False, hang=False):
        class Error(Exception):
            def __init__(self,code): self.code=code
        class Process:
            def __init__(self,pid): self.pid=pid; self.returncode=None
            async def wait(self): return self.returncode
            def kill(self): self.returncode=-1
        class Client:
            all=[]; owners={}; calls=0
            def __init__(self,app,profile):
                self.profile=profile; self._process=Process(len(self.all)+1); self.all.append(self)
            async def get_session(self):
                if self.profile in self.owners and self.owners[self.profile] is not self: raise Error('profile_locked')
                self.owners[self.profile]=self
                return {'state':'signed-out'}
            async def inspect_image(self,image,text):
                self.__class__.calls+=1
                if hang: await asyncio.sleep(10)
                await asyncio.sleep(0)
                if fail and self.calls==9: raise Error('injected_failure')
                raise Error('reauth_required' if image==stress.PNG else 'invalid_image')
            async def close(self):
                self._process.returncode=0
                if self.owners.get(self.profile) is self: self.owners.pop(self.profile)
        module=types.SimpleNamespace(AgentPort=Client,AgentPortError=Error)
        with patch.dict(sys.modules,{'agentport':module}), patch.object(stress,'sample',return_value={'rssBytes':1024,'handlesOrFds':5}):
            if hang:
                with self.assertRaises(asyncio.TimeoutError): await stress.exercise(_timeout=.01)
            elif fail:
                with self.assertRaises(RuntimeError): await stress.exercise()
            else:
                result=await stress.exercise()
                self.assertEqual(result['validImageRefusals'],1000)
                self.assertEqual(result['invalidImageRefusals'],100)
                self.assertEqual(result['lockRefusals'],4)
                self.assertEqual(result['reopens'],4)
                self.assertEqual(result['samples']['end']['rssBytes']['observedProcesses'],4)
        self.assertTrue(all(client._process.returncode is not None for client in Client.all))
        self.assertFalse(Client.owners)

    async def test_complete_workload_counts_and_cleanup(self): await self.probe()
    async def test_failed_workload_reaps_all_started_clients(self): await self.probe(fail=True)

    async def test_timeout_cancels_workers_and_reaps_all_clients(self): await self.probe(hang=True)
