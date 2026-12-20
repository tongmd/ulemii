'use strict';

const bilingual = (zh,en) => locale === 'zh' ? zh : en;
function initStudio() {
  const labels = {
    collaborate:['协作','Collaborate'], appHub:['应用中心','Mini apps'],
    draft:['起草','Draft'], review:['独立核查','Independent review']
  };
  for (const [key,[zh,en]] of Object.entries(labels)) {
    strings.zh[key]=zh;
    strings.en[key]=en;
  }
  const team=$('#collaborate');
  team.onclick=()=>{
    const enabled=team.getAttribute('aria-pressed')!=='true';
    team.setAttribute('aria-pressed',String(enabled));
    notice(enabled ? bilingual('下一条消息由两位助手分别起草和核查，再汇总。','Two assistants draft and check your next message, then combine their answers.') : '');
    deskModes(!!current); goal.focus();
  };
}

function deskModes(opened) {
  const team=$('#collaborate');
  if (opened) team.setAttribute('aria-pressed','false');
  team.hidden=opened || team.getAttribute("aria-pressed")!=="true";
}
function consumeDeskModes() {
  const team=$('#collaborate');
  const enabled=team.getAttribute('aria-pressed')==='true';
  team.setAttribute('aria-pressed','false');
  if (enabled) notice('');
  deskModes(false);
  return {team:enabled};
}

function disclosure(label,cls='studio-card') {
  const node=element('details',cls);
  node.append(element('summary','',label));
  return node;
}

function liveChildren(node,children) {
  const snapshot=children.map(c=>c.status).join('/');
  if (node.dataset.phase===snapshot) return;
  const open=[...node.querySelectorAll('details')].map(d=>d.open);
  node.dataset.phase=snapshot;
  const running=children.some(c=>c.status==='running');
  node.replaceChildren(element('div','step-line',running ? bilingual('并行协作','Working in parallel') : bilingual('正在汇总','Combining answers')));
  appendChildren(node,children,open);
}
function appendChildren(node,children,open=[]) {
  children.forEach((child,i)=>{
    const label=t(child.role)+'  '+t(child.status);
    const detail=disclosure(label,'');
    detail.open=!!open[i];
    detail.append(element('pre','',child.answer || child.error || t('thinking')));
    node.append(detail);
  });
}
