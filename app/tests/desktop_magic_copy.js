// Real app and local spell XML, with an isolated report directory.
(() => {
  'use strict';
  if(window!==window.top)return;
  const q=s=>document.querySelector(s),all=s=>Array.from(document.querySelectorAll(s));
  const el=k=>q('#mx-'+k),open=()=>q('[data-magic-copy]'),rows=()=>all('[data-mx-row]');
  const message=()=>el('status')?.textContent||'';
  const result={ok:false,checks:0};
  const check=(v,m)=>{if(!v)throw Error(m+' '+message());result.checks++;};
  const wait=async(fn,m)=>{
    const start=performance.now();
    while(!fn()){
      if(performance.now()-start>18000)throw Error(m+' '+message());
      await new Promise(done=>setTimeout(done,55));
    }
  };
  const input=(k,v)=>{
    el(k).value=String(v);
    el(k).dispatchEvent(new Event(el(k).tagName==='SELECT'?'change':'input',{bubbles:true}));
  };
  const fits=()=>all('.dialog,#magic-copy,.mx-bar,.mx-bar .btn,.mx-side,#mx-values').every(e=>
    !e.clientWidth||e.scrollWidth<=e.clientWidth+1&&e.scrollHeight<=e.clientHeight+1);
  const close=()=>q('.dialog-head [data-action="close-dialog"]').click();
  const ready=()=>wait(()=>el('import')&&!el('import').disabled,'load');
  async function run(){
    await wait(()=>window.__TAURI__?.core?.invoke&&window.CTWLive,'init');
    const invoke=window.__TAURI__.core.invoke;
    window.navigate('magic','');
    await window.CTWLive.refresh();
    await wait(()=>open()&&!open().disabled,'magic');
    check(!q('#magic-copy')&&all('[data-magic-copy]').length===1,'manual open');
    const data=await invoke('get_magic_copy_catalog');
    const find=name=>data.rows.find(r=>r.item===name);
    const portal=find('mportal_s'),fire=find('mfireball'),light=find('mlight_green'),collect=find('mcollect_tool_all');
    check(data.ok&&data.spells===12&&portal&&fire&&light&&collect,'require main file, DLC and Mod');
    result.entries=data.entries;result.fields=data.fields;
    open().click();await ready();
    check(el('edit').hidden&&el('export').disabled&&el('review').disabled,'no auto selection');
    check(rows().length===data.entries&&fits(),'all records and size');
    input('filter','multiple');check(rows().length>=6&&rows().length<data.entries,'variants');
    input('filter','protected');check(rows().length>0,'special values');
    const select=r=>{
      input('filter','');input('file',r.file);input('search',r.item);
      const b=rows().find(b=>b.title===r.file+' · 第 '+(r.index+1)+' 条');
      check(b,'exact row');
      b.click();
      check(el('origin').textContent.startsWith(r.file)&&el('title').textContent.includes(r.item)&&el('add').disabled,'identity');
    };
    select(portal);
    check(!el('value-time')&&!el('value-use_mana')&&el('value-radius')&&el('values').innerText.includes('-1')&&
      el('values').innerText.includes('保留特殊值')&&el('values').innerText.includes('未定义'),'fixed special and missing fields');
    select(find('micearrow'));
    check(all('#mx-values input').length===5&&fits(),'five fields fit');
    const changes=[];
    const add=(r,values)=>{
      select(r);
      for(const [field,after] of Object.entries(values)){
        const before=r.fields.find(f=>f.name===field).value;
        check(el('value-'+field).value===before,'original');
        input('value-'+field,after);
        const {file,file_revision,index,item,spell}=r;
        changes.push({file,file_revision,index,item,spell,field,before,after});
      }
      check(!el('add').disabled&&el('review').disabled&&fits(),'pending');
      el('add').click();
      check(!el('review').disabled&&el('export').disabled&&!el('remove').disabled,'review required');
    };
    add(fire,{healt:'-2.25',use_mana:'0'});
    input('value-healt','-1.8');el('add').click();
    check(el('total').textContent.includes('1 个参数'),'restore just one value');
    el('undo').click();check(el('value-healt').value==='-2.25','undo field');
    el('redo').click();check(el('value-healt').value==='-1.8','redo field');
    el('undo').click();
    add(light,{time:'222'});add(collect,{radius:'199'});
    check(el('total').textContent.includes('3 个物品 · 4 个参数 · 3 份 XML'),'counts');
    el('remove').click();check(el('total').textContent.includes('2 个物品'),'remove');
    el('undo').click();check(el('value-radius').value==='199','undo');
    const review=await invoke('preview_magic_copy',{changes,document:null});
    check(review.ok&&review.entries===3&&review.fields===4&&review.files===3&&review.verified_rollback,'actual preview');
    result.revision=review.revision;
    el('review').click();check(el('clear').disabled&&el('import').disabled,'busy');
    await ready();
    check(!el('export').disabled&&!el('verify').disabled&&message().includes('逐字节回退通过'),'manual review');
    check(rows().length===3&&all('.mx-diff').length===4&&fits(),'review layout');
    check(!el('report').hidden&&[fire,light,collect].every(r=>el('report').innerText.includes(r.file)),'report by file');
    close();check(open().textContent.includes('4'),'session draft');
    open().click();await ready();
    check(el('export').disabled&&!el('review').disabled,'reopen requires review');
    el('clear').click();
    const importDoc=async doc=>{
      const transfer=new DataTransfer();
      transfer.items.add(new File([JSON.stringify(doc)],'magic-project.json',{type:'application/json'}));
      el('upload').files=transfer.files;
      el('upload').dispatchEvent(new Event('change',{bubbles:true}));
      await ready();
    };
    await importDoc({...review.document,revision:'b'.repeat(64)});
    check(el('export').disabled&&el('review').disabled&&message().includes('不符'),'tamper');
    await importDoc(review.document);
    check(!el('export').disabled&&rows().length===3,'import');
    el('export').click();await ready();
    check(message().includes('magic-project.json')&&!el('verify').disabled&&el('export').disabled&&fits(),'publish');
    el('verify').click();await ready();
    check(message().includes('副本一致 · 3 份 XML · 4 个参数变更')&&el('export').disabled&&fits(),'verify folder');
    close();
    const after=await invoke('get_magic_copy_catalog');
    check(JSON.stringify(after.rows)===JSON.stringify(data.rows),'originals');
    check(!window.__CTW_ERRORS?.length,'script errors');
    result.ok=true;
  }
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{result.error=String(e?.message||e).slice(0,255);})
    .finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(result);}),{once:true});
})();
