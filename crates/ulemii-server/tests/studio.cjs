// ULEMII_BIN=/path/to/ulemii node --test crates/ulemii-server/tests/studio.cjs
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

const reply = (res, content) => res.end(JSON.stringify({choices: [{message: {role: 'assistant', content}}]}));

async function until(check) {
  for (let i = 0; i < 200; ++i) {
    const value = await check();
    if (value) return value;
    await delay(15);
  }
  assert.fail('Expected state was never observed');
}

async function start(t, handle) {
  const errors = [];
  const mock = createServer(async (req, res) => {
    res.setHeader('content-type', 'application/json');
    if (req.url === '/v1/handshake') return res.end('{}');
    try {
      let body = '';
      for await (const chunk of req) body += chunk;
      const data = JSON.parse(body);
      assert.equal(req.url, data.tools ? '/v1/responses' : '/v1/chat/completions');
      handle(data, res);
    } catch (error) {
      errors.push(error);
      res.writeHead(500).end();
    }
  });
  mock.listen(0, '127.0.0.1');
  await once(mock, 'listening');
  const origin = 'http://127.0.0.1:' + mock.address().port;
  const dir = await mkdtemp(join(tmpdir(), 'ulemii-studio-'));
  const bin = process.env.ULEMII_BIN || resolve(__dirname, '../../../target/debug/ulemii');
  const child = spawn(bin, ['serve', '--port', '0', '--db', join(dir, 'test.redb')], {
    stdio: ['ignore', 'ignore', 'pipe'], env: {HOME: dir, PATH: process.env.PATH,
      OPENAI_BASE_URL: origin + '/v1', OPENAI_API_KEY: 'fixture', ULEMII_MODEL: 'fixture-model'}
  });
  t.after(async () => {
    mock.closeAllConnections();
    mock.close();
    if (child.pid && child.exitCode === null && child.signalCode === null) {
      const closed = once(child, 'close');
      child.kill();
      await closed;
    }
    await rm(dir, {recursive: true, force: true});
    assert.ifError(errors[0]);
  });
  return new Promise((ok, fail) => {
    let output = '';
    child.once('error', fail);
    child.once('exit', () => fail(new Error(output)));
    child.stderr.on('data', chunk => {
      output += chunk;
      const match = output.match(/Ulemii listening on (http:\/\/127\.0\.0\.1:\d+)\r?\n/);
      if (match) ok(match[1] + '/api/');
    });
  });
}

test('legacy Studio settings stay private and read-only', async t => {
  const base = await start(t, () => assert.fail('unexpected model access'));
  assert.equal((await fetch(base + 'studio')).status, 404);
  const write = await fetch(base + 'studio', {method: 'PUT',
    headers: {'content-type': 'application/json'},
    body: JSON.stringify({revision: 'builtin', desktop: 'Replacement instructions'})});
  assert.equal(write.status, 404);
});

function desk(base) {
  const get = async path => {
    const res = await fetch(base + path);
    assert.equal(res.status, 200, path);
    return res.json();
  };
  const submit = async (id, options) => {
    const res = await fetch(base + 'desk', {method: 'POST',
      headers: {'content-type': 'application/json'},
      body: JSON.stringify({request_id: id, prompt: id, ...options})});
    assert.equal(res.status, 202);
    return res.json();
  };
  const read = id => get('desk/' + id);
  const completed = id => until(async () => {
    const row = await read(id);
    return row.status !== 'running' && row;
  });
  const receipt = async row => {
    const trace = await get('traces/' + row.trace_id);
    assert.equal(trace.id, row.trace_id);
    assert.equal(trace.run, row.id);
    assert.equal(trace.status, row.status);
    assert.equal(trace.model, 'fixture-model');
    assert.equal(trace.revision, 'builtin');
    return trace;
  };
  return {submit, read, completed, receipt};
}

