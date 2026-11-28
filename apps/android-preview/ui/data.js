const iconPaths = {
  book:'M12 6C9 3.8 5 3.8 2.5 5v14c3-1.3 6.4-1.1 9.5 .8 3.1-1.9 6.5-2.1 9.5-.8V5C19 3.8 15 3.8 12 6Zm0 0v13.8',
  play:'M8 5v14l12-7z',
  clipboard:'M9 5H6a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7a2 2 0 0 0-2-2h-3 M9 4a1 1 0 0 1 1-1h4a1 1 0 0 1 1 1v3H9z M8.5 14l2.5 2.5 4.5-5',
  user:'M16 8a4 4 0 1 1-8 0 4 4 0 0 1 8 0ZM4 21v-2a5 5 0 0 1 5-5h6a5 5 0 0 1 5 5v2z',
  search:'M16 10a6 6 0 1 1-12 0 6 6 0 0 1 12 0Zm-1.7 4.3L20 20',
  plus:'M12 5v14M5 12h14',
  right:'m9 5 7 7-7 7',
  back:'m10 5-7 7 7 7M3 12h17',
  file:'M6 3h8l5 5v13H6z M14 3v5h5',
  filter:'M3 5h18l-7 8v5l-4 2v-7z',
  star:'m12 3 2.7 5.5 6.1 .9-4.4 4.3 1 6.1-5.4-2.9-5.4 2.9 1-6.1-4.4-4.3 6.1-.9z',
  bookmark:'M6 4h12v16l-6-4-6 4z',
  list:'M8 6h12M8 12h12M8 18h12M4 6h.1M4 12h.1M4 18h.1',
  cards:'M7 7h14v13H7z M17 7V4H3v13h4',
  edit:'M12 4H4v16h16v-8M9 15l.6-3L17 4l3 3-8 7.4z',
  cloud:'M7 19H6a4 4 0 0 1-.4-8 6 6 0 0 1 11.5-1.7A5 5 0 0 1 18 19h-1m-5 2v-7m-3 3 3-3 3 3',
  server:'M4 4h16v6H4zM4 14h16v6H4zM7 7h.1M7 17h.1',
  info:'M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0ZM12 11v5m0-8h.1',
  exit:'M11 4H4v16h7m3-12 4 4-4 4m-5-4h9',
  pencil:'m4 16-1 5 5-1L20 8l-4-4zM14 6l4 4',
  alert:'M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0ZM12 7v6m0 3h.1',
  records:'M5 3h14v18H5zM8 8h8m-8 4h8m-8 4h5'
};
const slots = [...'ABCDEFGHIJKLMNO'];
const sampleNames = Array.from({length:4}, (_, i) => '综合测试题（'+(i+1)+'）');
const examples = [
  {type:'单选题', stem:'在文件管理器中，下列哪个操作能保留原文件，并在另一个文件夹中创建一份相同的文件？', options:['剪切并粘贴','复制并粘贴','重命名','移动到回收站'], key:['B'], explanation:'复制后粘贴会保留原文件，并在目标文件夹创建副本。'},
  {type:'多选题', stem:'某同学需要整理一组课程资料，既要保留原始文档，又要让同组同学容易识别最新的修改版本。整理后的资料需要能够追溯到原文件。\n\n阅读以上条件，选择符合资料整理要求的做法。', options:['保留原文件，并在独立的副本上完成修改。','每次修改后都覆盖原来的文件，同时删除以前的记录，只保留最新内容。','在文件名中记录版本，并保留与原文对应的说明。','把所有文件统一改名为“资料”，放在不同位置。'], key:['A','C'], explanation:'保留原件、在副本上修改并记录版本，可以识别最新内容，也可以追溯到来源。'},
  {type:'单选题', stem:'观察下方文档处理示意图。完成最后一步后，应到哪里查看新生成的题库？', options:['文件选择页','题库列表','账号设置','图片查看器'], key:['B'], diagram:true, explanation:'题库生成后，可以从题库列表打开它。'},
  {type:'判断题', stem:'同一题库可以通过不同练习方式进入。', options:['正确','错误'], key:['A'], explanation:'题库中可以选择顺序、随机、章节等不同练习方式。'},
  {type:'单选题', stem:'请对照原文配图，判断流程中应先完成哪一步。', options:['生成题库','查看题库','选择文件','选择练习方式'], key:['C'], diagram:true, imageError:true, explanation:'文档导入流程始于选择文件。'},
  {type:'单选题', stem:'本题用于展示文档未提供可用参考答案时的界面。', options:['原文选项 A','原文选项 B','原文选项 C','原文选项 D'], key:null, explanation:''}
];
function makeBank(name, file='', questions=examples) {
  return {name,file,questions:structuredClone(questions),imported:questions!==examples,revisions:[],favorites:new Set(),wrong:new Map(),sessions:new Map()};
}
const importStorageKey='shuati.compact-v3.imports';
function restoreImportBanks(accounts) {
  try{
    const stored=JSON.parse(localStorage.getItem(importStorageKey)||'[]');
    for(const [name,banks] of stored){
      if(!accounts.has(name))accounts.set(name,makeAccount());
      accounts.get(name).banks.push(...banks.map(bank=>makeBank(bank.name,bank.file,bank.questions)));
    }
  }catch(error){console.warn('本地题库读取失败',error);}
}
function storeImportBank(accountName,bank){
  const stored=new Map(JSON.parse(localStorage.getItem(importStorageKey)||'[]'));
  const items=stored.get(accountName)||[];
  if(items.some(entry=>entry.name===bank.name))return false;
  items.push({name:bank.name,file:bank.file,questions:bank.questions});
  stored.set(accountName,items);
  localStorage.setItem(importStorageKey,JSON.stringify([...stored]));
  return true;
}
function makeSession(bank,mode,ids=bank.questions.map((_,id)=>id)) {
  return {mode,ids:[...ids],questions:structuredClone(bank.questions),position:0,answers:new Map(),ai:new Map(),images:new Set()};
}
function makeAccount(withSamples=false) {
  const banks=withSamples?sampleNames.map(name=>makeBank(name,name+'-疯狂刷题导入版.xlsx')):[];
  let last=null;
  if (withSamples) {
    const bank=banks[0], session=makeSession(bank,'顺序练习');
    [1,3,0,4].forEach((id,i)=>bank.wrong.set(id,{times:2,streak:i===1?2:1}));
    session.position=1;
    bank.sessions.set(session.mode,session);
    last={bank,session};
  }
  return {banks,last,threshold:3};
}
const extraPaths={
  wifi:'M2 8a16 16 0 0 1 20 0 M5 12a11 11 0 0 1 14 0 M8 16a6 6 0 0 1 8 0 M12 20h.1',
  signal:'M4 20v-3m5 3v-7m5 7V9m5 11V5', battery:'M3 6h16v12H3z M22 10v4 M6 12h10',
  close:'m6 6 12 12M18 6 6 18', check:'m5 12 4 4 10-10',
  wrong:'M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z M9 9l6 6m0-6-6 6'
};
const assetIcons=new Set(['shuffle','layers','gear','database','lock','image','eye']);
function icon(name) {
  if (assetIcons.has(name)) return '<img class="icon png" alt="" src="assets/'+name+'.png">';
  const filled=name.endsWith('-fill'), key=filled?name.slice(0,-5):name;
  return '<svg aria-hidden="true" class="icon'+(filled?' filled':'')+'" viewBox="0 0 24 24"><path d="'+(iconPaths[key]||extraPaths[key])+'"/></svg>';
}
