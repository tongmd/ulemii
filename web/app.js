'use strict';
const $ = selector => document.querySelector(selector);
const strings = {
  zh: {
    language:'语言',automatic:'跟随地区',menu:'菜单',close:'关闭',
    intro:'我多想一步，你说了算。', apps:'我的应用', archiveTitle:'已归档', expand:'放大', shrink:'还原', library:'已归档', gallery:'桌面', memory:'记忆', search:'搜索应用', manage:'管理', activity:'记录', send:'发送',
    closeDesk:'关闭问答',followup:'继续追问', none:'没有找到应用',
    agent:'助手', ask:'让助手操作当前应用', revise:'修改', change:'描述你想修改的界面或功能',
    working:'正在执行…', generating:'正在生成应用…', starters:'从示例开始', confirmAction:'允许助手执行以下指令吗？', canceled:'已取消',
    archive:'归档', restore:'恢复', pin:'置顶', unpin:'取消置顶', remove:'删除', confirm:'永久删除此应用、数据、版本和定时任务？此操作无法撤销。工作区会话和诊断记录会保留。',
    get_app_state:'读取应用', set_field:'更新字段', save_note:'保存笔记', list_notes:'查找笔记', read_note:'读取笔记', fetch_page:'读取网页',
    notes:'笔记', done:'已保存', failed:'执行失败', interrupted:'已中断', noActivity:'暂无记录',
    all:'全部', incomplete:'未完成', sort:'按名称排序', defaultSort:'原始顺序',
    reading:'阅读清单', packing:'出行清单', dinner:'今晚吃什么', research:'科研卡片台',
    unsaved:'无法保存修改', saved:'已保存', requestFailed:'请求失败', proseError:'应用生成失败。'
  },
  en: {
    language:'Language',automatic:'Automatic',menu:'Menu',close:'Close',
    intro:'I’ll look out for you. You make the call.', apps:'My apps', archiveTitle:'Archive', expand:'Expand', shrink:'Restore size', library:'Archive', gallery:'Desktop', memory:'Memory', search:'Search apps', manage:'Manage', activity:'Activity', send:'Send',
    closeDesk:'Close conversation',followup:'Continue conversation', none:'No apps found',
    agent:'Agent', ask:'Ask a question or give your agent a task', revise:'Edit', change:'Describe what you want to change',
    working:'Working…', generating:'Building your app…', starters:'Start with an example', confirmAction:'Let the agent run this instruction?', canceled:'Canceled',
    archive:'Archive', restore:'Restore', pin:'Pin', unpin:'Unpin', remove:'Delete', confirm:'Permanently delete this app, its data, versions and schedules? You cannot undo this. Workspace conversations and diagnostic logs will remain.',
    get_app_state:'Read app', set_field:'Update field', save_note:'Save note', list_notes:'Find notes', read_note:'Read note', fetch_page:'Read page',
    notes:'Notes', done:'Saved', failed:'Failed', interrupted:'Interrupted', noActivity:'No activity yet',
    all:'All', incomplete:'To do', sort:'Sort A–Z', defaultSort:'Original order',
    reading:'Reading List', packing:'Trip Packing', dinner:'Dinner Planner', research:'Research Card Workbench',
    unsaved:'Could not save this change', saved:'Saved', requestFailed:'Request failed', proseError:'The app could not be generated.'
  }
};
Object.assign(strings.zh,{
  copy:'复制',copied:'已复制',copyFailed:'复制失败',
  read_app:'读取应用',search_records:'搜索记录',list_schedules:'查看定时任务',list_versions:'查看版本历史',
  create_app:'创建应用',open_app:'打开应用',modify_app:'修改应用',operate_app:'操作应用',remove_app:'删除应用',
  inputs:'读取表单',search_sources:'检索来源',read_article:'读取正文',web_search:'搜索网页',multidrive_apps:'发现手机应用',multidrive_browse:'多屏代刷',get_weather:'查询天气',github_repo:'查询 GitHub 仓库',exchange_rate:'查询汇率',search_papers:'检索论文',
  calculate:'计算',statistics:'统计分析',convert_units:'单位换算',format_json:'格式化 JSON',encode_text:'文本编解码',
  open:'已打开',minimize:'最小化',stop:'停止',running:'正在执行',thinking:'思考中',queued:'等待中',commit:'正在保存',run_action:'执行动作',
  conflicts:'解决编辑冲突',compare:'本地修改已保留。选择要使用的内容。',localValue:'本地',serverValue:'服务端',mine:'保留我的',remote:'使用服务端',changed:'应用版本已变更，请重新确认。',
  versions:'版本历史',preserved:'恢复时会创建一个新版本，已有数据和笔记会保留。',preview:'预览',rollback:'恢复到',current:'当前版本',repaired:'已修复',browser:'浏览器检查',a2ui:'组件检查',syntax:'语法检查',static:'静态检查',validating:'正在验证应用…',repairing:'正在修复应用…',
  schedules:'定时执行',frequency:'重复频率',first:'首次执行',next:'下次',last:'上次',paused:'已暂停',pause:'暂停',resume:'继续',minute:'每分钟',hour:'每小时',day:'每天',week:'每周',schedule:'添加计划',confirmSchedule:'允许按以下计划自动执行？',future:'请选择未来的时间',removeSchedule:'删除这条计划？已开始的任务会继续执行。',noActions:'没有可定时执行的动作。切换到修改模式，添加一个不需要手动选择内容的动作。',
  action:'应用动作',unknown:'未找到此动作',permissions:'工具权限',selected:'读取选中项',input:'读取输入',checked:'已勾选',unchecked:'未勾选',dedup:'去重',filter:'筛选',map:'格式化',count:'计数',sum:'求和',analyze:'模型分析',sort:'排序'
});
Object.assign(strings.en,{
  copy:'Copy',copied:'Copied',copyFailed:'Copy failed',
  read_app:'Read app',search_records:'Search records',list_schedules:'List schedules',list_versions:'List versions',
  create_app:'Create app',open_app:'Open app',modify_app:'Edit app',operate_app:'Operate app',remove_app:'Delete app',
  inputs:'Read fields',search_sources:'Find sources',read_article:'Read article',web_search:'Search the web',multidrive_apps:'Discover phone apps',multidrive_browse:'Browse virtual screens',get_weather:'Check weather',github_repo:'Look up GitHub repository',exchange_rate:'Check exchange rate',search_papers:'Search papers',
  calculate:'Calculate',statistics:'Statistics',convert_units:'Convert units',format_json:'Format JSON',encode_text:'Encode or decode text',
  open:'Open',minimize:'Minimize',stop:'Stop',running:'Running',thinking:'Thinking',queued:'Queued',commit:'Saving',run_action:'Run action',
  conflicts:'Review edits',compare:'Your draft is safe. Choose which value to keep.',localValue:'Local',serverValue:'Server',mine:'Keep mine',remote:'Use server value',changed:'The app has changed. Confirm the new version first.',
  versions:'Versions',preserved:'Restoring creates a new version and keeps your data and notes.',preview:'Preview',rollback:'Restore',current:'Current',repaired:'Repaired',browser:'Browser checked',a2ui:'Components checked',syntax:'Syntax checked',static:'Static check',validating:'Checking app…',repairing:'Repairing app…',
  schedules:'Schedules',frequency:'Frequency',first:'First run',next:'Next',last:'Last',paused:'Paused',pause:'Pause',resume:'Resume',minute:'Every minute',hour:'Hourly',day:'Daily',week:'Weekly',schedule:'Add schedule',confirmSchedule:'Allow these recurring actions?',future:'Choose a future time',removeSchedule:'Delete this schedule? In-progress tasks will continue.',noActions:'No eligible actions. Use Edit to add an action that can run without a live selection.',
  action:'App actions',unknown:'Unknown action',permissions:'Tools',selected:'Read selection',input:'Read field',checked:'Checked',unchecked:'Unchecked',dedup:'Deduplicate',filter:'Filter',map:'Format',count:'Count',sum:'Sum',analyze:'Analyze'
});
function regionalLanguage() {
  const native = navigator.userAgent.match(/ UlemiLocale\/(zh|en)\b/);
  if (native) return native[1];
  const tag = navigator.language || 'en';
  const zone = Intl.DateTimeFormat().resolvedOptions().timeZone;
  return /^(zh|yue)(-|$)|^[a-z]{2,3}(-[a-z]{4})?-(CN|HK|MO|TW)(-|$)/i.test(tag) ||
    /^Asia\/(Shanghai|Chongqing|Urumqi|Harbin|Hong_Kong|Macau|Taipei)$/.test(zone) ? 'zh' : 'en';
}
function preferredLanguage() {
  const choice = localStorage.getItem('ulemi.language');
  return choice === 'zh' || choice === 'en' ? choice : regionalLanguage();
}
let locale = preferredLanguage();
// Service names, operation labels and the exact fields shown before a write.
const connectionLabels = {
  analyze_table:['表格统计','Analyze table'],
  use_skill:['使用技能','Use skill'], mcp_dates_interval:['计算日期间隔','Date interval'], search_conversations:['搜索历史对话','Search past conversations'],
  connections:['连接','Connections'], connectionOff:['未连接','Disconnected'], connectionDisconnect:['断开连接','Disconnect'], connectionTools:['个工具','tools'],
  connectionWarning:[
    '连接后，此私有工作区可通过所选账号读取记录，并将相关内容发送给模型。每次更改外部数据前都需要再次确认。',
    'This private workspace can read records through the connected account and send relevant results to its model. Each external change requires separate confirmation.'
  ],
  connectionAllow:['允许连接此账号吗？','Connect this account?'], connectionEmpty:['暂无可连接的账号。','No accounts are available.'],
  connectionWrite:['需确认','Confirmation required'], connectionConfirm:['确认执行','Confirm'], connectionCancel:['取消','Cancel'],
  connectionAccount:['账号','Account'], service_github:['GitHub','GitHub'], service_drive:['Google 云端硬盘','Google Drive'],
  service_calendar:['Google 日历','Google Calendar'], service_tasks:['Google 任务','Google Tasks'], service_gmail:['Gmail','Gmail'],
  service_contacts:['Google 通讯录','Google Contacts'], service_chat:['Google Chat','Google Chat'],
  github_profile:['查看 GitHub 资料','View GitHub profile'], github_repositories:['列出仓库','List repositories'],
  github_search_issues:['搜索议题和拉取请求','Search issues and pull requests'], github_issue:['查看议题','Read issue'],
  github_pull_request:['查看拉取请求','Read pull request'], github_commits:['查看近期提交','List recent commits'],
  github_runs:['查看工作流运行记录','List workflow runs'], github_file:['读取仓库文件','Read repository file'],
  github_create_issue:['创建 GitHub 议题','Create a GitHub issue'], github_comment:['发布 GitHub 评论','Post a GitHub comment'],
  drive_search:['搜索云端硬盘','Search Drive'], drive_list:['列出文件','List files'], drive_presentations:['查找演示文稿','Find presentations'], drive_pdfs:['查找 PDF','Find PDFs'], drive_get:['查看文件详情','View file details'],
  docs_read:['读取文档','Read document'], sheets_read:['读取表格','Read spreadsheet'], slides_list:['列出演示文稿中的幻灯片','List slides'],
  slides_read:['读取幻灯片','Read slide'], docs_create:['新建 Google 文档','Create a Google document'], docs_append:['向 Google 文档追加文字','Append text to a Google document'],
  calendar_list:['列出日历','List calendars'], calendar_events:['查看日程','List events'], calendar_search:['搜索日程','Search events'],
  calendar_freebusy:['查看空闲时间','Check availability'], calendar_create_event:['创建 Google 日历日程','Create a Google Calendar event'],
  tasks_lists:['列出任务清单','List task lists'], tasks_list:['查看任务','List tasks'], tasks_create:['创建 Google 任务','Create a Google task'],
  gmail_search:['搜索邮件会话','Search email threads'], gmail_messages:['搜索邮件','Search messages'], gmail_get:['阅读邮件','Read message'],
  gmail_thread:['查看邮件会话','Read email thread'], gmail_draft:['创建 Gmail 草稿','Create a Gmail draft'],
  contacts_search:['搜索联系人','Search contacts'], chat_spaces:['列出聊天空间','List chat spaces'], chat_messages:['查看聊天消息','Read chat messages'],
  field_repo:['仓库','Repository'], field_number:['议题或拉取请求编号','Issue or pull request number'], field_title:['标题','Title'],
  field_body:['正文','Body'], field_to:['收件人','Recipient'], field_subject:['主题','Subject'], field_from:['开始时间','Start'],
  field_end:['结束时间','End'], field_location:['地点','Location'], field_description:['说明','Description'], field_calendar_id:['日历 ID','Calendar ID'],
  field_due:['截止日期','Due date'], field_list_id:['任务清单 ID','Task list ID'], field_notes:['备注','Notes'],
  field_folder_id:['文件夹 ID','Folder ID'], field_doc_id:['文档 ID','Document ID'], field_text:['追加内容','Text to append']
};
for (const [key,[zh,en]] of Object.entries(connectionLabels)) {
  strings.zh[key] = zh;
  strings.en[key] = en;
}
const t = key => strings[locale]?.[key] ?? key;
const records = new Map(), pending = new Map(), uiState = new Map();
const board = $('#cards'), goal = $('#goal');
let current, drawerMode, apps = [], archived = false, revision = false, loadSequence = 0;
const views = new Map(), generating = new Set();
function element(tag, className, text) {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text !== undefined) node.textContent = String(text);
  return node;
}
function button(label, className, action) {
  const node = element('button', className, label);
  node.type = 'button';
  node.addEventListener('click', action);
  return node;
}
let noticeTimer;
function notice(message, dismiss=false, passthrough=false) {
  clearTimeout(noticeTimer);
  if (dismiss || message===t('saved')) noticeTimer=setTimeout(()=>notice(''),2800);
  const banner = $('#notice');
  banner.style.pointerEvents = passthrough ? 'none' : '';
  banner.textContent = message;
  banner.hidden = !message;
}
// Android's authenticated transport sends a port only to the top document.
const android = navigator.userAgent.includes(' UlemiAndroid/');
let mobileRequest;
if (android) window.addEventListener('message',event => {
  if (event.data !== 'ulemi' || !event.ports.length || event.source || mobileRequest) return;
  const port = event.ports[0], requests = new Map();
  let next = 0;
  port.onmessage = ({data}) => {
    const payload = JSON.parse(data);
    if (!Array.isArray(payload)) return finishPhoneRequest(payload);
    const [id,status,body] = payload;
    requests.get(id)?.(new Response(status === 204 ? null : body,{status}));
    requests.delete(id);
  };
  phonePort = port;
  mobileRequest = (url,options) => new Promise((resolve,reject) => {
    const id = ++next;
    const ms = /^\/api\/(?:desk|apps|edge)(?:\/|\?|$)/.test(url) ? 135000 : 45000;
    const timeout = setTimeout(() => { requests.delete(id); reject(new Error(t('requestFailed'))); },ms);
    requests.set(id,response => { clearTimeout(timeout); resolve(response); });
    port.postMessage(JSON.stringify({id,url,method:options.method,body:options.body}));
  });
});
async function api(url, method = 'GET', data, signal) {
  const options = {method};
  if (signal) options.signal = signal;
  if (data !== undefined) {
    options.headers = {'Content-Type':'application/json'};
    options.body = JSON.stringify(data);
  }
  let response;
  try {
    response = await (mobileRequest && method !== 'GET' ? mobileRequest(url,options) : fetch(url,options));
  } catch (cause) {
    if (!(cause instanceof TypeError)) throw cause;
    throw new Error(bilingual('连接中断，请检查网络后重试。','Connection interrupted. Check your network and retry.'),{cause});
  }
  if (response.ok) return response.status === 204 ? undefined : response.json();
  const body = await response.json().catch(() => ({}));
  const error = new Error(body.error || `${t('requestFailed')} (${response.status})`);
  error.status = response.status;
  throw error;
}
// Gallery rows, installed apps and shortcuts use the same identity and artwork.
const appIcon = (() => {
  const NS = 'http://www.w3.org/2000/svg';
  let serial = 0;
  const el = (tag, attrs, kids) => {
    const node = document.createElementNS(NS, tag);
    if (attrs) for (const [k, v] of Object.entries(attrs)) node.setAttribute(k, String(v));
    if (kids) for (const k of kids) node.append(k);
    return node;
  };
  const R = (x, y, width, height, rx, fill, extra) => el('rect', Object.assign({x, y, width, height, fill}, rx ? {rx} : null, extra));
  const C = (cx, cy, r, fill, extra) => el('circle', Object.assign({cx, cy, r, fill}, extra));
  const P = (d, fill, extra) => el('path', Object.assign({d, fill}, extra));
  const S = (d, stroke, sw, extra) => el('path', Object.assign({d, fill:'none', stroke, 'stroke-width':sw, 'stroke-linecap':'round', 'stroke-linejoin':'round'}, extra));
  const wrapSvg = (size, kids) => {
    const wrap = element('span', 'tile-icon');
    wrap.append(el('svg', {viewBox:`0 0 ${size} ${size}`, width:'100%', height:'100%', 'aria-hidden':'true'}, kids));
    return wrap;
  };
  const hex = v => typeof v === 'string' && /^#(?:[0-9a-f]{3}|[0-9a-f]{6})$/i.test(v.trim()) ? v.trim() : null;

  const drawings = {
    'reading': () => ['#FFE5D9',
      R(12,18,36,26,4,'#214E3B'),
      R(15,21,14,20,1,'#FFFFEE'),
      R(31,21,14,20,1,'#FFFFEE'),
      R(28,18,4,12,0,'#FF7F50'),
      S('M18 25h8M18 30h8M34 25h8M34 30h8','#214E3B',1.5)],
    'packing': () => ['#E2F0D9',
      R(15,22,30,24,5,'#008080'),
      R(22,15,16,10,3,'#008080'),
      R(25,18,10,4,1,'#E2F0D9'),
      P('M38 32l6 3-2 6-6-3z','#FFFFEE'),
      C(20,46,3,'#214E3B'),
      C(40,46,3,'#214E3B')],
    'dinner': () => ['#FFF2CC',
      P('M10 27a20 20 0 0 0 40 0z','#991B1B'),
      R(9,25,42,3,1,'#7F1D1D'),
      S('M15 27q10 12 20 0t20 0','#FBBF24',2),
      C(24,34,4,'#FFFFFF'),
      C(24,34,2,'#F59E0B'),
      P('M35 32h2v2h-2zM39 30h2v2h-2z','#22C55E'),
      S('M35 8l15 15M38 6l15 15','#451A03',2)],
    'research': () => ['#EFE9FA',
      R(18,10,24,32,2,'#9333EA'),
      R(15,14,24,32,2,'#A855F7'),
      R(22,22,26,30,1,'#FFFFFF'),
      S('M26 28h18M26 33h18','#DDD6FE',2),
      R(26,40,4,8,0,'#C084FC'),
      R(32,36,4,12,0,'#C084FC'),
      R(38,42,4,6,0,'#C084FC')],
    'travel-plan': () => ['#DFF0FA',
      R(27,8,6,42,3,'#176984'),
      P('M27 22L8 36h6l13-8zM33 22L52 36h-6l-13-8z','#176984'),
      P('M27 41L18 49h5l4-3zM33 41L42 49h-5l-4-3z','#176984'),
      S('M30 15v2M30 22v2M30 29v2','#FFFFFF',2),
      C(52,10,4,'#F97316'),
      C(12,15,3,'#FFFFFF'),
      C(48,45,3,'#FFFFFF')],
    'paper-watch': () => ['#E2F0D9',
      R(15,10,30,40,2,'#FFFFEE'),
      S('M20 20h20M20 28h20M20 36h10','#A5D6A7',2),
      C(38,40,10,'#214E3B'),
      C(38,40,7,'#E2F0D9'),
      S('M44 46l6 6','#214E3B',3)],
    'action-minutes': () => ['#FFE5D9', R(18,14,24,34,2,'#B03060'), R(24,10,12,6,1,'#B03060'), R(22,20,16,22,0,'#FFFFEE'), P('M27 26l8 5-8 5z','#B03060')],
    'fridge-keeper': () => ['#D9EDF7',
      R(18,10,24,44,4,'#008080'),
      S('M18 30h24','#D9EDF7',2),
      R(36,15,3,8,1,'#FFFFEE'),
      R(36,36,3,12,1,'#FFFFEE'),
      R(22,18,6,6,1,'#FF7F50')],
    'daily-draw': () => ['#E2F0D9',
      C(30,35,16,'#FF7F50'),
      P('M8 42c15-10 30 0 44 0v12h-44z','#008080'),
      S('M30 8v6','#D4AF37',3),
      S('M45 15l-4 4','#D4AF37',3),
      S('M15 15l4 4','#D4AF37',3),
      S('M50 30h-6','#D4AF37',3),
      S('M10 30h6','#D4AF37',3)],
    'study-map': () => ['#D1E7D2',
      S('M30 14V22M30 38V46M22 30H14M38 30H46','#214E3B',3),
      R(22,22,16,16,4,'#214E3B'),
      R(26,7,8,8,2,'#4A8D6E'),
      R(26,45,8,8,2,'#4A8D6E'),
      R(7,26,8,8,2,'#4A8D6E'),
      R(45,26,8,8,2,'#4A8D6E')],
    'reading-desk': () => ['#FEF1C7',
      R(15,48,30,4,2,'#966909'),
      S('M30 48V28','#966909',3),
      P('M12 32L20 12H40L48 32H12','#B8860B'),
      C(30,32,5,'#FFFFEE'),
      S('M34 48l3-3','#966909',2)],
    'english-workbench': () => ['#D1EAFE',
      R(10,12,32,24,6,'#4E9AAF'),
      P('M18 36L14 42L24 36H18','#4E9AAF'),
      R(18,22,32,24,6,'#1A5B66'),
      P('M42 46L46 52L36 46H42','#1A5B66'),
      S('M24 30H34M24 38H44','#FFFFEE',2)],
    'perler-studio': () => ['#FEE2E2',
      P('M15 12h12v6h6v-6h12v12h6v12h-6v6h-6v6h-6v6h-12v-6h-6v-6h-6v-6h-6v-12h6z','#EF4444'),
      R(15,18,6,6,0,'#FFFFFF'),
      R(39,24,6,12,0,'#B91C1C'),
      R(33,36,6,6,0,'#B91C1C'),
      R(27,42,6,6,0,'#B91C1C'),
      C(52,12,3,'#FCA5A5'),
      C(8,45,3,'#FCA5A5')],
    'kaoyan-flashcards': () => ['#FFE4D1',
      R(10,12,32,32,4,'#EF5350'),
      R(18,18,32,32,4,'#C53030'),
      S('M28 34l4 4 8-8','#FFFFEE',4),
      S('M24 26H40M24 32H32','#FFFFEE',2)],
    'tabletop-desk': () => ['#EBE2FF',
      R(12,12,36,36,8,'#3730A3'),
      C(20,20,3,'#FFFFEE'),
      C(40,20,3,'#FFFFEE'),
      C(30,30,3,'#FFFFEE'),
      C(20,40,3,'#FFFFEE'),
      C(40,40,3,'#FFFFEE')],
    'slide-room': () => ['#D1EAFE',
      S('M20 50L30 20L40 50','#71717A',3),
      R(10,12,40,28,2,'#1A5B66'),
      R(16,30,6,6,1,'#4ADE80'),
      R(27,24,6,12,1,'#FACC15'),
      R(38,18,6,18,1,'#F87171')],
    'tex-review': () => ['#D1E7D2',
      R(12,10,36,40,2,'#FFFFEE'),
      S('M12 10h36v40h-36z','#214E3B',2),
      S('M18 20h24M18 30h24M18 40h12','#214E3B',2),
      S('M46 16L52 10','#B45309',4),
      P('M46 16L42 24L50 20L46 16','#F59E0B')],
    'clip-room': () => ['#EBE2FF',
      R(10,24,40,24,2,'#1E293B'),
      R(10,12,40,10,2,'#1E293B'),
      P('M15 12L25 22H30L20 12H15M35 12L45 22H50L40 12H35','#FFFFEE'),
      C(12,23,3,'#1E293B'),
      S('M10 23h40','#FFFFEE',1)],
    'motion-track': () => ['#E1F5FE',
      S('M12 22V12H22','#1A237E',3),
      S('M38 12H48V22','#1A237E',3),
      S('M12 38V48H22','#1A237E',3),
      S('M38 48H48V38','#1A237E',3),
      S('M20 30a10,10 0 1,1 20,0a10,10 0 1,1 -20,0','#FFA000',2),
      C(30,30,3,'#1A237E'),
      P('M40 25l1 2 2 1-2 1-1 2-1-2-2-1 2-1z','#FFFFEE')],
    'story-room': () => ['#F3E5F5',
      C(22,32,11,'#E6B325'),
      C(38,32,11,'#AD1457'),
      C(19,30,1.5,'#212121'),
      C(25,30,1.5,'#212121'),
      C(35,30,1.5,'#FFFFEE'),
      C(41,30,1.5,'#FFFFEE'),
      S('M20 36q2 3 4 0','#212121',1.5),
      S('M36 36q2 3 4 0','#FFFFEE',1.5)],
    'team-board': () => ['#FFF9C4',
      R(10,12,40,36,4,'#00695C'),
      S('M23 12v36','#FFFFEE',1),
      S('M37 12v36','#FFFFEE',1),
      R(13,16,7,5,1,'#D84315'),
      R(26,24,7,5,1,'#FFA000'),
      R(40,18,7,5,1,'#4FC3F7'),
      R(26,34,7,5,1,'#FFFFEE')],
    'code-notes': () => ['#F1F8E9',
      R(12,12,36,26,3,'#1E88E5'),
      R(15,15,30,20,1,'#FFFFEE'),
      P('M10 38h40l3 6H7z','#1E88E5'),
      S('M26 21l-4 4 4 4','#214E3B',2),
      S('M34 21l4 4-4 4','#214E3B',2)],
    'goal-board': () => ['#FFE0B2',
      C(30,30,20,'#D84315'),
      C(30,30,13,'#FFFFEE'),
      C(30,30,6,'#D84315'),
      S('M48 12L34 26','#214E3B',3),
      P('M48 12l-8 2l6 6z','#214E3B'),
      C(30,30,2,'#FFFFEE')],
    'party-shift': () => ['#FCE4EC',
      C(22,25,10,'#AD1457'),
      P('M22 35l-3 4h6z','#AD1457'),
      C(38,22,10,'#FFA000'),
      P('M38 32l-3 4h6z','#FFA000'),
      S('M22 39c0 5 4 5 4 10','#FFFFEE',2),
      S('M38 36c0 5-4 5-4 14','#FFFFEE',2),
      C(18,20,2,'#FFFFEE')],
    'dune-run': () => ['#FFF3E0', C(40,18,8,'#FFA000'), P('M7 45q15-15 30 0t16-5v13H7z','#D84315'), P('M7 53q25-10 46 0v0H7z','#BF360C')],
    'midnight-pine': () => ['#C5CAE9',
      C(45,15,8,'#FFFFEE'),
      C(41,15,8,'#C5CAE9'),
      P('M30 15l-12 15h24z','#214E3B'),
      P('M30 25l-15 15h30z','#214E3B'),
      P('M30 35l-18 15h36z','#214E3B'),
      R(28,50,4,5,1,'#214E3B'),
      C(15,15,1,'#FFA000'),
      C(22,10,1,'#FFA000')],
    'boat-yard': () => ['#D0EFFF',
      P('M12 36 L48 36 L42 46 L18 46 Z','#006064'),
      P('M28 10 L28 34 L14 34 Z','#0097A7'),
      P('M32 8 L32 34 L46 34 Z','#FFFFFFEE'),
      S('M8 50 Q30 45 52 50','#0097A7',3)],
    'beat-garden': () => ['#E8F5E9',
      C(18,44,6,'#1B5E20'),
      C(40,40,6,'#1B5E20'),
      R(21,20,3,24,0,'#1B5E20'),
      R(43,16,3,24,0,'#1B5E20'),
      P('M21 20 L46 16 L46 24 L21 28 Z','#1B5E20'),
      P('M45 8 C55 8 55 20 45 20 C35 20 35 8 45 8','#81C784'),
      S('M45 20 L45 8','#FFFFFFEE',2)],
    'island-mail': () => ['#FFF0F0',
      R(10,20,40,28,4,'#E64A19'),
      P('M10 20 L30 36 L50 20 Z','#BF360C'),
      P('M30 38 C26 34 22 36 22 41 C22 46 30 50 30 50 C30 50 38 46 38 41 C38 36 34 34 30 38','#FFFFFFEE'),
      R(14,24,32,2,0,'#FFFFFFEE')],
    'snow-sail': () => ['#E8EAF6',
      P('M6 52 L26 16 L46 52 Z','#303F9F'),
      P('M26 52 L46 26 L56 52 Z','#1A237E'),
      P('M26 16 L32 28 L26 24 L20 28 Z','#FFFFFFEE'),
      P('M46 26 L50 34 L46 31 L42 34 Z','#FFFFFFEE'),
      C(15,18,2,'#FFFFFFEE'),
      C(52,15,1.5,'#FFFFFFEE')],
    'collage-club': () => ['#FFF9C4',
      P('M30 8 L36 22 L52 22 L40 32 L45 48 L30 38 L15 48 L20 32 L8 22 L24 22 Z','#FBC02D'),
      C(24,28,2,'#5D4037'),
      C(36,28,2,'#5D4037'),
      S('M26 34 Q30 38 34 34','#5D4037',2),
      P('M48 10 L50 15 L55 17 L50 19 L48 24 L46 19 L41 17 L46 15 Z','#FFFFFFEE')],
    'pixel-cafe': () => ['#FFE0B2',
      R(14,26,28,22,0,'#8D6E63'),
      R(42,30,6,12,0,'#8D6E63'),
      R(16,28,24,4,0,'#FFFFFFEE'),
      R(20,12,4,4,0,'#8D6E63'),
      R(24,16,4,4,0,'#8D6E63'),
      R(32,10,4,4,0,'#8D6E63'),
      R(28,14,4,4,0,'#8D6E63')],
    'sound-shelf': () => ['#F3E5F5',
      C(30,32,22,'#1A237E'),
      C(30,32,8,'#FF9800'),
      C(30,32,2,'#FFFFFFEE'),
      C(48,14,4,'#3F51B5'),
      S('M48 14 L38 34 L34 34','#FFFFFFEE',3)],
    'leaf-friend': () => ['#F1F8E9',
      P('M16 32 L44 32 L40 54 L20 54 Z','#D84315'),
      R(14,32,32,6,2,'#BF360C'),
      S('M30 32 L30 18','#2E7D32',4),
      P('M30 22 C40 22 45 10 30 10 C15 10 20 22 30 22','#4CAF50'),
      C(24,42,2,'#FFFFFFEE'),
      C(36,42,2,'#FFFFFFEE')],
    festival: () => ['#2C363F',el('g', {transform:'rotate(-10 30 30)'}, [
        P('M15 19 H45 A3 3 0 0 1 48 22 V26.5 A3.5 3.5 0 0 0 48 33.5 V38 A3 3 0 0 1 45 41 H15 A3 3 0 0 1 12 38 V33.5 A3.5 3.5 0 0 0 12 26.5 V22 A3 3 0 0 1 15 19 Z', '#D46B52'),
        S('M35.5 22 V24 M35.5 27 V29 M35.5 32 V34 M35.5 37 V38.5', '#2C363F', 1.6, {'stroke-opacity':.45}),
        S('M22.5 34 V25.5 L30.5 23.8 V32', '#FFF7EA', 2.2),
        C(20.5, 34.5, 2.4, '#FFF7EA'), C(28.5, 32.5, 2.4, '#FFF7EA'),
        S('M39.5 26.5 H43.5 M39.5 30.5 H43 M39.5 34.5 H43.5', '#F8D49A', 1.9)
      ])],
    badminton: () => ['#E2EFEA',el('g', {transform:'rotate(38 30 30)'}, [
        P('M19 15 Q24.5 12.6 30 14.6 Q35.5 12.6 41 15 L34.8 34.2 H25.2 Z', '#FFFFFF', {stroke:'#2D5A43', 'stroke-width':1.6, 'stroke-linejoin':'round'}),
        S('M25 15.5 L27.8 33.8 M30 15 V33.8 M35 15.5 L32.2 33.8 M22 23.5 H38', '#B4CBBF', 1.3),
        R(24.8, 33.4, 10.4, 4, 1.5, '#2D5A43'),
        P('M25.4 37.2 H34.6 V40.2 A4.6 4.6 0 0 1 25.4 40.2 Z', '#C47843')
      ])],
    knit: () => ['#F4E8EC',
        S('M14 45 L44 15', '#7C543A', 2.6), S('M44 44 L16 16', '#9B6C4C', 2.6),
        C(45, 14, 3, '#DFB45F'), C(15, 15, 3, '#DFB45F'),
        S('M38 43 Q45 46 48 42', '#C06256', 2), C(30, 32, 13.5, '#C06256'),
        S('M20 24 Q30 22 41 31 M18 30 Q29 28 40 38', '#F7ECE6', 1.6, {'stroke-opacity':.78}),
        S('M22 41 Q29 36 33 21 M28 44 Q35 39 39 25', '#F7ECE6', 1.6, {'stroke-opacity':.62})
      ],
    tea: () => ['#E5EFE3',
        S('M27 17 C27 15 28.8 14.8 28.8 13 M33 17 C33 15 34.8 14.8 34.8 13', '#7BA186', 1.8),
        S('M19 34 C14.5 33 13.5 28.5 12 25.5', '#34614B', 3.4), S('M40 27.5 C46.5 27.5 47.5 36.5 40 37.5', '#34614B', 2.8),
        P('M21 25 H39 C42.5 29 42.5 40 37.5 44.5 A3 3 0 0 1 35.4 45.5 H24.6 A3 3 0 0 1 22.5 44.5 C17.5 40 17.5 29 21 25 Z', '#34614B'),
        P('M22.5 25 A7.5 4.2 0 0 1 37.5 25 Z', '#4A7B63'), C(30, 20.5, 2.3, '#DFB45F'),
        P('M30 39 C26.5 36.5 26.5 32.5 30 30.5 C33.5 32.5 33.5 36.5 30 39 Z', '#9BC4AA')
      ],
    split: () => ['#F6EEDC',
        P('M16 12 H36 A2.5 2.5 0 0 1 38.5 14.5 V45.5 L35.5 43 L32.5 45.5 L29.5 43 L26.5 45.5 L23.5 43 L20.5 45.5 L17.5 43 L14.5 45.5 V14.5 A2.5 2.5 0 0 1 16 12 Z', '#FFFFFF', {stroke:'#8C7A5B', 'stroke-width':1.5, 'stroke-linejoin':'round'}),
        S('M19 19 H33 M19 24 H29', '#B9AC95', 2), S('M18.5 30 H23 M26.5 30 H31 M34 30 H35', '#C47843', 2),
        S('M19 36 H27', '#2D5A43', 2.2), C(38, 36.5, 7, '#2D5A43'),
        C(42, 41.5, 7, '#DFB45F', {stroke:'#F6EEDC', 'stroke-width':1.5}),
        C(42, 41.5, 3.6, 'none', {stroke:'#A87424', 'stroke-width':1.2})
      ],
    finance: () => ['#EAEFE8',
        R(14, 21, 34, 25, 6, '#2D5A43'), R(14, 25, 34, 5, 0, '#234735'),
        C(40, 17, 6.5, '#DFB45F'), C(40, 17, 3.6, 'none', {stroke:'#B07E2A', 'stroke-width':1.3}),
        R(35, 32, 14, 8, 4, '#F9F7F1'), C(40, 36, 2, '#C47843')
      ],
    plan: () => ['#E8EEF2',
        R(13, 16, 34, 31, 7, '#FFFFFF', {stroke:'#46617A', 'stroke-width':1.6}),
        P('M13 22a6 6 0 0 1 6-6h22a6 6 0 0 1 6 6v3.5H13z', '#C46850'), S('M22 12v6M38 12v6', '#46617A', 2.4),
        R(19, 30, 5, 4.5, 1.4, '#D4DFEA'), R(27.5, 30, 5, 4.5, 1.4, '#D4DFEA'),
        R(36, 30, 5, 4.5, 1.4, '#D4DFEA'), R(19, 37.5, 5, 4.5, 1.4, '#D4DFEA'),
        R(27.5, 36.8, 13.5, 6, 3, '#2D5A43'), S('M31.8 39.8l1.6 1.6 3.2-3.2', '#FFFFFF', 1.7)
      ],
    habit: () => ['#2E5845',
        C(30, 30, 18, 'none', {stroke:'#FFFFFF', 'stroke-opacity':.18, 'stroke-width':2.6}),
        S('M30 12a18 18 0 1 1-14.6 28.4', '#CBE5D5', 2.6), S('M30 42V27', '#F9F7F1', 2.5),
        P('M30 33.5c-7 0-10.2-4.4-9.5-10 5.6-.4 9.5 3 9.5 10z', '#9AC6AC'),
        P('M30 29.5c7.4 0 10.8-4.8 10-10.6-6-.4-10 3.3-10 10.6z', '#F9F7F1')
      ],
    notes: () => ['#F5EFE1',
        P('M16 13h19l9.5 9.5V44a3.5 3.5 0 0 1-3.5 3.5H16a3.5 3.5 0 0 1-3.5-3.5V16.5A3.5 3.5 0 0 1 16 13z', '#FFFFFF', {stroke:'#C5A872', 'stroke-width':1.5}),
        P('M35 13v6.5a3 3 0 0 0 3 3h6.5z', '#EADAB6'), S('M18.5 25h12.5M18.5 31h16M18.5 37h10', '#C9B48B', 2.1),
        el('g', {transform:'rotate(-38 39 39)'}, [
          R(31.5, 36.4, 14.5, 5.2, 1.6, '#2D5A43'), R(43, 36.4, 3.2, 5.2, 1.2, '#C47843'),
          P('M31.5 36.4l-4 2.6 4 2.6z', '#E9CFA0')
        ])
      ],
    photo: () => ['#F2E7E5',
        R(13.5, 16, 28, 29.5, 4.5, '#E8D5D0', {transform:'rotate(-7 27.5 31)'}),
        R(16.5, 14.5, 29, 31, 5, '#FFFFFF', {stroke:'#B68D84', 'stroke-width':1.3}),
        R(19.5, 17.5, 23, 19, 2.5, '#F3E6DA'), C(25.2, 22.8, 2.7, '#D99A5B'),
        P('M19.5 36.5l6.5-7.6 4.6 4.8 3.6-3.6 8.3 6.4z', '#6A8B76'), P('M27.5 36.5l5.5-6 9.5 6z', '#3D624E')
      ]
  };
  const alternatives = [
    () => ['#FEE5D9', C(30,18,11,'#C62828'), C(42,30,11,'#006064'), C(30,42,11,'#F57F17'), C(18,30,11,'#214E3B'), C(30,30,6,'#FFFFEE')],
    () => ['#E0F2F1',
      P('M30 10 L48 22 L30 50 L12 22 Z','#006064'),
      P('M30 10 L48 22 L30 30 Z','#00838F'),
      P('M12 22 L30 10 L30 30 Z','#004D40'),
      C(28,18,3,'#FFFFEE44')],
    () => ['#F3E5F5',
      P('M15 42 L30 12 L45 42 L30 38 Z','#1A237E'),
      P('M30 38 L55 35 L45 42 Z','#283593'),
      P('M15 42 L5 35 L12 48 Z','#1A237E'),
      S('M30 12 L30 38','#FFFFEE22',1)],
    () => ['#E1F5FE', S('M10 32 Q10 48 50 32','#FFFFEE',5), C(30,30,14,'#880E4F'), S('M12 30 Q30 20 48 28','#FFFFEE',5), C(24,24,3,'#FFFFEE33')],
    () => ['#FFF9C4',
      P('M30 30 L30 10 L48 20 Z','#C62828'),
      P('M30 30 L50 30 L40 48 Z','#006064'),
      P('M30 30 L30 50 L12 40 Z','#F57F17'),
      P('M30 30 L10 30 L20 12 Z','#214E3B'),
      C(30,30,4,'#FFFFEE')],
    () => ['#FCE4EC',
      P('M30 35 Q52 10 52 35 Q52 50 30 42 Z','#880E4F'),
      P('M30 35 Q8 10 8 35 Q8 50 30 42 Z','#880E4F'),
      R(28,20,4,25,2,'#1A237E'),
      C(42,28,4,'#FFFFEE44'),
      C(18,28,4,'#FFFFEE44')],
    () => ['#E0F2F1',
      C(30,22,18,'#C62828'),
      R(24,46,12,10,2,'#F57F17'),
      S('M18 34 L24 46','#214E3B',1),
      S('M42 34 L36 46','#214E3B',1),
      P('M30 4 A18 18 0 0 1 48 22 L30 22 Z','#FFFFEE33')],
    () => ['#E8F5E9',
      P('M18 28 Q18 52 30 52 Q42 52 42 28 Z','#F57F17'),
      R(16,22,28,8,3,'#F57F17'),
      P('M22 22 Q25 40 32 35 Q35 30 38 22 Z','#FFFFEE'),
      C(20,26,2,'#FFFFEE')]
  ];
  // Only used for apps with neither a custom icon nor a known template.
  const subjects = [
    [/音乐节|演唱会|演出|门票|票夹|festival|concert|ticket/i,'festival'],
    [/唱片|黑胶|音乐|歌单|播客|音频|电台|sound|vinyl|music|audio|playlist|album|radio|podcast|song/i,'sound-shelf'],
    [/行李|打包|装箱|luggage|suitcase|baggage|packing/i,'packing'],
    [/出行|旅行|旅游|行程|机票|酒店|交通|地铁|路线|trip|travel|itinerary|flight|hotel|transit|journey|tour|fare/i,'travel-plan'],
    [/论文|科研|学术|文献|课题|实验|研究|arxiv|paper|research|scholar|science|preprint|academic|literature|benchmark/i,'research'],
    [/羽毛球|羽球|网球|乒乓|球拍|记分|计分|比分|球局|badminton|racket|score|tennis/i,'badminton'],
    [/毛衣|编织|毛线|钩针|棒针|刺绣|裁缝|knit|yarn|crochet|stitch|wool|sweater/i,'knit'],
    [/花草|浇水|绿植|盆栽|植物|园艺|养花|花园|plant|garden|flower|botanical|succulent|flora/i,'leaf-friend'],
    [/单词|词汇|英语|英文|外语|词典|vocab|english|glossary|flashcard/i,'kaoyan-flashcards'],
    [/泡茶|茶具|茶室|茶记|茶叶|抹茶|乌龙|普洱|绿茶|红茶|\btea\b|steeper|matcha|oolong|teapot/i,'tea'],
    [/手冲|咖啡|拿铁|烘豆|coffee|espresso|latte|barista|caf[eé]/i,'pixel-cafe'],
    [/便利贴|白板|看板|便签|思维导图|sticky|post-it|whiteboard|kanban|pinboard/i,'team-board'],
    [/分账|均摊|拼单|AA制|小票|收据|split|receipt/i,'split'],
    [/记账|开支|支出|消费|预算|账单|财务|钱包|工资|报销|汇率|expense|budget|finance|money|wallet|bill|cost/i,'finance'],
    [/阅读|读书|书单|书目|书籍|书架|小说|read|book|library|novel|shelf/i,'reading'],
    [/计划|日程|日历|待办|任务|清单|排期|提醒|番茄|plan|calendar|schedule|todo|task|week|agenda|checklist/i,'plan'],
    [/习惯|打卡|坚持|运动|健身|跑步|冥想|喝水|睡眠|健康|habit|streak|fitness|health|run|sleep/i,'habit'],
    [/菜谱|食谱|美食|做饭|烹饪|菜单|甜点|吃|餐|recipe|dinner|food|cook|meal|kitchen|dish|menu/i,'dinner'],
    [/代码|编程|开发|调试|接口|终端|脚本|code|developer|script/i,'code-notes'],
    [/笔记|日记|随笔|灵感|备忘|写作|文档|草稿|摘要|知识|语录|摘抄|note|memo|journal|diary|write|draft|doc|wiki|quote/i,'notes'],
    [/照片|相册|摄影|图片|画廊|回忆|胶片|photo|gallery|camera|memory/i,'photo'],
    [/邮件|邮箱|mail|inbox/i,'island-mail'],
    [/聊天|对话|chat/i,'story-room'],
    [/视频|电影|剪辑|video|movie|film/i,'clip-room']
  ];

  return app => {
    const {title,icon} = app.spec || app;
    if (icon && typeof icon === 'object' && Array.isArray(icon.paths)) {
      const bg = hex(icon.bg);
      const paths = [];
      for (const item of icon.paths.slice(0, 6)) {
        if (!Array.isArray(item) || item.length < 2) continue;
        const fill = hex(item[0]);
        const d = typeof item[1] === 'string' ? item[1].trim() : '';
        if (fill && d && d.length <= 2048 && /^[MmZzLlHhVvCcSsQqTtAa0-9.,+\-\s]+$/.test(d)) paths.push(el('path', {d, fill}));
      }
      if (bg && paths.length) {
        const uid = 'ic' + (++serial);
        return wrapSvg(64, [
          el('defs', null, [el('clipPath', {id: uid}, [el('rect', {width:64, height:64, rx:15})])]),
          el('g', {'clip-path': `url(#${uid})`}, [
            R(0, 0, 64, 64, 15, bg),
            el('g', {transform:'translate(3.2 3.2) scale(0.9)'}, paths)
          ])
        ]);
      }
    }
    const key = Object.hasOwn(drawings,app.template) ? app.template :
      subjects.find(([pattern]) => pattern.test(title))?.[1];
    const draw = drawings[key] || alternatives[recordHash(app.id || title || '',10) % alternatives.length];
    const [bg,...shapes] = draw();
    return wrapSvg(60, [R(0,0,60,60,15,bg), ...shapes]);
  };
})();
function menu(open) {
  open = !!open && !wideDesk.matches;
  $('#menu-panel').hidden = !wideDesk.matches && !open;
  document.body.classList.toggle('menu-open',open);
  $('#menu').setAttribute('aria-expanded',String(open));
}
// Names belong to the signed-in workspace, never to browser storage or a past turn.
// Reads may finish out of order. A successful rename supersedes all pending reads.
let assistantName='Ulemii', profileRead=0, renameRequest=0, appliedRename=0;