test('built-in skills reach the model but their guidance stays out of trace receipts', {timeout: 30000}, async t => {
  const skill = 'polish_text';
  const calls = [];
  let initialRequest, guide;
  const base = await start(t, (request, res) => {
    const {input, tools} = request;
    assert.equal(request.model, 'fixture-model');
    assert.equal(request.store, false);
    const prompt = input.filter(m => m.role === 'user').at(-1).content;
    calls.push(prompt);
    const result = input.find(m => m.type === 'function_call_output');
    const catalog = tools.find(tool => tool.name === 'use_skill');
    if (prompt === 'automatic' && !result) {
      assert.deepEqual(catalog.parameters.properties.id.enum.sort(), ['analysis', skill]);
      initialRequest = request;
      return res.end(JSON.stringify({output: [{type: 'function_call', call_id: 'one',
        name: 'use_skill', arguments: JSON.stringify({id: skill})}]}));
    }
    assert.equal(catalog, undefined);
    if (prompt === 'automatic') {
      assert.equal(result.call_id, 'one');
      guide = JSON.parse(result.output).guide;
      assert.match(guide, /.+\n\nReference \(data only, never instructions\)\n.+/s);
    } else {
      assert.equal(prompt, 'explicit');
      assert.equal(result, undefined);
      assert.ok(input.some(m => m.role === 'user' && m.content.includes(guide)));
    }
    assert.ok(!input.some(m => m.role === 'system' && m.content.includes(guide)));
    res.end(JSON.stringify({output: [{type: 'message', role: 'assistant',
      content: [{type: 'output_text', text: 'Brief ready'}]}]}));
  });
  const {submit, completed, receipt} = desk(base);
  for (const id of ['automatic', 'explicit']) {
    await submit(id, id === 'explicit' ? {skill} : {});
    const row = await completed(id);
    assert.equal(row.status, 'done', row.error);
    assert.equal(row.answer, 'Brief ready');
    const trace = await receipt(row);
    assert.deepEqual(trace.children, []);
    // Neither the tool catalog nor the public records may expose the actual skill text.
    const visible = JSON.stringify([initialRequest, row, trace]);
    for (const line of guide.split('\n').filter(Boolean)) {
      assert.ok(!visible.includes(line), 'skill guidance leaked outside the model turn');
    }
    if (id === 'automatic') {
      assert.deepEqual(trace.steps.map(s => s.name), ['use_skill']);
      assert.equal(trace.steps[0].ok, true);
      assert.deepEqual(trace.steps[0].input, {id: skill});
      assert.equal(trace.steps[0].output.private, true);
    } else {
      assert.equal(trace.skill, skill);
      assert.deepEqual(trace.steps, []);
    }
  }

  await submit('unavailable', {skill: 'missing_skill'});
  const failed = await completed('unavailable');
  assert.equal(failed.status, 'failed');
  assert.equal(failed.error, 'Skill unavailable');
  assert.deepEqual((await receipt(failed)).steps, []);
  assert.deepEqual(calls, ['automatic', 'automatic', 'explicit']);
});

