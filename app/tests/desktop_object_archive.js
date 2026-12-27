// Only the archived files enter IPC. No reads or writes to the current world.
(() => {
  'use strict';
  if(window!==window.top)return;
  const q=s=>document.querySelector(s),el=k=>q('#oa-'+k),count=s=>document.querySelectorAll(s).length;
  const result={ok:false,checks:0,actions:0};
  const check=(v,m)=>{if(!v)throw Error(m);result.checks++;};
  async function wait(fn){
    const t=performance.now();
    while(!fn()){
      if(performance.now()-t>20000)throw Error('timeout '+el('note')?.textContent);
      await new Promise(resolve=>setTimeout(resolve,65));
    }
  }
  const upload=(k,value)=>{
    const dt=new DataTransfer();
    dt.items.add(new File([typeof value==='string'?value:JSON.stringify(value)],k+'.json'));
    el(k+'-file').files=dt.files;
    el(k+'-file').dispatchEvent(new Event('change',{bubbles:true}));
  };
  const set=(k,v)=>{el(k).value=v;el(k).dispatchEvent(new Event('change'));};
  async function run(){
    await wait(()=>window.CTWLive&&window.__TAURI__?.core?.invoke);
    window.navigate('map','entities');
    await wait(()=>q('[data-object-archive]'));
    q('[data-object-archive]').click();
    const f=window.__archiveFiles;
    check(el('check').disabled&&el('body').hidden,'no automatic result');
    upload('later',f.latest);
    check(el('check').disabled,'requires both');
    for(const k of ['remove','copy']){
      upload('source',f[k]);
      check(el('body').hidden&&!el('check').disabled,'manual review');
      el('check').click();
      await wait(()=>!el('check').disabled);
      check(!el('body').hidden,el('note').textContent);
      check(count('[data-oa-role="target"]')===1,'one target');
      check(el('totals').textContent.includes(k==='remove'?'与原值相同 1':'数量符合 1'),'outcome');
      check(count('[data-oa-role="shared"]')===2,'shared neighbours');
      set('role','outside');
      check(count('[data-oa-role="outside"]')===(k==='remove'?2:1),'outside');
      set('role','all');set('mode','other');
      check(!count('[data-oa-role="target"]'),'exclude target');
      check(q('.dialog').scrollWidth<=q('.dialog').clientWidth+1&&q('.dialog').scrollHeight<=q('.dialog').clientHeight+1,'dialog fit');
      result.actions++;
    }
    const points=f.individual;
    upload('source',points.document);upload('later',points.latest);
    el('check').click();await wait(()=>!el('check').disabled);
    check(!el('body').hidden&&el('note').textContent.includes('逐个选点'),el('note').textContent);
    check(el('note').textContent.includes('同格同类仅核对数量')&&el('note').textContent.includes('无法确认'),'counts only');
    const rows=[...document.querySelectorAll('[data-oa-role="target"]')];
    check(rows.map(row=>row.cells[2].textContent).join('|')==='8,7|0,0|6,4','selection order');
    check(rows[0].innerText.includes('第 1 项 · 来源 3,3')&&rows[2].innerText.includes('第 3 项 · 来源 1,2'),'source coordinates');
    check(rows.map(row=>row.cells[5].textContent).join('|')==='1|0|2','matched, missing, repeated');
    check(el('totals').textContent.includes('未选对象减少 1'),'one fewer origin');
    check(!q('#object-archive [data-object-apply]'),'no apply action');
    const tampered=JSON.parse(JSON.stringify(points.document));
    tampered.projection.copies.reverse();
    upload('source',tampered);
    el('check').click();await wait(()=>!el('check').disabled);
    check(el('body').hidden&&el('note').textContent.includes('摘要'),'changed point order');
    upload('source',f.counted_remove.document);upload('later',f.counted_remove.latest);
    el('check').click();await wait(()=>!el('check').disabled);
    check(!el('body').hidden&&el('body').innerText.includes('原位保留 1 个'),'grouped coincident sources');
    upload('source',f.disk.document);upload('later',f.disk.latest);
    el('check').click();await wait(()=>!el('check').disabled);
    check(!el('body').hidden&&el('note').textContent.includes('存档固定对象'),el('note').textContent);
    check(el('body').innerText.includes('原位保留 1 个')&&count('[data-oa-role="target"]')===1,'partial duplicate removal');
    upload('source',f.copy);
    const invalid=JSON.parse(f.latest);
    invalid.world.objects=[];
    upload('later',invalid);
    el('check').click();await wait(()=>!el('check').disabled);
    check(el('body').hidden&&el('note').textContent.includes('摘要'),'invalid full file');
    upload('later',f.latest);
    upload('source',{...f.copy,executed:true});
    el('check').click();await wait(()=>!el('check').disabled);
    check(el('body').hidden&&el('note').textContent.includes('只读'),'invalid plan');
    check(!window.__CTW_ERRORS?.length,'script errors');
    result.ok=true;
  }
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{result.error=String(e?.message||e).slice(0,210);})
    .finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(result);}),{once:true});
})();