function composerHint() {
  const hint = current ? t(revision ? 'change' : 'ask') : tr('给 '+assistantName+' 发消息','Message '+assistantName);
  const queued=current?.outbox.items.length;
  goal.placeholder = queued ? tr('还有 '+queued+' 条待发送',queued+' queued') : hint;
  goal.setAttribute('aria-label',hint);
}
function greeting() {
  return tr('你好，我是 '+assistantName,'Hi, I’m '+assistantName);
}
function renderAssistant() {
  document.title = current?.spec.title || assistantName;
  for (const el of document.querySelectorAll('.brand-label,.brand-name')) {
    el.textContent = assistantName;
    const link = el.closest('a');
    link.setAttribute('aria-label',assistantName);
    link.title = assistantName;
  }
  for (const el of document.querySelectorAll('.welcome-title,.phone-welcome h2')) el.textContent = greeting();
  for (const img of document.querySelectorAll('.welcome-bear-halo img,.phone-welcome img')) img.alt = assistantName;
  composerHint();
}
function setAssistant(name) {
  if (typeof name !== 'string') return;
  const input = $('#assistant-name');
  const untouched = input && input.value === assistantName;
  assistantName = name.trim() || 'Ulemii';
  renderAssistant();
  if (untouched) input.value = assistantName;
  if (input && !input.disabled) input.dispatchEvent(new Event('input'));
}
function acceptRename(ticket,name) {
  if (ticket < appliedRename) return;
  appliedRename = ticket;
  ++profileRead;
  setAssistant(name);
}
async function refreshAssistant() {
  const read = ++profileRead;
  try {
    const profile = await api('/api/memory?profile=1');
    if (read === profileRead) setAssistant(profile.assistant_name);
  } catch (error) {
    if (read === profileRead && error.status === 401) acceptRename(++renameRequest,'');
  }
}

