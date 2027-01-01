// Exercise the production server and mobile shell. No external model or hardware required.
const assert = require('node:assert/strict');
const {randomBytes} = require('node:crypto');
const {spawn} = require('node:child_process');
const fs = require('node:fs/promises');
const os = require('node:os');
const path = require('node:path');
const net = require('node:net');
const {chromium} = require('playwright');

const root = path.join(__dirname, '../../..');
const pause = ms => new Promise(r => setTimeout(r, ms));
const port = () => new Promise((resolve, reject) => {
  const s = net.createServer();
  s.on('error', reject);
  s.listen(0, '127.0.0.1', () => {
    const p = s.address().port;
    s.close(() => resolve(p));
  });
});

async function main() {
  const out = process.env.DESKBOT_EVIDENCE;
  if (out) await fs.mkdir(out, {recursive:true});
  const dir = await fs.mkdtemp(path.join(os.tmpdir(),'ulemii-focus-'));
  const children = [];
  const env = {...process.env};
  for (const k of Object.keys(env)) {
    if (/^(ULEMI_|OPENAI_|ANTHROPIC_|GEMINI_|GOOGLE_|DEEPSEEK_)/.test(k)) delete env[k];
  }
  env.ULEMI_TOKEN = randomBytes(16).toString('hex');
  const call = (url, body, method=body?'POST':'GET') => fetch(url,{
    method, headers:{Authorization:'Bearer '+env.ULEMI_TOKEN,'Content-Type':'application/json'},
    body:body?JSON.stringify(body):undefined
  });
  env.ULEMI_DESKBOT_KEY = randomBytes(32).toString('hex');
  env.ULEMI_DESKBOT_PORT = String(await port());
  let p = await port();
  while (String(p) === env.ULEMI_DESKBOT_PORT) p = await port();
  const base = 'http://127.0.0.1:' + p;
  // An HTTP phone workspace on the LAN lacks localhost-only secure APIs.
  // Map the reserved name to the test service in Playwright. Only loopback listens.
  const phoneHTTP = process.argv.includes('--phone-http');
  const phoneBase = phoneHTTP ? 'http://ulemii.test:' + p : base;
  const child = (command, args) => {
    const c = spawn(command,args,{cwd:root,env,windowsHide:true});
    children.push(c);
    c.on('error', err => console.error(err.message));
    c.stderr.on('data', data => {
      const msg = data.toString();
      if (/error|panic|exception/i.test(msg)) console.error(msg.slice(-480));
    });
    return c;
  };
  const codes = [];
  const timeline = path.join(dir,'events.jsonl');
  const body = child(process.env.PYTHON || 'python', ['-B','examples/deskbot/bridge.py','--simulate',
    '--db',path.join(dir,'adapter.db'),'--trace',timeline]);
  body.stdout.setEncoding('utf8');
  body.stdout.on('data', s => {
    for (const m of s.matchAll(/Pairing code: (\d{6})/g)) codes.push(m[1]);
  });
  const app = child(process.env.ULEMI_BIN || path.join(root,'target','debug','ulemi'),
    ['serve','--port',String(p),'--db',path.join(dir,'test.redb')]);
  const sent = cmd => body.stdin.write(cmd+'\n');
  const errors = [];
  const closing = new WeakSet();
  let browser, mobile, pc;
  const results = {mode:'simulated',sync_ms:{}};
  async function open(mobile) {
    const origin = mobile ? phoneBase : base;
    const context = await browser.newContext({httpCredentials:{username:'ulemii',password:env.ULEMI_TOKEN}, ...mobile
      ? {viewport:{width:390,height:844},locale:'zh-CN',isMobile:true,hasTouch:true}
      : {viewport:{width:1366,height:860},locale:'en-US',timezoneId:'America/New_York'}});
    const page = await context.newPage();
    page.setDefaultTimeout(9000);
    page.on('pageerror', e => errors.push(e.message));
    await page.route('**/*', async route => {
      const url=route.request().url();
      if (!url.startsWith(origin+'/')) return route.abort();
      if (origin === base) return route.continue();
      try {
        const response = await route.fetch({url:base+url.slice(origin.length),maxRedirects:0});
        await route.fulfill({response});
      } catch {
        // Closing a tab cancels any request still reading an event stream.
        if (!closing.has(page)) {
          errors.push('Phone workspace request interrupted');
          await route.abort('failed').catch(()=>{});
        }
      }
    });
    return page;
  }
  async function capture(page, name) {
    if (out) await page.screenshot({path:path.join(out,name+'.png'), animations:'disabled', mask:[page.locator('.df-code:not(:placeholder-shown)')]});
  }
  const phase = (page,key) => page.locator('.desk-focus[data-phase="'+key+'"]').waitFor();
  const state = (page,key) => page.locator('.desk-focus[data-state="'+key+'"]').waitFor();
  async function pair(page) {
    for (let i=0;i<40 && !codes.length;i++) await pause(50);
    assert(codes.length);
    await page.locator('.df-code').fill(codes.shift());
    await page.locator('.df-pair button').click();
    await state(page,'connected');
  }
  async function both(key, name, act) {
    // Include the gesture and measure the first matching DOM state on both
    // clients without the selector retry backoff.
    const start = performance.now();
    await act();
    await Promise.all([mobile, pc].map(page=>page.waitForFunction(
      phase => document.querySelector('.app-view:not([hidden]) .desk-focus')?.dataset.phase === phase,
      key, {polling:16,timeout:5000})));
    results.sync_ms[name] = Math.round(performance.now()-start);
  }
  try {
    for(let i=0;i<120;i++) {
      if (app.exitCode !== null || body.exitCode !== null) throw Error('Service stopped during startup');
      if (codes.length && (await call(base+'/api/apps').catch(()=>null))?.ok) break;
      await pause(100);
    }
    assert.equal((await fetch(base+'/api/apps')).status,401);
    browser = await chromium.launch({headless:true,executablePath:process.env.BROWSER_BIN || undefined});
    mobile = await open(true);
    const front=await mobile.goto(phoneBase);
    assert.equal(front.status(),200);
    assert.equal(await mobile.evaluate(()=>window.isSecureContext),!phoneHTTP);
    await mobile.locator('#goal').fill('帮我做一个 25 分钟的阅读专注钟');
    await capture(mobile,'00-prompt');
    await mobile.locator('#create').tap();
    await state(mobile,'unpaired');
    const url = mobile.url();
    assert(url.includes('#app/'));
    const id = url.split('#app/').pop();
    const resource = base+'/api/apps/'+id;
    const phoneControl = phoneBase+'/api/apps/'+id+'/deskbot';
    const saved = await (await call(resource)).json();
    assert.equal(saved.deskbot.minutes,25);
    assert(!JSON.stringify(saved).includes(env.ULEMI_DESKBOT_KEY));
    assert(!JSON.stringify(saved).includes(codes[0]));
    const control = (q, resourceUrl=resource) => call(resourceUrl+'/deskbot',{version:saved.version,...q});
    const read = async () => (await control({action:'read'})).json();
    assert.equal((await control({action:'read',version:0})).status,409);
    assert.equal((await control({action:'retire',op_id:'private'})).status,422);
    assert.ok(!(await control({action:'read',owner:'f'.repeat(64)})).ok);
    await capture(mobile,'01-pair');
    const wrong=String((Number(codes[0])+1)%1000000).padStart(6,'0');
    await mobile.locator('.df-code').fill(wrong);
    await mobile.locator('.df-pair button').tap();
    await mobile.getByText('配对码有误',{exact:false}).waitFor();
    await pair(mobile);
    pc = await open(false);
    await pc.goto(base+'/#app/'+id);
    await state(pc,'connected');
    assert.equal(await pc.locator('.df-link-button').innerText(),'Disconnect');
    const first = await read();
    // A second app in this same workspace cannot see the first app's timer.
    const other=await open(false);
    await other.goto(base);
    await other.locator('#goal').fill('Create a 5-minute focus timer app for study');
    await other.locator('#create').click();
    await state(other,'occupied');
    const otherResource=base+'/api/apps/'+other.url().split('#app/').pop();
    assert.notEqual(otherResource,resource);
    const foreign=await (await control({action:'read'},otherResource)).json();
    assert.deepEqual(Object.keys(foreign).sort(),['result','simulated','state']);
    assert.equal((await (await control({action:'pause',binding:first.binding,stamp:first.stamp,
      op_id:'cross-app'},otherResource)).json()).result,'revoked');
    // Lose the first HTTP reply after the server has acknowledged the start.
    // The UI must retry the same request, even if both views already updated.
    const attempted=[];
    await mobile.route(phoneControl,async route=>{
      const q=route.request().postDataJSON();
      if (q.action==='start') {
        attempted.push(q.op_id);
        if (attempted.length===1) {
          // Playwright's Node HTTP client uses the real local address.
          const applied=await route.fetch({url:resource+'/deskbot'});
          assert.equal((await applied.json()).result,'applied');
          return route.abort('failed');
        }
      }
      return route.fallback();
    });
    await both('running','phoneStart',()=>mobile.locator('[data-action=start]').tap());
    assert.equal(attempted.length,2);
    assert.equal(new Set(attempted).size,1);
    await pause(out ? 3100 : 1200);
    await capture(mobile,'02-running');
    await capture(pc,'03-desktop');
    await both('paused','bodyPause',()=>sent('pause'));
    const remaining = await mobile.locator('.df-time').innerText();
    assert.equal(await pc.locator('.df-time').innerText(),remaining);
    await capture(mobile,'04-paused');
    const query={request_id:randomBytes(12).toString('hex'),prompt:'还剩多久？',locale:'zh',
      focus:{id,version:saved.version}};
    let reply=await (await call(base+'/api/desk',query)).json();
    for(let step=0;step<60 && reply.status==='running';step++) {
      await pause(40);
      reply=await (await call(base+'/api/desk/'+query.request_id)).json();
    }
    assert.equal(reply.status,'done');
    assert.equal(reply.intent,'answered');
    assert.match(reply.answer,/已经暂停/);
    assert(!JSON.stringify(reply).includes(first.binding));
    closing.add(mobile);
    await mobile.context().close();
    mobile = await open(true);
    await mobile.goto(phoneBase+'/#apps');
    await capture(mobile,'05-gallery');
    await mobile.getByText(saved.spec.title,{exact:true}).filter({visible:true}).first().click();
    await phase(mobile,'paused');
    assert.equal(await mobile.locator('.df-time').innerText(),remaining);
    await capture(mobile,'06-restored');
    // The workspace keeps minimized apps in memory. A cached confirmation
    // must disappear, and the clock must be re-read before enabling buttons.
    await mobile.locator('.df-link-button').tap();
    await mobile.locator('.df-actions:visible .df-primary').filter({hasText:'确定'}).waitFor();
    await mobile.locator('#minimize').tap();
    await mobile.waitForURL(phoneBase+'/#apps');
    await mobile.evaluate(()=>window.activeRoutePromise());
    let allowReply;
    const held = new Promise(resolve=>{ allowReply = resolve; });
    await mobile.route(phoneControl, async route=>{
      if(route.request().postDataJSON().action === 'open') await held;
      return route.fallback();
    });
    try {
      await Promise.all([
        mobile.waitForRequest(req=>req.url()===phoneControl
          && req.postDataJSON().action==='open',{timeout:9000}),
        mobile.locator('#cards .tile[data-id="'+id+'"]').tap(),
      ]);
      await state(mobile,'loading');
      assert.equal(await mobile.locator('.df-actions:visible').count(),0);
    } finally {
      allowReply();
    }
    await phase(mobile,'paused');
    await mobile.unroute(phoneControl);
    assert.equal(await mobile.locator('.df-time').innerText(),remaining);
    assert.equal(await mobile.locator('[data-action=resume]').isVisible(),true);
    // Simulate the document lifecycle when a phone locks mid-confirmation.
    // A return from the background is a fresh read, not another app open.
    await mobile.locator('.df-link-button').tap();
    await mobile.evaluate(()=>{
      Object.defineProperty(document,'hidden',{value:true, configurable:true});
      document.dispatchEvent(new Event('visibilitychange'));
    });
    await state(mobile,'loading');
    assert.equal(await mobile.locator('.df-actions:visible').count(),0);
    assert.equal(await mobile.locator('.df-time').innerText(),'−−:−−');
    await mobile.evaluate(()=>{
      delete document.hidden;
      document.dispatchEvent(new Event('visibilitychange'));
    });
    await phase(mobile,'paused');
    assert.equal(await mobile.locator('.df-time').innerText(),remaining);
    assert.equal(await mobile.locator('[data-action=resume]').isVisible(),true);
    await both('running','desktopResume',()=>pc.locator('[data-action=resume]').click());
    sent('offline');
    await state(mobile,'offline');
    assert.equal(await mobile.locator('[data-action=pause]').isVisible(),false);
    await capture(mobile,'07-offline');
    await both('running','restore',()=>sent('online'));
    await mobile.locator('.df-link-button').click();
    await mobile.locator('.df-actions:visible .df-primary').click();
    await state(pc,'unpaired');
    await capture(mobile,'08-unpaired');
    await both('running','rePair',()=>pair(pc));
    await capture(mobile,'09-rejoined');
    const reconnected=await read();
    assert.notEqual(reconnected.binding,first.binding);
    const late=await (await control({action:'pause',op_id:'expired',
      binding:first.binding,stamp:reconnected.stamp})).json();
    assert.equal(late.result,'revoked');
    assert(!late.stamp&&!late.binding);
    assert.equal((await read()).phase,'running');
    await both('finished','finish',()=>sent('finish'));
    await both('running','bodyStart',()=>sent('start'));
    await both('paused','phonePause',()=>mobile.locator('[data-action=pause]').click());
    await pc.locator('.df-secondary:visible').click();
    await both('ready','cancel',()=>pc.locator('.df-actions:visible .df-primary').click());
    const last=await read();
    const begin={action:'start',binding:last.binding,stamp:last.stamp,op_id:'retry-start'};
    const concurrent=await Promise.all([begin,begin,begin,begin].map(async input=>(await control(input)).json()));
    assert.equal(concurrent.filter(x=>x.result==='applied').length,1);
    assert.equal(concurrent.filter(x=>x.result==='replayed').length,3);
    const running=await read();
    const end={binding:running.binding,stamp:running.stamp};
    const two=await Promise.all(['pause','cancel'].map(async action=>(await control({...end,action,op_id:action})).json()));
    assert.deepEqual(two.map(x=>x.result).sort(),['applied','stale']);
    const now=await read();
    if(now.phase==='paused') await control({binding:now.binding,stamp:now.stamp,action:'cancel',op_id:'clear'});
    assert.equal((await call(resource,undefined,'DELETE')).status,204);
    await state(other,'unpaired');
    await pair(other);
    await phase(other,'ready');
    assert.equal(await other.locator('.df-time').innerText(),'05:00');
    assert.equal((await control({action:'read'})).status,404);
    await other.context().close();
    const trace=await fs.readFile(timeline,'utf8');
    for (const privateValue of [env.ULEMI_TOKEN,env.ULEMI_DESKBOT_KEY,id,attempted[0],first.binding,first.stamp]) {
      assert(!trace.includes(privateValue));
    }
    const timelineRows=trace.trim().split('\n').map(line=>JSON.parse(line));
    const restored=timelineRows.find(e=>e.action==='open' && e.phase==='paused');
    const original=timelineRows.find(e=>e.phase==='paused');
    assert.equal(restored.round_index,1);
    assert.equal(restored.remaining_ms,original.remaining_ms);
    assert.equal(timelineRows.filter(e=>e.action==='start'&&e.result==='applied').length,2);
    assert.equal(timelineRows.filter(e=>e.action==='start'&&e.result==='replayed').length,4);
    assert(timelineRows.every(e=>e.source==='simulated'&&Object.keys(e).every(k=>
      ['t_ms','elapsed_ms','source','action','result','state','phase','minutes','remaining_ms','feedback','round_index'].includes(k))));
    if(out) await fs.writeFile(path.join(out,'simulated.jsonl'),trace);
    results.checks = ['authorized mobile and desktop','wrong code','create and pair','pause and reopen',
      'cached gallery reopen','tab visibility','focused answer','app isolation','lost HTTP acknowledgement','disconnect and pair again','race',
      'retire on delete','redacted timeline'];
    if (phoneHTTP) results.checks.push('plain HTTP mobile origin');
    assert.deepEqual(errors,[]);
    console.log(JSON.stringify(results));
    if(out) await fs.writeFile(path.join(out,'results.json'),JSON.stringify(results,null,2)+'\n');
  } catch (e) {
    if (mobile && !mobile.isClosed()) {
      await capture(mobile,'failure').catch(()=>{});
      console.error('Visible:', (await mobile.locator('body').innerText({timeout:900}).catch(()=>'')).slice(-500),errors);
    }
    throw e;
  } finally {
    if (mobile) closing.add(mobile);
    await browser?.close();
    for (const c of children) {
      if(c.exitCode === null && !c.signalCode) {
        const ended = new Promise(resolve => c.once('exit',resolve));
        c.kill();
        await Promise.race([ended,pause(2000)]);
      }
    }
    await fs.rm(dir,{recursive:true,force:true,maxRetries:3});
  }
}
main().catch(e=>{ console.error(e); process.exitCode=1; });
