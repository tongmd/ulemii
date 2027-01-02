'use strict';

const launcherAndroid=navigator.userAgent.includes(' UlemiiAndroid/3');
let pinHelpFor, installEvent;
window.addEventListener('beforeinstallprompt',event=>{
  if (!location.pathname.startsWith('/mini/')) return;
  event.preventDefault();
  installEvent={event,path:location.pathname};
  const button=document.querySelector('#install-app');
  if (button && button.dataset.path===location.pathname) button.hidden=false;
});
function startLauncher() {
  const start=/^\/mini\/([\w-][\w.-]{0,95})\/$/.exec(location.pathname);
  if (start && !location.hash) {
    pinHelpFor=new URLSearchParams(location.search).has('pin')?start[1]:null;
    history.replaceState(null,'',location.pathname+'#app/'+start[1]);
  }
}
function openPinnedApp(id) {
  if (!/^[\w-][\w.-]{0,95}$/.test(id)) return;
  if (location.hash==='#app/'+id) safe(route)();
  else location.hash='app/'+id;
}
function pinResult(status) {
  const labels={
    requested:bilingual('请在系统提示中确认添加。','Confirm the shortcut on your home screen.'),
    pinned:bilingual('已添加到主屏幕。','Added to the home screen.'),
    unsupported:bilingual('当前桌面不支持添加快捷方式。','Your launcher does not support pinned shortcuts.'),
    error:bilingual('添加失败，请重试。','Unable to add the shortcut. Please retry.')
  };
  if (status==='pinned') $('#drawer').close();
  const feedback=$('#pin-feedback');
  if (feedback && $('#drawer').open) feedback.textContent=labels[status];
  else notice(labels[status]);
}
async function iconPNG(node,size) {
  const svg=node.querySelector('svg').cloneNode(true);
  svg.setAttribute('width',size);
  svg.setAttribute('height',size);
  const image=new Image();
  image.src='data:image/svg+xml;charset=UTF-8,'+encodeURIComponent(new XMLSerializer().serializeToString(svg));
  await image.decode();
  const canvas=element('canvas');
  canvas.width=canvas.height=size;
  const ctx=canvas.getContext('2d');
  // Home-screen web apps get their mask from the OS. Fill the rounded SVG's
  // transparent corners with its own background before exporting the PNG.
  if (!launcherAndroid) {
    ctx.fillStyle=svg.querySelector('rect[fill]')?.getAttribute('fill') || '#F9F7F1';
    ctx.fillRect(0,0,size,size);
  }
  ctx.drawImage(image,0,0);
  const bytes=canvas.toDataURL().split(',')[1];
  return launcherAndroid && bytes.length>56000 && size>96 ? iconPNG(node,Math.floor(size*0.75)) : bytes;
}
const miniPath=id=>'/mini/'+encodeURIComponent(id)+'/';
function pinRow(app) {
  const row=element('div','pin-row'), info=element('div');
  const {title}=app.spec || app;
  row.dataset.app=app.id;
  const active=()=>row.isConnected && $('#drawer').open && drawerMode==='manage' &&
    (app.spec ? current===app : !current && apps.some(item=>item.id===app.id && item.version===app.version));
  const icon=appIcon(app);
  const feedback=element('p','',iosPhone ?
    bilingual('在 Safari 点分享，选择“添加到主屏幕”。','In Safari, tap Share, then Add to Home Screen.') :
    bilingual('打开同一应用，数据保存在 Ulemii。','Opens this app with your Ulemii data.'));
  feedback.id='pin-feedback';
  feedback.setAttribute('role','status');
  info.append(element('strong','',title),feedback);
  const pin=button(bilingual('添加到主屏幕','Add to home screen'),'primary',async()=>{
    if (!active()) {feedback.textContent=t('changed');return;}
    if (launcherAndroid) {
      location.href='ulemii://pin?'+new URLSearchParams({id:app.id,title,icon:data}).toString().replaceAll('+','%20');
      return;
    }
    if (android) {
      feedback.textContent=bilingual('请更新 Ulemii 安卓客户端后再添加。','Update Ulemii for Android to add shortcuts.');
      return;
    }
    pin.disabled=true;
    try {
      await api('/api/apps/'+app.id+'/shortcut','PUT',data);
      await flush(app.id);
      if (!active()) return;
      if (iosPhone) return await phoneRequest('openSafari',{path:miniPath(app.id)});
      // Leave the workspace and any unsent drafts intact.
      showPinHelp(app)?.click();
    } catch (e) {feedback.textContent=e.message;}
    finally {pin.disabled=false;}
  });
  let data;
  pin.id='pin-shortcut';
  pin.disabled=true;
  iconPNG(icon,launcherAndroid?192:512).then(png=>{data=png;pin.disabled=false;},()=>{feedback.textContent=t('failed');});
  row.append(icon,info,pin);
  return row;
}
function showPinHelp(app) {
  const row=$('#drawer .pin-row');
  if ($('#drawer .pin-help') || row?.dataset.app!==app.id || drawerMode!=='manage') return;
  const {title}=app.spec || app;
  const box=element('section','pin-help');
  const path=miniPath(app.id);
  const link=new URL(path,location.origin).href;
  const help=/iPhone|iPad|iPod/.test(navigator.userAgent)||navigator.platform==='MacIntel' && navigator.maxTouchPoints>1 ?
    bilingual('在 Safari 打开下方地址，轻点分享，选择“添加到主屏幕”。','Open this address in Safari, tap Share, then Add to Home Screen.') :
    bilingual('在应用页面打开浏览器菜单，选择“添加到主屏幕”或“创建快捷方式”。','Use the browser menu on the app page to install it or create a shortcut.');
  const url=element('input');url.readOnly=true;url.value=link;url.setAttribute('aria-label',title);
  const install=button(bilingual('安装','Install'),'primary',safe(async()=>{
    if (installEvent?.path!==path || location.pathname!==path) return;
    const offer=installEvent.event;installEvent=null;install.hidden=true;
    await offer.prompt();
  }));
  install.id='install-app';install.dataset.path=path;
  install.hidden=installEvent?.path!==path || location.pathname!==path;
  const copy=button(bilingual('复制链接','Copy link'),'quiet',safe(async()=>{await copyAnswer(link);copy.textContent=t('copied');}));
  const actions=actionGroup(install,copy);
  let open;
  if (location.pathname!==path) {
    // Browsers may block the automatically opened tab after the icon upload.
    open=element('a','primary',bilingual('打开安装页','Open install page'));
    open.href=link+'?pin=1';open.target='_blank';open.rel='noopener';
    actions.prepend(open);
  }
  if (!/Android|iPhone|iPad|iPod/.test(navigator.userAgent)) {
    actions.append(button(bilingual('下载快捷方式','Download shortcut'),'quiet',()=>{
      const mac=/Mac/.test(navigator.platform);
      const file=mac?'<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict><key>URL</key><string>'+link+'</string></dict></plist>':'[InternetShortcut]\r\nURL='+link+'\r\n';
      saveFile(new Blob([file],{type:'application/octet-stream'}),title.replace(/[\\/:*?"<>|\u0000-\u001f]/g,'_')+(mac?'.webloc':'.url'));
    }));
  }
  box.append(element('p','',help),url,actions);
  row.querySelector('#pin-shortcut').hidden=true;
  row.after(box);
  return open;
}
function saveFile(blob,name) {
  const a=element('a'); a.href=URL.createObjectURL(blob);a.download=name;a.click();
  setTimeout(()=>URL.revokeObjectURL(a.href),30000);
}

async function miniHub() {
  const body=drawer('appHub');
  const items=['reading','packing','dinner','research'].map(id=>({id,zh:t(id),title:t(id),category:'work'}));
  const box=element('div','mini-hub'), grid=element('div','mini-grid');
  body.append(box);
  const search=element('input','mini-search'),tabs=element('nav','mini-tabs');
  search.type='search';search.placeholder=t('search');search.setAttribute('aria-label',t('search'));
  let category='all';
  const categories={all:bilingual('全部','All'),work:bilingual('效率','Work'),learn:bilingual('学习','Study'),play:bilingual('娱乐','Play')};
  for (const [key,label] of Object.entries(categories)) {
    const btn=button(label,'quiet',()=>{category=key;draw();});btn.dataset.category=key;tabs.append(btn);
  }
  function draw(){
    grid.replaceChildren();
    for (const btn of tabs.children) btn.setAttribute('aria-pressed',String(category===btn.dataset.category));
    const query=search.value.trim().toLowerCase();
    for (const item of items) {
      if (category!=='all' && item.category!==category || ![item.title,item.zh,item.id].join(' ').toLowerCase().includes(query)) continue;
      const label=bilingual(item.zh,item.title);
      const existing=!archived && apps.find(a=>a.template===item.id);
      const tile=button('','mini-tile',safe(async()=>{
        $('#drawer').close();
        if (existing) openPinnedApp(existing.id);
        else await generate({demo:item.id});
      }));
      tile.dataset.demo=item.id;
      tile.setAttribute('aria-label',label);
      tile.append(appIcon(existing || {template:item.id, title:label}),element('span','mini-name',label));
      if (existing) tile.append(element('small','mini-open',bilingual('已添加','Added')));
      grid.append(tile);
    }
    if (!grid.childElementCount) grid.append(element('p','studio-muted',t('none')));
  }
  box.append(search,tabs,grid);
  search.oninput=draw;
  draw();
  const entries=await api('/api/library');
  if (!box.isConnected) return;
  for (const item of entries) {
    items.push(item.category==='studio'?{...item,category:'work'}:item);
  }
  draw();
}

let activeCapture=false;
async function handleMedia(event,app) {
  const {action,id,blob}=event.data;
  if (activeCapture || $('#drawer').open) return;
  let answered=false;
  const reply=(result,error)=>{if (!answered) event.source.postMessage({bridge:'ulemii',id,result,error},'*');answered=true;};
  const video=action==='exportVideo';
  if (video && (!(blob instanceof Blob) || !/^video\/(mp4|webm)(;|$)/i.test(blob.type) || blob.size>64*1024*1024)) return;
  const body=drawer(app.spec.title);
  const dialog=$('#drawer');
  const text=element('p','',video ? bilingual('保存当前视频到此设备？','Save this video to the device?') :
    bilingual('请在系统弹窗中选择要录制的窗口。录制上限为两分钟。','Choose a window to record. Recording stops after two minutes.'));
  const start=button(video?bilingual('保存视频','Save video'):bilingual('开始录屏','Record screen'),'primary',async()=>{
    if (current!==app) return dialog.close();
    if (video) {
      saveFile(blob,'ulemii.'+(blob.type.startsWith('video/mp4')?'mp4':'webm'));
      return dialog.close();
    }
    start.disabled=true;
    let stream,timer;
    try {
      stream=await navigator.mediaDevices.getDisplayMedia({video:true,audio:false});
      if (!dialog.open || app!==current || !start.isConnected) return;
      const recorder=new MediaRecorder(stream,{videoBitsPerSecond:2000000});
      let size=0,parts=[];
      recorder.ondataavailable=e=>{
        size+=e.data.size;
        if (size>64*1024*1024) { if (recorder.state!=='inactive') recorder.stop(); }
        else parts.push(e.data);
      };
      const stop=()=>{if (recorder.state!=='inactive') recorder.stop();};
      const finished=new Promise((ok,fail)=>{recorder.onstop=ok;recorder.onerror=fail;});
      stream.getVideoTracks()[0].onended=stop;
      const done=button(bilingual('停止录制','Stop recording'),'primary',stop);
      start.replaceWith(done);
      dialog.addEventListener('close',stop,{once:true});
      recorder.start(500);
      timer=setTimeout(stop,120000);
      await finished;
      if (size>64*1024*1024 || !size || !done.isConnected) throw Error(t('failed'));
      reply(new Blob(parts,{type:recorder.mimeType}));
      dialog.close();
    } catch {text.textContent=t('failed');reply(null,t('failed'));}
    finally {clearTimeout(timer);stream?.getTracks().forEach(track=>track.stop());activeCapture=false;}
  });
  activeCapture=true;
  dialog.addEventListener('close',()=>{
    if (!video) reply(null,t('canceled'));
    activeCapture=false;
  },{once:true});
  body.append(text,start);
}

function inlineResult(data) {
  const box=disclosure(data.title,'inline-result');
  box.open=true;
  const fields=[];
  for (const [i,label] of data.labels.entries()) {
    const line=element('label',data.kind==='bars'?'measure':'');
    line.append(element('span','',label));
    const input=element(data.kind==='bars'?'progress':'input');
    if (data.kind==='bars') {
      input.max=Math.max(1,...data.values.map(Math.abs));
      input.value=Math.abs(data.values[i]);
      line.append(input,element('span','',data.values[i]));
    } else {
      input.type=data.kind==='checklist'?'checkbox':'text';
      input.maxLength=450;
      fields.push(()=>label+'  '+(input.type==='checkbox'?input.checked?'✓':'—':input.value));
      line.prepend(input);
    }
    box.append(line);
  }
  if (fields.length) box.append(button(bilingual('填入对话','Insert into chat'),'quiet',()=>{
    if ($('#drawer').open) $('#drawer').close();
    goal.value=[goal.value,data.title,...fields.map(f=>f())].filter(Boolean).join('\n');
    goal.oninput();goal.focus();
  }));
  return box;
}

async function runExperiment(input) {
  if (!Array.isArray(input?.train)||!Array.isArray(input?.test)) throw Error(t('failed'));
  const count=1+input.train.length+2*input.test.length;
  if (count>9 || !confirm(bilingual('本次将向当前模型发送指令和样例，最多调用 '+count+' 次。验证样例只用于评分。','Send the instruction and examples to the current model for up to '+count+' calls? Validation examples are used only for scoring.')+'\n\n'+pretty(input))) throw Error(t('canceled'));
  const key=requestId();
  let job=await api('/api/experiments','POST',{...input,request_id:key});
  while(job.status==='running'){
    await new Promise(resolve=>setTimeout(resolve,750));
    job=await api('/api/experiments/'+key);
  }
  if(job.status!=='done')throw Error(job.error||t('failed'));
  return job;
}

// App definitions and frames stay lazy. Sort and search the small catalog,
// then create icons only for the current page.
const gallery={page:0,size:48,offset:0,selected:null,visible:[],busy:false};
function resetGallery() { gallery.page=0; gallery.selected=null; }
function galleryLanguage() {
  const sort=$('#gallery-sort');
  sort.setAttribute('aria-label',bilingual('应用排序','Sort apps'));
  [bilingual('桌面顺序','Desktop order'),bilingual('最近更新','Last updated'),bilingual('名称排序','Name A–Z')]
    .forEach((text,i)=>sort.options[i].textContent=text);
  $('#gallery-page').setAttribute('aria-label',bilingual('页码','Page'));
  $('#gallery-pages').setAttribute('aria-label',bilingual('应用分页','App pages'));
  $('#gallery-prev').textContent=bilingual('上一页','Previous');
  $('#gallery-next').textContent=bilingual('下一页','Next');
  $('#gallery-create').textContent=bilingual('新建','New');
  $('#gallery-archive').textContent=t(archived?'gallery':'library');
  $('#gallery-archive').setAttribute('aria-pressed',String(archived));
}
function gallerySlice(query) {
  const words=query.normalize('NFKC').split(/\s+/);
  const filtered=apps.filter(app=>{
    if (!!app.archived!==archived) return false;
    if (!query) return true;
    const text=(app.title+' '+(app.template||'')).normalize('NFKC').toLowerCase();
    return words.every(word=>text.includes(word));
  });
  const sort=$('#gallery-sort').value;
  if (sort!=='desk') {
    const compare=new Intl.Collator(locale,{numeric:true,sensitivity:'base'}).compare;
    filtered.sort((a,b)=>b.pinned-a.pinned || (sort==='recent'?b.updated-a.updated:compare(a.title,b.title)));
  }
  const pages=Math.ceil(filtered.length/gallery.size);
  gallery.page=Math.max(0,Math.min(gallery.page,pages-1));
  gallery.offset=gallery.page*gallery.size;
  gallery.visible=filtered.slice(gallery.offset,gallery.offset+gallery.size);
  $('#count').textContent=filtered.length || '';
  $('#gallery-pages').hidden=pages<=1;
  const page=$('#gallery-page');
  if (page.options.length!==pages) page.replaceChildren(...Array.from({length:pages},(_,i)=>new Option((i+1)+' / '+pages,i)));
  page.value=gallery.page;
  $('#gallery-prev').disabled=gallery.page===0;
  $('#gallery-next').disabled=gallery.page>=pages-1;
  $('#gallery-batch').disabled=!apps.length || gallery.busy;
  $('#gallery-batch').setAttribute('aria-pressed',String(!!gallery.selected));
  $('#gallery-batch').textContent=gallery.selected?bilingual('完成','Done'):bilingual('多选','Select');
  $('#gallery-selection').hidden=!gallery.selected;
  selectionStatus();
  return gallery.visible;
}
function selectionStatus() {
  const selected=gallery.selected;
  if (!selected) return;
  const all=gallery.visible.every(app=>selected.has(app.id));
  $('#selected-count').textContent=bilingual('已选 ','Selected ')+selected.size;
  $('#gallery-all').textContent=all?bilingual('取消本页','Clear page'):bilingual('全选本页','Select page');
  $('#gallery-all').disabled=!gallery.visible.length || gallery.busy;
  $('#gallery-apply').textContent=archived?bilingual('恢复所选','Restore'):bilingual('归档所选','Archive');
  $('#gallery-apply').disabled=!selected.size || gallery.busy;
  for (const tile of board.querySelectorAll('.tile[data-id]')) tile.setAttribute('aria-pressed',String(selected.has(tile.dataset.id)));
}
function selectOrOpen(app) {
  if (!gallery.selected) return openPinnedApp(app.id);
  if (gallery.busy) return;
  if (!gallery.selected.delete(app.id)) gallery.selected.set(app.id,app);
  selectionStatus();
}
function galleryCell(app,tile) {
  const cell=element('div',app.pinned?'app-cell pinned':'app-cell');
  if (gallery.selected) tile.setAttribute('aria-pressed',String(gallery.selected.has(app.id)));
  const more=button('…','app-more',()=>galleryActions(drawer('manage'),app));
  more.hidden=!!gallery.selected;
  more.title=t('manage')+' '+app.title;
  more.setAttribute('aria-label',more.title);
  tile.oncontextmenu=event=>{
    if (gallery.selected) return;
    event.preventDefault();
    more.click();
  };
  cell.append(tile,more);
  return cell;
}
function galleryNew() {
  const body=drawer('create_app');
  const form=element('form','gallery-new');
  const label=element('label','field',bilingual('描述你想做的应用','Describe your app'));
  const prompt=element('textarea');
  prompt.rows=4; prompt.maxLength=10000; prompt.required=true;
  label.append(prompt);
  const submit=element('button','primary',bilingual('创建','Create'));
  submit.type='submit';
  const mic=$('#dictate').cloneNode(true);
  mic.removeAttribute('id');
  mic.disabled=false;
  wireMic(mic,prompt);
  form.append(label,actionGroup(submit,mic,button(t('appHub'),'quiet',safe(miniHub))));
  form.onsubmit=safe(async e=>{
    e.preventDefault();
    if (dictation || !prompt.value.trim()) return;
    $('#drawer').close();
    await generate({prompt:prompt.value.trim()});
  });
  body.append(form);
  prompt.focus();
}
function galleryActions(body,item,opened=false) {
  if (!opened) body.append(pinRow(item));
  const form=element('form','gallery-name'), label=element('label','field',bilingual('应用名称','App name'));
  const name=element('input');
  name.required=true; name.maxLength=240; name.value=item.title; name.dataset.app=item.id;
  const rename=element('button','quiet',bilingual('重命名','Rename'));
  rename.type='submit';rename.disabled=true;
  name.oninput=()=>{rename.disabled=!name.value.trim() || name.value.trim()===item.title;};
  label.append(name);form.append(label,rename);
  form.onsubmit=safe(async event=>{
    event.preventDefault();
    const title=name.value.trim();
    if (!title || title===item.title) return;
    if (new TextEncoder().encode(title).length>240) {
      name.setCustomValidity(bilingual('名称太长，请缩短。','Choose a shorter name.'));
      name.reportValidity();return;
    }
    await galleryUpdate('rename',[item],title);
  });
  name.addEventListener('input',()=>name.setCustomValidity(''));
  const actions=element('div','gallery-actions actions');
  if (!opened) actions.append(button(bilingual('打开','Open'),'primary',()=>{ $('#drawer').close(); openPinnedApp(item.id); }));
  for (const key of [item.pinned?'unpin':'pin',item.archived?'restore':'archive','delete']) {
    actions.append(button(t(key==='delete'?'remove':key),key==='delete'?'danger':'quiet',safe(()=>galleryUpdate(key,[item]))));
  }
  body.append(form,actions);
}
async function galleryChange({action,items,title},remote=false) {
  const affected=items.some(({id})=>current?.id===id);
  if (items.some(({id})=>$('.gallery-name input')?.dataset.app===id)) $('#drawer').close();
  const closing=['archive','restore','delete'].includes(action);
  for (const {id,version} of items) {
    if (remote) gallery.selected?.delete(id);
    const view=views.get(id);
    if (!view) continue;
    if (remote) await flush(id);
    if (closing) closeView(id);
    else if (action==='rename' && view.version===version) {
      if (remote) {
        const app=await api('/api/apps/'+id);
        if (app.version!==version+1 || view!==views.get(id)) continue;
        title=app.spec.title;
      }
      view.spec.title=title;
      view.version++;
      if (view===current) {
        document.title=$('#stage-title').textContent=title;
        $('#stage-icon').replaceChildren(appIcon(view));
      }
    }
  }
  if (closing && affected) {
    history.replaceState(null,'','/');
    await route();
    if (remote && action==='delete') notice(bilingual('此应用已移除。请从工作区重新选择。','This app was removed. Choose another in your workspace.'));
  } else await refreshGallery();
}
async function galleryUpdate(action,appsToEdit,title) {
  if (gallery.busy || !appsToEdit.length) return false;
  if (action==='delete' && !confirm(t('confirm')+'\n'+appsToEdit[0].title)) return false;
  if (appsToEdit.length>500) throw Error(bilingual('一次最多选择 500 个应用。','Select up to 500 apps at a time.'));
  const items=appsToEdit.map(({id,version,pinned,archived})=>({id,version,pinned,archived}));
  const data={action,items,title,request_id:requestId(),confirmed:action==='delete'};
  gallery.busy=true;
  selectionStatus();
  try {
    await Promise.all(items.map(item=>flush(item.id)));
    try { await api('/api/gallery','POST',data); }
    catch (error) {
      if (error.status && error.status!==503) throw error;
      await api('/api/gallery','POST',data);
    }
    gallery.selected=null;
    gallery.channel?.postMessage({action,items});
    await galleryChange(data);
    return true;
  } catch (error) {
    if (error.status===409 || error.status===404) {
      $('#drawer').close();
      gallery.selected=null;
      await refreshGallery();
      throw Error(bilingual('应用已更改，列表已刷新。请重新选择。','Apps changed. Check the refreshed list and select again.'));
    }
    throw error;
  } finally {
    gallery.busy=false;
    $('#gallery-batch').disabled=!apps.length;
    selectionStatus();
  }
}
function initGallery() {
  const page=n=>{
    gallery.page=n;
    renderGallery();
    $('.hub-bar').scrollIntoView({block:'start'});
  };
  $('#gallery-prev').onclick=()=>page(gallery.page-1);
  $('#gallery-next').onclick=()=>page(gallery.page+1);
  $('#gallery-page').onchange=e=>page(Number(e.target.value));
  $('#gallery-sort').onchange=()=>page(0);
  $('#gallery-archive').onclick=()=>$('#archive-toggle').click();
  $('#gallery-create').onclick=galleryNew;
  $('#gallery-batch').onclick=()=>{
    gallery.selected=gallery.selected?null:new Map();
    renderGallery();
  };
  $('#gallery-all').onclick=()=>{
    const all=gallery.visible.every(app=>gallery.selected.has(app.id));
    for (const app of gallery.visible) {
      if (all) gallery.selected.delete(app.id);
      else gallery.selected.set(app.id,app);
    }
    selectionStatus();
  };
  $('#gallery-apply').onclick=safe(()=>galleryUpdate(archived?'restore':'archive',[...gallery.selected.values()]));
  if (window.BroadcastChannel) {
    gallery.channel=new BroadcastChannel('ulemii-gallery');
    gallery.channel.onmessage=safe(({data})=>galleryChange(data,true));
  }
}
