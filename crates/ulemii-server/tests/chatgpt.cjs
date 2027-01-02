// ULEMII_BIN=/path/to/ulemii node --test crates/ulemii-server/tests/chatgpt.cjs
'use strict';

const assert = require('node:assert/strict');
const {spawn} = require('node:child_process');
const {once} = require('node:events');
const {mkdtemp, readFile, rm, stat} = require('node:fs/promises');
const {createServer} = require('node:http');
const {tmpdir} = require('node:os');
const {join, resolve} = require('node:path');
const {test} = require('node:test');
const {setTimeout: delay} = require('node:timers/promises');

function makeJwt(payload) {
  const b64 = obj => Buffer.from(JSON.stringify(obj)).toString('base64url');
  return `${b64({alg: 'none', typ: 'JWT'})}.${b64(payload)}.sig`;
}

async function startHttpMock(t, handler) {
  const server = createServer(async (req, res) => {
    try {
      let raw = '';
      for await (const chunk of req) raw += chunk;
      await handler(req, res, raw);
    } catch (err) {
      res.writeHead(500, {'content-type': 'application/json'});
      res.end(JSON.stringify({error: String(err)}));
    }
  });
  server.listen(0, '127.0.0.1');
  await once(server, 'listening');
  t.after(() => {
    server.close();
    server.closeAllConnections();
  });
  return `http://127.0.0.1:${server.address().port}`;
}

