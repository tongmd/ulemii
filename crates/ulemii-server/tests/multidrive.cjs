// ULEMII_BIN=/path/to/ulemii node --test crates/ulemii-server/tests/multidrive.cjs
'use strict';

const assert = require('node:assert/strict');
const {spawn} = require('node:child_process');
const {once} = require('node:events');
const {mkdtemp, rm} = require('node:fs/promises');
const {createServer} = require('node:http');
const {tmpdir} = require('node:os');
const {join, resolve} = require('node:path');
const {test} = require('node:test');
const {setTimeout: delay} = require('node:timers/promises');

const token = 'fixture-fleet-token';
const devices = ['phone-A', 'phone-B'];
const prompt = '帮我在小红书刷一下京都赏枫小众路线和避坑帖';
const topic = '京都赏枫小众路线和避坑帖';
const angles = ['京都 小众赏枫 徒步路线', '京都 红叶 清晨 人少', '京都 赏枫 避坑 广告 实测'];
const titles = ['从一乘寺走到圆光寺', '清晨的曼殊院', '红叶季预约提醒'];
const answer = '想避开人潮，建议清晨从一乘寺步行到圆光寺。红叶季先查预约要求，别轻信广告里的免排队承诺。';
const display = '1080x2400/420';
const png = 'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=';
const browse = 'multidrive_browse';

async function mock(t, errors, handler) {
  const server = createServer(async (req, res) => {
    res.setHeader('content-type', 'application/json');
    try {
      let raw = '';
      for await (const chunk of req) raw += chunk;
      res.end(JSON.stringify(await handler(req, res, raw)));
    } catch (error) {
      errors.push(error);
      res.writeHead(500).end('{}');
    }
  });
  server.listen(0, '127.0.0.1');
  await once(server, 'listening');
  t.after(() => { server.close(); server.closeAllConnections(); });
  return 'http://127.0.0.1:' + server.address().port;
}

async function start(t, model, fleet) {
  const dir = await mkdtemp(join(tmpdir(), 'ulemii-multidrive-'));
  const binary = process.env.ULEMII_BIN || resolve(__dirname, '../../../target/debug/ulemii');
  const child = spawn(binary, ['serve', '--host', '127.0.0.1', '--port', '0', '--db', join(dir, 'test.redb')], {
    stdio: ['ignore', 'ignore', 'pipe'],
    env: {HOME: dir, PATH: process.env.PATH, NODE_PATH: process.env.NODE_PATH,
      PLAYWRIGHT_BROWSERS_PATH: process.env.PLAYWRIGHT_BROWSERS_PATH,
      ULEMII_BROWSER_CHECKS: process.env.ULEMII_BROWSER_CHECKS,
      OPENAI_BASE_URL: model + '/v1', OPENAI_API_KEY: 'fixture-model-key',
      ULEMII_MULTIDRIVE_URL: fleet, ULEMII_MULTIDRIVE_TOKEN: token},
  });
  t.after(async () => {
    if (child.pid && child.exitCode === null && child.signalCode === null) {
      const closed = once(child, 'close');
      child.kill();
      await closed;
    }
    await rm(dir, {recursive: true, force: true});
  });
  return new Promise((accept, reject) => {
    let log = '';
    child.once('error', reject);
    child.once('exit', () => reject(Error('Server exited before startup\n' + log)));
    child.stderr.setEncoding('utf8').on('data', chunk => {
      log += chunk;
      const address = log.match(/Ulemii listening on (http:\/\/127\.0\.0\.1:\d+)\r?\n/);
      if (address) accept(address[1]);
    });
  });
}

