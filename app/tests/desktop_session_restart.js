// Runs in two fresh processes. The only source for both is the session itself.
(()=>{
  if(window!==window.top)return;
  const q=s=>document.querySelector(s),el=k=>q('#ss-'+k),f=window.__slotReopen;
  const result={ok:false,checks:0};
  const note=()=>el('message')?.textContent||'';
  const check=(v,m)=>{if(!v)throw Error(m+' '+note());result.checks++;};
  const wait=async(test,m)=>{
    const t=performance.now();
    while(!test()){
      if(performance.now()-t>25000)throw Error(m+' '+note());
      await new Promise(done=>setTimeout(done,60));
    }
  };
  const ready=async m=>{
    await wait(()=>el('back')&&!el('back').disabled,m);
    check(!el('message').classList.contains('gold'),m);
  };
  const verify=async step=>{
    const expected=step?f.copy:f.source;
    check(q('#ss-table [data-focus] code')?.title===expected,'digest '+step);
    el('inspect').click();await ready('inspect '+step);
    check(q('#sc-back')&&document.querySelectorAll('[data-sc-state]').length===1&&
      q('[data-sc-state="'+(1-step)+'"]'),'inventory comparison '+step);
    q('#sc-back').click();
  };
  async function run(){
    await wait(()=>window.CTWLive&&window.__TAURI__?.core?.invoke,'init');
    const invoke=window.__TAURI__.core.invoke;
    const catalog=await invoke('get_save_manager_catalog');
    check(catalog.ok&&catalog.slots.length===0&&catalog.roots.length===0,'isolated from source');
    window.navigate('saves');
    await wait(()=>q('[data-test-slots]:enabled'),'direct entry');
    q('[data-test-slots]').click();await ready('list');
    const button=q('[data-session="'+f.id+'"]');
    check(button&&document.querySelectorAll('[data-session]').length===1,'durable session');
    button.click();await ready('reopen');
    await verify(f.step);
    if(!f.step)check(!el('next').disabled&&el('next').textContent==='重做一步','durable redo');
    else check(!el('undo').disabled,'durable undo');
    el(f.step?'undo':'next').click();await ready('switch');
    await verify(1-f.step);
    const opened=await invoke('open_slot_session',{id:f.id});
    check(opened.ok&&opened.step===1-f.step&&opened.through===1&&opened.pending===null,'durable state');
    check(!el('export').hidden&&el('export').disabled===!opened.step,'export eligibility');
    if(opened.step){
      el('export').click();
      check(el('export').disabled&&el('undo').disabled,'one export at once');
      await ready('export');
      const saved=el('saved');
      check(saved?.title===saved?.textContent&&saved?.textContent.includes('slot-project-')&&
        note().includes('第 1 步')&&note().includes('复制路径'),'portable archive');
      const dialog=q('.dialog');
      check(dialog.scrollWidth<=dialog.clientWidth+1&&dialog.scrollHeight<=dialog.clientHeight+1,'export fits');
      const after=await invoke('open_slot_session',{id:f.id});
      check(after.stamp===opened.stamp&&after.sha256===f.copy,'saved without cursor movement');
    }
    el('back').click();check(!q('#ss-panel')&&!window.__CTW_ERRORS?.length,'return to saves');
    result.id=f.id;result.before=f.step;result.after=opened.step;result.ok=true;
  }
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{result.error=String(e?.message||e).slice(0,300);})
    .finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(result);}),{once:true});
})();