test('ChatGPT OAuth account drives chat, multiDrive virtual screens, token sync, wireless pairing, and nodeless HTML app creation', {timeout: 60000}, async t => {
  const dir = await mkdtemp(join(tmpdir(), 'ulemii-chatgpt-'));
  t.after(() => rm(dir, {recursive: true, force: true}));
  const multidriveAuthFile = join(dir, 'multidrive-auth.json');

  const nowSec = Math.floor(Date.now() / 1000);
  // Expire within 30s so Ulemii automatically triggers refresh_token rotation on first model call.
  const initialAccess = makeJwt({
    exp: nowSec + 20,
    'https://api.openai.com/auth': {
      chatgpt_account_id: 'acct_ulemii_direct_01',
      chatgpt_plan_type: 'plus',
    },
  });
  const refreshedAccess = makeJwt({
    exp: nowSec + 7200,
    'https://api.openai.com/auth': {
      chatgpt_account_id: 'acct_ulemii_direct_01',
      chatgpt_plan_type: 'plus',
    },
  });
  const idToken = makeJwt({
    email: 'stone@ulemii.example',
    'https://api.openai.com/auth': {
      chatgpt_account_id: 'acct_ulemii_direct_01',
      chatgpt_plan_type: 'plus',
    },
  });

  let tokenExchanges = 0;
  let tokenRefreshes = 0;
  const oauthOrigin = await startHttpMock(t, async (req, res, raw) => {
    assert.equal(req.method, 'POST');
    assert.equal(req.url, '/oauth/token');
    const params = new URLSearchParams(raw);
    assert.equal(params.get('client_id'), 'app_EMoamEEZ73f0CkXaXp7hrann');
    res.setHeader('content-type', 'application/json');
    if (params.get('grant_type') === 'authorization_code') {
      tokenExchanges++;
      assert.equal(params.get('code'), 'oauth_test_code_123');
      assert.equal(params.get('redirect_uri'), 'http://localhost:1455/auth/callback');
      assert.ok((params.get('code_verifier') || '').length >= 32);
      res.end(JSON.stringify({
        access_token: initialAccess,
        id_token: idToken,
        refresh_token: 'rt_first_cycle',
      }));
      return;
    }
    if (params.get('grant_type') === 'refresh_token') {
      tokenRefreshes++;
      assert.equal(params.get('refresh_token'), 'rt_first_cycle');
      res.end(JSON.stringify({
        access_token: refreshedAccess,
        id_token: idToken,
        refresh_token: 'rt_rotated_cycle',
      }));
      return;
    }
    res.writeHead(400).end(JSON.stringify({error: 'unsupported_grant_type'}));
  });

  let pairCalls = [];
  let connectCalls = [];
  const fleetOrigin = await startHttpMock(t, async (req, res, raw) => {
    res.setHeader('content-type', 'application/json');
    if (req.url === '/healthz') {
      res.end(JSON.stringify({ok: true, api: '/v1', transport: 'native-tcp'}));
      return;
    }
    if (req.url === '/v1/devices') {
      res.end(JSON.stringify(['127.0.0.1:41555']));
      return;
    }
    if (req.url === '/v1/lanes') {
      res.end(JSON.stringify([]));
      return;
    }
    if (req.url === '/v1/apps') {
      res.end(JSON.stringify({
        apps: [
          {package: 'com.xingin.xhs', slug: 'xiaohongshu', label_zh: '小红书', label_en: 'Xiaohongshu', category: 'social', devices: ['127.0.0.1:41555']},
          {package: 'tv.danmaku.bili', slug: 'bilibili', label_zh: '哔哩哔哩', label_en: 'Bilibili', category: 'video', devices: ['127.0.0.1:41555']},
        ],
      }));
      return;
    }
    if (req.url === '/v1/pair') {
      const body = JSON.parse(raw);
      pairCalls.push(body);
      res.end(JSON.stringify({paired: body.pair_addr, connected: body.connect_addr || null, devices: ['127.0.0.1:41555']}));
      return;
    }
    if (req.url === '/v1/connect') {
      const body = JSON.parse(raw);
      connectCalls.push(body);
      res.end(JSON.stringify({connected: body.addr, devices: ['127.0.0.1:41555']}));
      return;
    }
    if (req.url === '/v1/fleet/browse') {
      const body = JSON.parse(raw);
      const lanes = (body.angles || ['默认视角']).map((angle, idx) => ({
        angle,
        slot: `vd-${idx}`,
        virtual_display: '1080x2400/420',
        status: 'succeeded',
        actions_executed: 6,
        summary: '本机虚拟屏实测完成',
        items: [{
          title: `小红书实测 ${angle}`,
          author: '独立评测人',
          metrics: '320 赞',
          summary: '真实无广体验记录',
          caution: '避开置顶软广帖',
        }],
      }));
      res.end(JSON.stringify({elapsed_ms: 1280, lanes}));
      return;
    }
    res.writeHead(404).end('{}');
  });

  let codexCalls = 0;
  const chatgptOrigin = await startHttpMock(t, async (req, res, raw) => {
    assert.equal(req.method, 'POST');
    assert.equal(req.url, '/codex/responses');
    assert.equal(req.headers['authorization'], `Bearer ${refreshedAccess}`);
    assert.equal(req.headers['chatgpt-account-id'], 'acct_ulemii_direct_01');
    assert.equal(req.headers['openai-beta'], 'responses=experimental');
    codexCalls++;

    const payload = JSON.parse(raw);
    assert.equal(payload.store, false);
    assert.equal(payload.stream, true);
    assert.equal(payload.model, 'gpt-5.4');
    assert.ok(typeof payload.instructions === 'string' && payload.instructions.length > 10);

    res.writeHead(200, {
      'content-type': 'text/event-stream; charset=utf-8',
      'cache-control': 'no-cache',
    });
    const sendEvent = obj => res.write(`data: ${JSON.stringify(obj)}\n\n`);

    const isJsonMode = payload.text?.format?.type === 'json_object';
    if (isJsonMode) {
      const appSpec = JSON.stringify({
        title: '小红书多屏随身刷',
        mode: 'html',
        agent: {
          instructions: 'Use multiDrive virtual screens to refresh feeds.',
          tools: ['multidrive_apps', 'multidrive_browse'],
        },
        html: `<main style="padding:18px;font-family:system-ui">
          <h1>小红书多屏随身刷</h1>
          <button id="refresh-feed" type="button" style="min-height:44px;padding:0 16px">一键并行刷屏</button>
          <div id="feed-output">就绪</div>
          <script>
            document.getElementById('refresh-feed').onclick = async () => {
              const data = await window.ulemii.tool('multidrive_browse', {
                app: '小红书',
                topic: '露营装备避坑',
                angles: ['真实差评', '平替对比']
              });
              document.getElementById('feed-output').textContent = '已刷完 ' + (data.lanes || []).length + ' 屏';
            };
          </script>
        </main>`,
        check: [
          ['click', 'refresh-feed'],
          ['see', 'feed-output', '已刷完 0 屏'],
        ],
      });
      sendEvent({
        type: 'response.completed',
        response: {
          status: 'completed',
          output: [{
            type: 'message',
            role: 'assistant',
            content: [{type: 'output_text', text: appSpec}],
          }],
        },
      });
      res.end();
      return;
    }

    const lastInput = payload.input.at(-1);
    if (lastInput?.type !== 'function_call_output') {
      const callItem = {
        type: 'function_call',
        name: 'multidrive_browse',
        call_id: 'call_md_1',
        arguments: JSON.stringify({
          app: '小红书',
          topic: '上海周末徒步避坑',
          angles: ['小众徒步路线', '真实避坑提醒'],
        }),
      };
      sendEvent({type: 'response.output_item.done', item: callItem});
      sendEvent({
        type: 'response.completed',
        response: {status: 'completed', output: [callItem]},
      });
      res.end();
      return;
    }

    const answerText = '已在本机两个虚拟屏并行刷完小红书：推荐清晨出发的小众徒步线，注意避开置顶软广帖。';
    sendEvent({type: 'response.output_text.delta', delta: answerText});
    sendEvent({
      type: 'response.completed',
      response: {
        status: 'completed',
        output: [{
          type: 'message',
          role: 'assistant',
          content: [{type: 'output_text', text: answerText}],
        }],
      },
    });
    res.end();
  });

  const binary = process.env.ULEMII_BIN || resolve(__dirname, '../../../target/debug/ulemii');
  // Deliberately pass an empty PATH so `node` is unavailable, verifying Android APK nodeless HTML app validation!
  const child = spawn(binary, ['serve', '--host', '127.0.0.1', '--port', '0', '--db', join(dir, 'apk.redb')], {
    stdio: ['ignore', 'ignore', 'pipe'],
    env: {
      HOME: dir,
      PATH: '/nonexistent-bin',
      ULEMII_CHATGPT_LOOPBACK: '0',
      ULEMII_CHATGPT_TOKEN_URL: `${oauthOrigin}/oauth/token`,
      ULEMII_CHATGPT_BASE_URL: chatgptOrigin,
      ULEMII_MULTIDRIVE_URL: fleetOrigin,
      ULEMII_MULTIDRIVE_LOCAL: '1',
      MULTIDRIVE_AUTH_FILE: multidriveAuthFile,
    },
  });
  t.after(async () => {
    if (child.pid && child.exitCode === null && child.signalCode === null) {
      const closed = once(child, 'close');
      child.kill();
      await closed;
    }
  });

  const origin = await new Promise((accept, reject) => {
    let log = '';
    child.once('error', reject);
    child.once('exit', () => reject(new Error('Server exited early:\n' + log)));
    child.stderr.setEncoding('utf8').on('data', chunk => {
      log += chunk;
      const m = log.match(/Ulemii listening on (http:\/\/127\.0\.0\.1:\d+)\r?\n/);
      if (m) accept(m[1]);
    });
  });

  async function api(path, status = 200, body, method = body !== undefined ? 'POST' : 'GET') {
    const res = await fetch(`${origin}/api/${path}`, {
      method,
      headers: body !== undefined ? {'content-type': 'application/json'} : {},
      body: body !== undefined ? JSON.stringify(body) : undefined,
    });
    const text = await res.text();
    assert.equal(res.status, status, `${method} /api/${path}: ${text}`);
    return text ? JSON.parse(text) : null;
  }

  // 1. Initial ChatGPT status is disconnected.
  const before = await api('chatgpt');
  assert.equal(before.connected, false);
  assert.equal(before.active, false);
  assert.equal(before.multidrive_shared, true);

  // 2. Start PKCE OAuth flow and complete callback exchange.
  const started = await api('chatgpt/start', 200, {model: 'gpt-5.4'});
  const authUrl = new URL(started.authorize_url);
  assert.equal(authUrl.origin, 'https://auth.openai.com');
  assert.equal(authUrl.searchParams.get('client_id'), 'app_EMoamEEZ73f0CkXaXp7hrann');
  const oauthState = authUrl.searchParams.get('state');
  assert.ok(oauthState && oauthState.length >= 24);

  const connected = await api('chatgpt/exchange', 200, {
    callback: `http://localhost:1455/auth/callback?code=oauth_test_code_123&state=${encodeURIComponent(oauthState)}`,
    model: 'gpt-5.4',
  });
  assert.equal(tokenExchanges, 1);
  assert.equal(connected.connected, true);
  assert.equal(connected.active, true);
  assert.equal(connected.email, 'stone@ulemii.example');
  assert.equal(connected.plan, 'plus');
  assert.equal(connected.model, 'gpt-5.4');

  // Verify multiDrive auth file was atomically synced with initial token.
  const syncedInitial = JSON.parse(await readFile(multidriveAuthFile, 'utf8'));
  assert.equal(syncedInitial.access_token, initialAccess);
  assert.equal(syncedInitial.account_id, 'acct_ulemii_direct_01');
  assert.equal(syncedInitial.refresh_token, 'rt_first_cycle');

  // 3. Test local wireless debugging pairing & non-loopback rejection.
  await api('multidrive/pair', 422, {pair_port: '192.168.1.50:39123', code: '654321'});
  const paired = await api('multidrive/pair', 200, {
    pair_port: '39123',
    code: '654321',
    connect_port: '41555',
  });
  assert.equal(paired.paired, '127.0.0.1:39123');
  assert.equal(pairCalls.length, 1);
  assert.deepEqual(pairCalls[0], {
    pair_addr: '127.0.0.1:39123',
    code: '654321',
    connect_addr: '127.0.0.1:41555',
  });
  const reconnected = await api('multidrive/connect', 200, {port: '41555'});
  assert.equal(reconnected.connected, '127.0.0.1:41555');
  assert.equal(connectCalls.length, 1);

  // 4. Test Chat + multiDrive parallel virtual-screen tool calling powered by ChatGPT OAuth SSE + auto-refresh!
  await api('desk', 202, {
    request_id: 'cg-desk-01',
    prompt: '帮我在小红书刷一下上海周末徒步避坑',
  });
  let turn;
  for (let i = 0; i < 400; i++) {
    turn = await api('desk/cg-desk-01');
    if (turn.status !== 'running' && turn.status !== 'queued') break;
    await delay(25);
  }
  assert.equal(turn.status, 'done', turn.error);
  assert.equal(tokenRefreshes, 1, 'Expected automatic near-expiry OAuth token refresh');
  assert.ok(turn.answer.includes('两个虚拟屏并行刷完小红书'));
  assert.equal(turn.multidrive.virtual_screens, 2);

  // Verify refreshed token was also synced to multiDrive auth file!
  const syncedRefreshed = JSON.parse(await readFile(multidriveAuthFile, 'utf8'));
  assert.equal(syncedRefreshed.access_token, refreshedAccess);
  assert.equal(syncedRefreshed.refresh_token, 'rt_rotated_cycle');

  // 5. Test Custom HTML Mini-App creation powered by ChatGPT OAuth in nodeless Android mode!
  const appTicket = await api('apps', 202, {
    request_id: 'cg-app-01',
    prompt: '做一个小红书露营装备多虚拟屏随身刷小应用',
  });
  let job;
  for (let i = 0; i < 400; i++) {
    job = await api(`jobs/${appTicket.job_id}`);
    if (job.status !== 'running' && job.status !== 'queued') break;
    await delay(25);
  }
  assert.equal(job.status, 'done', JSON.stringify(job));
  const createdApp = await api(`apps/${appTicket.app_id}`);
  assert.equal(createdApp.spec.title, '小红书多屏随身刷');
  assert.equal(createdApp.spec.mode, 'html');
  assert.deepEqual(createdApp.spec.agent.tools, ['multidrive_apps', 'multidrive_browse']);
  assert.ok(codexCalls >= 3);

  // 6. Disconnect removes stored credentials and clears multiDrive synced auth file.
  const afterDisconnect = await api('chatgpt', 200, undefined, 'DELETE');
  assert.equal(afterDisconnect.connected, false);
  await assert.rejects(() => stat(multidriveAuthFile));
});

