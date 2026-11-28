const importFileLimit=10*1024*1024;
const sheetXmlLimit=24*1024*1024;
function importError(message) {
  return new Error(message);
}
function openWorkbook(buffer) {
  const view=new DataView(buffer), bytes=new Uint8Array(buffer);
  const decoder=new TextDecoder();
  const u32=offset=>view.getUint32(offset,true), u16=offset=>view.getUint16(offset,true);
  const malformed=()=>importError('无法读取该 Excel 文件，请确认文件完整且未加密。');
  let end=bytes.length-22;
  const lower=Math.max(0,end-65535);
  for(;end>=lower;end--){
    if(u32(end)===0x06054b50&&end+22+u16(end+20)===bytes.length)break;
  }
  if(end<lower||u16(end+4)!==0||u16(end+6)!==0)throw malformed();
  let pos=u32(end+16);
  const entries=new Map();
  for(let n=0;n<u16(end+10);n++){
    if(pos+46>end||u32(pos)!==0x02014b50)throw malformed();
    const nameEnd=pos+46+u16(pos+28);
    if(nameEnd>end)throw malformed();
    const name=decoder.decode(bytes.subarray(pos+46,nameEnd));
    entries.set(name,{flags:u16(pos+8),method:u16(pos+10),packed:u32(pos+20),size:u32(pos+24),local:u32(pos+42)});
    pos=nameEnd+u16(pos+30)+u16(pos+32);
  }
  if([...entries.keys()].some(name=>name.startsWith('xl/drawings/')||name.startsWith('xl/media/')||name==='xl/vbaProject.bin')){
    throw importError('此文件包含图片、绘图或宏，请选择纯文字 XLSX 题库。');
  }
  return async function read(name,optional=false){
    const entry=entries.get(name);
    if(!entry&&optional)return null;
    if(!entry)throw malformed();
    const {flags,method,packed,size,local}=entry;
    if(flags&1||local+30>bytes.length||u32(local)!==0x04034b50||size>sheetXmlLimit)throw malformed();
    const start=local+30+u16(local+26)+u16(local+28);
    if(start+packed>bytes.length)throw malformed();
    const payload=bytes.subarray(start,start+packed);
    if(method===0&&packed===size)return decoder.decode(payload);
    if(method!==8)throw malformed();
    const reader=new Blob([payload]).stream().pipeThrough(new DecompressionStream('deflate-raw')).getReader();
    let length=0, xml='';
    try {
      while(true){
        const part=await reader.read();
        if(part.done)break;
        length+=part.value.byteLength;
        if(length>size){await reader.cancel();throw malformed();}
        xml+=decoder.decode(part.value,{stream:true});
      }
      if(length!==size)throw malformed();
      return xml+decoder.decode();
    }finally{reader.releaseLock();}
  };
}
const elements=(root,name)=>[...root.getElementsByTagNameNS('*',name)];
function parseImportXml(text) {
  if(/<!DOCTYPE/i.test(text))throw importError('文件包含不支持的 XML 格式。');
  const document=new DOMParser().parseFromString(text,'application/xml');
  if(elements(document,'parsererror').length)throw importError('Excel 文件结构异常。');
  return document;
}
function worksheetRows(document,shared) {
  const rows=elements(document,'row').map(row=>{
    const cells=new Map(), formulas=new Set();
    for(const cell of elements(row,'c')){
      const col=/^[A-Z]+/.exec(cell.getAttribute('r'))?.[0];
      if(!col)continue;
      if(elements(cell,'f').length){formulas.add(col);continue;}
      const value=elements(cell,'v')[0]?.textContent??'';
      const type=cell.getAttribute('t');
      cells.set(col,type==='s'?(shared[Number(value)]??''):type==='inlineStr'?
        elements(cell,'t').map(t=>t.textContent).join(''):value);
    }
    return {number:row.getAttribute('r'),cells,formulas};
  });
  return rows.filter(row=>row.formulas.size||[...row.cells.values()].some(value=>value.trim()));
}
function readImportQuestions(document,shared,sheet) {
  const rows=worksheetRows(document,shared);
  if(!rows.length)return [];
  const headers=new Map([...rows[0].cells].map(([col,title])=>[title.trim().replace(/s/g,''),col]));
  const stemCol=headers.get('题干')||headers.get('题目');
  const typeCol=headers.get('题型');
  const answerCol=headers.get('答案')||headers.get('正确答案');
  const optionCols=slots.map(letter=>headers.get('选项'+letter));
  if(!stemCol||!typeCol)throw importError('工作表「'+sheet+'」缺少「题型」或「题干」表头。');
  return rows.slice(1).map(({number,cells,formulas})=>{
    const get=col=>cells.get(col)??'';
    const stem=get(stemCol);
    const rawType=get(typeCol).trim();
    const types={单选:'单选题',多选:'多选题',判断:'判断题',简答:'简答题',填空:'填空题'};
    const type=Object.hasOwn(types,rawType)?types[rawType]:rawType;
    const location='「'+sheet+'」第 '+number+' 行';
    if(!stem.trim())throw importError(location+'缺少题干。');
    if(!Object.values(types).includes(type))throw importError(location+'的题型暂不支持。');
    const optionValues=optionCols.map(get);
    while(optionValues.length&&!optionValues.at(-1).trim())optionValues.pop();
    const textResponse=['简答题','填空题'].includes(type)||(type==='判断题'&&optionValues.length===0);
    const originalAnswer=get(answerCol);
    const letters=originalAnswer.trim().toUpperCase().replace(/[\s、,，;；]+/g,'').split('');
    const optionsIncomplete=!textResponse&&(optionValues.length<2||optionValues.some(value=>!value.trim()));
    const formulaUsed=[stemCol,typeCol,answerCol,...optionCols].some(col=>formulas.has(col));
    const valid=letters.length>0&&letters.every(letter=>optionValues[slots.indexOf(letter)]?.trim())&&
      (type==='多选题'||letters.length===1)&&new Set(letters).size===letters.length;
    const key=!textResponse&&!optionsIncomplete&&!formulaUsed&&valid?letters:null;
    const issue=formulaUsed?'公式单元格未读取':optionsIncomplete?'选项缺失':!textResponse&&originalAnswer.trim()&&!valid?'答案无法匹配选项':'';
    return {type,stem,options:optionValues,key,textResponse,originalAnswer,issue,
      explanation:get(headers.get('解析')||headers.get('原解析')),
      chapter:sheet,source:{sheet,row:number,number:get(headers.get('原题号'))}};
  });
}
async function parseImportWorkbook(file) {
  if(!/\.xlsx$/i.test(file.name))throw importError('请选择 .xlsx 格式的 Excel 文件。');
  if(!file.size||file.size>importFileLimit)throw importError('请选择一个非空、10 MB 以内的 Excel 文件。');
  const read=openWorkbook(await file.arrayBuffer());
  const workbook=parseImportXml(await read('xl/workbook.xml'));
  const relationships=parseImportXml(await read('xl/_rels/workbook.xml.rels'));
  const targets=new Map(elements(relationships,'Relationship').filter(item=>
    item.getAttribute('Type')?.endsWith('/worksheet')&&item.getAttribute('TargetMode')!=='External'
  ).map(item=>[item.getAttribute('Id'),item.getAttribute('Target')]));
  const sharedXml=await read('xl/sharedStrings.xml',true);
  const shared=sharedXml?elements(parseImportXml(sharedXml),'si').map(item=>elements(item,'t').map(t=>t.textContent).join('')):[];
  const questions=[];
  for(const sheet of elements(workbook,'sheet')){
    const rel=[...sheet.attributes].find(a=>a.localName==='id')?.value;
    const target=targets.get(rel);
    if(!target)continue;
    const path=target.startsWith('/')?target.slice(1):'xl/'+target;
    if(!/^xl\/worksheets\/[^/]+\.xml$/.test(path))throw importError('Excel 工作表路径无法读取。');
    const document=parseImportXml(await read(path));
    questions.push(...readImportQuestions(document,shared,sheet.getAttribute('name')));
  }
  if(!questions.length)throw importError('文件中没有可导入的题目。');
  return questions;
}
