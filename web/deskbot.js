// Only the trusted workspace renders these controls. No app script or frame
// receives a MessagePort for operating the user's hardware.
'use strict';
window.mountDeskbot = function (app, api, tr, requestId, visible) {
  const root = document.createElement('section');
  root.className = 'desk-focus';
  root.setAttribute('aria-label', app.spec.title);
  const el = (tag, className, parent = root) => {
    const n = document.createElement(tag);
    n.className = className;
    parent.append(n);
    return n;
  };
  const label = (parent, cn, en, cls) => {
    const b = el('button', cls, parent);
    b.type = 'button';
    b.textContent = tr(cn, en);
    return b;
  };
  const top = el('div', 'df-top');
  const link = el('span', 'df-link', top);
  const badge = el('span', 'df-kind', top);
  const unpair = label(top, '断开', 'Disconnect', 'df-link-button');
  const stage = el('div', 'df-stage');
  const dial = el('div', 'df-dial', stage);
  const bear = el('img', 'df-bear', dial);
  bear.src = '/assets/bear.png';
  bear.alt = '';
  const timer = el('div', 'df-time', dial);
  timer.setAttribute('role', 'timer');
  const phase = el('strong', 'df-phase', dial);
  const panel = el('div', 'df-panel');
  const hint = el('p', 'df-hint', panel);
  const form = el('form', 'df-pair', panel);
  const code = el('input', 'df-code', form);
  code.placeholder = tr('六位配对码', '6-digit code');
  code.setAttribute('aria-label', code.placeholder);
  code.inputMode = 'numeric';
  code.enterKeyHint = 'go';
  code.autocomplete = 'off';
  code.pattern = '[0-9]{6}';
  code.maxLength = 6;
  code.required = true;
  const pair = label(form, '连接', 'Pair', 'df-primary');
  pair.type = 'submit';
  const actions = el('div', 'df-actions', panel);
  const main = label(actions, '开始', 'Start', 'df-primary');
  const cancel = label(actions, '结束', 'End', 'df-secondary');
  const confirm = el('div', 'df-actions', panel);
  const ok = label(confirm, '确定', 'Confirm', 'df-primary');
  const back = label(confirm, '返回', 'Back', 'df-secondary');
  const error = el('div', 'df-error', panel);
  error.setAttribute('role', 'status');
  const town = el('div', 'df-town', panel);
  app.view.replaceChildren(root);

  const path = '/api/apps/' + encodeURIComponent(app.id) + '/deskbot';
  const preset = app.deskbot.minutes;
  const notices = {
    bad_code: tr('配对码有误，请核对后重试。', 'Check the code and try again.'),
    expired: tr('请使用连接窗口里的新配对码。', 'Use the new code in the adapter window.'),
    occupied: tr('另一份应用已连接。请先在那里断开。', 'Disconnect the other app first.'),
    busy: tr('等我回到主页，再点一次开始。', 'Start again when I’m idle on the home screen.'),
    active: tr('桌上的计时已经开始了。', 'A round is already in progress.'),
    wrong_firmware: tr('桌宠版本与本次连接不符，请核对固件。', 'Check the firmware version for this device.'),
    skipped: tr('计时已开始，圆屏正忙，已略过表情。', 'The timer started while the screen was busy.'),
    stale: tr('刚才进度有变，已更新。', 'This round changed. You’re up to date.'),
    conflict: tr('进度有变，请按最新状态操作。', 'Choose an action from the current state.'),
    revoked: tr('连接已变更，请查看当前进度。', 'Pairing changed. Check the current round.'),
    finish_first: tr('请先在圆屏上结束上一轮。', 'End the previous round on the device first.'),
    different_device: tr('请接回原先的桌宠。', 'Reconnect the original device.'),
    offline: tr('正在寻找桌上的 Ulemii…', 'Looking for Ulemii on your desk…'),
  };
  let data = {state:'loading'}, lastAt = 0, stopped = false, busy = false;
  let prompt, noticeUntil = 0, seq = 0, reading = false, lastStamp, opening = true;
  const active = () => !stopped && root.isConnected && visible();
  const pending = new Set();
  async function send(input) {
    const request = new AbortController();
    pending.add(request);
    const deadline = setTimeout(()=>request.abort(),5200);
    try { return await api(path,'POST',input,request.signal); }
    finally { clearTimeout(deadline); pending.delete(request); }
  }
  const connected = () => data.state === 'connected';
  function tick() {
    if (!active()) return;
    const now = performance.now();
    if (noticeUntil && now > noticeUntil) {
      noticeUntil = 0;
      error.textContent = '';
    }
    const s = data.phase;
    const timing = connected() && (s === 'running' || s === 'paused');
    const remaining = timing ? Math.max(0, data.remaining_ms - (s === 'running' ? now - lastAt : 0))
      : connected() && s === 'finished' ? 0 : preset * 60000;
    const seconds = Math.ceil(remaining / 1000);
    const digits = n => String(n).padStart(2,'0');
    const text = ['loading','offline','unavailable','changed','discovering'].includes(data.state)
      ? '−−:−−' : digits(Math.floor(seconds/60)) + ':' + digits(seconds%60);
    if (timer.textContent !== text) timer.textContent = text;
    dial.style.setProperty('--df-angle',(remaining / ((timing ? data.minutes : preset)*60000)*360)+'deg');
  }
  function paint() {
    const s = data.state, p = data.phase;
    const paired = !!data.binding;
    const live = connected();
    const running = live && p === 'running', paused = live && p === 'paused';
    const done = live && p === 'finished';
    const needsCode = s === 'unpaired';
    root.dataset.state = s;
    root.dataset.phase = live ? p : '';
    link.textContent = ({
      loading:tr('连接中','Connecting'),connected:tr('已连接','Connected'),
      discovering:tr('查找桌宠','Finding device'),
      occupied:tr('已被其他应用连接','In use'),unpaired:tr('待连接','Pair a device'),
      offline:tr('桌宠离线','Device offline'),unavailable:tr('连接服务离线','Adapter offline'),
      changed:tr('应用已更新','App updated')
    })[s];
    badge.textContent = data.simulated ? tr('模拟桌宠','Simulation') : 'Ulemii';
    unpair.hidden = !paired || !!prompt;
    unpair.disabled = busy;
    phase.textContent = running ? tr('专注中','Focusing') : paused ? tr('已暂停','Paused')
      : done ? tr('本轮完成','Complete') : tr('专注','Focus') + ' · ' + preset + ' min';
    form.hidden = !needsCode;
    pair.disabled = code.disabled = busy;
    actions.hidden = !live || !!prompt;
    cancel.hidden = !running && !paused;
    main.disabled = cancel.disabled = ok.disabled = busy;
    confirm.hidden = !prompt;
    main.textContent = running ? tr('暂停','Pause') : paused ? tr('继续','Resume')
      : done ? tr('再来一轮','Start again') : tr('开始','Start');
    main.dataset.action = running ? 'pause' : paused ? 'resume' : 'start';
    hint.textContent = prompt?.action === 'disconnect' ?
      tr('断开后，桌上的计时会继续。','The timer on your desk will keep going.')
      : prompt ? tr('现在结束这一轮？','End this round now?')
      : needsCode ? tr('输入电脑连接窗口里的配对码。','Enter the code from the adapter on your computer.')
      : s === 'occupied' ? notices.occupied
      : data.problem && notices[data.problem] ? notices[data.problem]
      : s === 'discovering' ? tr('正在核对 USB 上的桌宠和固件版本。','Checking USB and the firmware version.')
      : s === 'changed' ? tr('请重新打开应用。','Reopen the app to continue.')
      : s === 'unavailable' ? tr('请检查电脑上的连接服务。','Check the adapter on your computer.')
      : !live ? tr('正在核对桌上的进度…','Checking the timer on your desk…')
      : paused ? tr('回来时，从这里继续。','Pick up where you left off.')
      : running && data.feedback === 'skipped' ? notices.skipped
      : running ? (data.simulated ? tr('可在连接窗口模拟暂停。','You can pause from the simulator.')
        : tr('也可以对我说「暂停番茄钟」。','You can also ask me to pause the timer.'))
      : done ? tr('休息一会儿吧。','Take a moment to rest.')
      : tr('点开始，或者直接告诉我想专注多久。','Tap start or tell me how long you’d like to focus.');
    const t = live && data.town;
    town.hidden = !t;
    if (t) town.textContent = tr('洄水镇 · ','Huishui · ') + [t.name, t.place, t.activity].filter(Boolean).join(' · ');
    tick();
  }
  function update(row) {
    if (prompt && (row.binding !== prompt.binding || (prompt.stamp && prompt.stamp !== row.stamp))) prompt = null;
    data = row;
    lastAt = performance.now();
    if (row.state !== 'unpaired') code.value = '';
    if (notices[row.result] && row.state !== 'offline') {
      error.textContent = notices[row.result];
      noticeUntil = lastAt + 4400;
    } else if (['paired','disconnected','applied'].includes(row.result)) {
      error.textContent = '';
      noticeUntil = 0;
    }
    const signature = JSON.stringify([row.state, row.binding, row.phase, row.stamp, row.simulated, row.town, row.problem, row.feedback]);
    if (signature !== lastStamp || row.result !== 'ok') paint();
    lastStamp = signature;
    tick();
  }
  async function read() {
    if (!active() || busy || reading || data.state === 'changed') return;
    reading = true;
    const token = ++seq;
    try {
      const next = await send({action:opening?'open':'read',version:app.version});
      if (token === seq && !stopped) {
        opening = false;
        update(next);
      }
    } catch (e) {
      if (token === seq && !stopped) update({state:e.status === 409 || e.status === 404 ? 'changed' : 'unavailable'});
    } finally { reading = false; }
  }
  async function act(input) {
    if (!active() || busy) return;
    const token = ++seq;
    busy = true;
    prompt = null;
    paint();
    const cmd = {...input,version:app.version,op_id:requestId()};
    try {
      let next;
      try { next = await send(cmd); }
      catch (e) {
        // Retain the operation id on an ambiguous transport failure. The
        // adapter checks its receipt before asking the device to do anything.
        if ((e.status && e.status !== 503) || !active() || token !== seq) throw e;
        next = await send(cmd);
      }
      // A freshly opened USB console may need one 10 s HELLO period.
      // Keep this user gesture in memory only, scoped to the visible view.
      for (let i=0; i<22 && input.action==='pair' && next.state==='discovering' && !next.problem; i++) {
        if (!active() || token !== seq) return;
        update(next);
        await new Promise(resolve=>setTimeout(resolve,550));
        if (!active() || token !== seq) return;
        next = await send(cmd);
      }
      if (!stopped && token === seq) update(next);
    } catch (e) {
      if (!stopped && token === seq) update({state:e.status === 409 || e.status === 404 ? 'changed' : 'unavailable'});
    } finally {
      busy = false;
      if (!stopped) paint();
    }
  }
  form.onsubmit = event => {
    event.preventDefault();
    if (/^[0-9]{6}$/.test(code.value)) void act({action:'pair',code:code.value});
  };
  main.onclick = () => act({action:main.dataset.action, binding:data.binding, stamp:data.stamp});
  cancel.onclick = () => { prompt = {action:'cancel',binding:data.binding,stamp:data.stamp}; paint(); };
  unpair.onclick = () => { prompt = {action:'disconnect',binding:data.binding}; paint(); };
  ok.onclick = () => { if (prompt) void act(prompt); };
  back.onclick = () => { prompt = null; paint(); };
  paint();
  void read();
  const poll = setInterval(read, 420), render = setInterval(tick, 200);
  function visibility() {
    if (!document.hidden) return void read();
    // The user may interact with the physical clock while this tab sleeps.
    // Discard any confirmation and wait for a live reading on return.
    ++seq;
    for (const request of pending) request.abort();
    prompt = null;
    code.value = '';
    error.textContent = '';
    if (data.state !== 'changed') update({state:'loading'});
    // tick() normally skips background documents. Clear the old reading
    // synchronously so it cannot flash when the tab becomes visible again.
    timer.textContent = '−−:−−';
    dial.style.setProperty('--df-angle','0deg');
  }
  document.addEventListener('visibilitychange', visibility);
  return () => {
    if (stopped) return;
    stopped = true;
    code.value = '';
    for (const request of pending) request.abort();
    clearInterval(poll);
    clearInterval(render);
    document.removeEventListener('visibilitychange', visibility);
  };
};