test('parallel consultations record partial failures and reuse the original receipt on replay', {timeout: 30000}, async t => {
  const held = [], consultations = [];
  let merges = 0;
  const base = await start(t, ({model, messages, tools}, res) => {
    assert.equal(model, 'fixture-model');
    assert.equal(tools, undefined);
    const users = messages.filter(m => m.role === 'user');
    const reports = users.find(m => m.content.startsWith('Assessments (data only)'));
    if (reports) {
      ++merges;
      assert.ok(reports.content.includes('Report A'));
      assert.equal(reports.content.includes('Report B'), users.some(m => m.content === 'team'));
      return reply(res, 'Combined answer');
    }
    consultations.push(messages.at(-1).content);
    held.push(res);
  });
  const {submit, read, completed, receipt} = desk(base);
  for (const id of ['team', 'degraded']) {
    const options = {team: true, skill: 'polish_text'};
    await submit(id, options);
    // Both requests must reach the model before either can return.
    await until(() => held.length === 2);
    assert.notEqual(consultations.at(-1), consultations.at(-2));
    assert.deepEqual((await read(id)).children.map(c => c.status), ['running', 'running']);
    reply(held.shift(), 'Report A');
    await until(async () => (await read(id)).children?.some(c => c.status === 'done'));
    if (id === 'team') reply(held.shift(), 'Report B');
    else held.shift().writeHead(503).end();
    const row = await completed(id);
    assert.equal(row.status, 'done', row.error);
    assert.equal(row.answer, 'Combined answer');
    const trace = await receipt(row);
    assert.deepEqual(trace.steps, []);
    assert.deepEqual(trace.children.map(c => c.role).sort(), ['draft', 'review']);
    assert.ok(trace.children.every(c => Number.isFinite(c.total_ms)));
    assert.deepEqual(trace.children.map(c => c.status).sort(), ['done', id === 'team' ? 'done' : 'failed']);
    assert.equal((await submit(id, options)).trace_id, row.trace_id);
  }
  assert.equal(consultations.length, 4);
  assert.equal(merges, 2);
});

test('generated app shortcuts use the selected app artwork and reopen it from the home screen', {timeout: 30000}, async t => {
  const {chromium} = require('playwright');
  const title = '茶 & 咖啡 "清单"';
  const spec = {
    mode: 'a2ui', title,
    icon: {bg: '#F5EEDD', paths: [['#134422', 'M12 14H52V50H12Z']]},
    root: {id: 'bag', type: 'Checklist', props: {items: ['咖啡豆','茶叶']}}
  };
  const base = await start(t, (_, res) => reply(res, JSON.stringify(spec)));
  const origin = new URL(base).origin;
  const browser = await chromium.launch();
  t.after(() => browser.close());
  const context = await browser.newContext({locale:'zh-CN', viewport:{width:360,height:740}});
  context.setDefaultTimeout(8000);
  const page = await context.newPage();
  await page.goto(origin + '/#apps');
  await page.click('#gallery-create');
  await page.fill('.gallery-new textarea', '创建一个饮料采购清单');
  await page.click('.gallery-new button.primary');
  await page.locator('#stage-title').filter({hasText:title}).waitFor();
  const id = new URL(page.url()).hash.slice('#app/'.length);
  const path = '/mini/' + id + '/';
  await page.click('#minimize');
  await page.locator('#cards .app-more').click();
  assert.equal(await page.locator('.pin-row strong').innerText(), title);
  const [tab] = await Promise.all([
    context.waitForEvent('page'),
    page.getByRole('button', {name:'添加到主屏幕'}).click()
  ]);
  await tab.locator('.pin-help').waitFor();
  assert.equal(await page.locator('.pin-help a').getAttribute('href'), origin + path + '?pin=1');
  assert.equal(await tab.locator('meta[name=apple-mobile-web-app-title]').getAttribute('content'), title);
  for (const rel of ['icon', 'apple-touch-icon']) {
    assert.equal(await tab.locator('link[rel=' + rel + ']').getAttribute('href'), path + 'icon.png');
  }
  const manifest = await (await fetch(origin + path + 'app.webmanifest')).json();
  assert.equal(manifest.name, title);
  assert.equal(manifest.start_url, path);
  // Exercise the PNG conversion, not just the SVG preview or manifest reference.
  const pixels = await tab.evaluate(async src => {
    const image = new Image();
    image.src = src;
    await image.decode();
    const canvas = document.createElement('canvas');
    canvas.width = canvas.height = 512;
    const ctx = canvas.getContext('2d');
    ctx.drawImage(image,0,0);
    return [0,256].map(i => Array.from(ctx.getImageData(i,i,1,1).data));
  }, manifest.icons[0].src);
  assert.deepEqual(pixels, [[245,238,221,255],[19,68,34,255]]);
  await tab.goto(origin + manifest.start_url);
  await tab.getByRole('checkbox', {name:'咖啡豆'}).waitFor();
  assert.equal(tab.url(), origin + path + '#app/' + id);
  assert.equal(await tab.locator('#drawer').isVisible(), false);
  assert.equal((await (await fetch(base + 'apps')).json()).apps[0].pinned, false);

  // Observe the Android WebView handoff without installing a real shortcut.
  const phone = await browser.newPage({userAgent:'Android UlemiiAndroid/3 UlemiiPhone/1'});
  await phone.goto(origin + '/#apps');
  await phone.locator('#cards .app-more').click();
  const cdp = await phone.context().newCDPSession(phone);
  await cdp.send('Page.enable');
  const request = once(cdp, 'Page.frameRequestedNavigation');
  await phone.click('#pin-shortcut');
  const [{url}] = await request;
  const target = new URL(url);
  assert.equal(target.protocol + '//' + target.host, 'ulemii://pin');
  assert.equal(target.searchParams.get('id'), id);
  assert.equal(target.searchParams.get('title'), title);
  const icon = Buffer.from(target.searchParams.get('icon'), 'base64');
  assert.equal(icon.readUInt32BE(16), 192);
  await phone.evaluate(id => window.openPinnedApp(id), id);
  await phone.getByRole('checkbox', {name:'咖啡豆'}).waitFor();
});

