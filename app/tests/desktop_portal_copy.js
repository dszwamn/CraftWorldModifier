// Uses the disk-based action even if the game is running. Exports go to a
// profile owned by the Rust test. Re-import checks only the single time field.
(()=>{
  'use strict';
  if(window!==window.top)return;
  const q=s=>document.querySelector(s),el=k=>q('#mx-'+k),result={ok:false,checks:0};
  const message=()=>el('status')?.textContent||q('[data-live-portal-duration]')?.textContent||'';
  function check(v,m){if(!v)throw Error(m+' '+message());result.checks++;}
  async function wait(f,m){
    const t=performance.now();
    while(!f()){
      if(performance.now()-t>18000)throw Error(m+' '+message());
      await new Promise(r=>setTimeout(r,55));
    }
  }
  const open=()=>q('#portal-copy-duration'),run=async v=>{
    const input=q('#portal-multiplier');
    input.value=v;input.dispatchEvent(new Event('input',{bubbles:true}));
    open().click();await wait(()=>el('value-time')||open()&&!open().disabled,'transfer');
  };
  const portals=async()=>{
    window.navigate('magic','portals');await window.CTWLive.refresh();
    await wait(()=>open()&&!open().hidden&&!open().disabled,'file mode');
  };
  async function test(){
    await wait(()=>window.CTWLive&&window.__TAURI__?.core?.invoke,'startup');
    await portals();
    const invoke=window.__TAURI__.core.invoke;
    check(!q('#portal-multiplier').disabled&&q('#portal-duration-mode').innerText==='文件副本','mode');
    await run(1);check(message().includes('相同')&&!el('edit'),'no change');
    await run(.011);check(message().includes('整秒')&&!el('edit'),'fractional');
    const plan=await invoke('prepare_portal_duration_copy',{token:null,multiplier:2.5});
    check(plan.ok&&plan.applied===false&&plan.original===240&&plan.target===600&&plan.pid===null,'disk plan');
    result.revision=plan.revision;result.source=plan.change.file;
    await run(2.5);
    check(el('title').innerText.endsWith(' · mportal')&&el('value-time').value==='600','ordinary only');
    check(!el('add').disabled&&el('export').disabled&&el('review').disabled,'not added');
    el('reset').click();
    check(el('value-time').value==='240'&&el('add').disabled,'reset to XML');
    q('.dialog-head [data-action="close-dialog"]').click();await portals();await run(2.5);
    el('add').click();check(el('total').textContent.includes('1 个参数')&&el('export').disabled,'pending review');
    q('.dialog-head [data-action="close-dialog"]').click();await portals();await run(3);
    check(!el('edit')&&message().includes('已有普通门时长'),'draft protected');
    window.navigate('magic','');await window.CTWLive.refresh();
    q('[data-magic-copy]').click();await wait(()=>el('review')&&!el('review').disabled,'draft');
    el('review').click();await wait(()=>!el('export').disabled,'review');
    check(q('.mx-diff').textContent.includes('240 → 600')&&document.querySelectorAll('.mx-diff').length===1,'one change');
    el('export').click();await wait(()=>!el('import').disabled,'export');
    check(message().includes('magic-project.json'),'saved');
    el('verify').click();await wait(()=>!el('import').disabled,'verified');
    check(message().includes('副本一致 · 1 份 XML · 1 个参数变更'),'readback');
    check(!window.__CTW_ERRORS?.length,'runtime');
    result.ok=true;
  }
  document.addEventListener('DOMContentLoaded',()=>test().catch(e=>{result.error=String(e.message||e).slice(0,255);})
    .finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(result);}),{once:true});
})();
