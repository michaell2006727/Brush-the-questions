
const errorLine='<p class="form-error" role="alert" hidden></p>';
function showError(form,message) {
  const line=form.querySelector('.form-error');
  line.textContent=message;line.hidden=false;
}
function importPage() {
  const job=state.job;
  if(job.stage!=='choose'){
    const file=panel('<div class="file-card">'+icon('file')+'<div class="fill"><b>'+safe(job.file.name)+'</b><small>'+importSize(job.file.size)+'</small></div></div>');
    const detail={
      loading:loader('正在处理文档'),
      done:'<span class="status-glyph">'+icon('check')+'</span><h2>题库已生成</h2><p>共 '+(job.bank?.questions.length??0)+' 道题</p>'+importWarnings(job.bank),
      error:'<span class="status-glyph">'+icon('close')+'</span><h2>导入失败</h2><p role="alert">'+safe(job.error||'暂时无法导入，请重试。')+'</p>'
    }[job.stage];
    return file+'<section class="import-status flow centered">'+detail+'</section>'+
      (job.stage==='done'?panel(row('book',safe(job.name),'bank:'+account().banks.indexOf(job.bank),'查看导入的题库')):'');
  }
  const file=job.file;
  return '<form class="flow" id="import-form"><input hidden id="local-import-file" type="file" accept=".xlsx,application/vnd.openxmlformats-officedocument.spreadsheetml.sheet">'+
    panel('<div class="file-card import-picker"><span class="file-icon">'+icon('file')+'</span><div class="fill"><b>'+
      (file?safe(file.name):'从本机选择文件')+'</b>'+(file?'<small>'+importSize(file.size)+'</small>':'')+
      '<div class="import-formats"><p>当前支持 Excel（.xlsx）</p><p class="muted">PDF、Word 后续支持</p></div></div>'+
      button(file?'更换文件':'选择文件','pick-local-file','outline')+'</div>')+
    panel(field('题库名称','name',job.name,'text','required maxlength="60" placeholder="选择文件后自动填写"'),'pad')+
    '<p class="muted import-hint">缺少参考答案的题目会标为待补充。</p>'+errorLine+'</form>';
}
const importSize=size=>size>=1024*1024?(size/1024/1024).toFixed(1)+' MB':(size/1024).toFixed(1)+' KB';
function importWarnings(bank){
  const count=bank?.questions.filter(q=>q.issue||(!q.key&&!q.originalAnswer?.trim())).length;
  return count?'<p class="muted">'+count+' 道题待补充或需检查</p>':'';
}
function chooseLocalImport(input){
  const file=input.files[0];
  if(!file)return;
  const form=input.form, job=state.job;
  if(!/\.xlsx$/i.test(file.name)||!file.size||file.size>importFileLimit){
    input.value='';
    showError(form,'请选择一个非空、10 MB 以内的 .xlsx 文件。');
    return;
  }
  const name=form.elements.name.value;
  const suggested=file.name.replace(/\.xlsx$/i,'').slice(0,60);
  const base=name.trim()&&name!==job.suggested?name:suggested;
  Object.assign(job,{file,name:base,suggested});
  render();document.querySelector('[data-act=pick-local-file]').focus({preventScroll:true});
}
function editPage() {
  const i=id(), q=state.bank.questions[i], revision=state.bank.revisions.filter(r=>r.id===i).slice(-1)[0];
  if(q.textResponse)return '<form id="edit-form" class="flow">'+panel(field('题干','stem',q.stem,'textarea'),'pad')+
    panel(field('文本参考答案','text-key',q.originalAnswer,'textarea'),'pad')+panel(field('原解析','explanation',q.explanation,'textarea'),'pad')+
    panel(field('修订依据','reason',revision?.reason||'','textarea'),'pad')+errorLine+'</form>';
  return '<form id="edit-form" class="flow">'+panel(field('题干','stem',q.stem,'textarea'),'pad')+
    panel('<h2>选项</h2><div id="edit-options">'+q.options.map(editOption).join('')+'</div>'+
      (q.type==='判断题'?'':button('+ 添加选项','add-option','light wide',q.options.length===slots.length)),'flow pad')+
    panel(field('正确答案（例如 A、C）','key',q.key?.join('、')||''),'pad')+panel(field('原解析','explanation',q.explanation,'textarea'),'pad')+
    panel(field('修订依据','reason',revision?.reason||'','textarea'),'pad')+errorLine+'</form>';
}
function editOption(value,index) {
  const letter=slots[index];
  return '<div class="edit-option"><b>'+letter+'</b><input name="option" aria-label="选项 '+letter+'" value="'+safe(value)+'" required>'+
    (question().type==='判断题'?'':iconButton('close','删除选项 '+letter,'remove-option'))+'</div>';
}
function updateEditOptions() {
  const rows=[...document.querySelectorAll('.edit-option')];
  rows.forEach((row,i)=>{
    row.querySelector('b').textContent=slots[i];
    row.querySelector('input').setAttribute('aria-label','选项 '+slots[i]);
    const remove=row.querySelector('button');
    if(remove){
      remove.setAttribute('aria-label','删除选项 '+slots[i]);
      remove.disabled=rows.length<=2;
    }
  });
  const add=document.querySelector('[data-act=add-option]');
  if(add)add.disabled=rows.length>=slots.length;
}
function loginField(label,name,password=false) {
  return '<div class="login-field">'+icon(password?'lock':'user')+
    '<input name="'+name+'" type="'+(password?'password':'text')+'" aria-label="'+label+'" placeholder="'+label+'" required maxlength="40" autocomplete="off">'+
    (password?iconButton('eye','显示'+label,'toggle-password'):'')+'</div>';
}
function accountPage(register) {
  const title=register?'注册账号':'登录';
  return '<form id="account-form" class="flow account-form panel pad"><h1>'+title+'</h1>'+
    loginField('账号','username')+loginField('密码','password',true)+(register?loginField('确认密码','confirmation',true):'')+errorLine+
    '<button class="btn primary wide" type="submit">'+title+'</button><div class="account-alt">'+
    (register?'已有账号？':'没有账号？')+button(register?'返回登录':'注册账号',register?'login':'register','plain')+
    '</div><small>本地体验 · 示例密码 123456</small></form>';
}
function settingsPage() {
  return '<form id="settings-form" class="flow">'+panel('<h2>连续答对移出阈值</h2><p>达到该次数后从错题本移出。</p>'+
    field('连续答对次数','threshold',account().threshold,'number','min="1" max="10" required'),'flow pad')+'</form>';
}
function startImport(form) {
  const data=new FormData(form), name=data.get('name').trim();
  if(!state.job.file){showError(form,'请先选择文件。');return;}
  if(!name){showError(form,'请填写题库名称。');return;}
  if(account().banks.some(bank=>bank.name===name)){showError(form,'已存在同名题库，请修改名称。');return;}
  const job=state.job;
  job.name=name;
  runImport(job);
}
async function runImport(job) {
  if(job.stage==='loading'||job.stage==='done')return;
  const owner=account();
  const run=Symbol();job.run=run;job.stage='loading';render(true);
  const current=()=>job.stage==='loading'&&state.job===job&&job.run===run&&account()===owner;
  try{
    const questions=await parseImportWorkbook(job.file);
    if(!current())return;
    const bank=makeBank(job.name,job.file.name,questions);
    let saved;
    try{saved=storeImportBank(state.account,bank);}
    catch{throw importError('保存失败，请检查浏览器存储后重试。');}
    if(!saved)throw importError('已存在同名题库，请返回并修改题库名称。');
    owner.banks.push(bank);
    job.bank=bank;job.stage='done';
  }catch(error){
    if(!current())return;
    job.stage='error';job.error=error.message||'文件无法读取，请检查后重试。';
  }
  if(state.page==='import')render(true);
}
function saveEdit(form) {
  const data=new FormData(form), q=state.bank.questions[id()], stem=data.get('stem').trim(), reason=data.get('reason').trim();
  const options=data.getAll('option').map(value=>value.trim());
  const values=(data.get('key')||'').toUpperCase().trim().split(/[、,，\s]+/).filter(Boolean);
  const key=[...new Set(values)];
  if(!stem||!reason||(!q.textResponse&&(options.length<2||options.length>slots.length||options.some(item=>!item)))){
    showError(form,q.textResponse?'请填写题干和修订依据。':'请填写题干、至少两个选项和修订依据。');return;
  }
  if(key.some(letter=>!slots.slice(0,options.length).includes(letter))||(q.type!=='多选题'&&key.length>1)){
    showError(form,'请填写与题型和选项匹配的答案。');return;
  }
  state.bank.revisions.push({id:id(),original:structuredClone(q),reason,time:Date.now()});
  state.bank.questions[id()]={...q,stem,options,key:key.length?key:null,issue:'',explanation:data.get('explanation').trim(),
    ...(q.textResponse?{originalAnswer:data.get('text-key')}: {})};
  state.bank.sessions.forEach(session=>{session.stale=true;});
  back();toast('保存成功 · 新练习生效');
}
function submitAccount(form) {
  const data=new FormData(form), name=data.get('username').trim(), password=data.get('password'), register=state.page==='register';
  if(!name){showError(form,'请输入账号。');return;}
  if(password!=='123456'){showError(form,register?'请使用示例密码 123456。':'账号或密码有误。');return;}
  if(register) {
    if(data.get('confirmation')!==password){showError(form,'两次输入的密码不一致。');return;}
    if(accounts.has(name)){showError(form,'该账号已存在。');return;}
    accounts.set(name,makeAccount());go('login',true);
    $('#account-form [name=username]').value=name;toast('注册成功');return;
  }
  if(!accounts.has(name)){showError(form,'账号或密码有误。');return;}
  Object.assign(state,{account:name,bank:null,session:null,job:null,bankFilter:'',types:[],wrongTab:0});
  tab('library');toast('登录成功');
}