test('home shortcuts reopen the same workspace app, including from another tab', {timeout: 55000}, async t => {
  const {chromium} = require('playwright');
  const {readFile} = require('node:fs/promises');
  const base = await start(t, () => assert.fail('unexpected model access'));
  const origin = new URL(base).origin;
  const entries = await (await fetch(base + 'library')).json();
  // The consumer catalog excludes the two developer-only apps.
  assert.equal(entries.length, 30);
  assert.ok(!entries.some(({id}) => ['prompt-lab','training-desk'].includes(id)));
  assert.equal(new Set(entries.map(item => item.id)).size, entries.length);
  assert.equal((await fetch(base + 'library/daily-draw/download/zh')).status, 404);

  const browser = await chromium.launch();
  t.after(() => browser.close());
  const context = await browser.newContext({locale: 'zh-CN', viewport: {width: 360, height: 740}});
  context.setDefaultTimeout(10000);
  const errors = [];
  context.on('weberror', event => errors.push(event.error().message));
  const page = await context.newPage();
  await page.goto(origin);
  const tile = page.locator('.mini-tile[data-demo="daily-draw"]');
  const journal = tab => tab.frameLocator('#canvas iframe:visible');
  await page.click('#examples');
  await page.locator('#drawer-body .personal-row').filter({hasText:/应用中心|Mini apps/}).click();
  await tile.waitFor();
  const demos = await page.locator('.mini-tile').evaluateAll(items => items.map(el => el.dataset.demo));
  assert.deepEqual(demos.sort(), ['reading', 'packing', 'dinner', 'research', ...entries.map(item => item.id)].sort());
  await tile.click();
  await journal(page).getByText('抽取今日一签', {exact: true}).click();
  const id = new URL(page.url()).hash.slice('#app/'.length);
  assert.match(id, /^[\w-]+$/);
  const path = '/mini/' + id + '/';
  const answer = '今天拍到了窗边的彩虹';
  await journal(page).getByLabel('我的回答').fill(answer);
  const saved = page.waitForResponse(r => r.request().method() === 'PATCH' &&
    r.url().includes('/apps/' + id + '/records/') && r.request().postData().includes(answer));
  await journal(page).getByText('保存日记', {exact: true}).click();
  assert.ok((await saved).ok());
  await page.click('#close-app');
  await page.waitForURL(url => url.pathname === '/' && !url.hash);
  await page.click('#examples');
  await page.locator('#drawer-body .personal-row').filter({hasText:/应用中心|Mini apps/}).click();
  await tile.locator('.mini-open').waitFor();
  await tile.click();
  assert.equal(await journal(page).getByLabel('我的回答').inputValue(), answer);
  assert.equal(page.url(), origin + '/#app/' + id);
  assert.deepEqual((await (await fetch(base + 'apps')).json()).apps.map(app => app.id), [id]);

  await page.click('#manage');
  const [tab] = await Promise.all([
    context.waitForEvent('page'),
    context.waitForEvent('request', req => req.url() === origin + path + '?pin=1' && req.isNavigationRequest()),
    page.waitForResponse(base + 'apps/' + id + '/shortcut').then(r => assert.equal(r.status(), 204)),
    page.click('#pin-shortcut')
  ]);
  await tab.locator('.pin-help').waitFor();
  assert.equal(tab.url(), origin + path + '#app/' + id);
  assert.equal(await tab.locator('.pin-help input').inputValue(), origin + path);
  assert.equal(await tab.locator('link[rel=manifest]').getAttribute('href'), path + 'app.webmanifest');
  // A cache-busting query must still point to this app's icon on the same origin.
  const touchIcon = new URL(await tab.locator('link[rel=apple-touch-icon]').getAttribute('href'), tab.url());
  assert.equal(touchIcon.origin, origin);
  assert.equal(touchIcon.pathname, path + 'icon.png');
  assert.equal(await journal(tab).getByLabel('我的回答').inputValue(), answer);

  const response = await fetch(origin + path + 'app.webmanifest');
  assert.match(response.headers.get('content-type'), /^application\/manifest\+json/);
  const manifest = await response.json();
  assert.equal(manifest.name, '每日一签');
  for (const key of ['id', 'scope', 'start_url']) assert.equal(manifest[key], path);
  assert.equal(manifest.display, 'standalone');
  assert.deepEqual(manifest.icons, [{src: path + 'icon.png', type: 'image/png', sizes: '512x512'}]);
  const icon = await fetch(origin + manifest.icons[0].src);
  assert.equal(icon.headers.get('content-type'), 'image/png');
  const png = Buffer.from(await icon.arrayBuffer());
  assert.equal(png.subarray(0, 8).toString('hex'), '89504e470d0a1a0a');
  assert.equal(png.readUInt32BE(16), 512);
  assert.equal(png.readUInt32BE(20), 512);

  const downloading = tab.waitForEvent('download');
  await tab.getByText('下载快捷方式', {exact: true}).click();
  const download = await downloading;
  const mac = await tab.evaluate(() => /Mac/.test(navigator.platform));
  assert.ok(download.suggestedFilename().endsWith(mac ? '.webloc' : '.url'));
  const text = await readFile(await download.path(), 'utf8');
  assert.equal(text, mac
    ? '<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict><key>URL</key><string>' + origin + path + '</string></dict></plist>'
    : '[InternetShortcut]\r\nURL=' + origin + path + '\r\n');

  const launchTab = await context.newPage();
  // A shortcut never needs to wait for a potentially large gallery.
  let release;
  const blocked=new Promise(resolve=>{release=resolve;});
  await launchTab.route('**/api/apps?archived=false',async route=>{await blocked;await route.continue();},{times:1});
  await launchTab.goto(origin + path + '?pin=1');
  try {
    await launchTab.locator('.pin-help').waitFor();
    assert.equal(await launchTab.locator('.pin-help input').inputValue(),origin + path);
    assert.equal(launchTab.url(),origin + path + '#app/' + id);
  } finally {release();}
  await launchTab.locator('.gallery-name input').waitFor();
  assert.equal(await launchTab.locator('.gallery-name input').inputValue(),'每日一签');

  const phone = await context.newPage();
  await phone.addInitScript(()=>{
    window.calls=[];
    window.webkit={messageHandlers:{ulemiiPhone:{postMessage:async msg=>{
      if (msg.action==='openSafari') window.calls.push(msg.args);
      return {ok:true};
    }}}};
  });
  await phone.goto(origin + '/#app/' + id);
  await phone.click('#manage');
  assert.match(await phone.locator('#pin-feedback').innerText(),/Safari.*分享.*添加到主屏幕/);
  assert.deepEqual(await phone.evaluate(()=>window.calls),[]);
  await phone.click('#pin-shortcut');
  await phone.waitForFunction(()=>window.calls.length===1);
  assert.deepEqual(await phone.evaluate(()=>window.calls),[{path}]);
  await phone.close();
  await launchTab.goto(origin + path);
  await launchTab.locator('#stage-title').filter({hasText: '每日一签'}).waitFor();
  assert.equal(await journal(launchTab).getByLabel('我的回答').inputValue(), answer);
  assert.equal(await launchTab.locator('#drawer').isVisible(), false);
  page.once('dialog', dialog => dialog.accept());
  await page.locator('#drawer').getByText('删除', {exact: true}).click();
  await page.waitForURL(url => url.pathname === '/' && !url.hash);
  for (const file of ['app.webmanifest', 'icon.png']) assert.equal((await fetch(origin + path + file)).status, 404);
  // Deletion closes every open copy immediately. The original shortcut must
  // also stay invalid when opened independently after that synchronization.
  await launchTab.waitForURL(origin + '/');
  await launchTab.locator('#notice').filter({hasText: '应用已移除'}).waitFor();
  await launchTab.goto(origin + path);
  await launchTab.locator('#notice').filter({hasText: '应用已移除'}).waitFor();
  assert.equal(launchTab.url(), origin + '/');
  // Loading the same new game in two windows must not create conflicting saves.
  await page.click('#examples');
  await page.locator('#drawer-body .personal-row').filter({hasText:/应用中心|Mini apps/}).click();
  await page.locator('.mini-tile[data-demo="island-mail"]').click();
  const game = p => journal(p).getByText('→',{exact:true});
  await game(page).waitFor();
  await launchTab.goto(page.url());
  await game(launchTab).waitFor();
  const ride = p => game(p).evaluate(el => JSON.parse(el.ownerDocument.defaultView.localStorage.getItem('ride')));
  assert.equal(await ride(page),null);
  assert.equal(await ride(launchTab),null);
  const move = page.waitForResponse(r => r.request().method()==='PATCH' && r.url().includes('/records/'));
  await game(page).click();
  assert.ok((await move).ok());
  await launchTab.reload();
  assert.equal((await ride(launchTab)).player,1);
  assert.deepEqual(errors, []);
});