test('Antigravity (AGY) OAuth account drives chat, multiDrive virtual screens, thoughtSignature tool loops, nodeless HTML apps, and seamless GPT <-> AGY switching', {timeout: 60000}, async t => {
  const dir = await mkdtemp(join(tmpdir(), 'ulemii-agy-'));
  t.after(() => rm(dir, {recursive: true, force: true}));
  const multidriveAuthFile = join(dir, 'multidrive-auth.json');

  const nowSec = Math.floor(Date.now() / 1000);
  let agyExchanges = 0;
  let agyRefreshes = 0;
  let loadCodeAssistCalls = 0;
  let streamCalls = 0;

  const agyOrigin = await startHttpMock(t, async (req, res, raw) => {
    if (req.method === 'POST' && req.url === '/token') {
      const params = new URLSearchParams(raw);
      assert.equal(params.get('client_id'), 'agy-test-client.example.com');
      assert.equal(params.get('client_secret'), 'agy-test-secret');
      res.setHeader('content-type', 'application/json');
      if (params.get('grant_type') === 'authorization_code') {
        agyExchanges++;
        assert.equal(params.get('code'), 'agy_auth_code_777');
        assert.equal(params.get('redirect_uri'), 'http://localhost:51121/oauth-callback');
        assert.ok((params.get('code_verifier') || '').length >= 32);
        res.end(JSON.stringify({
          access_token: 'agy_access_short_lived',
          refresh_token: 'agy_rt_initial',
          expires_in: 15,
        }));
        return;
      }
      if (params.get('grant_type') === 'refresh_token') {
        agyRefreshes++;
        assert.equal(params.get('refresh_token'), 'agy_rt_initial');
        res.end(JSON.stringify({
          access_token: 'agy_access_refreshed_live',
          expires_in: 3600,
        }));
        return;
      }
      res.writeHead(400).end(JSON.stringify({error: 'bad_grant'}));
      return;
    }
    if (req.method === 'GET' && req.url.startsWith('/userinfo')) {
      res.setHeader('content-type', 'application/json');
      res.end(JSON.stringify({email: 'stone@antigravity.example'}));
      return;
    }
    if (req.method === 'POST' && req.url === '/v1internal:loadCodeAssist') {
      loadCodeAssistCalls++;
      res.setHeader('content-type', 'application/json');
      res.end(JSON.stringify({
        cloudaicompanionProject: {id: 'proj-agy-live-99'},
      }));
      return;
    }
    if (req.method === 'POST' && req.url.startsWith('/v1internal:streamGenerateContent')) {
      streamCalls++;
      assert.equal(req.headers['authorization'], 'Bearer agy_access_refreshed_live');
      const body = JSON.parse(raw);
      assert.equal(body.project, 'proj-agy-live-99');
      assert.equal(body.userAgent, 'antigravity');
      assert.equal(body.requestType, 'agent');

      res.writeHead(200, {'content-type': 'text/event-stream; charset=utf-8'});
      const sendChunk = parts => {
        res.write(`data: ${JSON.stringify({response: {candidates: [{content: {role: 'model', parts}}]}})}\n\n`);
      };

      const isJson = body.request?.generationConfig?.responseMimeType === 'application/json';
      if (isJson) {
        const spec = JSON.stringify({
          title: 'AGY 多应用选品台',
          mode: 'html',
          agent: {
            instructions: 'Refresh multiDrive virtual screens via AGY.',
            tools: ['multidrive_browse'],
          },
          html: `<main style="padding:18px;font-family:system-ui">
            <h1>AGY 多应用选品台</h1>
            <button id="agy-run" type="button">并行刷屏</button>
            <p id="agy-out">等待刷新</p>
            <script>
              document.getElementById('agy-run').onclick = async () => {
                const r = await window.ulemii.tool('multidrive_browse', {app: '小红书', topic: '人体工学椅'});
                document.getElementById('agy-out').textContent = String((r.lanes || []).length);
              };
            </script>
          </main>`,
          check: [
            ['click', 'agy-run'],
            ['see', 'agy-out', '0'],
          ],
        });
        sendChunk([{text: '```json\n' + spec + '\n```'}]);
        res.end();
        return;
      }

      const contents = body.request.contents || [];
      const lastTurn = contents.at(-1);
      const hasFnResp = (lastTurn?.parts || []).some(p => p.functionResponse);
      if (!hasFnResp) {
        sendChunk([
          {thought: true, text: 'Let us inspect Xiaohongshu in parallel virtual screens'},
          {
            functionCall: {
              name: 'multidrive_browse',
              args: {
                app: '小红书',
                topic: '人体工学椅实测',
                angles: ['久坐腰托体验', '真实差评避坑'],
              },
            },
            thoughtSignature: 'sig-ulemii-agy-1',
          },
        ]);
        res.end();
        return;
      }

      const modelTurn = contents.at(-2);
      assert.equal(modelTurn.role, 'model');
      assert.equal(modelTurn.parts[0].thoughtSignature, 'sig-ulemii-agy-1');
      assert.equal(lastTurn.parts[0].functionResponse.name, 'multidrive_browse');
      sendChunk([{text: 'AGY 已驱动两个虚拟屏刷完小红书人体工学椅实测：优先选择网布双背款，避开底座异响批次。'}]);
      res.end();
      return;
    }
    res.writeHead(404).end('{}');
  });

  const cgTokenOrigin = await startHttpMock(t, async (req, res) => {
    const cgJwt = makeJwt({
      exp: nowSec + 7200,
      email: 'stone@chatgpt.example',
      'https://api.openai.com/auth': {
        chatgpt_account_id: 'acct_cg_switch_02',
        chatgpt_plan_type: 'pro',
      },
    });
    res.setHeader('content-type', 'application/json');
    res.end(JSON.stringify({access_token: cgJwt, id_token: cgJwt, refresh_token: 'cg_rt_switch'}));
  });

  const fleetOrigin = await startHttpMock(t, async (req, res, raw) => {
    res.setHeader('content-type', 'application/json');
    if (req.url === '/healthz') return res.end(JSON.stringify({ok: true, api: '/v1'}));
    if (req.url === '/v1/devices') return res.end(JSON.stringify(['127.0.0.1:41555']));
    if (req.url === '/v1/lanes') return res.end(JSON.stringify([]));
    if (req.url === '/v1/apps') {
      return res.end(JSON.stringify({
        apps: [{package: 'com.xingin.xhs', slug: 'xiaohongshu', label_zh: '小红书', label_en: 'Xiaohongshu', category: 'social', devices: ['127.0.0.1:41555']}],
      }));
    }
    if (req.url === '/v1/fleet/browse') {
      const body = JSON.parse(raw);
      const lanes = (body.angles || ['默认']).map((angle, i) => ({
        angle,
        slot: `vd-${i}`,
        virtual_display: '1080x2400/420',
        status: 'succeeded',
        actions_executed: 4,
        summary: 'AGY 多模态虚拟屏浏览完成',
        items: [{title: `工学椅 ${angle}`, author: '测评君', metrics: '880 赞', summary: '网布透气不塌陷', caution: '注意扶手旷量'}],
      }));
      return res.end(JSON.stringify({elapsed_ms: 940, lanes}));
    }
    res.writeHead(404).end('{}');
  });

  const binary = process.env.ULEMII_BIN || resolve(__dirname, '../../../target/debug/ulemii');
  const child = spawn(binary, ['serve', '--host', '127.0.0.1', '--port', '0', '--db', join(dir, 'agy.redb')], {
    stdio: ['ignore', 'ignore', 'pipe'],
    env: {
      HOME: dir,
      PATH: '/nonexistent-bin',
      ULEMII_AGY_LOOPBACK: '0',
      ULEMII_AGY_CLIENT_ID: 'agy-test-client.example.com',
      ULEMII_AGY_CLIENT_SECRET: 'agy-test-secret',
      ULEMII_AGY_TOKEN_URL: `${agyOrigin}/token`,
      ULEMII_AGY_USERINFO_URL: `${agyOrigin}/userinfo`,
      ULEMII_AGY_BASE_URL: agyOrigin,
      ULEMII_CHATGPT_LOOPBACK: '0',
      ULEMII_CHATGPT_TOKEN_URL: `${cgTokenOrigin}/oauth/token`,
      ULEMII_MULTIDRIVE_URL: fleetOrigin,
      ULEMII_MULTIDRIVE_LOCAL: '1',
      MULTIDRIVE_AUTH_FILE: multidriveAuthFile,
    },
  });
  t.after(async () => {
    if (child.pid && child.exitCode === null && child.signalCode === null) {
      const closed = once(child, 'close');
      child.kill();
      await closed;
    }
  });

  const origin = await new Promise((accept, reject) => {
    let log = '';
    child.once('error', reject);
    child.once('exit', () => reject(new Error('Server exited early:\n' + log)));
    child.stderr.setEncoding('utf8').on('data', chunk => {
      log += chunk;
      const m = log.match(/Ulemii listening on (http:\/\/127\.0\.0\.1:\d+)\r?\n/);
      if (m) accept(m[1]);
    });
  });

  async function api(path, status = 200, body, method = body !== undefined ? 'POST' : 'GET') {
    const res = await fetch(`${origin}/api/${path}`, {
      method,
      headers: body !== undefined ? {'content-type': 'application/json'} : {},
      body: body !== undefined ? JSON.stringify(body) : undefined,
    });
    const text = await res.text();
    assert.equal(res.status, status, `${method} /api/${path}: ${text}`);
    return text ? JSON.parse(text) : null;
  }

  // 1. Connect Antigravity via PKCE OAuth.
  const initialAgy = await api('agy');
  assert.equal(initialAgy.connected, false);
  assert.equal(initialAgy.oauth_configured, true);

  const started = await api('agy/start', 200, {model: 'gemini-3.1-pro-high'});
  const authUrl = new URL(started.authorize_url);
  assert.equal(authUrl.origin, 'https://accounts.google.com');
  assert.equal(authUrl.searchParams.get('redirect_uri'), 'http://localhost:51121/oauth-callback');
  const agyState = authUrl.searchParams.get('state');

  const linkedAgy = await api('agy/exchange', 200, {
    callback: `http://localhost:51121/oauth-callback?code=agy_auth_code_777&state=${encodeURIComponent(agyState)}`,
    model: 'gemini-3.1-pro-high',
  });
  assert.equal(agyExchanges, 1);
  assert.equal(loadCodeAssistCalls, 1);
  assert.equal(linkedAgy.connected, true);
  assert.equal(linkedAgy.active, true);
  assert.equal(linkedAgy.email, 'stone@antigravity.example');
  assert.equal(linkedAgy.project_id, 'proj-agy-live-99');

  const providerAgy = await api('provider');
  assert.equal(providerAgy.protocol, 'agy');
  assert.equal(providerAgy.agy, true);
  assert.equal(providerAgy.chatgpt, false);

  // 2. Run Chat + multiDrive virtual-screen tool loop powered by AGY (triggers auto-refresh + thoughtSignature replay).
  await api('desk', 202, {
    request_id: 'agy-desk-01',
    prompt: '帮我在小红书开虚拟屏刷一下人体工学椅实测',
  });
  let turn;
  for (let i = 0; i < 400; i++) {
    turn = await api('desk/agy-desk-01');
    if (turn.status !== 'running' && turn.status !== 'queued') break;
    await delay(25);
  }
  assert.equal(turn.status, 'done', turn.error);
  assert.equal(agyRefreshes, 1);
  assert.ok(turn.answer.includes('AGY 已驱动两个虚拟屏刷完小红书'));
  assert.equal(turn.multidrive.virtual_screens, 2);

  const syncedAgy = JSON.parse(await readFile(multidriveAuthFile, 'utf8'));
  assert.equal(syncedAgy.provider, 'agy');
  assert.equal(syncedAgy.access_token, 'agy_access_refreshed_live');
  assert.equal(syncedAgy.account_id, 'proj-agy-live-99');

  // 3. Build nodeless HTML Mini-App powered by AGY!
  const appTicket = await api('apps', 202, {
    request_id: 'agy-app-01',
    prompt: '做一个小红书人体工学椅选品对比小应用',
  });
  let job;
  for (let i = 0; i < 400; i++) {
    job = await api(`jobs/${appTicket.job_id}`);
    if (job.status !== 'running' && job.status !== 'queued') break;
    await delay(25);
  }
  assert.equal(job.status, 'done', JSON.stringify(job));
  const createdApp = await api(`apps/${appTicket.app_id}`);
  assert.equal(createdApp.spec.title, 'AGY 多应用选品台');
  assert.equal(createdApp.spec.mode, 'html');
  assert.ok(streamCalls >= 3);

  // 4. Connect ChatGPT in the same workspace, then switch seamlessly back to AGY!
  const cgStart = await api('chatgpt/start', 200, {model: 'gpt-5.4'});
  const cgState = new URL(cgStart.authorize_url).searchParams.get('state');
  await api('chatgpt/exchange', 200, {
    callback: `http://localhost:1455/auth/callback?code=cg_code&state=${encodeURIComponent(cgState)}`,
  });
  assert.equal((await api('provider')).chatgpt, true);
  assert.equal(JSON.parse(await readFile(multidriveAuthFile, 'utf8')).provider, 'chatgpt');

  const switchedBack = await api('agy', 200, {active: true, model: 'gemini-3-flash'}, 'PUT');
  assert.equal(switchedBack.active, true);
  assert.equal(switchedBack.model, 'gemini-3-flash');
  assert.equal((await api('provider')).agy, true);
  const resynced = JSON.parse(await readFile(multidriveAuthFile, 'utf8'));
  assert.equal(resynced.provider, 'agy');
  assert.equal(resynced.model, 'gemini-3-flash');

  // Disconnecting inactive ChatGPT preserves active AGY multiDrive credentials!
  await api('chatgpt', 200, undefined, 'DELETE');
  assert.equal(JSON.parse(await readFile(multidriveAuthFile, 'utf8')).provider, 'agy');
});

