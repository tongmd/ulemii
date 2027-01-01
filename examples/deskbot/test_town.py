"""Optional contract test using a real Huishui service and a fresh in-memory town."""

import json
import os
import pathlib
import secrets
import subprocess
import time
import unittest

from body import VirtualBody
from town import Town


# Only load a local, caller-selected checkout. The in-memory town and the
# virtual clock never touch an installed app, saved town or physical device.
SERVER = """
import {App} from './src/app.mjs';
import {Store} from './src/store.mjs';
import {serve} from './src/server.mjs';
import {randomUUID} from 'node:crypto';
import {createInterface} from 'node:readline';
const app = new App({store:new Store(':memory:'),clock:()=>Date.UTC(2026,11,30,4)});
const live=()=>app.town.run('live');
const server=serve({app,port:0,townOnly:true});
server.on('listening',()=>console.log(server.address().port));
const reader=createInterface({input:process.stdin});
reader.on('line',line=>{
  if (['on','off'].includes(line)) app.town.run('live',{
    rid:randomUUID(),expected:live().revision,body:{op:'prefs',lifeTools:line==='on',name:'Maple'}
  });
  console.log(JSON.stringify({total:live().town.focusMinutes||0}));
});
reader.on('close',()=>server.close());
"""


@unittest.skipUnless(os.environ.get("HUISHUI_DIR"), "optional Node 24 Huishui checkout")
class CrossRepo(unittest.TestCase):
    def test_completion_rapid_restart_consent_and_disconnect(self):
        key = secrets.token_hex(32)
        proc = subprocess.Popen(
            ["node", "--input-type=module", "-e", SERVER],
            cwd=pathlib.Path(os.environ["HUISHUI_DIR"]).resolve(),
            env={**os.environ, "ULEMI_TOWN_KEY": key},
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            text=True,
            encoding="utf-8",
        )

        def cleanup():
            proc.stdin.close()
            try:
                proc.wait(timeout=3)
            except subprocess.TimeoutExpired:
                proc.kill()
                proc.wait()
            proc.stdout.close()

        self.addCleanup(cleanup)
        port = int(proc.stdout.readline())

        def town(command="check"):
            proc.stdin.write(command + "\n")
            proc.stdin.flush()
            return json.loads(proc.stdout.readline())["total"]

        def wait(check):
            end = time.monotonic() + 5
            while not check():
                if time.monotonic() > end:
                    self.fail("town did not converge")
                time.sleep(0.04)

        link = Town(port, key)
        self.addCleanup(link.disconnect)
        self.assertIsNone(link._call())
        self.assertEqual(town("on"), 0)
        self.assertEqual(link._call()["name"], "Maple")
        clock = 0
        body = VirtualBody(lambda: clock)
        link.observe(body.read())
        wait(lambda: link.status)

        def act(action, minutes=3):
            row = body.command(action, body.read(), "", minutes)
            link.observe(row)

        act("start")
        act("pause")
        act("resume")
        clock += 181
        act("start", 2)  # new round before the first post-completion poll
        wait(lambda: town() == 3)
        for _ in range(5):
            link.observe(body.read())
        act("cancel")
        self.assertEqual(town(), 3)
        act("start", 2)
        clock += 121
        for _ in range(5):
            link.observe(body.read())
        wait(lambda: town() == 5)
        act("start", 1)
        link.disconnect()
        clock += 61
        link.observe(body.read())
        wait(lambda: link.status)
        self.assertEqual(town(), 5)
        act("start", 4)
        town("off")
        clock += 241
        link.observe(body.read())
        wait(lambda: link.status is None)
        self.assertEqual(town(), 5)
        self.assertFalse(link.pending)