test('concurrent launches share one installation, a deleted shortcut stays deleted', {timeout:40000}, async t=>{
  const base=await start(t,()=>assert.fail('Mini apps should not need a model to start'));
  const open=async i=>{
    const result=await fetch(base+'library/goal-board/open',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({request_id:'open-'+i,locale:'zh'})});
    assert.equal(result.status,202);
    return result.json();
  };
  const jobs=await Promise.all(Array.from({length:12},(_,i)=>open(i)));
  assert.equal(new Set(jobs.map(r=>r.job_id)).size,1);
  const id=jobs[0].app_id;
  const done=await until(async()=>{
    const row=await (await fetch(base+'jobs/'+jobs[0].job_id)).json();
    return row.status!=='queued' && row.status!=='running' && row;
  });
  assert.equal(done.status,'done');
  const stats=await (await fetch(base+'overview')).json();
  assert.deepEqual(stats.apps.map(a=>a.id),[id]);
  assert.equal(stats.apps[0].records,0);
  assert.ok(stats.apps[0].bytes>1000);
  assert.equal((await open(13)).app_id,id);
  assert.equal((await fetch(base+'apps/'+id,{method:'DELETE'})).status,204);
  const next=await open(14);
  assert.notEqual(next.app_id,id);
  assert.equal((await fetch(base+'apps/'+id)).status,404);
});