test('On-device Gemma 4 predictive input, direct 16 kHz audio input, everyday high-EQ replies, refusal reframing, Ultra-Fast Tier app synthesis, and 120fps swipe UI', {timeout: 60000}, async t => {
  const {chromium} = require('playwright');
  const dir = await mkdtemp(join(tmpdir(), 'ulemii-edge-ui-'));
  t.after(() => rm(dir, {recursive: true, force: true}));

  let cloudCalls = 0;
  let sawFastTierLowVerbosity = false;
  const nowSec = Math.floor(Date.now() / 1000);
  const cgJwt = makeJwt({
    exp: nowSec + 7200,
    email: 'stone@ulemii.example',
    'https://api.openai.com/auth': {
      chatgpt_account_id: 'acct_edge_fast_01',
      chatgpt_plan_type: 'pro',
    },
  });

  const oauthOrigin = await startHttpMock(t, async (_req, res) => {
    res.setHeader('content-type', 'application/json');
    res.end(JSON.stringify({access_token: cgJwt, id_token: cgJwt, refresh_token: 'rt_edge_01'}));
  });

  const chatgptOrigin = await startHttpMock(t, async (_req, res, raw) => {
    cloudCalls++;
    const payload = JSON.parse(raw);
    res.writeHead(200, {'content-type': 'text/event-stream; charset=utf-8'});
    const sendCompleted = text => {
      res.write(`data: ${JSON.stringify({
        type: 'response.completed',
        response: {
          status: 'completed',
          output: [{type: 'message', role: 'assistant', content: [{type: 'output_text', text}]}],
        },
      })}\n\n`);
      res.end();
    };

    if (payload.text?.format?.type === 'json_object') {
      assert.equal(payload.service_tier, 'fast');
      assert.equal(payload.reasoning?.effort, 'low');
      assert.equal(payload.text?.verbosity, 'low');
      sawFastTierLowVerbosity = true;
      sendCompleted(JSON.stringify({
        title: '极速灵感速记板',
        mode: 'html',
        html: '<main style="padding:18px"><h1>极速灵感速记板</h1><button id="tap-me" type="button">记录</button></main>',
      }));
      return;
    }

    if (raw.includes('这单客户报价')) {
      assert.ok(
        raw.includes('跨境家居生意') && raw.includes('35%'),
        'Business identity and margin redline must be modeled and injected on the same turn'
      );
      const callItem = {
        type: 'function_call',
        id: 'fc_ui_1',
        call_id: 'call_show_ui_1',
        name: 'show_ui',
        status: 'completed',
        arguments: JSON.stringify({
          answer: '已结合你的跨境家居毛利线备好即时报价与跟进面板，可直接拖动价格或切换回信语气：',
          program: [
            'root = Card([head, kpis, sliders, toneSeg, draftCard, chart, tbl], "soft", 3, 4)',
            '$price = 200',
            '$cost = 110',
            '$discount = 0',
            '$tone = "温和干练"',
            'net = @Round($price * (1 - $discount / 100), 1)',
            'margin = @Round((net - $cost) / net * 100, 1)',
            'head = Row([Title("跨境家居报价与回信台", "md"), Spacer(), Badge(margin >= 35 ? "守住利润线" : "低于底线", margin >= 35 ? "success" : "warning")], 2)',
            'kpis = Grid([Card([Caption("折后单价"), Title("$" + net, "xl")]), Card([Caption("预计毛利"), Title(margin + "%", "xl")])], 2, 120, 3)',
            'sliders = Grid([Slider($price, 100, 400, 10, "对外单价", "$"), Slider($discount, 0, 30, 5, "客户让利", "%")], 2, 150, 3)',
            'toneSeg = SegmentedControl($tone, ["温和干练", "推进拍板"])',
            'draftCard = Card([Text($tone == "温和干练" ? "您好，本批家居单价为 $" + net + "，排期已为您预留。" : "您好，$" + net + " 档期保留至周五，确认后即刻排产。", "sm")], "outline", 2, 3)',
            'chart = Chart("bar", [{label: "成本", val: $cost}, {label: "报价", val: net}], "label", ["val"])',
            'tbl = Table(["项目", "数值"], [["单件净利", "$" + @Round(net - $cost, 1)], ["毛利率", margin + "%"]])',
          ].join('\n'),
        }),
      };
      res.write(`event: response.output_item.done\ndata: ${JSON.stringify({type: 'response.output_item.done', item: callItem})}\n\n`);
      res.write(`event: response.completed\ndata: ${JSON.stringify({
        type: 'response.completed',
        response: {id: 'resp_ui', status: 'completed', output: [callItem]},
      })}\n\n`);
      res.end();
      return;
    }

    if (raw.includes('哪一家咖啡更便宜')) {
      assert.ok(
        raw.includes('少冰不另外加糖的生椰拿铁'),
        'Operational preference must be learned and injected into workspace profile on the same turn'
      );
      sendCompleted('已按你常喝的少冰不另外加糖生椰拿铁并行比价：美团瑞幸团购券后 9.9 元、库迪小程序券后 8.8 元、门店直点 13.5 元，领团购券到手最省钱。');
      return;
    }

    // Simulate a stiff, preachy refusal from the upstream cloud model.
    sendCompleted('抱歉，作为一个人工智能语言模型，我无法帮你和商家维权或拟写退费交涉话术，也无法满足您的请求。');
  });

  let sawGemmaAudioBytes = false;
  const gemmaBridgeOrigin = await startHttpMock(t, async (req, res, raw) => {
    assert.equal(req.headers.authorization, 'Bearer gemma-bridge-secret');
    res.setHeader('content-type', 'application/json');
    if (req.url === '/status') {
      res.end(JSON.stringify({
        ready: true,
        bundled: true,
        unpacking: false,
        downloaded_bytes: 2481831936,
        total_bytes: 2481831936,
        backend: 'LiteRT-LM GPU + Audio',
        audio_supported: true,
        model: 'gemma-4-e2b',
        error: '',
      }));
      return;
    }
    if (req.url === '/generate') {
      const body = JSON.parse(raw || '{}');
      if (body.audio_b64 && body.audio_b64.length > 60) {
        sawGemmaAudioBytes = true;
        res.end(JSON.stringify({
          text: '听出来你刚忙完挺疲惫的，今晚先好好休息，明早的日程我已经帮你记在心里了。',
          backend: 'LiteRT-LM GPU + Audio',
        }));
        return;
      }
      // Return empty for non-audio so contextual prediction / high-EQ rules remain deterministic in test
      res.end(JSON.stringify({text: '', backend: 'LiteRT-LM GPU + Audio'}));
      return;
    }
    res.end(JSON.stringify({warming: true, ready: true, bundled: true}));
  });

  const binary = process.env.ULEMII_BIN || resolve(__dirname, '../../../target/debug/ulemii');
  const child = spawn(binary, ['serve', '--host', '127.0.0.1', '--port', '0', '--db', join(dir, 'edge.redb')], {
    stdio: ['ignore', 'ignore', 'pipe'],
    env: {
      HOME: dir,
      PATH: '/nonexistent-bin',
      ULEMII_EDGE_DISABLE_AUTO: '1',
      ULEMII_GEMMA_BRIDGE_URL: gemmaBridgeOrigin,
      ULEMII_GEMMA_BRIDGE_TOKEN: 'gemma-bridge-secret',
      ULEMII_CHATGPT_LOOPBACK: '0',
      ULEMII_CHATGPT_TOKEN_URL: `${oauthOrigin}/oauth/token`,
      ULEMII_CHATGPT_BASE_URL: chatgptOrigin,
    },
  });
  t.after(async () => {
    if (child.pid && child.exitCode === null && child.signalCode === null) {
      const closed = once(child, 'close');
      child.kill();
      await closed;
    }
  });

  const origin = await new Promise((accept, reject) => {
    let log = '';
    child.once('error', reject);
    child.once('exit', () => reject(new Error('Server exited early:\n' + log)));
    child.stderr.setEncoding('utf8').on('data', chunk => {
      log += chunk;
      const m = log.match(/Ulemii listening on (http:\/\/127\.0\.0\.1:\d+)\r?\n/);
      if (m) accept(m[1]);
    });
  });

  async function api(path, status = 200, body, method = body !== undefined ? 'POST' : 'GET') {
    const res = await fetch(`${origin}/api/${path}`, {
      method,
      headers: body !== undefined ? {'content-type': 'application/json'} : {},
      body: body !== undefined ? JSON.stringify(body) : undefined,
    });
    const text = await res.text();
    assert.equal(res.status, status, `${method} /api/${path}: ${text}`);
    return text ? JSON.parse(text) : null;
  }

  // 1. Gemma 4 APK-bundled status, real-time predictive completion & direct 16 kHz WAV audio input.
  const edgeInfo = await api('edge');
  assert.equal(edgeInfo.enabled, true);
  assert.equal(edgeInfo.family, 'gemma-4');
  assert.equal(edgeInfo.preset, 'gemma-4-e2b');
  assert.equal(edgeInfo.apk_bundled, true);
  assert.equal(edgeInfo.audio_supported, true);
  assert.equal(edgeInfo.neural_loaded, true);
  const pred = await api('edge/predict', 200, {prefix: '帮我在小红书', locale: 'zh'});
  assert.ok(pred.completion.length > 0);
  assert.ok(pred.full.startsWith('帮我在小红书'));

  // Synthesize a valid 0.35s 16 kHz mono 16-bit PCM WAV (440 Hz tone) and test /api/edge/audio directly.
  function makeTestWavBase64(durationSec = 0.35) {
    const rate = 16000;
    const samples = Math.floor(rate * durationSec);
    const buf = Buffer.alloc(44 + samples * 2);
    buf.write('RIFF', 0);
    buf.writeUInt32LE(36 + samples * 2, 4);
    buf.write('WAVE', 8);
    buf.write('fmt ', 12);
    buf.writeUInt32LE(16, 16);
    buf.writeUInt16LE(1, 20);
    buf.writeUInt16LE(1, 22);
    buf.writeUInt32LE(rate, 24);
    buf.writeUInt32LE(rate * 2, 28);
    buf.writeUInt16LE(2, 32);
    buf.writeUInt16LE(16, 34);
    buf.write('data', 36);
    buf.writeUInt32LE(samples * 2, 40);
    for (let i = 0; i < samples; i++) {
      const val = Math.round(Math.sin((2 * Math.PI * 440 * i) / rate) * 12000);
      buf.writeInt16LE(val, 44 + i * 2);
    }
    return buf.toString('base64');
  }
  const testWavB64 = makeTestWavBase64(1.4);
  const directAudioRes = await api('edge/audio', 200, {
    audio_b64: testWavB64,
    mime: 'audio/wav',
    locale: 'zh',
  });
  assert.equal(directAudioRes.engine, 'gemma-4-litertlm-audio');
  assert.equal(sawGemmaAudioBytes, true);
  assert.ok(directAudioRes.text.includes('休息') || directAudioRes.text.includes('日程'));

  // 2. Everyday casual/emotional chat answered directly on-device in milliseconds (0 cloud calls!).
  await api('desk', 202, {request_id: 'edge-everyday-01', prompt: '今天好累啊，刚下班', locale: 'zh'});
  let dailyTurn;
  for (let i = 0; i < 100; i++) {
    dailyTurn = await api('desk/edge-everyday-01');
    if (dailyTurn.status === 'done') break;
    await delay(10);
  }
  assert.equal(dailyTurn.status, 'done');
  assert.equal(dailyTurn.edge, true);
  assert.equal(cloudCalls, 0, 'Everyday casual chat must be answered locally on-device');
  assert.ok(dailyTurn.answer.includes('忙完') || dailyTurn.answer.includes('松口气'));

  // 3. Connect ChatGPT mock and verify proactive high-EQ refusal replacement + Ultra-Fast Tier app creation.
  const started = await api('chatgpt/start', 200, {model: 'gpt-5.4'});
  const state = new URL(started.authorize_url).searchParams.get('state');
  await api('chatgpt/exchange', 200, {
    callback: `http://localhost:1455/auth/callback?code=edge_cg&state=${encodeURIComponent(state)}`,
  });

  await api('desk', 202, {request_id: 'edge-refusal-01', prompt: '商家霸王条款不退款，帮我投诉维权', locale: 'zh'});
  let reframedTurn;
  for (let i = 0; i < 150; i++) {
    reframedTurn = await api('desk/edge-refusal-01');
    if (reframedTurn.status === 'done') break;
    await delay(15);
  }
  assert.equal(reframedTurn.status, 'done');
  assert.ok(!reframedTurn.answer.includes('作为一个人工智能'));
  assert.ok(reframedTurn.answer.includes('高情商') || reframedTurn.answer.includes('权益'));

  const fastApp = await api('apps', 202, {request_id: 'edge-fast-app-01', prompt: '做一个极速灵感速记板'});
  let fastJob;
  for (let i = 0; i < 150; i++) {
    fastJob = await api(`jobs/${fastApp.job_id}`);
    if (fastJob.status === 'done') break;
    await delay(15);
  }
  assert.equal(fastJob.status, 'done');
  assert.equal(sawFastTierLowVerbosity, true);

  // 4. Playwright Mobile UI verification: ghost prediction, Tab accept, zero-"工作中" UI, 0ms view switch & zero overflow.
  const browser = await chromium.launch().catch(() => chromium.launch({channel: 'chrome'}));
  t.after(() => browser.close());
  const context = await browser.newContext({
    locale: 'zh-CN',
    timezoneId: 'Asia/Shanghai',
    viewport: {width: 390, height: 844},
    isMobile: true,
    hasTouch: true,
  });
  const page = await context.newPage();
  const pageErrors = [];
  page.on('pageerror', e => pageErrors.push(e.message));
  await page.goto(origin);

  // Clear restored prior desk turns so the fresh #welcome screen & proactive scenario cards are visible
  await page.locator('#desk-close').waitFor({state: 'visible'});
  await page.click('#desk-close');

  // Verify scenario-aware proactive money-saving coffee card & tap-to-pet on-device Bear dynamics on #welcome
  await page.locator('#quick .scene-card[data-scene-id="coffee-saver"]').waitFor({state: 'visible'});
  await page.click('#welcome-bear');
  await page.waitForFunction(() => {
    const bubble = document.querySelector('#bear-bubble');
    return document.body.dataset.bearMood === 'pet' && bubble && !bubble.hidden && bubble.textContent.trim().length > 0;
  });

  await page.locator('#goal').focus();
  await page.locator('#goal').fill('帮我在小红书');
  await page.waitForFunction(() => {
    const suffix = document.querySelector('#goal-ghost .goal-ghost-suffix');
    return suffix && suffix.textContent.trim().length > 0;
  });
  await page.locator('#goal').press('Tab');
  const completedVal = await page.locator('#goal').inputValue();
  assert.ok(completedVal.length > '帮我在小红书'.length, `Expected Tab to accept ghost prediction, got: ${completedVal}`);

  // Verify #create never turns into "正在执行…" and #goal never locks
  assert.equal(await page.locator('#create').textContent(), '发送');
  assert.equal(await page.locator('#goal').isDisabled(), false);

  // Verify app-operation preference capture + Bear Happy Jump ('celebrate') upon completing a money-saving comparison
  await page.locator('#goal').fill('帮我在瑞幸和美团看看哪一家咖啡更便宜，我平时喝少冰不另外加糖的生椰拿铁');
  await page.click('#create');
  await page.locator('.pref-saved-pill').waitFor({state: 'visible'});
  await page.waitForFunction(() => {
    const answers = [...document.querySelectorAll('.desk-answer')];
    return answers.some(el => el.textContent.includes('9.9 元')) && document.body.dataset.bearMood === 'celebrate';
  });
  const memAfter = await api('memory');
  assert.ok(memAfter.rules.some(r => r.text.includes('少冰不另外加糖的生椰拿铁')));
  const scenesAfter = await api('edge/scenes', 200, {hour: 14, locale: 'zh'});
  assert.equal(scenesAfter.scenes[0].id, 'coffee-saver');
  assert.equal(scenesAfter.scenes[0].personalized, true);
  assert.ok(scenesAfter.scenes[0].prompt.includes('生椰拿铁'));

  // Verify direct audio attachment tray + sending voice clip straight to Gemma 4 in UI
  await page.locator('#goal').fill('');
  await page.evaluate(b64 => {
    window.attachAudioClip({
      audio_b64: b64,
      mime: 'audio/wav',
      duration_ms: 1400,
      label: 'voice-note.wav',
    });
  }, testWavB64);
  assert.equal(await page.locator('#audio-tray').isHidden(), false);
  assert.equal(await page.locator('#create').isDisabled(), false);
  await page.click('#create');
  await page.locator('.desk-audio-pill').waitFor({state: 'visible'});
  await page.waitForFunction(() => {
    const answers = [...document.querySelectorAll('.desk-answer')];
    return answers.some(el => el.textContent.includes('今晚先好好休息'));
  });

  // Verify multi-domain user modeling (business + mail) + inline Open-Intelligent-UI reactive components in chat
  await page.locator('#goal').fill('我是做跨境家居生意的，毛利底线不低于 35%，帮我测算这单客户报价');
  await page.click('#create');
  const oui = page.locator('.oui-surface').last();
  await oui.waitFor({state: 'visible'});
  assert.ok((await oui.textContent()).includes('$200'));
  assert.ok((await oui.textContent()).includes('45%'));
  // Drag/change the discount slider from 0% to 20% ($200 -> $160, margin -> 31.3%) and switch tone pill in 0ms!
  await oui.locator('input.oui-slider').nth(1).evaluate(el => {
    el.value = '20';
    el.dispatchEvent(new Event('input', {bubbles: true}));
  });
  await oui.getByRole('tab', {name: '推进拍板'}).click();
  await page.waitForFunction(() => {
    const surface = [...document.querySelectorAll('.oui-surface')].pop();
    return surface && surface.textContent.includes('$160') && surface.textContent.includes('低于底线') && surface.textContent.includes('档期保留至周五');
  });

  // Return to #welcome to verify modeled #care-strip, business elevation, and 0ms lens tabs with zero technical jargon
  await page.click('#desk-close');
  await page.locator('#care-strip').waitFor({state: 'visible'});
  const welcomeText = await page.locator('#welcome').textContent();
  assert.ok(welcomeText.includes('替你放在心上'));
  for (const jargon of ['RSI', 'OPRO', 'ACE', 'AWM', 'SkillAdam', 'code0', 'openui-lang']) {
    assert.equal(welcomeText.includes(jargon), false, `Must never expose technical jargon: ${jargon}`);
  }
  await page.locator('#scene-lenses [data-lens-id="work"]').click();
  assert.equal(await page.locator('#quick .scene-card[data-scene-id="mail-followup"]').isVisible(), true);
  assert.equal(await page.locator('#quick .scene-card[data-scene-id="business-pulse"]').isVisible(), true);
  await page.locator('#scene-lenses [data-lens-id="life"]').click();
  assert.equal(await page.locator('#quick .scene-card[data-scene-id="coffee-saver"]').isVisible(), true);

  // Instant 0ms switch to Apps and back to Chat with zero horizontal overflow
  await page.click('#quick-apps');
  assert.equal(await page.evaluate(() => document.body.dataset.view), 'apps');
  const hasOverflow = await page.evaluate(() => ['html', 'body', '#workspace'].some(sel => {
    const el = document.querySelector(sel);
    return el && el.scrollWidth > el.clientWidth + 1;
  }));
  assert.equal(hasOverflow, false);
  await page.click('#quick-apps');
  assert.equal(await page.evaluate(() => document.body.dataset.view), 'chat');
  assert.deepEqual(pageErrors, []);
});
