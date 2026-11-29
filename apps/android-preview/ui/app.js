
const $=selector=>document.querySelector(selector);
const main=$('main'), phone=$('#phone'), header=$('header'), dock=$('#dock'), nav=$('nav'), dialog=$('dialog');
const safe=value=>String(value).replace(/[&<>"']/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));
const tabs=[['library','题库','book'],['practice','练习','pencil'],['wrong','错题','clipboard'],['profile','我的','user']];
nav.innerHTML='<span class="nav-glass" aria-hidden="true"></span>'+tabs.map(([key,title,symbol])=>
  '<button type="button" data-act="tab:'+key+'"><span>'+icon(symbol)+'<b>'+title+'</b></span></button>').join('');
const navButtons=[...nav.querySelectorAll('button')];
let activeTab=-1, navPointer=null, ignoreClickUntil=0;

function placeNavGlass(position) {
  nav.style.setProperty('--glass-x',100*position+'%');
}
function updateNav(page) {
  const index=tabs.findIndex(([key])=>key===page);
  if(index===activeTab)return;
  if(navPointer)finishNavDrag(false);
  activeTab=index;
  nav.hidden=index<0;
  navButtons.forEach((btn,i)=>{
    if(i===index)btn.setAttribute('aria-current','page');
    else btn.removeAttribute('aria-current');
  });
  if(index>=0)placeNavGlass(index);
}
function finishNavDrag(commit,event) {
  const pointer=navPointer;
  if(!pointer)return;
  navPointer=null;
  if(!pointer.dragged){
    if(commit&&event.pointerType==='touch'&&Math.abs(event.clientX-pointer.startX)<8&&Math.abs(event.clientY-pointer.startY)<8){
      ignoreClickUntil=performance.now()+450;
      tab(tabs[pointer.index][0]);
    }
    return;
  }
  ignoreClickUntil=performance.now()+450;
  if(nav.hasPointerCapture(pointer.id))nav.releasePointerCapture(pointer.id);
  delete nav.dataset.dragging;
  const target=commit?Math.round(pointer.position):activeTab;
  placeNavGlass(target);
  if(commit&&target!==activeTab)tab(tabs[target][0]);
}
nav.addEventListener('pointerdown',event=>{
  const index=navButtons.indexOf(event.target.closest('button'));
  if(navPointer||!event.isPrimary||event.button!==0||index<0)return;
  ignoreClickUntil=0;
  navPointer={id:event.pointerId,index,startX:event.clientX,startY:event.clientY,dragged:false,position:activeTab};
});
nav.addEventListener('pointermove',event=>{
  const p=navPointer;
  if(!p||event.pointerId!==p.id)return;
  if(!p.dragged){
    if(Math.abs(event.clientX-p.startX)<8)return;
    p.dragged=true;
    nav.setPointerCapture(p.id);
    nav.dataset.dragging='';
  }
  const first=navButtons[0].getBoundingClientRect();
  const center=first.left+first.width/2;
  p.position=Math.min(tabs.length-1,Math.max(0,(event.clientX-center)/first.width));
  placeNavGlass(p.position);
});
window.addEventListener('pointerup',event=>{
  if(event.pointerId===navPointer?.id)finishNavDrag(true,event);
});
window.addEventListener('pointercancel',event=>{
  if(event.pointerId===navPointer?.id)finishNavDrag(false);
});
nav.addEventListener('lostpointercapture',event=>{
  if(event.target===nav&&event.pointerId===navPointer?.id)finishNavDrag(false);
});
nav.addEventListener('click',event=>{
  if(event.detail!==0&&performance.now()<ignoreClickUntil){
    event.preventDefault();
    event.stopPropagation();
  }
},true);
const modes=[['list','顺序练习'],['shuffle','随机练习'],['layers','章节练习'],['star','收藏练习'],['book','背题模式'],['clipboard','模拟考试']];
const accounts=new Map([['体验账号',makeAccount(true)]]);
restoreImportBanks(accounts);
const state={page:'library',stack:[],account:'体验账号',bank:null,session:null,mode:'顺序练习',query:'',wrongTab:0,types:[],bankFilter:'',job:null};
const account=()=>accounts.get(state.account);
const id=()=>state.session.ids[state.session.position];
const question=()=>state.session.questions[id()];
const answer=()=>state.session.answers.get(id());
const hasDraft=a=>Boolean(a?.selected?.length||a?.response?.trim());
const button=(label,act,style='primary',disabled=false)=>'<button type="button" class="btn '+style+'" data-act="'+act+'"'+(disabled?' disabled':'')+'><span>'+label+'</span></button>';
const iconButton=(symbol,label,act)=>'<button class="icon-btn" type="button" data-act="'+act+'" aria-label="'+label+'">'+icon(symbol)+'</button>';
const panel=(content,style='')=>'<section class="panel '+style+'">'+content+'</section>';
const row=(symbol,label,act,sub='')=>'<button class="row" type="button" data-act="'+act+'">'+icon(symbol)+'<span class="fill"><b>'+label+'</b>'+(sub?'<small>'+sub+'</small>':'')+'</span>'+icon('right')+'</button>';
const search=label=>'<label class="search">'+icon('search')+'<input type="search" aria-label="'+label+'" placeholder="'+label+'" value="'+safe(state.query)+'"></label>';
const empty=(symbol,title,desc,cta='')=>'<div class="empty">'+icon(symbol)+'<h2>'+title+'</h2><p>'+desc+'</p>'+cta+'</div>';
const bar=(n,total)=>'<div class="bar" role="progressbar" aria-label="练习进度" aria-valuemin="0" aria-valuemax="'+total+'" aria-valuenow="'+n+'"><i style="width:'+100*n/total+'%"></i></div>';
const loader=label=>'<div class="loading" role="status"><i class="spinner"></i>'+label+'</div>';
function field(label,name,value='',type='text',attrs='') {
  return '<label class="form-field"><span>'+label+'</span>'+(type==='textarea'?'<textarea name="'+name+'" rows="3">'+safe(value)+'</textarea>':
    '<input name="'+name+'" type="'+type+'" value="'+safe(value)+'" '+attrs+'>')+'</label>';
}
function choices(name,items,selected,radio=false,compact=false) {
  const controls=items.map(item=>'<label class="choice"><input type="'+(radio?'radio':'checkbox')+'" name="'+name+'" value="'+safe(item)+'" '+(selected.includes(item)?'checked':'')+'>'+safe(item)+'</label>').join('');
  return compact?'<div class="choices-inline">'+controls+'</div>':controls;
}
function go(page,replace=false) {
  if(page===state.page){if(replace){state.query='';render(true);}return;}
  $('#toast').hidden=true;
  if(!replace)state.stack.push(state.page);
  state.page=page;state.query='';render(true);
}
function back() {
  $('#toast').hidden=true;
  state.page=state.stack.pop()||(state.account?'library':'login');state.query='';render(true);
}
function tab(page) {
  state.stack=[];go(page,true);
}
function toast(message) {
  const el=$('#toast');
  clearTimeout(toast.timer);el.textContent=message;el.hidden=false;
  toast.timer=setTimeout(()=>{el.hidden=true;},2200);
}
function sheet(title,content,actions=button('关闭','close'),aside='',focusTitle=false) {
  dialog.className='sheet';
  dialog.setAttribute('aria-label',title);
  dialog.innerHTML='<div class="handle"></div><div class="between"><h2'+(focusTitle?' tabindex="-1" autofocus':'')+'>'+title+'</h2>'+aside+'</div>'+content+'<div class="sheet-actions">'+actions+'</div>';
  if(!dialog.open)dialog.showModal();
}
function banks() {
  const list=account().banks, matches=list.filter(b=>b.name.includes(state.query.trim()));
  return matches.length?matches.map(b=>row('book',safe(b.name),'bank:'+list.indexOf(b))).join(''):
    list.length?empty('search','没有找到题库','换一个关键词试试。'):empty('book','暂无题库','导入文档后即可开始练习。',button('导入文档','import'));
}
function library() {
  return search('搜索题库')+'<div class="count-strip"><b>我的题库 · '+account().banks.length+' 个</b>'+button('导入','import','light')+'</div><div class="bank-list" id="bank-list">'+banks()+'</div>';
}
function practice() {
  const last=account().last;
  const resume=last?panel('<small>继续上次练习</small><div class="between"><div><h2>'+safe(last.bank.name)+'</h2><p>第 '+(last.session.position+1)+' / '+last.session.ids.length+' 题'+(last.bank.imported?'':' · 示例')+'</p></div>'+button('继续','resume','light')+'</div>'+bar(last.session.position+1,last.session.ids.length),'resume'):
    panel('<h2>还没有练习记录</h2><p>从下方选择一个题库开始练习。</p>','resume');
  return resume+'<h2 class="section-title">选择题库</h2>'+panel(banks(),'practice-list');
}
function modeSummary() {
  const active=state.bank.sessions.get(state.mode);
  return (state.bank.imported?'':'示例 ')+state.bank.questions.length+' 题 · 已提交 '+(active?submitted(active):0)+' 题';
}
function selectPracticeMode(mode) {
  state.mode=mode;
  for(const card of main.querySelectorAll('.mode-grid button')){
    card.setAttribute('aria-pressed',String(card.dataset.act==='mode:'+mode));
  }
  main.querySelector('.mode-summary strong').textContent=modeSummary();
}
function modePage() {
  return '<h2 class="mode-kicker">选择练习方式</h2><h1 class="bank-name">'+safe(state.bank.name)+'</h1>'+
    panel('<strong>'+modeSummary()+'</strong>','mode-summary')+
    '<div class="mode-grid">'+modes.map(([symbol,mode])=>'<button data-act="mode:'+mode+'" class="mode panel" aria-pressed="'+(mode===state.mode)+'">'+icon(symbol)+'<b>'+mode+'</b></button>').join('')+'</div>'+
    button('开始练习','start','primary press wide');
}
const questionTypes=['单选题','多选题','判断题','简答题','填空题'];
const chapterFor=(q,i)=>q.chapter||'第 '+(i<3?1:2)+' 章';
function config() {
  const exam=state.mode==='模拟考试';
  const questions=state.bank.questions;
  const chapters=[...new Set(questions.map(chapterFor))];
  const types=questionTypes.filter(type=>questions.some(q=>q.type===type));
  const limit=exam?questions.filter(q=>q.key).length:questions.length;
  return '<form id="config-form" class="flow">'+panel(row('book',safe(state.bank.name),'pick-config-bank','题库'))+
    (exam?panel(field('考试时长（分钟）','duration','10','number','min="1" max="180" required'),'pad'):
    panel('<h2>章节</h2><small>选择本次练习包含的章节，可多选</small>'+choices('chapter',chapters,chapters),'pad'))+
    panel('<h2>出题顺序</h2><small>设置本次练习的出题顺序</small>'+choices('order',['顺序','随机'],[exam?'随机':'顺序'],true,true),'pad')+
    panel('<h2>题型</h2><small>选择本次练习包含的题型，可多选</small>'+choices('type',types,types,false,true),'pad')+
    panel(field('练习题量','count',String(limit||1),'number','min="1" max="'+Math.max(limit,1)+'" required'),'pad')+errorLine+'</form>';
}
function wrongItems() {
  const p=account(), near=p.threshold-1;
  return p.banks.flatMap(bank=>[...bank.wrong.entries()].map(([index,record])=>({bank,index,...record}))).filter(({bank,index,streak})=>{
    const q=bank.questions[index];
    return (!state.bankFilter||bank.name===state.bankFilter)&&(!state.types.length||state.types.includes(q.type))&&
      (!state.wrongTab||(state.wrongTab===2?streak>=near:streak<near))&&(bank.name+' '+q.stem).includes(state.query.trim());
  });
}
function wrongCards() {
  const list=wrongItems();
  return list.length?list.map(({bank,index,times,streak},i)=>'<button class="panel wrong-card" data-act="review:'+i+'"><span class="fill"><small>'+
    icon('records')+safe(bank.name)+'</small><b>'+safe(bank.questions[index].stem)+'</b><small>错误 '+times+' 次 · 连续答对 '+streak+'/'+account().threshold+
    '</small></span>'+icon('right')+'</button>').join(''):empty('clipboard','暂无错题','当前范围内没有需要复习的题目。');
}
function wrong() {
  return search('搜索错题')+'<div class="segments">'+['全部','待巩固','接近掌握'].map((t,i)=>button(t,'wrong-tab:'+i,state.wrongTab===i?'primary':'light')).join('')+'</div><div id="wrong-list">'+wrongCards()+'</div>';
}
const submitted=s=>[...s.answers.values()].filter(a=>a.submitted).length;
function historyList(exam=false) {
  const list=account().banks.flatMap((bank,b)=>[...bank.sessions.entries()].filter(([,s])=>Boolean(s.exam)===exam).map(([key,s])=>({bank,b,key,s})));
  return list.length?'<div class="flow">'+list.map(({bank,b,key,s})=>panel(row('records',safe(bank.name),'history:'+b+':'+encodeURIComponent(key),safe(s.mode)+' · 已提交 '+submitted(s)+' / '+s.ids.length))).join('')+'</div>':
    empty('records',exam?'暂无模考记录':'暂无练习记录','开始练习后可在这里查看。');
}
function profilePage() {
  const sessions=account().banks.flatMap(b=>[...b.sessions.values()]);
  const answers=sessions.flatMap(s=>[...s.answers.values()].filter(a=>a.submitted));
  const graded=answers.filter(a=>typeof a.correct==='boolean'&&!a.manual);
  const stats=[answers.length,graded.length?Math.round(100*graded.filter(a=>a.correct).length/graded.length)+'%':'—',account().banks.reduce((n,b)=>n+b.wrong.size,0)];
  return panel(row('user','个人学习空间','ref:G43','你的题库与学习记录'),'profile-card')+
    panel('<h2>示例统计</h2><div class="stats">'+stats.map((n,i)=>'<span><b>'+n+'</b><small>'+['已练题数','客观正确率','当前错题'][i]+'</small></span>').join('')+'</div>','stats-panel')+
    '<h2 class="section-title">学习记录</h2>'+panel(row('records','练习记录','history')+row('clipboard','模考记录','exam-history'))+
    '<h2 class="section-title">学习设置</h2>'+panel(row('gear','错题设置','settings'))+
    '<h2 class="section-title">数据与连接</h2>'+panel(row('cloud','服务状态','service')+row('database','备份与恢复','ref:G52'))+
    '<h2 class="section-title">应用</h2>'+panel(row('info','关于与更新','ref:G56')+row('exit','退出登录','logout'));
}
function diagram() {
  return '<div class="diagram" role="img" aria-label="文档导入流程示意图">'+['选择示例文档','读取文档内容','识别原题和原答案','生成题库','从题库开始练习'].map((label,i)=>'<div><b>'+String(i+1).padStart(2,'0')+'</b>'+label+'</div>').join('')+'</div>';
}
function aiBlock(info,q) {
  const status=info||'idle';
  return panel('<div class="between"><h2>AI 解析</h2><small>'+({idle:'未生成',loading:'生成中',error:'生成失败',ready:'已生成'})[status]+'</small></div>'+
    ({idle:button('生成解析','generate','primary wide'),loading:loader('正在生成'),error:'<p role="status">暂时无法生成，请稍后重试。</p>'+button('重试','generate','primary wide'),
    ready:'<p>'+safe(q.explanation||'解析将在此处显示。')+'</p><small>AI 解析展示示例</small>'+button('重新生成','generate','light wide')})[status],'explanation ai');
}
function questionPage() {
  const q=question(), a=answer(), s=state.session, submitted=a?.submitted, selected=a?.selected||[], memorize=s.mode==='背题模式';
  const reveal=Boolean(submitted&&(!s.exam||s.finished))||memorize, key=q.key;
  const image=q.diagram?(q.imageError&&!s.images.has(id())?panel(icon('image')+'<strong>图片加载失败</strong>'+button('重新加载','retry-image','light'),'image-error'):
    '<button class="inline-image" data-act="view-image" aria-label="查看长图">'+diagram()+'<span>点击查看原图</span></button>'):'';
  const options=q.textResponse?(memorize?'':submitted?panel('<h2>你的答案</h2><p class="option-text">'+safe(a.response)+'</p>','explanation'):
    field('输入你的答案','response',a?.response||'','textarea')):q.options.map((text,i)=>{
    const letter=slots[i], picked=selected.includes(letter);
    const color=reveal&&key?(key.includes(letter)?' correct':picked?' incorrect':''):'';
    const content='<b class="option-letter">'+letter+'</b><span class="option-text">'+safe(text||'选项缺失')+'</span>';
    if(submitted||reveal) return '<div class="option'+color+'">'+content+(color?'<span class="sr-only">'+(color===' correct'?'正确答案':'实际错选')+'</span>':'')+'</div>';
    return '<label class="option"><input name="option" type="'+(q.type==='多选题'?'checkbox':'radio')+'" value="'+letter+'" '+(picked?'checked':'')+(!text.trim()?' disabled':'')+'>'+content+'</label>';
  }).join('');
  let result='';
  if(reveal) {
    const verdict=memorize?'参考答案':a.correct?'回答正确':'回答错误';
    result=key?'<div class="result-strip" role="status"><b class="'+(memorize?'':a.correct?'text-correct':'text-incorrect')+'">'+verdict+'</b><span>正确答案 <strong>'+key.join('、')+'</strong></span></div>':
      '<div class="result-strip" role="status"><b>待补充</b><span>原文未提供可用参考答案</span></div>';
    if(q.textResponse&&q.originalAnswer?.trim()){
      result=panel('<h2>原文参考答案</h2><p class="option-text">'+safe(q.originalAnswer)+'</p>'+
        (memorize?'':a.correct==null?'<div class="sheet-actions">'+button('答错','judge-wrong','outline')+button('答对','judge-right')+'</div>':
          '<p role="status">'+(a.correct?'回答正确':'回答错误')+'</p>'),'explanation');
    }
    if(q.explanation)result+=panel('<h2>原解析</h2><p class="option-text">'+safe(q.explanation)+'</p>','explanation');
    if(key&&!memorize&&!state.bank.imported)result+=aiBlock(s.ai.get(id()),q);
  }
  return '<article class="question-card"><div class="between"><span class="tag">'+q.type+'</span>'+
    (s.exam&&!s.finished?'':button('查看原文 '+icon('right'),'source','plain'))+'</div><p class="stem">'+safe(q.stem)+'</p>'+image+
    (q.issue?'<p class="form-error">'+safe(q.issue)+'</p>':'')+'<div class="options">'+options+'</div>'+result+'</article>';
}


function render(reset=false) {
  const page=state.page, mainTab=tabs.find(([key])=>key===page);
  phone.dataset.page=page;
  phone.dataset.importStage=state.job?.stage||'';
  const ref=page.startsWith('ref:')?window.referencePages?.[page.slice(4)]:null;
  const titles={history:'练习记录','exam-history':'模考记录',config:state.mode==='模拟考试'?'模考设置':'练习设置',
    question:state.session?.mode,import:{choose:'导入文档',loading:'正在导入',done:'导入完成',error:'导入失败'}[state.job?.stage],
    edit:'编辑题目',settings:'错题设置',service:'服务状态'};
  header.innerHTML=(mainTab||(page==='login'&&!state.stack.length)?'':iconButton('back','返回','back'))+
    (page==='bank'||page==='login'||page==='register'?'':'<h1>'+safe(mainTab?.[1]??titles[page]??ref?.title??'页面预览')+'</h1>')+
    (page==='wrong'?iconButton('filter','筛选错题','filter'):page==='question'?button('答题卡','answer-card','outline'):'');
  const navPage=mainTab?.[0]||({import:'library',config:'practice'})[page]||'';
  updateNav(navPage);
  $('#progress').hidden=page!=='question';
  dock.innerHTML='';
  if(page==='question') {
    const s=state.session,n=s.position+1,total=s.ids.length;
    const favor=state.bank.favorites.has(id()), submitted=answer()?.submitted;
    const noOptions=!question().textResponse&&!question().options.some(text=>text.trim());
    $('#progress').innerHTML='<span>'+safe(state.bank.name)+(state.bank.imported?'':' · 示例')+'</span><b>'+n+' / '+total+'</b>'+bar(n,total);
    dock.innerHTML='<button class="btn light favorite" data-act="favorite" aria-pressed="'+favor+'">'+icon(favor?'star-fill':'star')+(favor?'已收藏':'收藏')+'</button>'+
      button('上一题','prev','light',n===1)+
      (s.mode==='背题模式'||submitted||s.finished||noOptions ? button(n===total?(s.exam&&!s.finished?'交卷':'完成'):'下一题',n===total?'finish':'next'):
      button('提交答案','submit-answer','primary',!hasDraft(answer())))+
      (s.exam&&!s.finished&&!(submitted&&n===total)?button('交卷','finish','outline exam-submit'):'');
  }
  if(page==='wrong')dock.innerHTML='<small>连续答对 '+account().threshold+' 次后自动移出</small>'+button('开始重练','review:0','primary wide');
  if(page==='config')dock.innerHTML='<button class="btn primary press wide" form="config-form" type="submit"><span>开始练习</span></button>';
  if(page==='import')dock.innerHTML=({
    choose:'<button class="btn primary wide" form="import-form" type="submit" '+(state.job.file?'':'disabled')+'>开始导入</button>',
    loading:button('取消导入','cancel-import','light wide'),done:button('查看题库','tab:library','primary wide'),
    error:button('重试','retry-import','primary wide')+button('更换文件','choose-import','outline wide')
  })[state.job.stage];
  if(page==='edit')dock.innerHTML='<button class="btn primary wide" form="edit-form" type="submit">保存修改</button>';
  if(page==='settings')dock.innerHTML='<button class="btn primary wide" form="settings-form" type="submit">保存</button>';
  dock.hidden=!dock.innerHTML||(page==='wrong'&&!wrongItems().length);
  const pages={library,practice,wrong,profile:profilePage,bank:modePage,question:questionPage,config,history:historyList,'exam-history':()=>historyList(true),
    import:importPage,edit:editPage,login:()=>accountPage(false),register:()=>accountPage(true),settings:settingsPage,
    service:()=>panel(state.checking?loader('正在检查'):'<h2>服务状态</h2><p>正常 · 示例</p>'+button('重试','service-retry','outline'),'centered flow')};
  main.innerHTML=pages[page]?pages[page]():ref?'<img class="reference" src="'+safe(ref.url)+'" alt="'+safe(ref.title)+'">':'';
  if(page==='edit')updateEditOptions();
  if(reset){main.scrollTop=0;main.focus({preventScroll:true});}
}
function startSession(bank,session) {
  state.bank=bank;state.session=session;account().last={bank,session};
  if(state.page==='question')render(true);else go('question');
}
function newPractice(mode,ids,opts={}) {
  const bank=state.bank, session=makeSession(bank,mode,ids);
  Object.assign(session,opts);
  bank.sessions.set(mode,session);
  startSession(bank,session);
}
function shuffled(items) {
  const result=[...items];
  for(let i=result.length-1;i>0;i--){const j=Math.floor(Math.random()*(i+1));[result[i],result[j]]=[result[j],result[i]];}
  return result;
}
function startMode() {
  const {mode,bank}=state;
  const saved=bank.sessions.get(mode);
  if(mode==='章节练习'||mode==='模拟考试'){go('config');return;}
  const ids=bank.questions.map((_,i)=>i);
  if(mode==='收藏练习'&&!bank.favorites.size){sheet('收藏练习',empty('star','暂无收藏题目','做题时可以点击收藏。'));return;}
  if(saved&&!saved.stale&&mode!=='收藏练习'){startSession(bank,saved);return;}
  newPractice(mode,mode==='随机练习'?shuffled(ids):mode==='收藏练习'?ids.filter(i=>bank.favorites.has(i)):ids);
}
function startConfig(form) {
  const data=new FormData(form), count=Number(data.get('count')), types=data.getAll('type'), chapters=data.getAll('chapter'), exam=state.mode==='模拟考试';
  const ids=state.bank.questions.flatMap((q,i)=>types.includes(q.type)&&(exam?Boolean(q.key):chapters.includes(chapterFor(q,i)))?[i]:[]);
  if(count>ids.length){showError(form,'当前范围只有 '+ids.length+' 道可用题，请调整范围或题量。');return;}
  const ordered=data.get('order')==='随机'?shuffled(ids):ids;
  newPractice(state.mode,ordered.slice(0,count),{exam,endTime:exam?Date.now()+60000*Number(data.get('duration')):null});
}
function answerCard() {
  const labels={blank:'未答',draft:'已选未提交',done:'已提交'}, s=state.session;
  const cells=s.ids.map((i,position)=>{
    const a=s.answers.get(i), status=a?.submitted?'done':hasDraft(a)?'draft':'blank';
    return '<button class="tile '+status+'" data-act="jump:'+position+'" aria-label="第 '+(position+1)+' 题，'+labels[status]+'"'+
      (s.position===position?' aria-current="true"':'')+'>'+(position+1)+'</button>';
  });
  sheet('答题卡','<div class="answer-grid">'+cells.join('')+'</div><div class="legend">'+Object.entries(labels).map(([kind,label])=>
    '<span><i class="tile '+kind+'"></i>'+label+'</span>').join('')+'</div>',button('关闭','close','primary wide'),
    '<small>已提交 '+submitted(s)+' / '+s.ids.length+'</small>',true);
}
function reportWrong(bank,index,correct) {
  const entry=bank.wrong.get(index);
  if(correct&&entry) {
    entry.streak++;
    if(entry.streak>=account().threshold)bank.wrong.delete(index);
  }
  if(!correct)bank.wrong.set(index,{times:(entry?.times||0)+1,streak:0});
}
function grade(q,selected) {
  return q.key ? selected.length===q.key.length&&q.key.every(letter=>selected.includes(letter)) : null;
}
function submitAnswer() {
  const a=answer(), s=state.session;
  if(!hasDraft(a)||a.submitted||s.finished)return;
  a.submitted=true;
  if(!s.exam) {
    a.correct=grade(question(),a.selected);
    if(a.correct!==null)reportWrong(state.bank,id(),a.correct);
  }
  render();
  if(!s.exam)main.querySelector('.result-strip')?.scrollIntoView({block:'nearest'});
}
function questionJump(position) {
  if(dialog.open)dialog.close();
  state.session.position=position;render(true);
}
function finishExam() {
  const s=state.session;
  if(s.finished)return;
  s.finished=true;
  s.ids.forEach(index=>{
    const a=s.answers.get(index)||{selected:[]};
    a.submitted=true;a.correct=grade(s.questions[index],a.selected);
    s.answers.set(index,a);
  });
  if(dialog.open)dialog.close();
  if(state.page==='question')render();
  toast('已交卷');
}
function filterSheet() {
  const bankOptions=['全部题库',...account().banks.map(b=>b.name)];
  const group=(title,html)=>'<div class="filter-group"><h3>'+title+'</h3>'+html+'</div>';
  const progress=['全部','待巩固','接近掌握'];
  sheet('筛选错题','<form id="filter-form" class="flow">'+group('题库',choices('bank',bankOptions,[state.bankFilter||bankOptions[0]],true,true))+
    group('题型',choices('type',['全部',...questionTypes],[state.types[0]||'全部'],true,true))+
    group('巩固进度',choices('status',progress,[progress[state.wrongTab]],true,true))+'</form>',
    button('重置','filter-reset','light')+'<button class="btn primary" type="submit" form="filter-form">应用筛选</button>');
}
function generate() {
  const s=state.session,index=id(),status=s.ai.get(index);
  if(status==='loading'||!question().key)return;
  s.ai.set(index,'loading');render();
  setTimeout(()=>{
    s.ai.set(index,index===1&&!status?'error':'ready');
    if(state.page==='question'&&state.session===s&&id()===index)render();
  },900);
}
function viewImage() {
  dialog.className='image-viewer';dialog.setAttribute('aria-label','长图预览');
  dialog.innerHTML='<div class="viewer-head">'+iconButton('back','关闭长图','close')+'<div><h2>原题配图</h2><small id="view-mode">示例 · 适应宽度</small></div></div>'+
    '<div class="image-scroll">'+diagram()+'</div><div class="viewer-tools">'+button('适应宽度','image-fit','primary')+
    button('原始大小','image-original','light')+'<div class="zoom">'+button('−','image-minus','plain')+'<output id="zoom-value">100%</output>'+button('+','image-plus','plain')+'</div></div>';
  dialog.showModal();
  updateZoom(100,true);
}
function updateZoom(percent,fit=false) {
  const scroll=$('.image-scroll'), content=scroll.querySelector('.diagram');
  content.style.width=(fit?scroll.clientWidth:380)+'px';content.style.maxWidth='none';
  content.style.zoom=fit?'1':String(percent/100);
  $('#zoom-value').textContent=percent+'%';dialog.dataset.zoom=String(percent);
  $('#view-mode').textContent='示例 · '+(fit?'适应宽度':percent===100?'原始大小':'缩放显示');
  $('[data-act=image-fit]').classList.toggle('primary',fit);
  $('[data-act=image-fit]').classList.toggle('light',!fit);
  $('[data-act=image-minus]').disabled=percent===50;
  $('[data-act=image-plus]').disabled=percent===200;
}
function review(index) {
  const item=wrongItems()[index];
  if(!item)return;
  state.bank=item.bank;
  const ids=[item.index,...wrongItems().filter(other=>other.bank===item.bank&&other.index!==item.index).map(other=>other.index)];
  newPractice('错题重练',ids);
}
const actions={
  back,close:()=>dialog.close(), start:startMode, resume:()=>{const last=account().last;if(last)startSession(last.bank,last.session);},
  'answer-card':answerCard,'submit-answer':submitAnswer,
  prev:()=>questionJump(Math.max(0,state.session.position-1)),next:()=>questionJump(Math.min(state.session.ids.length-1,state.session.position+1)),
  finish:()=>state.session.exam&&!state.session.finished?sheet('确认交卷','<p>交卷后可查看答案。</p>',button('继续答题','close','light')+button('确认交卷','confirm-finish')):back(),
  'confirm-finish':finishExam,
  favorite:()=>{
    const list=state.bank.favorites,index=id();
    if(list.has(index))list.delete(index);else list.add(index);
    const btn=$('.favorite'), active=list.has(index);
    btn.setAttribute('aria-pressed',String(active));btn.innerHTML=icon(active?'star-fill':'star')+(active?'已收藏':'收藏');
  },
  source:()=>{
    const q=question(), source=q.source;
    const location=source?safe(source.sheet)+' · 第 '+safe(source.row)+' 行'+(source.number?' · 原题号 '+safe(source.number):''):'原题第 '+(id()+1)+' 题 · 示例';
    sheet('查看原文','<p class="option-text">'+safe(state.bank.file||state.bank.name)+'</p><p>'+location+'</p>'+
      (source?'<p class="option-text">'+safe(q.stem)+'</p>':''),
      button('关闭','close','light')+button('编辑题目','edit'));
  },
  'judge-wrong':()=>judgeText(false),'judge-right':()=>judgeText(true),
  edit:()=>{dialog.close();go('edit');},
  'view-image':viewImage,'retry-image':()=>{state.session.images.add(id());render();},
  'image-fit':()=>updateZoom(100,true),'image-original':()=>updateZoom(100),
  'image-minus':()=>updateZoom(Math.max(50,Number(dialog.dataset.zoom)-25)),
  'image-plus':()=>updateZoom(Math.min(200,Number(dialog.dataset.zoom)+25)),
  'pick-config-bank':()=>sheet('选择题库',account().banks.map((b,i)=>row('book',safe(b.name),'config-bank:'+i)).join('')),
  generate,filter:filterSheet,
  'filter-reset':()=>{state.bankFilter='';state.types=[];state.wrongTab=0;dialog.close();render();},
  logout:()=>sheet('退出登录','<p>退出后可重新登录。</p>',button('取消','close','light')+button('退出登录','confirm-logout')),
  'confirm-logout':()=>{dialog.close();Object.assign(state,{account:null,bank:null,session:null,job:null,stack:[]});go('login',true);},
  'service-retry':()=>{state.checking=true;render();setTimeout(()=>{state.checking=false;if(state.page==='service')render();},700);},
  import:()=>{state.job={name:'',file:null,stage:'choose'};go('import');},
  'pick-local-file':()=>$('#local-import-file').click(),
  'retry-import':()=>runImport(state.job),
  'cancel-import':()=>{state.job.stage='choose';render(true);},
  'choose-import':()=>{state.job.stage='choose';render(true);$('#local-import-file').click();}
};
function judgeText(correct){
  const a=answer(), q=question();
  if(!q.textResponse||!q.originalAnswer?.trim()||!a?.submitted||a.correct!=null)return;
  a.correct=correct;a.manual=true;
  reportWrong(state.bank,id(),correct);
  render();
}
const leafPages=new Set(['login','register','history','exam-history','settings','service']);
document.addEventListener('click',event=>{
  if(event.target===dialog){dialog.close();return;}
  const btn=event.target.closest('[data-act]');
  if(!btn||btn.disabled)return;
  const act=btn.dataset.act;
  if(act==='toggle-password'){
    const input=btn.parentElement.querySelector('input'), reveal=input.type==='password';
    input.type=reveal?'text':'password';
    btn.setAttribute('aria-label',(reveal?'隐藏':'显示')+input.getAttribute('aria-label'));
    btn.setAttribute('aria-pressed',String(reveal));return;
  }
  if(act==='add-option'||act==='remove-option'){
    const list=$('#edit-options');
    if(act==='add-option'&&list.children.length<slots.length){
      list.insertAdjacentHTML('beforeend',editOption('',list.children.length));
      list.lastElementChild.querySelector('input').focus();
    }else if(act==='remove-option'&&list.children.length>2){
      const row=btn.closest('.edit-option');
      (row.nextElementSibling||row.previousElementSibling).querySelector('input').focus();
      row.remove();
    }
    updateEditOptions();return;
  }
  if(actions[act]){actions[act]();return;}
  if(leafPages.has(act)||act.startsWith('ref:')){go(act);return;}
  const [type,value,...rest]=act.split(':');
  switch(type) {
    case 'tab':
      tab(value);
      if(event.isTrusted&&event.detail===0)btn.focus({preventScroll:true});
      break;
    case 'bank': state.bank=account().banks[Number(value)];state.mode='顺序练习';go('bank');break;
    case 'config-bank': state.bank=account().banks[Number(value)];dialog.close();render(true);break;
    case 'mode': selectPracticeMode(value);break;
    case 'jump': questionJump(Number(value));break;
    case 'wrong-tab': state.wrongTab=Number(value);render();break;
    case 'review': review(Number(value));break;
    case 'history': {const bank=account().banks[Number(value)];startSession(bank,bank.sessions.get(decodeURIComponent(rest.join(':'))));break;}
  }
});
document.addEventListener('change',event=>{
  const field=event.target;
  if(field.name==='option') {
    const selected=[...main.querySelectorAll('[name=option]:checked')].map(input=>input.value);
    state.session.answers.set(id(),{selected,submitted:false});
    dock.querySelector('[data-act=submit-answer]').disabled=!selected.length;
  }
  if(field.id==='local-import-file'&&state.page==='import')chooseLocalImport(field);
});
document.addEventListener('input',event=>{
  if(event.target.name==='response'&&state.page==='question'){
    const response=event.target.value;
    state.session.answers.set(id(),{selected:[],response,submitted:false});
    dock.querySelector('[data-act=submit-answer]').disabled=!response.trim();
    return;
  }
  if(event.target.type!=='search')return;
  state.query=event.target.value;
  if(state.page==='library')$('#bank-list').innerHTML=banks();
  if(state.page==='wrong'){
    $('#wrong-list').innerHTML=wrongCards();
    dock.hidden=!wrongItems().length;
    if(!dock.hidden&&!dock.children.length)dock.innerHTML='<small>连续答对 '+account().threshold+' 次后自动移出</small>'+button('开始重练','review:0','primary wide');
  }
});
document.addEventListener('submit',event=>{
  const form=event.target;
  event.preventDefault();
  switch(form.id) {
    case 'import-form': startImport(form);break;
    case 'account-form': submitAccount(form);break;
    case 'edit-form': saveEdit(form);break;
    case 'config-form': startConfig(form);break;
    case 'settings-form': account().threshold=Number(new FormData(form).get('threshold'));back();toast('保存成功');break;
    case 'filter-form': {
      const data=new FormData(form), bank=data.get('bank'), type=data.get('type');
      state.bankFilter=bank==='全部题库'?'':bank;state.types=type==='全部'?[]:[type];
      state.wrongTab=['全部','待巩固','接近掌握'].indexOf(data.get('status'));dialog.close();render();break;
    }
  }
});
$('#status-icons').innerHTML=icon('signal')+icon('wifi')+icon('battery');
setInterval(()=>{
  const s=state.session;
  if(s?.exam&&!s.finished&&Date.now()>=s.endTime)finishExam();
},1000);
render();