function language() {
  document.documentElement.lang = locale === 'zh' ? 'zh-CN' : 'en';
  renderAssistant();
  for (const node of document.querySelectorAll('[data-text]')) node.textContent = t(node.dataset.text);
  $('#language').textContent = t('language');
  for (const node of document.querySelectorAll('#menu-panel,.nav-group')) node.setAttribute('aria-label',tr('主导航','Main navigation'));
  for (const [id,key] of Object.entries({language:'language',menu:'menu',search:'search',cards:'apps',activity:'activity',manage:'manage',
    'close-app':'close','close-drawer':'close',expand:document.body.classList.contains('expanded')?'shrink':'expand'})) {
    $('#'+id).setAttribute('aria-label',t(key));
  }
  labelMic($('#dictate'),dictation?.mic===$('#dictate'));
  $('#examples').setAttribute('aria-label',t('more'));
  $('#desk-close').setAttribute('aria-label',t('closeDesk'));
  $('#logout').textContent = locale === 'zh' ? '退出登录' : 'Sign out';
  $('#search').placeholder = t('search');
  galleryLanguage();
  $('#archive-toggle').textContent = t(archived ? 'gallery' : 'library');
  $('#quick-apps').setAttribute('aria-label',t('navApps'));
  $('#create').setAttribute('aria-label',t('send'));
  $('#nav-phone').hidden = !nativePhone;
  $('#welcome-bear')?.setAttribute('aria-label', tr('轻点与小熊互动','Tap to interact with bear'));
  $('#brand-bear')?.setAttribute('aria-label', tr('轻点与小熊互动','Tap to interact with bear'));
  $('#quick')?.setAttribute('aria-label', tr('分场景主动建议','Scenario suggestions'));
  controls();
  renderGallery();
  void refreshProactiveScenes();
}
const composerBusy = () => false;
function breathingNode(caption = '') {
  const wrap = document.createDocumentFragment();
  const dots = element('span', 'breath-dots');
  dots.setAttribute('aria-hidden', 'true');
  dots.append(element('i'), element('i'), element('i'));
  wrap.append(dots);
  if (caption) wrap.append(element('span', 'breath-caption', caption));
  return wrap;
}
function controls() {
  const opened = !!current;
  deskModes(opened);
  document.body.classList.toggle('in-app',opened);
  $('#stage').hidden = $('#mode').hidden = !opened;
  $('#mode').textContent = t(revision ? 'revise' : 'agent');
  $('#mode').setAttribute('aria-pressed',String(revision));
  $('#mode').title = t(revision ? 'agent' : 'revise');
  composerHint();
  $('#dictate').disabled = false;
  const directRec = !!dictation?.isDirectAudio;
  $('#create').disabled = (!!dictation && !directRec) || (!directRec && !goal.value.trim() && !window.hasPendingAudio?.());
  $('#create').textContent = t('send');
  $('#minimize').title=t('minimize');
  $('#minimize').setAttribute('aria-label',t('minimize'));
  for (const node of document.querySelectorAll('#goal, #examples, #mode, #gallery-create, .starter')) node.disabled = false;
  $('#manage').disabled = generating.has(current?.id);
}
const flag = (id, key, value) => api('/api/apps/' + id + '/layout/' + key,'PUT',value);
let gallerySequence = 0, building, galleryLoad;
async function refreshGallery() {
  const seq = ++gallerySequence;
  galleryLoad = api('/api/apps?archived=' + archived).finally(()=>{
    if (seq===gallerySequence) galleryLoad=null;
  });
  const data = await galleryLoad;
  if (seq !== gallerySequence) return;
  apps = data.apps;
  gallery.hasApps=data.has_apps;
  renderGallery();
}
function renderGallery() {
  renderNavigation();
  if (current) {
    $('#gallery-selection').hidden=$('#gallery-pages').hidden=true;
    return;
  }
  const query = $('#search').value.toLowerCase().trim();
  const empty = $('#desk').hidden;
  $('.hub-bar').hidden = board.hidden = false;
  document.body.classList.toggle('is-empty',empty);
  document.body.classList.toggle('has-apps',!!apps.length);
  $('#welcome').hidden = !empty;
  $('[data-text="apps"]').textContent = t(archived ? 'archiveTitle' : 'apps');
  const items = gallerySlice(query);
  board.replaceChildren();
  if (building && !archived) {
    const tile = button('','tile building',() => {});
    tile.disabled = true;
    tile.append(appIcon({title:building}),element('span','tile-label',t('generating')));
    board.append(tile);
  }
  if (!items.length && !building) {
    const hidden=!archived && !query && gallery.hasApps;
    if (!hidden && !archived && !query) board.append(libraryStart());
    else board.append(element('div','empty',hidden?bilingual('应用都在「已归档」中。','All your apps are in the archive.'):t('none')));
  }
  for (const [index,app] of items.entries()) {
    const tile = button('','tile',() => selectOrOpen(app));
    tile.title = app.title;
    tile.dataset.id=app.id;
    markTile(tile,app.id);
    tile.setAttribute('aria-current',String(app.id === current?.id));
    tile.append(appIcon(app),element('span','tile-label',app.title));
    board.append(galleryCell(app,tile));
    if (query || archived || gallery.selected || $('#gallery-sort').value!=='desk') continue;
    tile.draggable = true;
    tile.ondragstart = event => {
      tile.classList.add('dragging');
      event.dataTransfer.setData('application/x-ulemi',String(index));
    };
    tile.ondragover = event => {
      if (!board.querySelector('.dragging')) return;
      event.preventDefault();
      tile.classList.add('drop-target');
    };
    tile.ondragleave = () => tile.classList.remove('drop-target');
    tile.ondragend = () => board.querySelectorAll('.drop-target,.dragging').forEach(el => el.classList.remove('drop-target','dragging'));
    tile.ondrop = safe(async event => {
      event.preventDefault();
      const from = Number.parseInt(event.dataTransfer.getData('application/x-ulemi'),10);
      if (!items[from] || from === index || items[from].pinned !== app.pinned || !board.querySelector('.dragging')) return;
      try {
        await flag(items[from].id,'position',{other:app.id,from:gallery.offset+from,to:gallery.offset+index});
      } finally { await refreshGallery(); }
    });
  }
}
function closeView(id) {
  views.get(id)?.stopDeskbot?.();
  views.get(id)?.tools?.close();
  views.get(id)?.view.remove();
  views.delete(id);
  records.delete(id);
  for (const key of uiState.keys()) if (key.startsWith(id+'/')) uiState.delete(key);
}
const readRecords = app => api('/api/apps/'+app.id+'/records?version='+app.version);
async function readApp(id,previous,reopening) {
  // A revision can land between the two requests. Retry a fresh open once.
  for (let attempt=0;;attempt++) {
    const app=await api('/api/apps/'+id);
    if (previous?.version===app.version) {
      await syncRecords(previous);
      return {app:previous};
    }
    // A minimized view may still have private input. Only follow our own completed revision.
    if (reopening && previous && (previous.builtVersion!==app.version || chatPending(previous) || unsaved(previous.id))) {
      previous.stale=previous.version;
      return {app:previous};
    }
    try { return {app,stored:await readRecords(app)}; }
    catch (error) { if (attempt || error.status!==409) throw error; }
  }
}
let activeRoutePromise = null;
window.activeRoutePromise = () => activeRoutePromise;
async function route(loaded) {
  const task = routeInner(loaded);
  activeRoutePromise = task;
  try { return await task; }
  finally { if (activeRoutePromise === task) activeRoutePromise = null; }
}
async function routeInner(loaded) {
  cancelDictation();
  const seq = ++loadSequence;
  menu(false);
  $('#drawer').close();
  $('#reply').hidden = true;
  notice('');
  document.title=assistantName;
  if (location.pathname.startsWith('/mini/') && location.hash!=='#app/'+location.pathname.split('/')[2]) {
    history.replaceState(null,'','/'+location.hash);
  }
  const id = /^#app\/([\w.-]{1,96})$/.exec(location.hash)?.[1];
  const reopening=current?.id!==id;
  if (!current) {
    homeDraft=goal.value;
    if (id) returnView=deskView;
  }
  if (!id) {
    const nextView = location.hash==='#apps'?'apps':'chat';
    if (deskView !== nextView && !current) startPaneGlide();
    deskView = nextView;
  }
  if (current && current.id !== id) {
    current.stopDeskbot?.();
    delete current.lastControl;
    current.draft = goal.value;
    current.revision = revision;
    current.view.hidden = true;
  } else if (current && !id) {
    delete current.lastControl;
    current.draft = goal.value;
    current.revision = revision;
    current.view.hidden = true;
  }
  if (!id || current?.id !== id) expand(false);
  if (!id) {
    current = undefined;
    revision = false;
    goal.value = homeDraft;
    goal.style.height = '';
    controls();
    goal.oninput();
    renderGallery();
    return refreshGallery();
  }
  const previous = views.get(id);
  // Optimistic 0ms app restore when already cached in memory
  if (previous && !loaded) {
    current = previous;
    current.view.hidden = false;
    // Cached timer controls belong to the previous visit. Reopen against
    // the current clock before offering any actions or confirmation.
    if (reopening && current.deskbot) renderStage();
    document.title = previous.spec.title;
    $('#stage-title').textContent = previous.spec.title;
    $('#stage-icon').replaceChildren(appIcon(previous));
    revision = !!previous.revision;
    goal.value = previous.draft;
    controls();
    goal.oninput();
    showProgress();
  } else if (!loaded) {
    const known = apps.find(a => a.id === id);
    if (known) {
      document.body.classList.add('in-app');
      $('#stage').hidden = false;
      $('#stage-title').textContent = known.title;
      $('#stage-icon').replaceChildren(appIcon(known));
    } else {
      current = undefined;
      revision = false;
      goal.value = '';
      goal.style.height = '';
      controls();
      renderGallery();
    }
  }
  let app,stored;
  try {
    ({app,stored}=loaded || await readApp(id,previous,reopening));
  } catch (error) {
    if (seq!==loadSequence) return;
    if (previous) previous.view.hidden = true;
    current = undefined;
    revision = false;
    history.replaceState(null,'',deskView==='apps' ? '/#apps' : '/');
    goal.value=homeDraft;
    controls();
    goal.oninput();
    renderGallery();
    notice(error.status===404
      ? bilingual('此应用已移除。请从工作区重新选择。','This app was removed. Choose another in your workspace.')
      : error.message);
    return;
  }
  if (seq !== loadSequence) return;
  if (app===previous) {
    current = previous;
  } else {
    closeView(id);
    current = {...app,view:element('div','app-view'),draft:previous?.draft || '',context:{},
      revision:previous?.revision,outbox:previous?.outbox || {items:[]}};
    views.set(id,current);
    $('#canvas').append(current.view);
    records.set(id,new Map(Object.entries(stored)));
    renderStage();
  }
  current.view.hidden = false;
  document.title=app.spec.title;
  $('#stage-title').textContent = current.spec.title;
  $('#stage-icon').replaceChildren(appIcon(current));
  revision = !!current.revision;
  if (goal.value !== current.draft && (!previous || reopening)) goal.value = current.draft;
  controls();
  goal.oninput();
  showProgress();
  renderGallery();
  rememberApp(id);
  if (current.polished && typeof current.polished === 'object') {
    const note = locale === 'en' ? current.polished.note_en : current.polished.note_zh;
    delete current.polished;
    void flag(id, 'polished', false).catch(() => {});
    window.celebrateBear?.('app_polished', note || current.spec?.title || '');
  }
  if (hasConflicts(id)) conflictsDrawer();
  else if (current.outbox.items.length) void sendNext();
  else if (pinHelpFor===id) {pinHelpFor=null; await manage(true);}
  else offerUpdate(current);
}
function frameFor(app,preview=false) {
  const frame = element('iframe');
  frame.title = app.spec.title;
  if (!preview) frame.onload=safe(async()=>{
    if (!await syncRecords(app) || views.get(app.id)!==app) return;
    const data={};
    for (const [key,item] of records.get(app.id)) if (key.startsWith('html.') && item?.key!=null) data[item.key]=item.value;
    frame.contentWindow?.postMessage({bridge:'ulemi',action:'snapshot',data},'*');
  });
  frame.setAttribute('sandbox','allow-scripts');
  frame.src = '/runtime/' + app.id + (preview ? '?preview=' : '?v=') + app.version;
  if (/^<html [^>\n]*\bdata-tool=/.test(app.spec.html)) frame.src += '&lang=' + locale;
  return frame;
}
function renderStage() {
  current.stopDeskbot?.();
  if (current.deskbot && window.mountDeskbot) {
    const app = current;
    app.stopDeskbot = window.mountDeskbot(app,api,tr,requestId,()=>current===app && !app.view.hidden && !document.hidden);
    return;
  }
  current.view.replaceChildren(current.spec.mode === 'html' ? frameFor(current) : renderNode(current.spec.root,current.id,0));
  if (current.spec.mode==='a2ui') decoratePlanner(current);
}
function contextFor(app,extra) {
  const view = app.view;
  const active = el => !el.closest('[role="tabpanel"][hidden]');
  const choice = [...view.querySelectorAll('.pick[aria-pressed=true]')].filter(active);
  const checks = [...view.querySelectorAll('input:checked')].filter(active);
  const tab = [...view.querySelectorAll('[role=tab][aria-selected=true]')].filter(active).map(el => el.textContent);
  const highlight=typeof app.context.highlight==="string" && app.context.highlight.trim();
  const selected = highlight ? [highlight] : choice.length ? choice.map(el => el.textContent) : checks.map(el => el.parentElement.textContent);
  return {tab,selected:selected.slice(0,80),keys:[...(choice.length ? choice : checks)].map(el=>el.dataset.key).slice(0,80),
    ...app.context,...extra};
}
function generationError(job) {
  const message = job.error==='Model request timed out' ? tr('生成超时，请重试。','Generation timed out. Please retry.')
    : job.error==='Model request failed' ? tr('暂时无法连接，请稍后重试。','Couldn’t connect. Please try again later.') : job.error || t('proseError');
  return Object.assign(new Error(message),{finished:true});
}
async function listen(id,progress=notice) {
  if (android) {
    let retries = 0, step = 0;
    const pollSteps = [28, 55, 95, 160, 260, 420];
    for (;;) {
      let job;
      try {
        job = await api('/api/jobs/' + id);
        retries = 0;
      } catch (e) {
        if ((e.status && e.status < 500 && e.status !== 429) || ++retries > 12) throw e;
        notice(locale === 'zh' ? '正在重新连接，任务进度会自动恢复' : 'Reconnecting to check progress');
        await new Promise(resolve => setTimeout(resolve,Math.min(5000,1000 * retries)));
        continue;
      }
      if (job.status === 'done') return job;
      if (['failed','interrupted'].includes(job.status)) throw generationError(job);
      if (['repairing','validating'].includes(job.status)) progress(t(job.status));
      const waitMs = pollSteps[Math.min(step++, pollSteps.length - 1)];
      await new Promise(resolve => setTimeout(resolve, waitMs));
    }
  }
  return new Promise((resolve,reject) => {
    const sse = new EventSource('/api/jobs/' + id + '/events');
    sse.onmessage = event => {
      const job = JSON.parse(event.data);
      if (['repairing','validating'].includes(job.status)) progress(t(job.status));
      if (job.status === 'done') { sse.close(); resolve(job); }
      if (['failed','interrupted'].includes(job.status)) {
        sse.close();
        reject(generationError(job));
      }
    };
    sse.onerror = () => {
      if (sse.readyState === EventSource.CLOSED) reject(new Error(t('requestFailed')));
    };
  });
}
const requestId = () => Array.from(crypto.getRandomValues(new Uint32Array(4)), n => n.toString(16).padStart(8,'0')).join('');
async function run(id,action) {
  const token = id ?? Symbol('app-build');
  if (id !== undefined && generating.has(id)) return;
  generating.add(token);
  controls();
  try { if (id !== undefined) await flush(id); return await action(); }
  finally { generating.delete(token); controls(); void sendNext(); }
}
function updateNotice(unchanged) {
  notice(unchanged ? tr('检查通过，应用没有改动。','Checks passed. No changes made.')
    : tr('已更新，可以再试了。','Updated. Try it now.'),true,true);
}
function generate(data, edit) {
  const from = location.hash;
  return run(edit?.id,async () => {
    notice(data.interaction?tr('正在补全这个功能…','Building this feature…'):t('generating'));
    const path = edit ? '/api/apps/' + edit.id + '/revise' : data.demo ? '/api/library/'+encodeURIComponent(data.demo)+'/open' : '/api/apps';
    const job = await api(path,'POST',{...data,locale,request_id:requestId(),expected_version:edit?.version});
    if (!edit) {
      building = data.prompt || t(data.demo);
      renderGallery();
    }
    let result;
    try { result=await listen(job.job_id); }
    finally { if (!edit) building = undefined; renderGallery(); }
    if (result.unchanged) {
      if (edit===current) updateNotice(true);
      return;
    }
    if (edit) edit.builtVersion=result.version;
    notice('');
    window.celebrateBear?.('celebrate', edit ? edit.spec?.title : (data.prompt || ''));
    if (!edit) { resetGallery(); archived = false; $('#search').value = ''; language(); }
    gallery.channel?.postMessage({action:'refresh',items:[]});
    await refreshGallery();
    if (from !== location.hash) return;
    const ready=()=>notice(tr('已补好，再点一次即可使用。','Ready. Tap the control again to use it.'),true,true);
    if (data.interaction && edit===current && result.validation?.control===data.interaction) {
      const next=await api('/api/apps/'+edit.id);
      if (edit!==current || from!==location.hash) return;
      const handler=localHandler(edit,next,data.interaction);
      if (handler) {
        Object.assign(edit,next);
        const activate=!result.validation.external && !result.validation.targetWrites &&
          !/\b(?:ulemi|localStorage|sessionStorage)\b/.test(handler);
        if (!activate) ready();
        return {handler,activate};
      }
    }
    if (edit) {
      await route();
      if (data.interaction && current?.id===edit.id) ready();
    }
    else location.hash = 'app/' + job.app_id;
  });
}
// Remember receipt IDs, never the private content of a phone result.
const turns = $('#desk-turns');
function saveDesk() {
  const ids = [...turns.children].filter(turn => !turn.dataset.local).map(turn => turn.dataset.id).slice(-24);
  if (phoneSpace) sessionStorage.setItem('ulemi.desk.'+phoneSpace,JSON.stringify(ids));
  $('#desk').hidden = !turns.childElementCount;
  renderGallery();
}
$('#desk-close').onclick = () => {
  turns.replaceChildren();
  saveDesk();
  const pop = $('#brand-bear-pop');
  if (pop) pop.hidden = true;
  void refreshProactiveScenes();
  goal.focus();
};
function sourceLink(url,label) {
  let target;
  try { target = new URL(url); } catch {}
  if (target?.protocol !== 'https:' || target.username || target.password || !/^https:\/\/[^/\\]/i.test(url) || /[\s\\]/.test(url)) {
    return document.createTextNode(label || '');
  }
  const link = element('a','',label || target.hostname);
  link.href = target.href;
  link.target = '_blank';
  link.rel = 'noopener noreferrer';
  return link;
}
function appendInline(node,text) {
  let pos = 0;
  for (const match of text.matchAll(/\[([^\]\n]{1,512})\]\((https:\/\/(?:[^()\s]|\([^()\s]*\))+)\)|\*\*([^*\n]+)\*\*/gi)) {
    node.append(text.slice(pos,match.index),match[3] ? element('strong','',match[3]) : sourceLink(match[2],match[1]));
    pos = match.index + match[0].length;
  }
  node.append(text.slice(pos));
}
function tableCells(line) {
  if (!line?.includes('|')) return [];
  const cells = line.trim().split(/(?<!\\)\|/);
  if (cells.length === 1) return [];
  if (cells[0] === '') cells.shift();
  if (cells[cells.length-1] === '') cells.pop();
  return cells.map(cell => cell.trim().replace(/\\\|/g,'|'));
}
function renderAnswer(turn,row,desktop=false) {
  const answer = element('div','desk-answer');
  const lines = row.answer.replace(/^#{1,6} +/gm,'').split(/\r?\n/);
  const paragraph = [];
  function flush() {
    const text = paragraph.join('\n').replace(/^\n+|\n+$/g,'');
    paragraph.length = 0;
    if (!text) return;
    const p = element('p');
    appendInline(p,text);
    answer.append(p);
  }
  for (let i=0; i<lines.length;) {
    const header = tableCells(lines[i]), divider = tableCells(lines[i+1]);
    if (!header.some(Boolean) || divider.length !== header.length || !divider.every(s => /^:?-{3,}:?$/.test(s))) {
      paragraph.push(lines[i++]);
      continue;
    }
    const rows = [];
    let j = i + 2;
    while (j < lines.length && lines[j].includes('|')) rows.push(tableCells(lines[j++]));
    if (!rows.length || rows.some(cells => cells.length !== header.length)) {
      paragraph.push(...lines.slice(i,j));
      i = j;
      continue;
    }
    flush();
    const table = element('table');
    function addRow(section,cells,tag) {
      const tr = section.insertRow();
      for (const text of cells) {
        const cell = element(tag);
        if (tag === 'th') cell.scope = 'col';
        appendInline(cell,text);
        tr.append(cell);
      }
    }
    addRow(table.createTHead(),header,'th');
    const body = table.createTBody();
    for (const cells of rows) addRow(body,cells,'td');
    answer.append(table);
    i = j;
  }
  flush();
  turn.append(answer);
  const links = element('div','desk-sources');
  for (const source of row.sources || []) links.append(sourceLink(source.url,source.title));
  if (desktop) {
    const copy = button(t('copy'),'quiet desk-copy',async () => {
      copy.disabled = true;
      try {
        await copyAnswer(row.answer);
        copy.textContent = t('copied');
      } catch { copy.textContent = t('copyFailed'); }
      setTimeout(() => { copy.textContent = t('copy'); copy.disabled = false; },1800);
    });
    copy.dataset.text = 'copy';
    copy.setAttribute('aria-live','polite');
    links.append(copy);
  }
  if (links.childNodes.length) turn.append(links);
}
async function copyAnswer(text) {
  // Android WebView advertises the Clipboard API but can deny writeText.
  // Use the current tap to populate a single native copy event instead.
  if (android) {
    const copy = event => {
      event.clipboardData.setData('text/plain',text);
      event.preventDefault();
    };
    document.addEventListener('copy',copy,{once:true});
    try { if (document.execCommand('copy')) return; }
    finally { document.removeEventListener('copy',copy); }
  }
  await navigator.clipboard.writeText(text);
}
function showAnswer(turn,row) {
  renderAnswer(turn,row,true);
  if (typeof row.remembered_preference === 'string' && row.remembered_preference.trim()) {
    turn.append(
      element(
        'div',
        'pref-saved-pill',
        bilingual(
          `已记住你的偏好  ${row.remembered_preference}`,
          `Remembered preference  ${row.remembered_preference}`
        )
      )
    );
  }
  if (row.widget) turn.append(inlineResult(row.widget));
  if (row.ui && typeof window.renderIntelligentUi === 'function') {
    turn.append(window.renderIntelligentUi(row.ui, row));
  }
  if (row.multidrive && typeof renderMultidriveDigest === 'function') turn.append(renderMultidriveDigest(row.multidrive));
  if (row.connection) renderConnectionCard(turn,row);
  else if (!row.memory_action && (row.tools?.length || row.trace_id)) showResult(turn,row,true);
}
function paintTurnQuestion(qNode, promptText, audioMeta) {
  if (!audioMeta || typeof audioMeta !== 'object') {
    qNode.classList.remove('has-audio');
    qNode.textContent = promptText;
    return;
  }
  qNode.classList.add('has-audio');
  qNode.replaceChildren();
  const pill = element('span', 'desk-audio-pill');
  if (typeof window.audioWaveSvg === 'function') pill.append(window.audioWaveSvg());
  const dur = typeof window.formatAudioSeconds === 'function'
    ? window.formatAudioSeconds(audioMeta.duration_ms || 1200)
    : '1.2s';
  pill.append(element('span', '', bilingual(`语音  ${dur}`, `Audio  ${dur}`)));
  qNode.append(pill);
  const cleanText = String(promptText || '').trim();
  if (cleanText && cleanText !== '语音消息' && cleanText !== 'Voice message') {
    qNode.append(element('span', 'desk-question-text', cleanText));
  }
}

function addTurn(id,prompt,owner,audioMeta) {
  const turn = element('article','desk-turn');
  turn.dataset.id = id;
  const pendingNode = element('div','desk-pending');
  pendingNode.setAttribute('aria-label', bilingual('正在回应', 'Responding'));
  pendingNode.append(breathingNode());
  const qNode = element('p','desk-question');
  paintTurnQuestion(qNode, prompt || (audioMeta ? bilingual('语音消息','Voice message') : ''), audioMeta);
  turn.append(qNode,pendingNode);
  if (owner) {
    owner.chat=turn;
    showProgress();
    return turn;
  }
  turns.append(turn);
  saveDesk();
  turns.scrollTop = turns.scrollHeight;
  return turn;
}
function confirmTool(node,row) {
  if (row.expires_at && Date.now()>=row.expires_at) return null;
  node.className = 'tool-confirm';
  const fields = element('dl','tool-confirm-args');
  function field(label,value) {
    const content = element('dd','',value);
    content.dir = 'auto';
    fields.append(element('dt','',label),content);
  }
  field(t('connectionAccount'),row.account);
  if (row.scope) field(t('permissionScope'),row.scope);
  for (const [key,value] of Object.entries(row.args)) {
    const id = key === 'to' && row.name === 'calendar_create_event' ? 'end' : key;
    field(row.server_id ? key : t('field_' + id),typeof value === 'object' ? JSON.stringify(value,null,2) : value);
  }
  const actions = element('div','tool-confirm-actions actions');
  node.replaceChildren(element('strong','',row.server_id ? row.title : t(row.name)),fields,actions);
  return new Promise(resolve => {
    const expiry = row.expires_at && setTimeout(()=>resolve(null),row.expires_at-Date.now());
    function decide(confirmed,always=false) {
      clearTimeout(expiry);
      for (const child of actions.children) child.disabled=true;
      resolve(always ? {confirmed,always} : {confirmed});
    }
    const approve = button(t('connectionConfirm'),'primary',() => decide(true));
    const decline = button(t('connectionCancel'),'quiet',() => decide(false));
    if (row.can_remember){
      approve.textContent=t('once');
      approve.className='quiet';
      actions.append(button(t('always'),'primary',()=>decide(true,true)));
    }
    actions.append(approve,decline);
  });
}
// Retry a dropped transport only for a read or a submission with a stable
// request id. A new user turn must not inherit the previous turn's body.
const interrupted = e => !e.status || [502,503,504].includes(e.status);
async function deskFetch(send,active) {
  for (let attempt=0;;attempt++) {
    try {return await send();}
    catch(error) {
      if (attempt>=2 || !interrupted(error)) throw error;
      await new Promise(resolve=>setTimeout(resolve,attempt ? 1200 : 350));
      if (!active()) throw error;
    }
  }
}
async function askDesk(prompt,restore,owner,retry,audioClip) {
  if (owner && owner!==current) return;
  const ticket = restore && !retry ? 0 : ++renameRequest;
  const parent = turns.querySelectorAll('[data-answered]');
  const id = restore || requestId();
  if (!restore) {
    $('#desk').hidden = false;
    $('#welcome').hidden = true;
    document.body.classList.remove('is-empty');
    window.setBearMood?.('thinking', 0);
  }
  const turn = addTurn(id,prompt,owner,audioClip);
  const pending = turn.lastChild;
  const active = () => !owner && !restore && turn.isConnected && turns.lastChild === turn && !location.hash && !goal.value;
  const drop = () => {
    if (!owner) {turn.remove();saveDesk();}
    else if (owner.chat===turn) {
      owner.chat=null;
      if (owner===current) showProgress();
    }
  };
  const attached = () => owner ? views.get(owner.id)===owner && owner.chat===turn : turn.isConnected;
  const visible = () => attached() && (!owner || current===owner);
  const poll = () => deskFetch(()=>api('/api/desk/' + encodeURIComponent(id)),visible);
  let body=retry;
  try {
    const device_status=restore ? undefined : await deskDeviceStatus();
    if (owner && !attached()) return drop();
    if (!restore) body={
      ...(owner ? {focus:{id:owner.id,version:owner.version},recent_control:recentControl(owner),selection:contextFor(owner),parent_id:owner.chatParent}
        : {...consumeDeskModes(),parent_id:parent[parent.length-1]?.dataset.id}),
      ...(audioClip?.audio_b64 ? {
        audio_b64: audioClip.audio_b64,
        audio_mime: audioClip.mime || 'audio/wav',
        audio_duration_ms: audioClip.duration_ms || undefined
      } : {}),
      prompt,request_id:id,locale,local_time:new Date().toString(),device_status
    };
    let row = body ? await deskFetch(()=>api('/api/desk','POST',body),visible) : await poll();
    body=null;
    paintTurnQuestion(turn.firstChild, row.prompt, row.audio || audioClip);
    async function settled(receipt) {
      const pollDelays = [18, 32, 55, 95, 160, 260, 420];
      let step = 0;
      while (receipt.status === 'running' && attached()) {
        if (receipt.children) liveChildren(pending,receipt.children);
        const waitMs = pollDelays[Math.min(step++, pollDelays.length - 1)];
        await new Promise(resolve => setTimeout(resolve, waitMs));
        receipt = await poll();
      }
      return receipt;
    }
    row = await settled(row);
    if (!attached()) return;
    if (row.intent === 'confirm_tool' && row.status === 'done') {
      const choice = confirmTool(pending,row);
      if (choice) void taskSnapshot();
      if (turn === turns.lastChild) turns.scrollTop = Math.max(0,turn.offsetTop - turns.offsetTop - 16);
      const confirmed = await choice;
      // Mobile browsers can suspend timers while the confirmation is open.
      if (!confirmed || (row.expires_at && Date.now()>=row.expires_at)) {
        pending.className='desk-error finished';
        pending.textContent=t('expired');
        void taskSnapshot();
        return;
      }
      if (!visible()) return;
      pending.className = 'desk-pending';
      pending.replaceChildren(breathingNode());
      row = await settled(await api('/api/desk/' + encodeURIComponent(id) + '/confirm','POST',confirmed));
      void taskSnapshot();
    }
    if (!attached()) return;
    if (row.status !== 'done') {
      if (!restore) window.setBearMood?.('idle', 0);
      pending.className='desk-error finished';
      pending.textContent=row.error || t('failed');
      return;
    }
    if (ticket && ticket >= appliedRename) {
      if (typeof row.assistant_name === 'string') acceptRename(ticket,row.assistant_name);
      else {
        appliedRename = ticket;
        void refreshAssistant();
      }
    }
    if (row.intent === 'answered') {
      if (owner) owner.chatParent=id;
      turn.dataset.answered = '';
      if (row.audio) paintTurnQuestion(turn.firstChild, row.prompt, row.audio);
      pending.remove();
      showAnswer(turn,row);
      if (owner) revealReply(turn);
      if (row.remembered && !row.automatic) turn.append(element('small','',t('remembered')));
      if (!restore) {
        if (row.remembered_preference || row.memory_action) {
          void refreshProactiveScenes();
          window.celebrateBear?.('preference_saved', row.remembered_preference || prompt);
        } else if (row.multidrive || /便宜|省钱|比价|划算|券|cheaper|coupon|deal/i.test(`${prompt} ${row.answer || ''}`)) {
          window.celebrateBear?.('money_saved', prompt);
        } else {
          window.celebrateBear?.('celebrate', prompt);
        }
      }
      if (turn === turns.lastChild) turns.scrollTop = Math.max(0,turn.offsetTop - turns.offsetTop - 16);
      return;
    }
    if (row.intent === 'remove_app') {
      pending.replaceWith(button(t('remove') + ' ' + row.title,'quiet',safe(async () => {
        const item=(await api('/api/apps')).apps.find(app=>app.id===row.app_id);
        if (!item || item.version!==row.version) throw new Error(t('changed'));
        if (await galleryUpdate('delete',[item])) drop();
      })));
      return;
    }
    if (row.job_id) {
      pending.replaceChildren(breathingNode(row.repair ? t('repairing') : t('generating')));
      const job=await listen(row.job_id, label=>{pending.replaceChildren(breathingNode(label));});
      if (job.unchanged) {
        if (owner===current && owner) { drop();updateNotice(true); }
        else {
          pending.className='desk-answer';
          pending.textContent=tr('检查通过，应用没有改动。','Checks passed. No changes made.');
        }
        return;
      }
      if (owner && row.app_id===owner.id) owner.builtVersion=job.version;
      if (active()) { resetGallery(); archived = false; $('#search').value = ''; language(); notice(''); }
      gallery.channel?.postMessage({action:'refresh',items:[]});
      await refreshGallery();
    }
    if (!row.app_id) return drop();
    if (owner && row.app_id===owner.id) {
      if (row.run_id) {
        await onRun(await api('/api/apps/'+owner.id+'/runs/'+row.run_id));
        return drop();
      }
      if (row.job_id && owner===current) {
        drop();
        await route();
        if (current?.id===owner.id) updateNotice(false);
        return;
      }
    }
    const jump=active();
    pending.replaceWith(appResult(row));
    if (!restore) window.celebrateBear?.('celebrate', row.title || prompt);
    if (jump) openPinnedApp(row.app_id);
  } catch (error) {
    if (!restore) window.setBearMood?.('idle', 0);
    if (restore && error.status === 404) return drop();
    pending.className = 'desk-error';
    pending.textContent = error.message;
    if (error.finished) {
      if (owner) {
        pending.classList.add('finished');
        pending.textContent=tr('没能通过检查，已保留原版。可以再描述一下问题。','The change failed validation. Your app is unchanged. You can describe the problem again.');
      }
      pending.append(button(tr('重新生成','Generate again'),'quiet',()=>{
        if (!visible()) return;
        const text=turn.firstChild.textContent;
        drop();
        void askDesk(text,undefined,owner).finally(sendNext);
      }));
    } else if (!error.status || error.status >= 500) {
      if (interrupted(error)) pending.textContent=tr('连接中断，消息还在这里。','Connection interrupted. Your message is still here.');
      pending.append(button(body ? tr('重试','Retry') : tr('查看进度','Check progress'),'quiet',() => {
        const text = turn.firstChild.textContent;
        drop();
        void askDesk(text,id,owner,body).finally(sendNext);
      }));
    } else pending.classList.add('finished');
  }
}
function showResult(node, result, live=false) {
  const trace = element('div','tool-trace');
  for (const tool of result.tools || []) {
    if (!tool.changes?.length && tool.ok) continue;
    const labels=(tool.changes||[]).map(change=>change.title).filter(Boolean);
    const tag=element('span','',tool.ok ? tr('已更新','Updated') : tr('有一步未完成','One step failed'));
    if (labels.length) tag.textContent+=' · '+labels.join(', ');
    trace.append(tag);
  }
  if (!live) {
    if (result.answer) renderAnswer(node,result);
    else node.append(element('p','',result.error || t(result.status)));
  }
  if (trace.childElementCount) node.append(trace);
}
const active = new Map(), latest = new Map(), waiting = new Map();
const runPath = row => '/api/apps/'+row.app_id+'/runs/'+row.id;
const seenKey = id => 'ulemi.read.'+id;
const running = id => [...active.values()].filter(row=>row.app_id===id);
function markTile(tile,id) {
  const row = latest.get(id);
  const unread = row && localStorage.getItem(seenKey(id)) !== row.id;
  const status = running(id).length ? 'running' : unread ? row.status : views.has(id) ? 'open' : '';
  tile.dataset.state = ['failed','canceled','interrupted'].includes(status) ? 'failed' : status;
  tile.setAttribute('aria-label',tile.title+(status ? '  '+t(status) : ''));
}
function revealReply(turn) {
  const panel=$('#reply'), answer=turn.querySelector('.desk-answer');
  if (!answer || !panel.contains(answer) || panel.hidden) return;
  const bounds=panel.getBoundingClientRect(), top=answer.getBoundingClientRect().top;
  if (top+48>bounds.bottom) panel.scrollTop+=top-bounds.top-6;
}
function showProgress() {
  if (!current) return;
  const id = current.id, reply = $('#reply'), row = latest.get(id);
  const live = running(id);
  if (current.chat) {
    const app=current;
    reply.hidden=false;
    if (!reply.contains(app.chat)) {
      reply.replaceChildren(button('×','quiet close',()=>{
        const cancel=app.chat.querySelector('.tool-confirm button:last-child');
        if (cancel) return cancel.click();
        app.chat=null;
        reply.hidden=true;
        void sendNext();
      }),app.chat);
      reply.scrollTop=0;
      revealReply(app.chat);
    }
    return;
  }
  reply.replaceChildren();
  const rendered = row?.status==='done' && row.tools?.some(tool=>tool.changes?.length) &&
    ((row.action==='plan' && current.view.querySelector('.planner-travel')) ||
     (row.action==='watch' && current.view.querySelector('.planner-papers')) ||
     (current.spec.mode==='html' && current.spec.actions?.some(a=>a.id===row.action && a.steps.some(step=>step.op==='set_field'))));
  const preview = row?.status==='done' && row.action && (row.action===current.previewAction ||
    (current.previewAction===undefined && current.spec.actions?.some(a=>a.id===row.action && dailyPost(a))));
  reply.hidden = !live.length && (!row || rendered || preview || current.dismissed===row.id);
  if (row && !document.hidden) localStorage.setItem(seenKey(id),row.id);
  if (reply.hidden) return;
  for (const task of live) {
    const line = element('div','run-progress');
    const tools = element('div','actions');
    tools.append(button(t('stop'),'quiet',safe(async event=>{
      event.target.disabled = true;
      try { await api(runPath(task)+'/stop','POST'); }
      catch(e) {event.target.disabled=false; throw e;}
    })));
    line.append(element('span','',task.prompt.slice(0,70)+' — '+t(task.step || 'running')),tools);
    reply.append(line);
    if (task.tools.length) showResult(reply,task,true);
  }
  if (!live.length && row) {
    reply.append(button('×','quiet close',()=>{ current.dismissed=row.id; reply.hidden=true; }));
    showResult(reply,row);
  }
}
async function onRun(row) {
  const id = row.app_id, path = runPath(row);
  if (row.status === 'running') {
    active.set(path,row);
  } else {
    active.delete(path);
    const old = latest.get(id);
    if (!old || (row.finished||0) >= old.finished) latest.set(id,row);
    const app = views.get(id);
    try {
      if (app && row.id!==old?.id) await syncRecords(app);
    } catch(e) { notice(e.message); }
    waiting.get(path)?.(row);
  }
  if (current?.id===id) showProgress();
  for (const tile of board.querySelectorAll('.tile[data-id]')) if (tile.dataset.id===id) markTile(tile,id);
}
function followRuns() {
  async function apply(update) {
    if (!update.snapshot) return onRun(update);
    const missed = new Set([...active.keys(),...waiting.keys()]);
    for (const row of update.snapshot) {
      missed.delete(runPath(row));
      if (row.status === 'running' || latest.get(row.app_id)?.id !== row.id || waiting.has(runPath(row)))
        void onRun(row).catch(err=>notice(err.message));
    }
    for (const path of missed) {
      const row=await api(path);
      if (row.status!=='running' || active.has(path)) await onRun(row);
    }
  }
  if (!android && !iosPhone) {
    const stream = new EventSource('/api/runs/events');
    stream.onmessage = safe(e => apply(JSON.parse(e.data)));
    return;
  }
  // Native web views can lose a long-lived stream during network changes.
  // Poll while visible, and fetch one fresh snapshot when resuming.
  let timer, refreshing = false;
  async function refresh() {
    if (refreshing || document.hidden) return;
    refreshing = true;
    clearTimeout(timer);
    try { await apply(await api('/api/runs')); }
    catch (error) { if (error.status === 401) notice(error.message); }
    finally {
      refreshing = false;
      timer = setTimeout(refresh,active.size || waiting.size ? 1800 : 15000);
    }
  }
  document.addEventListener('visibilitychange',refresh);
  window.addEventListener('online',refresh);
  window.addEventListener('hashchange',refresh);
  void refresh();
}
function awaitResult(row) {
  if (row.status !== 'running') return Promise.resolve(row);
  const path = runPath(row);
  return new Promise((resolve,reject)=>{
    // Recover a fast response or a missed stream event without repeating a write.
    let timer;
    function clear() { clearTimeout(timer); waiting.delete(path); }
    waiting.set(path, result=>{clear();resolve(result);});
    const poll = async ()=>{
      if (!waiting.has(path)) return;
      try {
        const receipt=await api(path);
        if (receipt.status!=='running') return await onRun(receipt);
        timer=setTimeout(poll,5000);
      } catch(e){clear();reject(e);}
    };
    timer=setTimeout(poll,200);
  });
}
async function flush(id) {
  const results=await Promise.all([...pending.values()].filter(c=>c.app===id).map(c=>c.task));
  if (results.includes(false) || hasConflicts(id)) throw new Error(t('unsaved'));
}
async function ask(prompt,context,action,userChat=false) {
  const app=current;
  await flush(app.id);
  if (app!==current) {
    if (userChat) throw new Error(t('canceled'));
    return;
  }
  if (userChat) return askDesk(prompt,undefined,app);
  if (!chatPending(app)) app.chat=null;
  const input={prompt,action,context:contextFor(app,context),request_id:requestId(),expected_version:app.version};
  const path='/api/apps/'+app.id+'/runs';
  let row;
  try { row=await api(path,'POST',input); }
  catch (e) {
    if (e.status) throw e;
    row=await api(path,'POST',input);
  }
  if (android || row.status!=='running') await onRun(row);
  const result=await awaitResult(row);
  if (result.status!=='done') throw new Error(result.error||t(result.status));
  return result.answer;
}
function confirmAction(prompt,context) {
  if (!confirm(t('confirmAction') + '\n\n' + prompt)) throw new Error(t('canceled'));
  return ask(prompt,context);
}
const dailyPost = action => action?.steps.length===1 && action.steps[0].op==='daily_post';
const siteDay = publisher => new Date().toLocaleDateString('en-CA',{timeZone:publisher.time_zone});
function actionLabel(action){
  return dailyPost(action) ? tr('预览今日日记','Preview today’s diary') : action.label;
}
function describe(action) {
  if (dailyPost(action)) return tr('仅预览今日日记，不会发布。','Preview today’s diary only. This does not publish.');
  const labels = new Map();
  function collect(node) {
    if (node?.props?.label) labels.set(node.id,node.props.label);
    node?.children?.forEach(collect);
  }
  collect(current.spec.root);
  const label = id => labels.get(id) || id;
  return action.steps.map(step=>{
    if (step.op==='search_papers') return bilingual('将检索关键词发送到 Crossref','Send search keywords to Crossref');
    if (step.op==='inputs') return step.fields.map(label).join(locale==='zh'?'、':', ');
    if (step.op==='analyze') return bilingual('分析内容','Analyze the content');
    return [t(step.op),label(step.field),step.title,step.url,step.contains].filter(Boolean).join(' ');
  }).join(' → ');
}
// Approval belongs to one declared action and immutable version. Free-form
// frame prompts still require review each time.
function actionKey(app,action){return [app.id,app.version,action.id].join('/');}
function actionAllowed(app,action){
  return phoneSpace && storedValue('actions',{})[actionKey(app,action)]===true;
}
function allowAction(app,action,enabled){
  const rules=storedValue('actions',{});
  const key=actionKey(app,action);
  if(enabled)rules[key]=true;else delete rules[key];
  storeValue('actions',rules);
}
async function runAction(name,context,fromFrame=false) {
  const app=current,action=app?.spec.actions?.find(a=>a.id===name);
  if(!action)throw new Error(t('unknown'));
  if(fromFrame || action.steps.some(s=>['fetch_page','analyze','search_papers'].includes(s.op))){
    const active=!fromFrame || (navigator.userActivation?.isActive && Date.now()-(app.lastAction||0)>1000);
    if(!active || !actionAllowed(app,action)){
      const canceled=()=>new Error(t('canceled'));
      if(!phoneSpace){
        if(!confirm(actionLabel(action)+'\n\n'+describe(action)))throw canceled();
      }else{
        const modal=$('#drawer');
        if(modal.open)throw canceled();
        const body=titled('permissionScope');
        body.append(element('h3','',actionLabel(action)),element('p','',describe(action)),
          element('p','',tr('仅限当前版本的这项操作，可在应用管理中撤销。','Only this action in this version. Revoke it in Manage.')));
        const choice=await new Promise(resolve=>{
          let answer;
          const choose=value=>()=>{answer=value;modal.close();};
          const timer=setTimeout(choose(null),90000);
          modal.addEventListener('close',()=>{clearTimeout(timer);resolve(answer);},{once:true});
          const buttons=actionsLine();
          if(active)buttons.append(button(t('always'),'primary',choose('always')));
          buttons.append(button(t('once'),active?'quiet':'primary',choose('once')),
            button(t('connectionCancel'),'quiet',choose(null)));
          body.append(buttons);
        });
        if(!choice||current!==app||document.hidden)throw canceled();
        if(choice==='always')allowAction(app,action,true);
      }
    }
    app.lastAction=Date.now();
  }
  if (!dailyPost(action)) return ask(action.label,context,name);
  app.previewAction=fromFrame ? name : null;
  const day=app.publisher && siteDay(app.publisher);
  const text=await ask(actionLabel(action),{},name);
  if (text) app.diary={name,day,text};
  return text;
}
function recordHash(text, radix = 36) {
  let hash = 2166136261;
  for (let index = 0; index < text.length; index++) hash = Math.imul(hash ^ text.charCodeAt(index), 16777619);
  return (hash >>> 0).toString(radix);
}
const conflicts = new Map();
const same = (a,b) => JSON.stringify(a)===JSON.stringify(b);
const hasConflicts = id => [...conflicts.values()].some(change=>change.app===id);
const unsaved = id => hasConflicts(id) || [...pending.values()].some(change=>change.app===id);
function applyRecord(app,key,value,previous) {
  const store=records.get(app.id);
  if (value===undefined) store.delete(key); else store.set(key,value);
  if (app.planner || app.spec.mode==='a2ui') queueMicrotask(()=>refreshPlanner(app));
  if (key.startsWith('html.')) {
    app.view.querySelector('iframe')?.contentWindow.postMessage({bridge:'ulemi',action:'storage',
      key:value?.key ?? previous?.key,value:value?.value ?? null},'*');
  } else {
    const field=[...app.view.querySelectorAll('input[data-key],textarea[data-key]')].find(el=>el.dataset.key===key);
    if (!field) return;
    if (field.type==='checkbox') {
      field.checked=!!value;
      if (field.closest('.checklist').parentElement.querySelector('.check-tools button')?.getAttribute('aria-pressed')==='true') field.parentElement.hidden=field.checked;
    } else if (field.value!==(value??field.defaultValue)) {
      if (field.tagName==='INPUT' && value?.includes?.('\n')) {
        const multi=element('textarea');
        multi.dataset.key=key;
        multi.defaultValue=field.defaultValue;
        multi.maxLength=field.maxLength;
        multi.placeholder=field.placeholder;
        multi.oninput=field.oninput;
        multi.onfocus=multi.onselect=field.onfocus;
        multi.value=value;
        field.replaceWith(multi);
        if (app.context.field===key) delete app.context.highlight;
      } else field.value=value??field.defaultValue;
    }
  }
}
function canLoadUpdate(app) {
  return app && app.stale===app.version && current===app && views.get(app.id)===app &&
    location.hash==='#app/'+app.id && !document.hidden && !document.querySelector('dialog[open]') &&
    !dictation && !app.confirmingPost && !appBusy(app) && !app.outbox.items.length && !running(app.id).length &&
    !unsaved(app.id);
}
async function loadUpdate(app) {
  if (!canLoadUpdate(app)) return;
  const seq=loadSequence, epoch=app.epoch;
  const loaded=await readApp(app.id);
  if (seq===loadSequence && epoch===app.epoch && canLoadUpdate(app)) await route(loaded);
}
function offerUpdate(app) {
  if (!canLoadUpdate(app)) return;
  // An iframe can hold unsaved input that the host cannot inspect.
  notice(tr('应用有更新，请先保存编辑。','Update available. Save edits first.'));
  $('#notice').append(button(tr('载入新版','Load update'),'quiet',safe(event=>{
    event.stopPropagation();
    return loadUpdate(app);
  })));
}
async function syncRecords(app) {
  const seq=app.read=(app.read||0)+1, epoch=app.epoch, version=app.version;
  const active=()=>views.get(app.id)===app && app.read===seq && app.version===version;
  let stored;
  try { stored=await readRecords(app); }
  catch (error) {
    if (!active()) return;
    if (error.status!==409) throw error;
    app.stale=version;
    offerUpdate(app);
    return;
  }
  if (!active()) return;
  if (epoch!==app.epoch) return syncRecords(app);
  mergeRecords(app,stored);
  return true;
}
function mergeRecords(app,stored) {
  const store=records.get(app.id);
  for (const key of new Set([...store.keys(),...Object.keys(stored)])) {
    const path='/api/apps/'+app.id+'/records/'+key;
    if (pending.has(path)||conflicts.has(path)) continue;
    const previous=store.get(key);
    const value=Object.hasOwn(stored,key) ? stored[key] : undefined;
    if (!same(previous,value)) applyRecord(app,key,value,previous);
  }
}
function save(app, key, value, html = false) {
  if (html) {
    value=value===undefined ? undefined : {key,value};
    key='html.'+recordHash(key,16).padStart(8,'0');
  }
  const store=records.get(app), owner=views.get(app);
  if (!owner) return Promise.resolve(false);
  const expected=store.get(key);
  owner.epoch=(owner.epoch||0)+1;
  if (value===undefined) store.delete(key); else store.set(key,value);
  const path='/api/apps/'+app+'/records/'+key;
  const change=pending.get(path)||conflicts.get(path);
  if (change) {
    change.value=value;
    return change.task;
  }
  const edit={app,key,expected,value,version:owner.version};
  pending.set(path,edit);
  edit.task=(async()=>{
    do {
      const next=edit.value;
      for (let attempt=0;;attempt++) {
        try {
          await api(path,'PATCH',{expected_version:edit.version,missing:edit.expected===undefined,
            expected:edit.expected,remove:next===undefined,value:next});
          break;
        } catch (error) {
          if (error.status===409) {
            const server=await api('/api/apps/'+app);
            if (server.version!==edit.version) edit.stale=true;
            edit.remote=(await readRecords(server))[key];
            if (!edit.stale && same(edit.remote,next)) break;
          }
          if (error.status!==503 || attempt>=3) throw error;
          await new Promise(resolve=>setTimeout(resolve,500));
        }
      }
      edit.expected=next;
      owner.epoch++;
    } while (!same(edit.expected,edit.value));
    return true;
  })().catch(error=>{
    conflicts.set(path,edit);
    if (current?.id===app) {
      notice(t('unsaved')+'  '+error.message);
      conflictsDrawer();
    }
    return false;
  }).finally(()=>{pending.delete(path);offerUpdate(owner);});
  return edit.task;
}
function conflictsDrawer() {
  const app=current, body=drawer('conflicts');
  body.append(element('p','',t('compare')));
  for (const [path,change] of conflicts) {
    if (change.app!==app.id) continue;
    const row=element('article','conflict');
    const format=v=>String(v?.value??v??'—');
    const label=[...app.view.querySelectorAll('input,textarea')].find(n=>n.dataset.key===change.key)?.parentNode?.textContent;
    const actions=element('div','actions');
    async function resolve(mine) {
      if (!mine && !change.stale) {
        try { change.remote=(await readRecords(app))[change.key]; }
        catch (error) { if (error.status!==409) throw error; change.stale=true; }
      }
      conflicts.delete(path);
      if (change.stale) app.stale=app.version;
      else if (mine) {
        records.get(app.id).set(change.key,change.remote);
        await save(app.id,change.key,change.value);
      } else applyRecord(app,change.key,change.remote,change.value);
      if (hasConflicts(app.id)) conflictsDrawer();
      else { $('#drawer').close(); notice(''); if (change.stale) await loadUpdate(app); }
    }
    if (!change.stale) actions.append(button(t('mine'),'primary',safe(()=>resolve(true))));
    actions.append(button(t('remote'),'quiet',safe(()=>resolve(false))));
    row.append(element('strong','',label||change.value?.key||change.key),
      element('p','',t('localValue')+' '+format(change.value)),element('p','',t('serverValue')+' '+format(change.remote)),actions);
    if (change.stale) row.prepend(element('p','',t('changed')));
    body.append(row);
  }
}
function renderNode(node, app, depth) {
  if (!node || depth > 12 || !/^[\w.-]{1,96}$/.test(node.id)) return element('div');
  const props = node.props || {};
  const stored = records.get(app);
  const key = `node.${node.id}`.length <= 96 ? `node.${node.id}` : `node.${recordHash(node.id)}`;
  const localKey = `${app}/${node.id}`;
  const kids = () => (node.children || []).map(child => renderNode(child,app,depth+1));
  let el;
  switch (node.type) {
    case 'Text': el = element('p','',props.text); break;
    case 'Heading': el = element('h2','a2-heading',props.text); break;
    case 'Badge': el = element('span','a2-badge',props.text); break;
    case 'Divider': el = element('hr','a2-divider'); break;
    case 'Stack': el = element('div','a2-stack'); el.append(...kids()); break;
    case 'Grid':
      el = element('div','a2-grid'); el.style.setProperty('--columns',String(Math.min(4,Math.max(1,Number(props.columns) || 2))));
      el.append(...kids()); break;
    case 'Card':
      el = element('section','a2-card');
      if (props.title) el.append(element('h3','',props.title));
      el.append(...kids()); break;
    case 'Image':
      el = element('img','a2-image'); el.alt = props.alt || '';
      if (typeof props.src === 'string' && props.src.startsWith('https://')) el.src = props.src;
      break;
    case 'List':
      el = element('ul','a2-list');
      (props.items||[]).forEach((item,index)=>{
        const li=element('li');
        const pick=button(item,'pick',()=>pick.setAttribute('aria-pressed',String(pick.getAttribute('aria-pressed')!=='true')));
        pick.setAttribute('aria-pressed','false');
        pick.dataset.key=node.id+'.'+index;
        li.append(pick);
        el.append(li);
      });
      break;
    case 'Checklist': {
      el = element('div','checklist');
      const preferences = uiState.get(localKey) || {sort:false, filter:false};
      uiState.set(localKey,preferences);
      const tools = element('div','check-tools');
      const list = element('div','checklist');
      const options = [];
      const seen = new Map();
      if (props.label) el.append(element('p','',props.label));
      const filter = button('', 'quiet', () => { preferences.filter = !preferences.filter; refresh(); });
      const sort = button('', 'quiet', () => { preferences.sort = !preferences.sort; refresh(); });
      for (const item of props.items || []) {
        const index = seen.get(item) || 0;
        seen.set(item,index + 1);
        const id = `check.${recordHash(node.id)}.${recordHash(item)}.${index}`;
        const label = element('label');
        const check = element('input');
        check.type = 'checkbox';
        check.dataset.key = id;
        check.checked = Boolean(stored?.get(id));
        label.append(check,element('span','',item));
        check.addEventListener('change', () => {
          if (preferences.filter) label.hidden = check.checked;
          void save(app,id,check.checked);
        });
        options.push({item,label,check});
      }
      function refresh() {
        filter.textContent = preferences.filter ? t('all') : t('incomplete');
        filter.setAttribute('aria-pressed',String(preferences.filter));
        sort.textContent = preferences.sort ? t('defaultSort') : t('sort');
        sort.setAttribute('aria-pressed',String(preferences.sort));
        const ordered = preferences.sort ? options.slice().sort((a,b) => a.item.localeCompare(b.item)) : options;
        for (const option of ordered) { option.label.hidden = preferences.filter && option.check.checked; list.append(option.label); }
      }
      tools.append(filter,sort);
      el.append(tools,list);
      refresh();
      break;
    }
    case 'Input': {
      el = element('label','field',props.label || props.placeholder || 'Input');
      const input = element(props.multiline || String(stored?.get(key)??props.value??'').includes('\n') ? 'textarea':'input');
      if (input.tagName==='TEXTAREA') input.rows=8;
      input.defaultValue=props.value??'';
      input.dataset.key=key;
      input.value = stored?.get(key) ?? props.value ?? '';
      function focus() {
        const owner=views.get(app);
        if (owner) owner.context={field:key,label:props.label,highlight:this.value.slice(this.selectionStart,this.selectionEnd)};
      }
      input.onselect=input.onfocus=input.onkeyup=input.onmouseup=focus;
      input.placeholder = props.placeholder || '';
      input.maxLength = 8000;
      input.oninput=function(){
        const owner=views.get(app);
        if (owner) delete owner.context.highlight;
        void save(app,key,this.value);
      };
      el.append(input);
      break;
    }
    case 'Button':
      el = button(props.label,'primary',async () => {
        try {
          if (props.action === 'save' && await save(app,key,new Date().toISOString())) notice(t('saved'));
          if (props.action === 'ai') await confirmAction(props.prompt);
          else if (props.action !== 'save') {
            el.disabled=true;
            try { await runAction(props.action); } finally { el.disabled=false; }
          }
        } catch (error) { notice(error.message); }
      });
      break;
    case 'Metric':
      el = element('section','a2-card');
      el.append(element('p','mono',props.label),element('strong','a2-metric',props.value)); break;
    case 'Tabs': {
      el = element('section');
      const tabs = element('div','tab-list');
      tabs.setAttribute('role','tablist');
      const panels = kids();
      const controls = (props.labels || []).map((label,index) => {
        const tab = button(label,'chip',() => select(index));
        tab.setAttribute('role','tab');
        return tab;
      });
      function select(index) {
        if (views.has(app)) views.get(app).context={};
        uiState.set(localKey,index);
        panels.forEach((panel,i) => {
          panel.hidden = i !== index;
          panel.setAttribute('role','tabpanel');
          controls[i].setAttribute('aria-pressed',String(i === index));
          controls[i].setAttribute('aria-selected',String(i === index));
        });
      }
      tabs.append(...controls);
      el.append(tabs,...panels);
      select(Math.min(uiState.get(localKey) || 0, panels.length-1));
      break;
    }
    case 'Chart': {
      el = element('div','chart');
      const values = props.values || [];
      const max = Math.max(1,...values);
      const min = Math.min(0,...values);
      if (props.label) el.append(element('p','',props.label));
      values.forEach((value,index) => {
        const row = element('div','chart-row');
        const label = props.labels?.[index] || String(index+1);
        const meter = element('meter');
        meter.max = max; meter.min = min; meter.value = value;
        meter.setAttribute('aria-label',`${label}: ${value}`);
        row.append(element('span','',label),meter);
        el.append(row);
      });
      break;
    }
    default: el = element('div');
  }
  if (/^#[0-9a-f]{6}$/i.test(props.color)) el.style.color = props.color;
  if (/^#[0-9a-f]{6}$/i.test(props.background)) el.style.backgroundColor = props.background;
  return el;
}
function drawer(mode) {
  cancelDictation();
  drawerMode = mode;
  $('#drawer-title').textContent = t(mode);
  $('#drawer-body').replaceChildren();
  if (!$('#drawer').open) $('#drawer').showModal();
  return $('#drawer-body');
}
async function memoryDrawer() {
  const panel = element('div','memory-panel');
  drawer('memory').append(panel);
  $('#drawer').addEventListener('close',()=>panel.remove(),{once:true});
  const active = () => panel.isConnected && drawerMode === 'memory' && $('#drawer').open;
  const read = profileRead;
  panel.textContent = tr('加载中…','Loading…');
  let state;
  try { state = await api('/api/memory'); }
  catch {
    if (active()) panel.replaceChildren(button(tr('重新加载','Try again'),'quiet',safe(memoryDrawer)));
    return;
  }
  if (!active()) return;
  if (read === profileRead) {
    ++profileRead;
    setAssistant(state.assistant_name);
  }

  const learning = element('label','memory-learning');
  const toggle = element('input');
  toggle.id = 'memory-learning';
  toggle.type = 'checkbox';
  toggle.setAttribute('role','switch');
  toggle.onchange = () => update({learning:toggle.checked});
  learning.append(element('span','',tr('记住并使用我的偏好','Remember and use my preferences')),toggle);
  const hint = element('p','link-hint');
  const portrait = element('div','care-portrait');
  const list = element('div','memory-list');
  const feedback = element('p','memory-feedback');
  feedback.setAttribute('role','status');
  panel.replaceChildren(learning,hint,feedback,portrait,list);
  function render() {
    toggle.checked = state.learning;
    hint.textContent = state.learning
      ? tr('想换个做法，直接告诉我就好。比如「以后回答短一点」。','Just tell me what works for you. Try “Keep your answers short from now on.”')
      : tr('已暂停。我不会记下或使用这些偏好。','Paused. I won’t learn or use these preferences.');
    portrait.replaceChildren();
    if (state.learning && Array.isArray(state.portrait) && state.portrait.length) {
      portrait.hidden = false;
      for (const grp of state.portrait) {
        const block = element('section', 'care-portrait-group');
        block.append(
          element('h4', 'care-portrait-title', locale === 'en' ? (grp.label_en || grp.label_zh) : (grp.label_zh || grp.label_en))
        );
        const chips = element('div', 'care-portrait-chips');
        for (const item of grp.items || []) {
          chips.append(element('span', 'care-portrait-chip', item));
        }
        block.append(chips);
        portrait.append(block);
      }
    } else {
      portrait.hidden = true;
    }
    list.replaceChildren();
    for (const rule of state.rules) {
      const row = element('div','memory-rule');
      const actions = element('div','memory-actions');
      const remove = button(tr('忘掉','Forget'),'quiet memory-delete',()=>{
        if (confirm(tr('忘掉这条偏好？','Forget this preference?'))) void update({id:rule.id,forget:true});
      });
      actions.append(remove);
      row.append(element('p','',rule.text),actions);
      list.append(row);
    }
  }
  async function update(payload) {
    if (panel.ariaBusy==='true') return;
    panel.ariaBusy='true';
    feedback.textContent='';
    const controls = panel.querySelectorAll('input,button');
    controls.forEach(el=>el.disabled=true);
    try {
      state=await api('/api/memory','PUT',payload);
      if (active()) render();
    } catch {
      toggle.checked=state.learning;
      feedback.textContent=tr('没能确认更改，请重新打开查看。','Couldn’t confirm this change. Reopen to check.');
    } finally {
      controls.forEach(el=>el.disabled=false);
      panel.ariaBusy='false';
    }
  }
  render();
}
// Preview pixels stay in the authenticated shell. The sandbox receives only
// success or failure after the first page has actually loaded.
async function openDriveFile(app,file,start=1) {
  if (app!==current || !/^[\w-]{1,256}$/.test(file)) throw new Error(t('canceled'));
  const path='/api/apps/'+app.id+'/preview';
  const pane=titled(tr('文件预览','File preview'));
  const status=element('p','link-hint',tr('正在打开云盘文件…','Opening file from Drive…'));
  status.role='status';
  const link=sourceLink('https://drive.google.com/open?id='+file,tr('在 Google 云盘中打开','Open in Google Drive'));
  const controls=element('div','actions');
  const dialog=$('#drawer');
  const active=()=>current===app && dialog.open && pane.contains(status);
  pane.append(status,link);
  let base,picture;
  const release=()=>{
    dialog.removeEventListener('close',release);
    picture?.remove();
    if (base) void api(base,'DELETE').catch(()=>{});
    base=null;
  };
  dialog.addEventListener('close',release,{once:true});
  try {
    let doc=await api(path,'POST',{version:app.version,file});
    if (doc.key) base=path+'/'+doc.key;
    if (!active()) throw new Error(t('canceled'));
    if (base) {
      do {
        doc=await deskFetch(()=>api(base),active);
        if (!active()) throw new Error(t('canceled'));
      } while (doc.pending);
    }
    if (doc.connection) {
      renderConnectionCard(pane,doc);
      throw new Error(t('connectionOff'));
    }
    if (!base || !Number.isInteger(doc.pages) || doc.pages<1) throw new Error(t('requestFailed'));
    const label=element('span');
    const previous=button(tr('上一页','Previous'),'quiet',()=>void move(-1));
    const next=button(tr('下一页','Next'),'quiet',()=>void move(1));
    next.id='drive-next';
    previous.id='drive-prev';
    controls.append(previous,label,next);
    let index=0;
    async function show(n){
      previous.disabled=next.disabled=true;
      const img=element('img','a2-image');
      img.alt=tr('第 '+n+' 页','Page '+n);
      img.src=base+'/'+n;
      await img.decode();
      if (!active() || !img.naturalWidth) throw new Error(t('requestFailed'));
      index=n;
      picture?.replaceWith(img);
      picture=img;
      label.textContent=n+' / '+doc.pages;
      status.hidden=true;
      previous.disabled=n===1;
      next.disabled=n===doc.pages;
    }
    async function move(delta){
      try {await show(index+delta);}
      catch {
        if (!active()) return;
        // A decoder error is ambiguous. Only an expired handle warrants
        // another authorized download; a network failure can be retried.
        const expired=await api(base).then(()=>false,error=>error.status===404);
        if (!active()) return;
        if (expired) {
          release();
          await openDriveFile(app,file,index+delta).catch(()=>{});
          return;
        }
        status.hidden=false;
        status.textContent=tr('这一页加载失败，请重试或重新打开文件。','Page unavailable. Try again or reopen the file.');
        previous.disabled=index<=1;
        next.disabled=index>=doc.pages;
      }
    }
    await show(Math.min(start,doc.pages));
    link.before(picture,controls);
  } catch(error) {
    release();
    if (active()) {
      status.textContent=error.status===409?t('changed'):tr('暂时无法预览，请重试或在云盘中打开。','Preview unavailable. Try again or open in Drive.');
      link.before(button(tr('重新打开','Retry'),'quiet',safe(()=>openDriveFile(app,file,start))));
    }
    throw error;
  }
}


// Parse the immutable source in an inert template. Live DOM, form data and
// document contents cannot supply a feature prompt or grant a permission.
const featureTemplates=new WeakMap();
function featureSource(spec,id) {
  if (typeof id!=='string' || !/^[a-zA-Z][\w.-]{0,95}$/.test(id) || spec.mode!=='html') return;
  let template=featureTemplates.get(spec);
  if (!template) {
    template=element('template');
    template.innerHTML=spec.html;
    featureTemplates.set(spec,template);
  }
  const matches=template.content.querySelectorAll('[id="'+id+'"]');
  if (matches.length) {
    if (matches.length===1 && matches[0].matches('button,[role=button],select,input[type=range],input[type=checkbox],[draggable=true]')) return {control:matches[0]};
    return;
  }
  // Dynamic controls may only offer a repair for a literal ID in the original
  // script or template. Runtime labels, values and computed IDs stay local.
  for (const block of template.content.querySelectorAll('script,template')) {
    const code=block.tagName==='SCRIPT'?block.textContent:block.innerHTML;
    const declarations=code.matchAll(/(?:\bid\s*[=:]|\.setAttribute\(\s*['"]id['"]\s*,)\s*(['"`])([a-zA-Z][\w.-]{0,95})\1/g);
    for (const match of declarations) if (match[2]===id) return {dynamic:true};
  }
}
function recentControl(app) {
  const last=app?.lastControl;
  if (last && app.version===last.version && Date.now()-last.at<120000) return last.id;
}
function localHandler(app,next,id) {
  if (next.version!==app.version+1) return;
  const before=featureSource(app.spec,id)?.control,after=featureSource(next.spec,id)?.control;
  const attr=before?.matches('select,input')?'onchange':'onclick';
  const handler=after?.getAttribute(attr);
  if (!handler || !before?.hasAttribute('data-ulemi-feature') || after.hasAttribute('data-ulemi-feature')) return;
  const template=before.getRootNode().cloneNode(true);
  const patched=template.getElementById(id);
  patched.removeAttribute('data-ulemi-feature');
  patched.setAttribute(attr,handler);
  if (!template.isEqualNode(after.getRootNode())) return;
  if (JSON.stringify({...app.spec,html:null})!==JSON.stringify({...next.spec,html:null})) return;
  return handler;
}

// The sandbox runtime transfers a private port before any app script runs.
// Only the visible revision can receive a result. App HTML never sees credentials.
function connectTools(app,port) {
  if (app.tools) return port.close();
  app.tools=port;
  const foreground=()=>app===current && app.view.isConnected && !app.view.hidden && !document.hidden && app.tools===port;
  port.onmessage=async ({data})=>{
    const {id,action,name,args,file,prompt,controlId}=data;
    const fail=error=>port.postMessage({id,error});
    if (!foreground()) return fail(t('canceled'));
    try {
      if (action==='focused') {
        // Only a stable ID in the saved source can be used to repair this app.
        app.lastControl=featureSource(app.spec,controlId) ? {id:controlId,at:Date.now(),version:app.version} : null;
        return;
      }
      if (action==='feature' || action==='unresolved') {
        const source=featureSource(app.spec,controlId);
        const deferred=source?.control?.hasAttribute('data-ulemi-feature');
        if (!source || (!source.dynamic && deferred!==(action==='feature'))) return fail(t('canceled'));
        const version=app.version;
        const build=async()=>{
          if (!foreground() || app.version!==version) return;
          if (appBusy(app)) throw new Error(t('working'));
          return generate({interaction:controlId,prompt:tr('补全当前应用的控件 ','Implement the current app control ')+controlId},app);
        };
        if (!deferred) {
          notice(tr('操作没有可见结果','No visible result'),true);
          $('#notice').append(button(tr('补全功能','Add feature'),'quiet',safe(build)));
          if (action==='feature') port.postMessage({id,result:null});
          return;
        }
        const result=await build();
        if (foreground()) port.postMessage({id,result});
        return;
      }
      if (action==='phone') {
        if ($('#drawer').open || !navigator.userActivation?.isActive) return fail(t('canceled'));
        await openPhoneAction(name,args);
        if (foreground()) port.postMessage({id,result:{status:'opened'}});
        return;
      }
      if (action==='scheduleStatus') {
        const result=await postStatus(app,name);
        if (foreground()) port.postMessage({id,result});
        return;
      }
      if (action==='schedule') {
        if (app.confirmingPost) return fail(t('working'));
        app.confirmingPost=true;
        try {
          const result=await schedulePost(app,name,foreground);
          if (foreground()) port.postMessage({id,result});
        } finally { app.confirmingPost=false; }
        return;
      }
      if (action==='request') {
        if (!prompt?.trim() || goal.value.trim()) return fail(bilingual('请先处理输入框里的草稿。','Finish the draft in the composer first.'));
        revision=false;
        goal.value=prompt.slice(0,12000);
        controls();
        goal.oninput();
        goal.focus();
      } else if (action==='openFile') {
        if (typeof file!=='string' || !/^[\w-]{1,256}$/.test(file)) return fail(t('requestFailed'));
        await openDriveFile(app,file);
      } else if (action==='tool') {
        const row=await api('/api/apps/'+app.id+'/tools','POST',{version:app.version,name,args});
        if (!foreground()) return fail(t('canceled'));
        if (row.connection) {
          renderConnectionCard(scopedCard(t('connections')),row);
          return fail(t('connectionOff'));
        }
        return port.postMessage({id,result:row.result});
      } else return fail(t('requestFailed'));
      port.postMessage({id,result:true});
    } catch(error) {
      if (action==='feature' && foreground()) notice(error.status===409 ? t('changed') : tr('暂时无法补全，点原控件可重试。','Could not finish this feature. Tap the control to retry.'),true);
      fail(error.status===409?t('changed'):error.message===t('canceled')?t('canceled'):t('requestFailed'));
    }
  };
}
window.addEventListener('message',async event => {
  const message=event.data;
  if (event.origin!=='null'||message?.bridge!=='ulemi') return;
  const app=[...views.values()].find(a=>a.view.querySelector('iframe')?.contentWindow===event.source);
  if (!app) return;
  if (message.action==='tools' && event.ports[0]) return connectTools(app,event.ports[0]);
  if (['capture','exportVideo'].includes(message.action)) {
    if (current===app && !document.hidden && !android) await handleMedia(event,app);
    return;
  }
  if (message.action==='experiment' && app===current && !document.hidden) {
    try {
      const result=await runExperiment(message.input);
      event.source.postMessage({bridge:'ulemi',id:message.id,result},'*');
    } catch(e){event.source.postMessage({bridge:'ulemi',id:message.id,error:e.message},'*');}
    return;
  }
  if (message.action==='context') {
    try {
      const text=JSON.stringify(message.context);
      if (text.length<=12000 && message.context && typeof message.context==='object') app.context=JSON.parse(text);
    } catch { /* Ignore non-JSON frame data. */ }
    return;
  }
  if (message.action === 'set' || message.action === 'remove') {
    if (typeof message.key !== 'string' || message.key.length > 512) return;
    if (message.action === 'set' && (typeof message.value !== 'string' || message.value.length > 800000)) return;
    await save(app.id,message.key,message.action === 'set' ? message.value : undefined,true);
  } else if (['ai','run'].includes(message.action) && typeof message.id==='string') {
    try {
      if (app!==current || document.hidden) throw new Error(t('canceled'));
      const result = message.action==='run' ? await runAction(message.name,message.context,true)
        : await confirmAction(String(message.prompt),message.context);
      event.source.postMessage({bridge:'ulemi',id:message.id,result},'*');
    } catch (error) {
      event.source.postMessage({bridge:'ulemi',id:message.id,error:error.message},'*');
    }
  }
});
function safe(action) {
  return async (...args) => {
    try { await action(...args); } catch (error) { notice(error.message); }
  };
}
async function activityDrawer() {
  const id = current?.id;
  const body = drawer('activity');
  if (!id) {
    const [events,answers] = await Promise.all([api('/api/activity'),api('/api/desk')]);
    const rows = events.concat(answers).sort((a,b) => b.at-a.at);
    if (drawerMode !== 'activity') return;
    if (!rows.length) body.append(element('p','',t('noActivity')));
    for (const event of rows) {
      const row = element('article','receipt');
      if (event.intent === 'answered') {
        row.append(element('p','desk-question',event.prompt),element('p','mono',new Date(event.at).toLocaleString(locale)));
        showAnswer(row,event);
        row.append(button(t('followup'),'quiet desk-resume',() => {
          $('#drawer').close();
          turns.replaceChildren();
          const turn = addTurn(event.id,event.prompt);
          turn.lastChild.remove();
          turn.dataset.answered = '';
          showAnswer(turn,event);
          goal.focus();
        }));
        body.append(row);
        continue;
      }
      row.append(button(event.title,'quiet',() => { $('#drawer').close(); location.hash = 'app/' + event.app_id; }),
        element('p','mono',new Date(event.at).toLocaleString(locale)));
      if (event.prompt) row.append(element('strong','',event.prompt));
      showResult(row,event);
      body.append(row);
    }
    return;
  }
  const [activity,notes] = await Promise.all(['activity','notes'].map(key => api('/api/apps/' + id + '/' + key)));
  if (drawerMode !== 'activity' || !$('#drawer').open) return;
  if (Object.keys(notes).length) body.append(element('h3','',t('notes')));
  for (const note of Object.values(notes)) {
    const row = element('article','receipt');
    row.append(element('strong','',note?.title || t('notes')),element('p','',note?.text ?? JSON.stringify(note)));
    body.append(row);
  }
  body.append(element('h3','',t('activity')));
  if (!activity.length) body.append(element('p','',t('noActivity')));
  for (const receipt of activity.reverse()) {
    const row = element('article','receipt');
    row.append(element('strong','',receipt.prompt || 'v' + (receipt.version ?? '—')));
    showResult(row,receipt);
    body.append(row);
  }
}
function actionGroup(...nodes) {
  const row=element('div','actions');
  row.append(...nodes);
  return row;
}
async function versionsDrawer() {
  const app=current, body=drawer('versions'), base='/api/apps/'+app.id;
  const {versions}=await api(base+'/versions');
  if (drawerMode!=='versions' || app!==current) return;
  body.append(element('p','',t('preserved')));
  for (const v of versions) {
    const row=element('article','receipt');
    row.append(element('strong','',v.title+'  v'+v.version+(v.version===app.version ? '  '+t('current') : '')),
      element('span','mono',[v.updated && new Date(v.updated).toLocaleString(locale),v.validation?.repaired && t('repaired')].filter(Boolean).join('  ')));
    const actions=actionGroup(button(t('preview'),'quiet',safe(async()=>{
      if (row.querySelector('.version-preview')) return row.querySelector('.version-preview').remove();
      const old=await api(base+'/versions/'+v.version);
      const preview=element('section','version-preview');
      if (old.spec.mode==='html') preview.append(frameFor(old,true));
      else {
        const tree=renderNode(old.spec.root,app.id,0);
        tree.inert=true;
        preview.append(tree);
      }
      row.append(preview);
    })));
    if (v.version<app.version) actions.append(button(t('rollback'),'quiet',safe(async e=>{
      if (!confirm(t('rollback')+' v'+v.version+'?\n'+t('preserved'))) return;
      e.target.disabled=true;
      try {
        await flush(app.id);
        await api(base+'/rollback','POST',{version:v.version,expected_version:app.version,request_id:requestId()});
        $('#drawer').close();
        await Promise.all([route(),refreshGallery()]);
      } finally {e.target.disabled=false;}
    })));
    row.append(actions);
    body.append(row);
  }
}
const intervals = {60000:'minute',3600000:'hour',86400000:'day',604800000:'week'};
function publicationStatus(row,timeZone) {
  const state=row.enabled ? tr('已开启每日发布','Daily publishing enabled') : t('paused');
  const last=row.last_status ? ' '+t('last')+' '+(row.last_status==='done'?tr('已完成','Completed'):t(row.last_status)) : '';
  return state+last+(row.enabled&&row.next_at?' '+t('next')+' '+new Date(row.next_at).toLocaleString(locale,{timeZone})+' '+timeZone:'');
}
async function postStatus(app,name) {
  const action=app.spec.actions?.find(a=>a.id===name);
  if (!dailyPost(action) || !app.publisher) throw new Error(t('unknown'));
  const rows=await api('/api/apps/'+app.id+'/schedules');
  const row=rows.find(s=>!s.stale && s.action===name && s.expected_version===app.version);
  return row ? publicationStatus(row,app.publisher.time_zone) : null;
}
async function schedulePost(app,name,foreground) {
  const {version}=app;
  const saved=await postStatus(app,name);
  if (saved) return saved;
  const action=app.spec.actions.find(a=>a.id===name);
  const {publisher}=app;
  const {author,url,time_zone}=publisher;
  const path='/api/apps/'+app.id+'/schedules';
  const modal=$('#drawer');
  const active=()=>foreground() && app.version===version;
  if (!active() || modal.open) throw new Error(t('canceled'));
  const day=siteDay(publisher);
  app.previewAction=name;
  const preview=app.diary?.name===name && app.diary.day===day ? app.diary.text : await ask(actionLabel(action),{},name);
  if (!preview || !active() || modal.open) throw new Error(t('canceled'));
  const body=titled(tr('确认公开发布','Confirm public publishing'));
  body.append(element('strong','',author),element('p','',url),
    element('p','',t('day')+' '+action.steps[0].at+' '+time_zone),
    element('p','desk-answer',preview));
  const approved=await new Promise(resolve=>{
    let yes=false;
    const timer=setTimeout(()=>modal.close(),90000);
    modal.addEventListener('close',()=>{clearTimeout(timer);resolve(yes);},{once:true});
    body.append(button(tr('发布今天这篇并开启每日发布','Publish today’s post and enable daily publishing'),'primary',event=>{
      if (!event.isTrusted || !modal.open) return;
      yes=true;
      modal.close();
    }));
  });
  if (!approved || !active() || day!==siteDay(publisher)) throw new Error(t('canceled'));
  let row=await api(path,'POST',{request_id:requestId(),action:name,expected_version:version,
    confirmed:true,interval_ms:86400000,first_at:Date.now(),time_zone,publication:publisher,preview});
  row=await refreshSchedule(path,row,active);
  void taskSnapshot();
  return publicationStatus(row,time_zone);
}
// Read the receipt only. A slow connection must never replay the action.
async function refreshSchedule(path,row,active) {
  for (const delay of [750,1250,2000,3000,5000]) {
    if (!active() || !row.enabled || !['queued','running'].includes(row.last_status)) break;
    await new Promise(resolve=>setTimeout(resolve,delay));
    if (!active()) break;
    const schedules=await api(path).catch(()=>null);
    if (!schedules) break;
    const next=schedules.find(s=>s.id===row.id);
    if (!next || next.stale || next.last_at!==row.last_at) throw new Error(t('changed'));
    row=next;
  }
  return row;
}
async function schedulesDrawer() {
  const app=current, body=drawer('schedules'), path='/api/apps/'+app.id+'/schedules';
  const schedules=await api(path);
  if (drawerMode!=='schedules' || app!==current) return;
  const options=(app.spec.actions||[]).filter(a=>a.steps[0].op!=='selected' && !dailyPost(a));
  for (const schedule of schedules) {
    const row=element('article','receipt');
    const url=path+'/'+schedule.id;
    const status=schedule.stale ? t('changed') : schedule.enabled ?
      t('next')+' '+new Date(schedule.next_at).toLocaleString(locale) : t('paused');
    row.append(element('strong','',(schedule.topic||schedule.prompt)+'  '+t(intervals[schedule.interval_ms]||schedule.interval_ms/60000+' min')),element('p','',status));
    if (schedule.last_at) row.append(element('p','mono',t('last')+' '+new Date(schedule.last_at).toLocaleString(locale)+' '+t(schedule.last_status)));
    const actions=actionGroup();
    paperRetry(actions,schedule);
    if (!schedule.stale) actions.append(button(t(schedule.enabled?'pause':'resume'),'quiet',safe(async()=>{
      await api(url,'PUT',{enabled:!schedule.enabled});
      await schedulesDrawer();
    })));
    actions.append(button(t('remove'),'quiet',safe(async()=>{
      if (!confirm(t('removeSchedule'))) return;
      await api(url,'DELETE');
      await schedulesDrawer();
    })));
    row.append(actions);
    body.append(row);
  }
  if (!options.length) {
    if (!schedules.length) body.append(element('p','',app.spec.actions?.some(dailyPost)
      ? tr('在应用内预览并确认公开发布。','Preview and approve public publishing in the app.') : t('noActions')));
    return;
  }
  const form=element('form','schedule-form');
  const name=element('select'), interval=element('select'), start=element('input');
  const controls=[[name,'action'],[interval,'frequency'],[start,'first']];
  for (const [input,key] of controls) {
    const label=element('label','field',t(key));
    input.required=true;
    label.append(input);
    form.append(label);
  }
  options.forEach(a=>name.add(new Option(a.label,a.id)));
  for (const [ms,key] of Object.entries(intervals)) interval.add(new Option(t(key),ms));
  interval.value='86400000';
  start.type='datetime-local';
  const date=new Date(Date.now()+3600000);
  start.value=new Date(+date-date.getTimezoneOffset()*60000).toISOString().slice(0,16);
  const info=element('p','mono'), submit=element('button','primary',t('schedule'));
  const topic=element('input');
  topic.maxLength=120;
  topic.value=records.get(app.id)?.get('node.topic')||'';
  topic.placeholder=bilingual('固定追踪的论文主题','Fixed paper topic');
  topic.setAttribute('aria-label',topic.placeholder);
  name.onchange=()=>{
    const a=options[name.selectedIndex];
    topic.hidden=a.steps[0].op!=='search_papers';
    topic.required=!topic.hidden;
    info.textContent=describe(a);
  };
  name.onchange();
  form.append(topic,info,submit);
  form.onsubmit=safe(async e=>{
    e.preventDefault();
    const first_at=Date.parse(start.value);
    if (first_at<Date.now()) return alert(t('future'));
    if (!topic.hidden && !topic.value.trim()) return topic.focus();
    submit.disabled=true;
    try {
      await api(path,'POST',{action:name.value,expected_version:app.version,confirmed:true,first_at,interval_ms:Number(interval.value),request_id:requestId(),time_zone:timeZone(),topic:topic.hidden?undefined:topic.value.trim()});
      void taskSnapshot();
      await schedulesDrawer();
    } finally {submit.disabled=false;}
  });
  body.append(form);
}
async function manage(install=false) {
  const app = current;
  const body = drawer('manage');
  const pin = pinRow(app);
  body.append(pin);
  if (install===true) showPinHelp(app);
  // A direct launch can finish before the initial gallery request.
  if (galleryLoad) await galleryLoad;
  if (current!==app || !pin.isConnected || !$('#drawer').open) return;
  const item = apps.find(a => a.id === app.id) ||
    (await api('/api/apps?archived=' + !archived)).apps.find(a => a.id === app.id);
  if (!item || current!==app || !pin.isConnected || !$('#drawer').open) return;
  galleryActions(body,item,true);
  body.append(
    actionGroup(button(t('versions'),'quiet',safe(versionsDrawer)),button(t('schedules'),'quiet',safe(schedulesDrawer))));
  if (hasConflicts(app.id)) body.append(button(t('conflicts'),'quiet',conflictsDrawer));
  const detail=element('details','receipt');
  detail.append(element('summary','',t('permissions')));
  detail.ontoggle=()=>{
    if (detail.open && !detail.querySelector('.connection-card')) renderConnectionCard(detail,{connection:'all'});
  };
  body.append(detail);
  if (app.spec.actions?.length) body.append(element('h3','',t('action')));
  for (const action of app.spec.actions||[]) {
    const row=element('article','receipt');
    row.append(button(actionLabel(action),'quiet',safe(async()=>{
      $('#drawer').close();
      await runAction(action.id);
    })),element('p','mono',describe(action)));
    if(actionAllowed(app,action))row.append(actionButton(tr('撤销始终允许','Revoke always allow'),()=>{allowAction(app,action,false);return manage();}));
    body.append(row);
  }
}
wireMic($('#dictate'),goal);
$('#drawer').addEventListener('close',()=>{
  if(dictation?.mic.closest('dialog'))cancelDictation();
  offerUpdate(current);
});
// The outbox belongs to an open app, not a specific revision. Resolve the
// target and version only when each message reaches the front of the queue.
const chatPending = app => app.chat?.querySelector('.desk-pending,.tool-confirm,.desk-error:not(.finished)');
const appBusy = app => generating.has(app.id) || app.outbox.busy || chatPending(app);
async function sendNext() {
  const app=current;
  if (!app?.outbox.items.length || location.hash!=='#app/'+app.id || appBusy(app)) return;
  const box=app.outbox;
  const item=box.items.shift();
  box.busy=true;
  composerHint();
  try {
    if (item.revision) await generate({prompt:item.prompt},app);
    else if (item.day) {
      const turn=addTurn(requestId(),item.prompt,app);
      const result=await plannerApi.adjustDay(app,item.day,item.prompt);
      turn.lastChild.replaceWith(element('p','desk-answer',result));
      revealReply(turn);
    }
    else await personalMessage(item.prompt);
  } catch (error) {
    const owner=views.get(app.id);
    if (owner?.outbox!==box) return;
    if (owner===current && item.revision) notice('');
    const pending=addTurn(requestId(),item.prompt,owner).lastChild;
    pending.className='desk-error';
    pending.textContent=error.message;
    pending.append(button(tr('重试','Retry'),'quiet',()=>{
      owner.chat=null;
      showProgress();
      box.items.unshift(item);
      void sendNext();
    }));
  } finally {
    box.busy=false;
    void sendNext();
    offerUpdate(app);
  }
}
let edgeGhostFull = '', edgeGhostSuffix = '', edgePredictTimer = null, edgePredictAbort = null;
function clearEdgeGhost() {
  edgeGhostFull = '';
  edgeGhostSuffix = '';
  const prefixEl = $('#goal-ghost .goal-ghost-prefix');
  const suffixEl = $('#goal-ghost .goal-ghost-suffix');
  if (prefixEl) prefixEl.textContent = '';
  if (suffixEl) suffixEl.textContent = '';
}
function paintEdgeGhost() {
  const prefixEl = $('#goal-ghost .goal-ghost-prefix');
  const suffixEl = $('#goal-ghost .goal-ghost-suffix');
  if (!prefixEl || !suffixEl) return;
  const val = goal.value;
  const atEnd = document.activeElement === goal
    ? (goal.selectionStart === val.length && goal.selectionEnd === val.length)
    : true;
  if (!val || !edgeGhostSuffix || val.includes('\n') || !atEnd || goal.scrollHeight > 46) {
    prefixEl.textContent = '';
    suffixEl.textContent = '';
    return;
  }
  prefixEl.textContent = val;
  suffixEl.textContent = edgeGhostSuffix;
}
function acceptEdgeCompletion(fullText, autoSubmit = false) {
  if (!fullText) return false;
  goal.value = fullText;
  clearEdgeGhost();
  goal.oninput();
  goal.focus({preventScroll: true});
  goal.setSelectionRange(goal.value.length, goal.value.length);
  if (autoSubmit) $('#composer').requestSubmit();
  return true;
}
function renderEdgeSuggestions(res) {
  const bar = $('#edge-suggestions');
  if (!bar) return;
  const val = goal.value;
  if (res.prefix !== val) return;
  edgeGhostSuffix = res.completion || '';
  edgeGhostFull = res.completion ? (res.full || (val + res.completion)) : '';
  paintEdgeGhost();

  bar.replaceChildren();
  const focused = document.activeElement === goal;
  if (!focused && !val.trim()) {
    bar.hidden = true;
    return;
  }
  if (edgeGhostFull && edgeGhostSuffix && val.trim()) {
    const pill = button('', 'edge-chip is-completion', () => acceptEdgeCompletion(edgeGhostFull, false));
    pill.append(
      element('span', '', edgeGhostFull),
      element('span', 'edge-chip-kbd', 'Tab')
    );
    pill.title = bilingual('轻点或按 Tab 补全', 'Tap or press Tab to complete');
    bar.append(pill);
  }
  const list = Array.isArray(res.suggestions) ? res.suggestions : [];
  const limit = val.trim() ? 2 : 3;
  let shown = 0;
  for (const text of list) {
    if (!text || text === edgeGhostFull || text === val.trim()) continue;
    if (val.trim() && !text.toLowerCase().includes(val.trim().toLowerCase()) && edgeGhostFull) continue;
    const chip = button(text, 'edge-chip', () => acceptEdgeCompletion(text, !val.trim()));
    bar.append(chip);
    if (++shown >= limit) break;
  }
  bar.hidden = !bar.childElementCount;
}
function scheduleEdgePredict() {
  const val = goal.value;
  // 0.0ms local continuation slice if user just typed the next characters of the active prediction
  if (edgeGhostFull && val && edgeGhostFull.startsWith(val) && edgeGhostFull.length > val.length) {
    edgeGhostSuffix = edgeGhostFull.slice(val.length);
    paintEdgeGhost();
  } else {
    clearEdgeGhost();
  }
  clearTimeout(edgePredictTimer);
  edgePredictAbort?.abort();
  if (!val && document.activeElement !== goal) {
    const bar = $('#edge-suggestions');
    if (bar) { bar.replaceChildren(); bar.hidden = true; }
    return;
  }
  edgePredictTimer = setTimeout(async () => {
    const controller = new AbortController();
    edgePredictAbort = controller;
    const recentQuestion = turns.lastElementChild?.querySelector('.desk-question')?.textContent || '';
    try {
      const resp = await (mobileRequest
        ? mobileRequest('/api/edge/predict', {
            method: 'POST',
            headers: {'Content-Type': 'application/json'},
            body: JSON.stringify({
              prefix: val,
              app_title: current?.spec?.title || null,
              recent_prompt: recentQuestion || null,
              locale
            })
          })
        : fetch('/api/edge/predict', {
            method: 'POST',
            headers: {'Content-Type': 'application/json'},
            body: JSON.stringify({
              prefix: val,
              app_title: current?.spec?.title || null,
              recent_prompt: recentQuestion || null,
              locale
            }),
            signal: controller.signal
          }));
      if (!resp.ok || controller.signal.aborted) return;
      const data = await resp.json();
      if (!controller.signal.aborted) renderEdgeSuggestions(data);
    } catch { /* ignore aborted keystroke predictions */ }
  }, val ? 38 : 15);
}

let glideTimer = null;
function startPaneGlide() {
  clearTimeout(glideTimer);
  document.body.classList.add('is-gliding');
  glideTimer = setTimeout(() => {
    document.body.classList.remove('is-gliding');
  }, 260);
}
window.startPaneGlide = startPaneGlide;

function initSmoothGestures() {
  const viewport = $('#pager-viewport');
  const paneChat = $('#pane-chat');
  const paneApps = $('#pane-apps');
  const stage = $('#stage');
  const composerEl = $('#composer');
  if (!viewport || !paneChat || !paneApps || !stage) return;

  let gesture = null;
  const ignoreSwipeTarget = target => !!target?.closest(
    'input, textarea, select, [contenteditable], .edge-suggestions, .mini-tabs, table, pre, code, [draggable="true"], dialog'
  );

  // 1) 120fps 1:1 finger-tracking horizontal swipe between Chat <-> Apps
  viewport.addEventListener('touchstart', event => {
    if (current || event.touches.length !== 1 || $('#drawer').open || document.body.classList.contains('menu-open')) return;
    if (ignoreSwipeTarget(event.target)) return;
    const touch = event.touches[0];
    const nowTs = performance.now();
    gesture = {
      kind: 'pager',
      startX: touch.clientX,
      startY: touch.clientY,
      lastX: touch.clientX,
      lastTs: nowTs,
      vx: 0,
      locked: null,
      baseView: deskView === 'apps' ? 1 : 0,
      width: Math.max(280, viewport.clientWidth)
    };
  }, {passive: true});

  viewport.addEventListener('touchmove', event => {
    if (!gesture || gesture.kind !== 'pager' || event.touches.length !== 1) return;
    const touch = event.touches[0];
    const dx = touch.clientX - gesture.startX;
    const dy = touch.clientY - gesture.startY;
    if (!gesture.locked) {
      if (Math.abs(dx) < 8 && Math.abs(dy) < 8) return;
      gesture.locked = Math.abs(dx) > Math.abs(dy) * 1.15 ? 'x' : 'y';
      if (gesture.locked === 'x') {
        clearTimeout(glideTimer);
        document.body.classList.remove('is-gliding');
        document.body.classList.add('is-swiping');
      }
    }
    if (gesture.locked !== 'x') return;
    if (event.cancelable) event.preventDefault();

    const nowTs = performance.now();
    const dt = Math.max(1, nowTs - gesture.lastTs);
    const instVx = (touch.clientX - gesture.lastX) / dt;
    gesture.vx = gesture.vx * 0.35 + instVx * 0.65;
    gesture.lastX = touch.clientX;
    gesture.lastTs = nowTs;

    // Normalized progress p in [0, 1] with rubber-band resistance past outer edges
    let p = gesture.baseView - dx / gesture.width;
    if (p < 0) p = p * 0.24;
    else if (p > 1) p = 1 + (p - 1) * 0.24;

    const chatPct = -p * 100;
    const appsPct = (1 - p) * 100;
    paneChat.style.transform = `translate3d(${chatPct}%, 0, 0)`;
    paneApps.style.transform = `translate3d(${appsPct}%, 0, 0)`;
    paneChat.style.opacity = String(Math.max(0.92, 1 - Math.max(0, p) * 0.06));
    paneApps.style.opacity = String(Math.max(0.92, 1 - Math.max(0, 1 - p) * 0.06));
    if (composerEl) {
      const clamped = Math.min(1, Math.max(0, p));
      composerEl.style.visibility = 'visible';
      composerEl.style.transform = `translate3d(0, ${clamped * 108}%, 0)`;
      composerEl.style.opacity = String(1 - clamped);
    }
  }, {passive: false});

  const finishPagerSwipe = () => {
    if (!gesture || gesture.kind !== 'pager') return;
    const g = gesture;
    gesture = null;
    if (g.locked !== 'x') return;

    const dx = g.lastX - g.startX;
    const frac = dx / g.width;
    let nextIndex = g.baseView;
    if (g.baseView === 0 && (frac < -0.22 || (frac < -0.05 && g.vx < -0.32))) nextIndex = 1;
    else if (g.baseView === 1 && (frac > 0.22 || (frac > 0.05 && g.vx > 0.32))) nextIndex = 0;

    const nextView = nextIndex === 1 ? 'apps' : 'chat';
    document.body.classList.remove('is-swiping');
    paneChat.style.transform = '';
    paneApps.style.transform = '';
    paneChat.style.opacity = '';
    paneApps.style.opacity = '';
    if (composerEl) {
      composerEl.style.transform = '';
      composerEl.style.opacity = '';
      composerEl.style.visibility = '';
    }
    startPaneGlide();
    if (nextView !== deskView) showHome(nextView);
  };
  viewport.addEventListener('touchend', finishPagerSwipe, {passive: true});
  viewport.addEventListener('touchcancel', finishPagerSwipe, {passive: true});

  // 2) Left-edge / header swipe-back from an open mini-app (#stage)
  stage.addEventListener('touchstart', event => {
    if (!current || event.touches.length !== 1 || $('#drawer').open) return;
    const touch = event.touches[0];
    const inHeader = !!event.target?.closest('.stage-head') && !event.target?.closest('button');
    if (touch.clientX > 34 && !inHeader) return;
    const nowTs = performance.now();
    gesture = {
      kind: 'stage',
      startX: touch.clientX,
      startY: touch.clientY,
      lastX: touch.clientX,
      lastTs: nowTs,
      vx: 0,
      locked: null,
      width: Math.max(280, window.innerWidth)
    };
  }, {passive: true});

  stage.addEventListener('touchmove', event => {
    if (!gesture || gesture.kind !== 'stage' || event.touches.length !== 1) return;
    const touch = event.touches[0];
    const dx = touch.clientX - gesture.startX;
    const dy = touch.clientY - gesture.startY;
    if (!gesture.locked) {
      if (Math.abs(dx) < 8 && Math.abs(dy) < 8) return;
      gesture.locked = dx > 6 && Math.abs(dx) > Math.abs(dy) * 1.2 ? 'x' : 'y';
      if (gesture.locked === 'x') {
        document.body.classList.add('is-swiping', 'is-stage-swiping');
      }
    }
    if (gesture.locked !== 'x') return;
    if (event.cancelable) event.preventDefault();

    const nowTs = performance.now();
    const dt = Math.max(1, nowTs - gesture.lastTs);
    gesture.vx = gesture.vx * 0.35 + ((touch.clientX - gesture.lastX) / dt) * 0.65;
    gesture.lastX = touch.clientX;
    gesture.lastTs = nowTs;

    const offset = Math.max(0, dx);
    const ratio = Math.min(1, offset / gesture.width);
    stage.style.transform = `translate3d(${offset}px, 0, 0)`;
    stage.style.boxShadow = '-14px 0 34px rgba(31, 36, 31, 0.10)';
    viewport.style.transform = `translate3d(${(-18 * (1 - ratio)).toFixed(1)}px, 0, 0)`;
  }, {passive: false});

  const finishStageSwipe = () => {
    if (!gesture || gesture.kind !== 'stage') return;
    const g = gesture;
    gesture = null;
    if (g.locked !== 'x') return;

    const dx = Math.max(0, g.lastX - g.startX);
    const dismiss = dx > g.width * 0.26 || (dx > 28 && g.vx > 0.34);
    document.body.classList.remove('is-swiping');
    stage.style.transition = 'transform 0.2s cubic-bezier(0.22, 1, 0.36, 1)';
    viewport.style.transition = 'transform 0.2s cubic-bezier(0.22, 1, 0.36, 1)';
    if (dismiss) {
      stage.style.transform = `translate3d(${g.width}px, 0, 0)`;
      viewport.style.transform = 'translate3d(0, 0, 0)';
      setTimeout(() => {
        stage.style.transition = '';
        stage.style.transform = '';
        stage.style.boxShadow = '';
        viewport.style.transition = '';
        viewport.style.transform = '';
        document.body.classList.remove('is-stage-swiping');
        backFromApp();
      }, 185);
    } else {
      stage.style.transform = 'translate3d(0, 0, 0)';
      viewport.style.transform = 'translate3d(0, 0, 0)';
      setTimeout(() => {
        stage.style.transition = '';
        stage.style.transform = '';
        stage.style.boxShadow = '';
        viewport.style.transition = '';
        viewport.style.transform = '';
        document.body.classList.remove('is-stage-swiping');
      }, 190);
    }
  };
  stage.addEventListener('touchend', finishStageSwipe, {passive: true});
  stage.addEventListener('touchcancel', finishStageSwipe, {passive: true});
}

async function dispatchAudioTurn(clip, rawPrompt = '') {
  if (!clip?.audio_b64) return;
  if (current) showHome('chat');
  clearEdgeGhost();
  const bar = $('#edge-suggestions');
  if (bar) { bar.replaceChildren(); bar.hidden = true; }
  const promptText = rawPrompt.trim();
  await askDesk(promptText, undefined, undefined, undefined, clip);
}
window.sendDirectAudioTurn = async clip => {
  const promptText = goal.value.trim();
  goal.value = '';
  goal.oninput();
  await dispatchAudioTurn(clip, promptText);
};

$('#audio-file')?.addEventListener('change', safe(async event => {
  const file = event.target.files?.[0];
  event.target.value = '';
  if (!file) return;
  await window.decodeUploadedAudioFile?.(file);
  goal.focus({preventScroll: true});
}));

$('#composer').addEventListener('dragover', event => {
  if ([...(event.dataTransfer?.items || [])].some(i => i.kind === 'file' && i.type.startsWith('audio/'))) {
    event.preventDefault();
  }
});
$('#composer').addEventListener('drop', safe(async event => {
  const file = [...(event.dataTransfer?.files || [])].find(f => f.type.startsWith('audio/') || /\.(wav|mp3|m4a|aac|ogg|flac|webm)$/i.test(f.name));
  if (!file) return;
  event.preventDefault();
  await window.decodeUploadedAudioFile?.(file);
}));

$('#composer').addEventListener('submit',safe(async event => {
  event.preventDefault();
  if (dictation?.isDirectAudio) {
    dictation.stop();
    return;
  }
  const attachedAudio = window.takePendingAudio?.();
  const prompt = goal.value.trim();
  if (dictation || (!prompt && !attachedAudio)) return;
  clearEdgeGhost();
  const bar = $('#edge-suggestions');
  if (bar) { bar.replaceChildren(); bar.hidden = true; }
  if (attachedAudio) {
    goal.value = '';
    goal.oninput();
    await dispatchAudioTurn(attachedAudio, prompt);
    return;
  }
  if (current) {
    const day=revision ? undefined : plannerApi.chatDay(current,prompt);
    current.outbox.items.push({prompt,revision,day});
    goal.value='';
    goal.oninput();
    composerHint();
    return sendNext();
  }
  const request = personalMessage(prompt);
  goal.value='';
  goal.oninput();
  try { await request; } catch(e) {
    if (!current && !goal.value) {goal.value=prompt; goal.oninput();}
    if (!current) throw e;
  }
}));
goal.oninput = () => {
  showTaskBrief();
  const directRec = !!dictation?.isDirectAudio;
  $('#create').disabled = (!!dictation && !directRec) || (!directRec && !goal.value.trim() && !window.hasPendingAudio?.());
  goal.style.height = 'auto';
  goal.style.height = goal.scrollHeight + 'px';
  scheduleEdgePredict();
};
goal.addEventListener('focus', () => {
  paintEdgeGhost();
  scheduleEdgePredict();
});
goal.addEventListener('blur', () => {
  clearEdgeGhost();
  setTimeout(() => {
    if (document.activeElement !== goal && !document.activeElement?.closest('#edge-suggestions')) {
      const bar = $('#edge-suggestions');
      if (bar) bar.hidden = true;
    }
  }, 160);
});
goal.addEventListener('keyup', paintEdgeGhost);
goal.addEventListener('click', paintEdgeGhost);
goal.onkeydown = event => {
  if (event.key === 'Tab' && edgeGhostFull && edgeGhostSuffix && !event.shiftKey && !event.isComposing) {
    event.preventDefault();
    acceptEdgeCompletion(edgeGhostFull, false);
    return;
  }
  if (event.key === 'ArrowRight' && edgeGhostFull && edgeGhostSuffix && !event.shiftKey && !event.metaKey && !event.ctrlKey && !event.altKey && !event.isComposing &&
      goal.selectionStart === goal.value.length && goal.selectionEnd === goal.value.length) {
    event.preventDefault();
    acceptEdgeCompletion(edgeGhostFull, false);
    return;
  }
  if (event.key === 'Enter' && !event.shiftKey && !event.isComposing) {
    event.preventDefault();
    $('#composer').requestSubmit();
  }
};
$('#app-hub').onclick = safe(miniHub);
$('#examples').onclick = safe(quickActions);
$('#mode').onclick = () => { revision = !revision; controls(); goal.focus(); };
function followRegion() {
  const next = preferredLanguage();
  if (locale === next) return;
  locale = next;
  language();
  if (current?.spec.mode === 'a2ui' || current?.deskbot) renderStage();
}
window.addEventListener('languagechange',followRegion);
window.addEventListener('pageshow',event=>{ if (event.persisted) void refreshAssistant(); followRegion(); });
window.addEventListener('storage',event=>{if (event.key === 'ulemi.language') followRegion();});
document.addEventListener('visibilitychange',()=>{if (!document.hidden) { followRegion(); void refreshAssistant(); }});
$('#language').onclick = () => {
  const selected = localStorage.getItem('ulemi.language') || 'auto';
  const choices = {auto:t('automatic'),zh:'中文',en:'English'};
  drawer('language').append(actionGroup(...Object.entries(choices).map(([value,label]) => {
    const active = value === selected;
    const option = button(label,active?'primary':'quiet',()=>{
      if (value === 'auto') localStorage.removeItem('ulemi.language');
      else localStorage.setItem('ulemi.language',value);
      $('#drawer').close();
      followRegion();
    });
    option.dataset.locale = value;
    option.setAttribute('aria-pressed',String(active));
    return option;
  })));
};
function expand(on) {
  document.body.classList.toggle('expanded',on);
  $('#expand').setAttribute('aria-pressed', String(on));
  $('#expand').title = t(on ? 'shrink' : 'expand');
  $('#expand').setAttribute('aria-label',$('#expand').title);
}
$('#expand').onclick = () => expand(!document.body.classList.contains('expanded'));
$('#search').oninput = () => { gallery.page=0; gallery.selected?.clear(); renderGallery(); };
$('#search').onkeydown = event => {
  if (event.key === 'Enter') board.querySelector('.tile:not(:disabled)')?.click();
  if (event.key === 'Escape') { event.target.value = ''; event.target.oninput(); event.target.blur(); }
};
$('#archive-toggle').onclick = safe(async () => {
  resetGallery();
  archived = !archived;
  $('#search').value = '';
  language();
  if (location.hash!=='#apps') location.hash='apps';
  else await refreshGallery();
});
$('#memory').onclick = safe(memoryDrawer);
$('#connections').onclick = safe(connectionsDrawer);
$('#activity').onclick = $('#history').onclick = safe(activityDrawer);
$('#manage').onclick = safe(manage);
$('#close-drawer').onclick = () => $('#drawer').close();
$('#minimize').onclick = backFromApp;
$('#close-app').onclick = safe(async()=>{
  const app=current;
  await flush(app.id);
  if (current!==app) return;
  closeView(app.id);
  backFromApp();
});
document.addEventListener('visibilitychange',()=>{
  if (!document.hidden && current) {showProgress(); void safe(syncRecords)(current);}
  else if (!document.hidden) void safe(refreshGallery)();
});
$('#notice').onclick = () => notice('');
function workspaceBack() {
  if ($('#drawer').open) $('#drawer').close();
  else if (document.body.classList.contains('menu-open')) menu(false);
  else if (document.body.classList.contains('expanded')) expand(false);
  else if (current) backFromApp();
  else if (location.hash==='#apps' && !gallery.selected && !$('#search').value && !archived) location.hash='';
  else if (deskView==='chat') return false;
  else if (gallery.selected) { gallery.selected=null; renderGallery(); }
  else if ($('#search').value) { $('#search').value = ''; $('#search').oninput(); }
  else if (archived) $('#archive-toggle').click();
  else return false;
  return true;
}
function receiveText(text) {
  if (location.hash) {
    window.addEventListener('hashchange',() => receiveText(text),{once:true});
    location.hash = '';
    return;
  }
  if ($('#drawer').open) $('#drawer').close();
  menu(false);
  goal.value = goal.value ? goal.value + '\n' + text : text;
  goal.oninput();
  goal.focus();
}
if (nativePhone) {
  $('#logout').hidden = false;
  $('#logout').onclick=safe(()=>phoneRequest('signOut'));
} else if (android) {
  $('#logout').hidden = false;
  $('#logout').onclick = () => { location.href = 'ulemi://logout'; };
} else if (!navigator.userAgent.includes('UlemiMobile/')) {
  fetch('/auth/options').then(r => r.ok && r.json()).then(info => {
    if (!info?.signed_in) return;
    $('#logout').hidden = false;
    $('#logout').onclick = safe(async () => {
      const response = await fetch('/auth/logout',{method:'POST'});
      if (!response.ok) throw new Error(t('failed'));
      if(phoneSpace)sessionStorage.removeItem('ulemi.desk.'+phoneSpace);
      localStorage.setItem('ulemi.logout',String(Date.now()));
      location.replace('/login');
    });
  }).catch(() => {});
  window.addEventListener('storage',event => {
    if (event.key === 'ulemi.logout') {
      acceptRename(++renameRequest,'');
      if(phoneSpace)sessionStorage.removeItem('ulemi.desk.'+phoneSpace);
      location.replace('/login');
    }
  });
  window.addEventListener('pageshow',event => { if (event.persisted) location.reload(); });
}
window.addEventListener('offline',() => notice(locale === 'zh' ? '网络已断开，恢复连接后可继续' : 'Offline. Reconnect to continue.'));
window.addEventListener('online',safe(async () => {
  notice('');
  void refreshAssistant();
  if (current) await syncRecords(current);
  else await refreshGallery();
}));
$('#menu').onclick = () => menu($('#menu-panel').hidden);
document.addEventListener('click',event => {
  if (!event.target.closest('.top-left') || event.target.closest('#menu-panel button')) menu(false);
});
document.addEventListener('keydown',event => {
  if ($('#drawer').open || event.isComposing) return;
  if (event.key === 'Escape' && document.body.classList.contains('menu-open')) { menu(false); $('#menu').focus(); return; }
  if (event.target.closest('input,textarea,[contenteditable]')) return;
  if (event.key === 'Escape' && !current && gallery.selected) { gallery.selected=null; renderGallery(); return; }
  if (event.key === 'Escape' && current) {
    if (document.body.classList.contains('expanded')) expand(false);
    else location.hash = '';
  }
  if (!current && apps.length && (event.key === '/' || ((event.ctrlKey || event.metaKey) && event.key === 'k'))) {
    event.preventDefault();
    if (deskView!=='apps') {location.hash='apps';window.addEventListener('hashchange',()=>$('#search').focus(),{once:true});} else $('#search').focus();
  }
});
let bearMoodTimer = null, bearPopTimer = null, sceneLoadSeq = 0;

function launchScenarioPrompt(promptText) {
  if (!promptText) return;
  if (current) showHome('chat');
  goal.value = promptText;
  clearEdgeGhost();
  goal.oninput();
  $('#composer').requestSubmit();
}

function showBearWhisper(line, actionLabel = '', actionPrompt = '', showHeaderPop = false) {
  if (!line) return;
  const bubble = $('#bear-bubble');
  const textEl = $('#bear-bubble-text');
  const actBtn = $('#bear-bubble-action');
  if (bubble && textEl) {
    textEl.textContent = line;
    if (actBtn) {
      if (actionLabel && actionPrompt) {
        actBtn.textContent = actionLabel;
        actBtn.onclick = () => launchScenarioPrompt(actionPrompt);
        actBtn.hidden = false;
      } else {
        actBtn.hidden = true;
        actBtn.onclick = null;
      }
    }
    bubble.hidden = false;
  }
  const pop = $('#brand-bear-pop');
  const welcomeHidden = $('#welcome')?.hidden !== false || !!current;
  if (pop) {
    if (welcomeHidden && (showHeaderPop || actionLabel === '')) {
      clearTimeout(bearPopTimer);
      pop.textContent = line;
      pop.hidden = false;
      bearPopTimer = setTimeout(() => {
        pop.hidden = true;
      }, 3200);
    } else if (!welcomeHidden) {
      clearTimeout(bearPopTimer);
      pop.hidden = true;
    }
  }
}

function setBearMood(mood = 'idle', durationMs = 0) {
  clearTimeout(bearMoodTimer);
  const prev = document.body.dataset.bearMood;
  if ((mood === 'celebrate' || mood === 'pet') && prev === mood) {
    document.body.dataset.bearMood = 'idle';
    void document.body.offsetWidth;
  }
  document.body.dataset.bearMood = mood;
  const stage = $('#welcome-bear-stage');
  if (stage) stage.dataset.bearMood = mood;
  if (durationMs > 0) {
    bearMoodTimer = setTimeout(() => {
      if (document.body.dataset.bearMood === mood) {
        const next = dictation?.isDirectAudio ? 'listening' : 'idle';
        document.body.dataset.bearMood = next;
        if (stage) stage.dataset.bearMood = next;
      }
    }, durationMs);
  }
}
window.setBearMood = setBearMood;

async function requestBearReaction(eventKind, contextText = '', showHeaderPop = false) {
  try {
    const res = await api('/api/edge/bear', 'POST', {
      event: eventKind,
      context: String(contextText || '').slice(0, 120) || undefined,
      hour: new Date().getHours(),
      locale
    });
    if (res?.line) {
      showBearWhisper(
        res.line,
        res.action_label || '',
        res.action_prompt || '',
        showHeaderPop
      );
    }
    return res;
  } catch {
    return null;
  }
}

function celebrateBear(eventKind = 'celebrate', contextText = '') {
  setBearMood('celebrate', 1050);
  void requestBearReaction(eventKind, contextText, true);
}
window.celebrateBear = celebrateBear;

function petBear(originSource = 'welcome') {
  setBearMood('pet', 760);
  void requestBearReaction('tap', '', originSource === 'header');
}
window.petBear = petBear;

let activeSceneLens = 'for-you';
let cachedScenesPayload = null;

function sceneDomainIcon(category) {
  const ns = 'http://www.w3.org/2000/svg';
  const svg = document.createElementNS(ns, 'svg');
  svg.setAttribute('viewBox', '0 0 24 24');
  svg.setAttribute('width', '13');
  svg.setAttribute('height', '13');
  svg.setAttribute('fill', 'none');
  svg.setAttribute('stroke', 'currentColor');
  svg.setAttribute('stroke-width', '2');
  svg.setAttribute('stroke-linecap', 'round');
  svg.setAttribute('stroke-linejoin', 'round');
  svg.setAttribute('aria-hidden', 'true');
  const paths = {
    mail: ['M4 5h16a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2z', 'm22 7-10 6L2 7'],
    business: ['m22 7-8.5 8.5-5-5L2 17', 'M16 7h6v6'],
    schedule: ['M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20z', 'M12 6v6l4 2'],
    coffee: ['M17 8h1a4 4 0 1 1 0 8h-1', 'M3 8h14v9a4 4 0 0 1-4 4H7a4 4 0 0 1-4-4Z'],
    meal: ['M4 11h16a1 1 0 0 1 1 1v.5a7.5 7.5 0 0 1-15 0V12a1 1 0 0 1 1-1z', 'M12 4v4'],
    shopping: ['M6 2 3 6v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2V6l-3-4Z', 'M3 6h18', 'M16 10a4 4 0 0 1-8 0'],
    travel: ['M17.8 19.2 16 11l3.5-3.5C21 6 21.5 4 21 3c-1-.5-3 0-4.5 1.5L13 8 4.8 6.2c-.5-.1-.9.1-1.1.5l-.3.5c-.2.5-.1 1 .3 1.3L9 12l-2 3H4l-1 1 3 2 2 3 1-1v-3l3-2 3.5 5.3c.3.4.8.5 1.3.3l.5-.2c.4-.3.6-.7.5-1.2z'],
  };
  for (const d of paths[category] || paths.coffee) {
    const p = document.createElementNS(ns, 'path');
    p.setAttribute('d', d);
    svg.append(p);
  }
  return svg;
}

function paintProactiveScenes(data) {
  const quick = $('#quick');
  if (!quick || !data) return;
  cachedScenesPayload = data;

  const careStrip = $('#care-strip');
  if (careStrip) {
    const items = Array.isArray(data.care_items) ? data.care_items.filter(Boolean) : [];
    careStrip.replaceChildren();
    if (items.length) {
      careStrip.hidden = false;
      const btn = button('', 'care-strip-btn', safe(memoryDrawer));
      btn.append(element('span', 'care-strip-label', data.care_summary || bilingual('替你放在心上', 'Kept in mind')));
      const chips = element('span', 'care-strip-chips');
      for (const item of items.slice(0, 3)) {
        chips.append(element('span', 'care-chip', item));
      }
      btn.append(chips);
      careStrip.append(btn);
    } else {
      careStrip.hidden = true;
    }
  }

  const lensBar = $('#scene-lenses');
  const lenses = Array.isArray(data.lenses) ? data.lenses : [];
  if (lensBar) {
    lensBar.replaceChildren();
    if (lenses.length > 1) {
      lensBar.hidden = false;
      for (const lens of lenses) {
        const isSel = lens.id === activeSceneLens;
        const tab = button(lens.label, 'scene-lens-pill' + (isSel ? ' is-active' : ''), () => {
          if (activeSceneLens === lens.id) return;
          activeSceneLens = lens.id;
          paintProactiveScenes(cachedScenesPayload);
        });
        tab.dataset.lensId = lens.id;
        tab.setAttribute('role', 'tab');
        tab.setAttribute('aria-selected', String(isSel));
        lensBar.append(tab);
      }
    } else {
      lensBar.hidden = true;
    }
  }

  const allPool = Array.isArray(data.all_scenes) && data.all_scenes.length ? data.all_scenes : (data.scenes || []);
  const scenes = activeSceneLens === 'for-you'
    ? (Array.isArray(data.scenes) ? data.scenes.slice(0, 4) : [])
    : allPool.filter(c => c.lens === activeSceneLens).slice(0, 4);

  quick.replaceChildren();
  for (const card of scenes) {
    const btn = button('', 'starter scene-card' + (card.personalized ? ' is-personalized' : ''), () => {
      launchScenarioPrompt(card.prompt);
    });
    btn.dataset.sceneId = card.id || '';
    btn.dataset.lens = card.lens || '';
    const meta = element('span', 'scene-meta');
    const tagWrap = element('span', 'scene-tag');
    tagWrap.append(sceneDomainIcon(card.category), element('span', '', card.scene || ''));
    meta.append(tagWrap);
    if (card.personalized) {
      meta.append(element('span', 'scene-pref-pill', bilingual('懂你偏好', 'Tailored')));
    }
    btn.append(
      meta,
      element('span', 'scene-title', card.title || ''),
      element('span', 'scene-hint', card.hint || '')
    );
    quick.append(btn);
  }
}

async function refreshProactiveScenes() {
  const quick = $('#quick');
  if (!quick) return;
  const seq = ++sceneLoadSeq;
  try {
    const data = await api('/api/edge/scenes', 'POST', {
      hour: new Date().getHours(),
      locale
    });
    if (seq !== sceneLoadSeq || !data) return;
    paintProactiveScenes(data);
    if (data.bear_line && document.body.dataset.bearMood !== 'celebrate') {
      showBearWhisper(data.bear_line, '', '', false);
    }
  } catch { /* keep welcome clean if offline */ }
}
window.refreshProactiveScenes = refreshProactiveScenes;

function initBearInteractions() {
  setBearMood('idle', 0);
  const welcomeBear = $('#welcome-bear');
  if (welcomeBear) {
    welcomeBear.addEventListener('click', () => petBear('welcome'));
  }
  const brandBear = $('#brand-bear');
  if (brandBear) {
    brandBear.addEventListener('click', event => {
      event.preventDefault();
      event.stopPropagation();
      petBear('header');
    });
    brandBear.addEventListener('keydown', event => {
      if (event.key === 'Enter' || event.key === ' ') {
        event.preventDefault();
        event.stopPropagation();
        petBear('header');
      }
    });
  }
}

window.addEventListener('hashchange',safe(()=>route()));
initStudio();
initPersonal();
initGallery();
initSmoothGestures();
initBearInteractions();
startLauncher();
followRuns();
language();
if (location.hash) safe(refreshGallery)();
safe(route)();
void refreshAssistant();
void restoreWorkspace();