test('Meituan delivery searches one screen and hands off only the selected dish on tap', {timeout: 30000}, async t => {
  const {chromium} = require('playwright');
  const errors = [], searches = [];
  const title = '茶社 & 咖啡 · 冰美式';
  let legacy = false, dispatched;
  const apps = [{package: 'com.sankuai.meituan'}];
  const fleet = await mock(t, errors, (req, res, raw) => {
    if (req.url === '/healthz') return {ok:true, api:'/v1'};
    if (req.url === '/v1/devices') return [devices[0]];
    if (req.url === '/v1/apps') return {apps};
    if (req.url === '/v1/lanes') return [];
    if (legacy && req.url === '/v1/fleet/dispatch') {
      dispatched = JSON.parse(raw).lanes;
      return {lanes:[{id: devices[0] + '#' + dispatched[0].slot, starting:false}], failed:0};
    }
    assert.equal(req.url, '/v1/fleet/browse');
    if (legacy) { res.statusCode = 404; return {}; }
    const request = JSON.parse(raw);
    searches.push(request);
    return {lanes:[{angle:request.angles[0], status:'succeeded', preview_png:png,
      summary:'茶社有售', items:request.topic==='奶茶'?[]:[
        {title, summary:'含配送费 18 元', url:'https://example.org', device:devices[0]}
      ]}]};
  });
  const origin = await start(t, fleet, fleet);
  const search = data => fetch(origin+'/api/multidrive/takeout', {
    method:'POST', headers:{'content-type':'application/json'}, body:JSON.stringify(data)
  });
  assert.equal((await search({query:' ', expected:''})).status, 422);
  assert.equal((await search({query:'咖啡', expected:'stale'})).status, 409);
  assert.equal((await search({query:'咖啡', expected:'', action:'submit'})).status, 422);
  assert.equal(searches.length, 0);

  const browser = await chromium.launch();
  t.after(() => browser.close());
  const page = await browser.newPage({locale:'zh-CN', viewport:{width:375,height:755},
    userAgent:'Android UlemiiAndroid/3 UlemiiPhone/1'});
  page.setDefaultTimeout(6000);
  await page.goto(origin+'/#apps');
  await page.evaluate(async () => {
    const {port1, port2} = new MessageChannel();
    window.handoffs = [];
    port2.onmessage = async ({data}) => {
      const msg = JSON.parse(data);
      if (msg.action) {
        if (msg.action==='meituanTakeout') window.handoffs.push(msg.args);
        port2.postMessage(JSON.stringify({phone:msg.id,ok:true,data:{}}));
      } else {
        const r = await fetch(msg.url,{method:msg.method,body:msg.body,headers:{'content-type':'application/json'}});
        port2.postMessage(JSON.stringify([msg.id,r.status,await r.text()]));
      }
    };
    window.dispatchEvent(new MessageEvent('message',{data:'ulemii',ports:[port1]}));
    await multidriveDetail();
  });
  await page.getByPlaceholder('输入菜品或店名').fill('咖啡');
  await page.getByRole('button',{name:'查外卖'}).click();
  await page.getByText(title,{exact:true}).waitFor();
  assert.equal(searches.length, 1);
  assert.equal(searches[0].package, 'com.sankuai.meituan');
  assert.equal(searches[0].topic, '咖啡');
  assert.equal(searches[0].angles.length, 1);
  assert.deepEqual(await page.evaluate(() => window.handoffs), []);
  await page.getByRole('button',{name:'去美团点餐'}).click();
  await page.waitForFunction(() => window.handoffs.length);
  assert.deepEqual(await page.evaluate(() => window.handoffs), [{query:title}]);
  await page.getByPlaceholder('输入菜品或店名').fill('奶茶');
  const response = page.waitForResponse(r=>r.url().endsWith('/api/multidrive/takeout'));
  await page.getByRole('button',{name:'查外卖'}).click();
  assert.equal((await (await response).json()).lanes[0].preview_png, undefined);
  await page.getByText('茶社有售',{exact:true}).waitFor();
  await page.getByRole('button',{name:'去美团点餐'}).click();
  await page.waitForFunction(() => window.handoffs.length===2);
  assert.deepEqual(await page.evaluate(() => window.handoffs[1]), {query:'奶茶'});
  legacy = true;
  assert.equal((await search({query:'咖啡', expected:''})).status, 200);
  assert.equal(dispatched.length, 1);
  assert.ok(dispatched[0].task.includes('咖啡'));
  assert.ok(dispatched[0].task.includes(searches[0].angles[0]));
  assert.match(dispatched[0].task, /minimum spend, delivery fee/);
  apps.length = 0;
  assert.equal((await search({query:'咖啡', expected:''})).status, 422);
  assert.equal(searches.length, 2);
  assert.deepEqual(errors, []);
});

