// Exercise the embedded Rust commands with a temporary WebView2 profile.
(() => {
  'use strict';
  if(window!==window.top)return;
  const q=s=>document.querySelector(s),all=s=>Array.from(document.querySelectorAll(s));
  const el=k=>q('#sx-'+k),open=()=>q('[data-shop-copy]'),rows=()=>all('[data-sx-row]');
  const message=()=>el('status')?.textContent||'';
  const result={ok:false,checks:0};
  const check=(v,m)=>{if(!v)throw Error(m+' '+message());result.checks++;};
  const wait=async(fn,m)=>{
    const start=performance.now();
    while(!fn()){
      if(performance.now()-start>18000)throw Error(m+' '+message());
      await new Promise(done=>setTimeout(done,65));
    }
  };
  const input=(k,v)=>{
    el(k).value=String(v);
    el(k).dispatchEvent(new Event(el(k).tagName==='SELECT'?'change':'input',{bubbles:true}));
  };
  const fits=()=>all('.dialog,#shop-copy,.sx-bar,.sx-bar .btn,.sx-side,.sx-values').every(e=>
    !e.clientWidth||e.scrollWidth<=e.clientWidth+1&&e.scrollHeight<=e.clientHeight+1);
  const close=()=>q('.dialog-head [data-action="close-dialog"]').click();
  const ready=()=>wait(()=>el('import')&&!el('import').disabled,'load');
  async function run(){
    await wait(()=>window.__TAURI__?.core?.invoke&&window.CTWLive,'init');
    const invoke=window.__TAURI__.core.invoke;
    window.navigate('items','shop');
    await window.CTWLive.refresh();
    await wait(()=>open()&&!open().disabled,'shop');
    check(!q('#shop-copy'),'manual open');
    const data=await invoke('get_shop_copy_catalog');
    const counts=new Map();
    for(const r of data.rows)counts.set(r.id.toLowerCase(),(counts.get(r.id.toLowerCase())||0)+1);
    const first=data.rows.find(r=>counts.get(r.id.toLowerCase())>1);
    const second=data.rows.find(r=>r.file!==first.file&&r.before.pack===null&&r.before.price===null);
    check(first&&second,'need two resources from different files');
    result.total=data.total;result.duplicates=data.duplicates;
    open().click();await ready();
    check(el('edit').hidden&&el('export').disabled&&el('review').disabled,'no auto selection');
    check(rows().length===40&&fits(),'first page and size');
    el('next').click();check(el('page').textContent.startsWith('2 /'),'page');el('prev').click();
    input('filter','duplicate');check(rows().length>=2&&rows().every(b=>b.querySelector('em')),'duplicates');
    const select=r=>{
      input('filter','');input('file',r.file);input('search',r.id);
      const b=rows().find(b=>b.title===r.file+' · 第 '+(r.index+1)+' 条');
      check(b,'exact row');
      b.click();
      check(el('origin').textContent.startsWith(r.id+' · '+r.file)&&el('add').disabled,'exact source');
    };
    const add=(row,k,value)=>{
      select(row);
      check(el(k).value===String(row.before[k]??''),'original');
      input(k,value);check(!el('add').disabled&&el('review').disabled&&fits(),'draft edit');
      el('add').click();
      check(!el('review').disabled&&el('export').disabled&&!el('remove').disabled,'must review');
      const {file,index,id,file_revision,before}=row;
      return {file,index,id,file_revision,before,after:{...before,[k]:value}};
    };
    const changes=[add(first,'price',first.before.price===0?2:0),add(second,'pack',17)];
    check(el('price').value===''&&el('pack').value==='17','preserve missing price');
    check(el('total').textContent.includes('2 条 · 2 个字段 · 2 个文件'),'counts');
    el('remove').click();check(el('total').textContent.includes('1 条'),'remove');
    el('undo').click();check(el('pack').value==='17','undo');
    el('redo').click();check(el('pack').value==='','redo');
    el('undo').click();
    const review=await invoke('preview_shop_copy',{changes,document:null});
    check(review.ok&&review.entries===2&&review.fields===2&&review.verified_rollback,'actual review');
    result.revision=review.revision;
    el('review').click();check(el('clear').disabled&&el('import').disabled,'busy');
    await ready();
    check(!el('export').disabled&&!el('verify').disabled&&message().includes('逐字节回退通过'),'manual review');
    check(rows().length===2&&all('.sx-row s').length===2&&fits(),'review layout');
    check(!el('report').hidden&&[first,second].every(r=>el('report').innerText.includes(r.file)),'report by file');
    check(!el('budget')&&!el('estimate')&&!el('calculate'),'no standalone simulation');
    close();check(open().textContent.includes('2'),'session draft');
    open().click();await ready();
    check(el('export').disabled&&!el('review').disabled,'reopen requires review');
    el('clear').click();
    const importDoc=async doc=>{
      const transfer=new DataTransfer();
      transfer.items.add(new File([JSON.stringify(doc)],'shop-project.json',{type:'application/json'}));
      el('upload').files=transfer.files;
      el('upload').dispatchEvent(new Event('change',{bubbles:true}));
      await ready();
    };
    await importDoc({...review.document,revision:'b'.repeat(64)});
    check(el('export').disabled&&el('review').disabled&&message().includes('不符'),'tamper');
    await importDoc(review.document);
    check(!el('export').disabled&&rows().length===2,'import');
    check(!el('report').hidden&&!el('estimate'),'import keeps actual report');
    el('export').click();await ready();
    check(message().includes('shop-project.json')&&!el('verify').disabled&&el('export').disabled&&fits(),'publish');
    el('verify').click();await ready();
    check(message().includes('副本一致 · 2 份 XML · 2 个字段变更')&&el('export').disabled&&fits(),'verify folder');
    close();
    const after=await invoke('get_shop_copy_catalog');
    check(JSON.stringify(after.rows)===JSON.stringify(data.rows),'originals');
    check(!window.__CTW_ERRORS?.length,'script errors');
    result.ok=true;
  }
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{result.error=String(e?.message||e).slice(0,255);})
    .finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(result);}),{once:true});
})();
