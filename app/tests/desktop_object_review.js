// Use only visible anchors in the read-only world and local reports.
(() => {
  'use strict';
  if (window!==window.top) return;
  const q=s=>document.querySelector(s);
  const b=k=>q('[data-object-'+k+']');
  const state=()=>b('result')?.textContent||'';
  const result={ok:false,checks:0};
  const check=(v,msg)=>{if(!v) throw Error(msg);result.checks++;};
  const wait=async (test,msg)=>{
    const start=performance.now();
    while(!test()){
      if (performance.now()-start>18000) throw Error(msg+' '+state());
      await new Promise(done=>setTimeout(done,85));
    }
  };
  const change=(node,value,event)=>{
    node.value=String(value);node.dispatchEvent(new Event(event,{bubbles:true}));
  };
  const run=async()=>{
    await wait(()=>window.CTWLive && window.__TAURI__?.core?.invoke,'init');
    const invoke=window.__TAURI__.core.invoke;
    const connection=await invoke('connection_status');
    check([27313933,27408575,27501645].includes(connection.read_only_build),'read-only world required');
    window.navigate('map','entities');
    await window.CTWLive.refresh();
    await wait(()=>b('type'),'objects');
    (q('[data-object-type="portal"]')||b('type')).click();
    await wait(()=>q('.object-groups summary'),'groups');
    check(!b('pick') && b('preview').disabled && b('export').hidden,'explicit preview');
    q('.object-groups summary').click();
    await wait(()=>b('pick'),'pick');
    b('pick').click();
    check(b('selected').textContent==='已选 1 项' && !b('preview').disabled,'selection');
    const [x,y]=b('focus').textContent.split(',').map(Number);
    b('preview').click();
    await wait(()=>!b('preview').disabled,'preview');
    check(state().includes('移除 1 项') && !b('check').hidden,'remove preview '+state());
    check(state().includes('('+x+', '+y+')'),'confirmed coordinate');
    b('check').click();
    await wait(()=>!b('preview').disabled,'recheck');
    check(state().includes('均未变化'),'recheck '+state());
    check(b('apply').hidden && b('confirm').hidden,'remove stays read-only');
    b('export').click();
    await wait(()=>state().includes('.json'),'report');
    check(!b('export').disabled && !b('export').hidden,'review exported');
    change(b('action'),'copy','change');
    check(!b('destination').hidden && b('export').hidden && !state(),'old review revoked');
    change(b('left'),x,'input');change(b('top'),y,'input');
    b('preview').click();
    await wait(()=>!b('preview').disabled,'overlap');
    check(state().includes('重叠') && b('export').hidden,'collision guard');
    const scan=await invoke('scan_map_world_objects',{precise:false});
    let pos=0;
    while (scan.entities.some(o=>o.col===pos && o.row===0))pos++;
    change(b('left'),pos,'input');change(b('top'),0,'input');
    b('preview').click();
    await wait(()=>!b('preview').disabled,'project copy');
    check(state().includes('复制 1 项') && state().includes('→ ('+pos+', 0)'),'projection '+state());
    check(b('apply').hidden && b('confirm').hidden,'copy stays read-only');
    check(q('.dialog').scrollHeight<=q('.dialog').clientHeight+1,'review clipped');
    b('export').click();
    await wait(()=>state().includes('.json'),'export copy');
    change(b('search'),'no_such_key_under_test','input');
    check(b('selected').textContent==='已选 0 项' && b('export').hidden && b('preview').disabled,'clear hidden');
    const after=await invoke('scan_map_world_objects',{precise:false});
    check(after.ok && after.signature===scan.signature && after.count===scan.count,'anchor count');
    check(after.entities.every((o,i)=>['address','id','col','row'].every(k=>o[k]===scan.entities[i][k])),'anchor list');
    check(!window.__CTW_ERRORS?.length,'frontend errors');
    result.anchors=after.count;
    result.ok=true;
  };
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{result.error=String(e?.message||e).slice(0,210);})
    .finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(result);}),{once:true});
})();