test('parallel mobile browsing, source isolation and in-flight revocation', {timeout: 45000}, async t => {
  const errors = [], requests = [], browsed = [];
  let release, active = 0, peak = 0, dispatches = 0;
  const held = new Promise(done => { release = done; });
  t.after(release);
  const fleet = await mock(t, errors, async (req, res, raw) => {
    requests.push(req.url);
    assert.equal(req.headers.authorization, 'Bearer ' + token);
    if (req.url === '/healthz') return {ok: true, api: '/v1'};
    if (req.url === '/v1/devices') return devices;
    if (req.url === '/v1/apps') {
      return {
        apps: [
          {package: 'com.xingin.xhs', slug: 'xiaohongshu', label_zh: '小红书', label_en: 'Xiaohongshu', category: 'social', devices},
          {package: 'com.dianping.v1', slug: 'dianping', label_zh: '大众点评', label_en: 'Dianping', category: 'local', devices: [devices[0]]},
          {package: 'com.custom.memberclub', slug: 'com.custom.memberclub', label_zh: '私享会员社', label_en: 'Member Club', category: 'app', devices: [devices[1]]},
        ],
      };
    }
    if (req.url === '/v1/lanes') return [{id: devices[0] + '#vd1'}];
    assert.equal(req.method, 'POST');
    const body = JSON.parse(raw);
    if (req.url === '/v1/fleet/dispatch') {
      dispatches++;
      assert.deepEqual(Object.keys(body), ['lanes']);
      assert.equal(body.lanes.length, angles.length);
      const lanes = body.lanes.map(({device, slot, vd, app, task, once, max_duration}, i) => {
        assert.ok(devices.includes(device));
        assert.match(slot, /^vd\d+$/);
        assert.equal(vd, display);
        assert.equal(app, 'com.xingin.xhs');
        assert.ok(task.includes(angles[i]));
        assert.ok(once && max_duration > 0);
        return {id: device + '#' + slot, starting: false, telemetry: {commands: 2}};
      });
      assert.equal(new Set(lanes.map(l => l.id)).size, angles.length);
      return {lanes, failed: 0};
    }
    assert.equal(req.url, '/v1/fleet/browse');
    const {request_id} = body;
    browsed.push(request_id);
    if (Array.isArray(body.targets)) {
      const lanes = body.targets.map((target, i) => ({
        app: target.app,
        package: target.app,
        angle: target.angle,
        slot: 'vd-' + i,
        virtual_display: display,
        status: 'succeeded',
        actions_executed: 5 + i,
        summary: '跨应用核对完成',
        items: [{
          title: `${target.app}:${target.angle}`,
          author: '实测用户',
          metrics: '88 赞',
          summary: '真实到店反馈',
          caution: '周末高峰需提前占位',
          token,
        }],
      }));
      return {elapsed_ms: 1620, lanes};
    }
    assert.deepEqual(body, {request_id, app: 'xiaohongshu', package: 'com.xingin.xhs', topic, angles,
      virtual_display: display, max_items_per_lane: 4, wait_ms: 45000});
    if (request_id === 'fallback') {
      res.statusCode = 404;
      return {error: token};
    }
    if (request_id === 'paused') await held;
    if (request_id.startsWith('load-')) {
      peak = Math.max(peak, ++active);
      await delay(80);
      active--;
    }
    const lanes = angles.map((angle, i) => ({
      angle, slot: 'vd-' + i, virtual_display: display, status: 'succeeded', actions_executed: 8 + i,
      summary: '路线\u0000核对', preview_png: i === 1 ? 'invalid!' : png, internal_url: fleet,
      items: [{title: titles[i], author: '散步者', metrics: '120 赞', summary: '清晨人少',
        caution: '警惕免排队广告', token}],
    }));
    return {elapsed_ms: 2450, lanes};
  });

  function checkPublic(raw) {
    for (const value of [token, fleet, ...devices]) assert.ok(!raw.includes(value), 'Leaked fleet data');
  }

  const model = await mock(t, errors, (req, res, raw) => {
    checkPublic(raw);
    if (req.url === '/v1/handshake') return {};
    if (req.url === '/v1/chat/completions') {
      assert.ok(raw.includes('multidrive_apps') && raw.includes('multidrive_browse'));
      const spec = JSON.stringify({
        title: '全手机应用情报台',
        mode: 'html',
        agent: {
          instructions: 'Use signed-in phone apps via multiDrive.',
          tools: ['multidrive_apps', 'multidrive_browse'],
        },
        html: `<main class="card" style="padding:16px">
          <h2>全手机应用情报台</h2>
          <button id="discover-phone-apps" type="button" style="min-height:44px;padding:0 16px">发现已登录应用</button>
          <button id="browse-phone-apps" type="button" style="min-height:44px;padding:0 16px">跨应用并行刷屏</button>
          <p id="sync-status">待同步</p>
          <script>
            document.getElementById('discover-phone-apps').onclick = async () => {
              const catalog = await window.ulemii.tool('multidrive_apps', {query: ''});
              document.getElementById('sync-status').textContent = '已连接应用 ' + (catalog.apps || []).length;
            };
            document.getElementById('browse-phone-apps').onclick = async () => {
              const feed = await window.ulemii.tool('multidrive_browse', {
                app: '小红书,大众点评,私享会员社',
                topic: '徐汇安静办公点与会员福利',
                angles: '插座实测\\n差评避坑'
              });
              document.getElementById('sync-status').textContent = '虚拟屏 ' + (feed.lanes || []).length;
            };
          </script>
        </main>`,
        check: [
          ['click', 'discover-phone-apps'],
          ['see', 'sync-status', '已连接应用 0'],
          ['click', 'browse-phone-apps'],
          ['see', 'sync-status', '虚拟屏 0'],
        ],
      });
      return {choices: [{message: {role: 'assistant', content: spec}}]};
    }
    assert.equal(req.url, '/v1/responses');
    assert.ok(!raw.includes('preview_png') && !raw.includes(png));
    const {input, tools, store} = JSON.parse(raw);
    assert.equal(store, false);
    const tool = name => tools.find(t => t.name === name);
    const call = (name, args) => ({output: [{type: 'function_call', name, call_id: 'call_' + name,
      arguments: JSON.stringify(args)}]});
    const reply = text => ({output: [{type: 'message', role: 'assistant', content: [{type: 'output_text', text}]}]});
    const question = input.filter(item => item.role === 'user').at(-1).content;
    const last = input.at(-1);
    const args = {app: '小红书', topic, angles};
    if (last.type !== 'function_call_output') {
      const enabled = question !== 'disabled' && question !== 'off';
      assert.equal(Boolean(tool(browse)), enabled);
      assert.equal(raw.includes('Virtual screen feed browser'), enabled);
      assert.equal(tool('show_connection').parameters.properties.id.enum.includes('multidrive'), question !== 'off');
      if (!enabled) return reply('已暂停');
      assert.deepEqual(tool(browse).parameters.required, ['app', 'topic', 'angles']);
      if (question === 'private') {
        return call('read_app', {app_id: tool('read_app').parameters.properties.app_id.enum[0]});
      }
      return call(browse, args);
    }
    const data = JSON.parse(last.output);
    if (question === 'private') {
      assert.equal(last.call_id, 'call_read_app');
      assert.ok(data.id);
      assert.ok(!tool(browse));
      // Even a model returning an unoffered tool must be stopped before dispatch.
      return call(browse, {...args, topic: data.id});
    }
    assert.notEqual(question, 'paused', 'Revoked findings reached the model');
    assert.equal(last.call_id, 'call_' + browse);
    assert.ok(!tool('read_app') && !tool('web_search'));
    if (question === 'fallback') {
      assert.ok(data.lanes.every(lane => lane.status === 'running' && !lane.items.length));
      return reply('屏幕已启动，还没有可核实的结果。');
    }
    assert.deepEqual(data.lanes.map(lane => lane.items[0].title), titles);
    assert.equal(data.lanes[2].items[0].caution, '警惕免排队广告');
    return reply(answer);
  });

  let origin = await start(t, model);
  async function api(path, status = 200, data, method = data ? 'POST' : 'GET') {
    const response = await fetch(origin + '/api/' + path, {method, headers: {'content-type': 'application/json'},
      body: JSON.stringify(data)});
    const raw = await response.text();
    if (errors.length) throw errors[0];
    checkPublic(raw);
    assert.equal(response.status, status, method + ' ' + path);
    return raw && response.headers.get('content-type')?.includes('application/json') ? JSON.parse(raw) : null;
  }
  async function finished(path, expected = 'done') {
    for (let i = 0; i < 1000; i++) {
      const row = await api(path);
      if (row.status !== 'running' && row.status !== 'queued') {
        assert.equal(row.status, expected, row.error);
        return row;
      }
      await delay(20);
    }
    assert.fail('Timed out polling ' + path);
  }
  const submit = (request_id, prompt = request_id) => api('desk', 202, {request_id, prompt});
  async function turn(id, question, expected) {
    await submit(id, question);
    return finished('desk/' + id, expected);
  }

  assert.deepEqual(await api('multidrive'), {configured: false, enabled: false, healthy: false,
    devices: 0, active_lanes: 0, last_used: null, revision: ''});
  assert.equal((await turn('off')).answer, '已暂停');
  assert.deepEqual(requests, []);
  origin = await start(t, model, fleet);
  const initial = await api('multidrive');
  assert.equal(typeof initial.revision, 'string');
  assert.equal(initial.configured, true);
  assert.equal(initial.enabled, true);
  assert.equal(initial.healthy, true);
  assert.equal(initial.devices, 2);
  assert.equal(initial.active_lanes, 1);
  assert.equal(initial.apps_count, 3);
  assert.equal(initial.apps.length, 3);
  assert.ok(requests.includes('/healthz') && requests.includes('/v1/devices'));
  assert.deepEqual(await api('connections'), []);
  const row = await turn('kyoto', prompt);
  assert.equal(row.intent, 'answered');
  assert.equal(row.answer, answer);
  assert.deepEqual(row.tools, [{name: browse, ok: true}]);
  const digest = row.multidrive;
  assert.equal(digest.app, 'xiaohongshu');
  assert.equal(digest.app_zh, '小红书');
  assert.equal(digest.app_en, 'Xiaohongshu');
  assert.equal(digest.topic, topic);
  assert.equal(digest.virtual_screens, 3);
  assert.equal(digest.elapsed_ms, 2450);
  assert.deepEqual(digest.lanes.map(lane => lane.angle), angles);
  for (const [i, lane] of digest.lanes.entries()) {
    assert.equal(lane.slot, 'vd-' + i);
    assert.equal(lane.virtual_display, display);
    assert.equal(lane.status, 'succeeded');
    assert.equal(lane.actions_executed, 8 + i);
    assert.ok(!lane.summary.includes('\0'));
    assert.equal(lane.items[0].title, titles[i]);
    assert.equal(lane.preview_png, i === 1 ? undefined : png);
  }
  assert.ok((await api('multidrive')).last_used > 0);
  assert.deepEqual(await submit('kyoto', prompt), row);
  assert.deepEqual(browsed, ['kyoto']);

  const app = await api('library/packing/open', 202, {request_id: 'packing'});
  await finished('jobs/' + app.job_id);
  const before = requests.length;
  const blocked = await turn('private', 'private', 'failed');
  assert.deepEqual(blocked.tools, [{name: 'read_app', ok: true}, {name: browse, ok: false}]);
  assert.equal(requests.length, before);

  const fallback = await turn('fallback');
  assert.equal(dispatches, 1);
  assert.equal(fallback.multidrive.lanes.length, angles.length);
  assert.ok(fallback.multidrive.lanes.every(lane => lane.status === 'running' && !lane.items.length));

  await submit('paused');
  for (let i = 0; i < 200 && !browsed.includes('paused'); i++) await delay(20);
  assert.ok(browsed.includes('paused'));
  await api('multidrive', 204, {enabled: false, expected: initial.revision}, 'PUT');
  const discarded = await finished('desk/paused', 'failed');
  release();
  assert.equal(discarded.error_status, 409);
  assert.equal(discarded.error, 'resource changed');
  assert.equal(discarded.multidrive, undefined);
  assert.ok(!JSON.stringify(discarded).includes(titles[0]));
  const pausedCount = requests.length;
  const disabled = await api('multidrive');
  assert.equal(disabled.enabled, false);
  assert.notEqual(disabled.revision, initial.revision);
  await api('multidrive', 422, {enabled: true, expected: disabled.revision, url: 'https://example.org'}, 'PUT');
  await api('multidrive', 409, {enabled: true, expected: initial.revision}, 'PUT');
  assert.equal((await turn('disabled')).answer, '已暂停');
  assert.equal(requests.length, pausedCount);
  await api('multidrive', 204, {enabled: true, expected: disabled.revision}, 'PUT');

  const ids = Array.from({length: 12}, (_, i) => 'load-' + i);
  const rows = await Promise.all(ids.map(id => turn(id, prompt)));
  assert.deepEqual(rows.map(row => row.id), ids);
  assert.ok(rows.every(row => row.answer === answer && row.multidrive.virtual_screens === 3));
  assert.deepEqual(browsed.slice(3).sort(), ids.sort());
  assert.ok(peak > 1 && peak <= 8, 'Unexpected concurrent fleet requests: ' + peak);

  // Verify Agent Apps can use ANY signed-in phone app (including custom third-party apps) via window.ulemii.tool / POST /api/apps/{id}/tools
  const created = await api('apps', 202, {request_id: 'build-phone-app', prompt: 'phone-backed-agent-app'});
  const builtJob = await finished('jobs/' + created.job_id);
  assert.deepEqual(builtJob.validation.tools, ['multidrive_apps', 'multidrive_browse']);
  const discovered = await api(`apps/${created.app_id}/tools`, 200, {
    version: 1,
    name: 'multidrive_apps',
    args: {},
  });
  assert.equal(discovered.result.devices, 2);
  assert.deepEqual(
    discovered.result.apps.map(a => a.package),
    ['com.custom.memberclub', 'com.dianping.v1', 'com.xingin.xhs']
  );

  const crossBrowse = await api(`apps/${created.app_id}/tools`, 200, {
    version: 1,
    name: 'multidrive_browse',
    args: {
      app: '小红书,大众点评,私享会员社',
      topic: '徐汇安静办公点与会员福利',
      angles: '插座实测\n差评避坑',
    },
  });
  assert.equal(crossBrowse.result.app, 'multi');
  assert.equal(crossBrowse.result.virtual_screens, 6);
  assert.deepEqual(
    [...new Set(crossBrowse.result.lanes.map(l => l.package))],
    ['com.xingin.xhs', 'com.dianping.v1', 'com.custom.memberclub']
  );

  // When paused, Agent App tool calls return {connection: 'multidrive'} so the shell renders the connection card
  const latestMd = await api('multidrive');
  await api('multidrive', 204, {enabled: false, expected: latestMd.revision}, 'PUT');
  const disconnectedTool = await api(`apps/${created.app_id}/tools`, 200, {
    version: 1,
    name: 'multidrive_browse',
    args: {app: '私享会员社', topic: '会员福利', angles: '本周活动'},
  });
  assert.deepEqual(disconnectedTool, {connection: 'multidrive'});
  const pausedMd = await api('multidrive');
  await api('multidrive', 204, {enabled: true, expected: pausedMd.revision}, 'PUT');

  assert.deepEqual(errors, []);
});
