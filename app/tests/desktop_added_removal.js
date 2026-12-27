// WebView2 integration test. Only operate on the isolated profile's staged worlds.
(() => {
  if (window !== window.top) return;
  const q=s=>document.querySelector(s),all=s=>[...document.querySelectorAll(s)];
  const result={ok:false,checks:0};
  const check=(condition,why)=>{if(!condition)throw Error(why); result.checks++;};
  const wait=async(f,why)=>{
    const t=performance.now();
    while(!f()){
      if(performance.now()-t>25000)throw Error(why+' '+['#slp-note','#ss-message','#ot-status','#sr-foot','#saved-hint']
        .map(s=>q(s)?.textContent.trim()).filter(Boolean).join(' '));
      await new Promise(resolve=>setTimeout(resolve,60));
    }
  };
  function set(id,value,kind='input'){
    const element=q('#'+id);
    element.value=String(value);
    element.dispatchEvent(new Event(kind,{bubbles:true}));
  }
  async function run(){
    await wait(()=>window.CTWLive&&window.__TAURI__?.core?.invoke,'startup');
    window.navigate('saves','maps');
    await window.CTWLive.refresh();
    const invoke=window.__TAURI__.core.invoke;
    const catalog=await invoke('get_save_manager_catalog');
    await wait(()=>q('#saved-slot')?.options.length===catalog.slots.length,'slot list');
    const index=catalog.slots.findIndex(s=>s.slot==='slot6'&&/[\\/]source-0[\\/]saves[\\/]?$/i.test(s.profile));
    check(index>=0,'Expected a staged copy of the local slot6');
    set('saved-slot',index,'change');
    set('saved-file','game1.sav','change');
    q('#saved-load').click();
    await wait(()=>q('#saved-structures:enabled'),'load world');
    q('#saved-structures').click();
    await wait(()=>q('#sr-main')&&!q('#sr-main').hidden,'objects');
    q('[data-sr-mode="objects"]').click();
    q('#sr-spawn').click();
    await wait(()=>q('#ot-kind option[value="dragon_egg"]'),'catalog');
    set('ot-kind','dragon_egg');set('ot-count',window.__placedCount);
    set('ot-x',0);set('ot-y',0);set('ot-spacing',1);
    q('#ot-try').click();
    await wait(()=>q('#ot-session:enabled')&&!q('#ot-session').hidden,'layout');
    check(q('#ot-session').textContent.includes(window.__placedCount+' 个'),'layout count');
    q('#ot-session').click();
    await wait(()=>q('#ss-next:enabled')&&q('#ss-back:enabled'),'draft');
    q('#ss-next').click();
    await wait(()=>q('#ss-placement:enabled')&&!q('#ss-placement').hidden,'apply layout');
    q('#ss-placement').click();
    await wait(()=>q('#slp-export:enabled'),'preview');
    check(!q('#slp-remove'),'an unsaved layout cannot be removed');
    const ids=all('[data-added-object]').map(e=>Number(e.dataset.addedObject));
    check(ids.length===window.__placedCount && ids.every((v,i)=>v===ids[0]+i),'unique added serials');
    q('#slp-export').click();
    await wait(()=>q('#slp-path')&&q('#slp-remove'),'save');
    const before=q('#slp-path').title;
    check(q('#slp-remove').disabled,'no default selection');
    const boxes=all('input[data-slp-pick]');
    check(boxes.length===ids.length&&boxes.every((v,i)=>v.dataset.slpPick===String(ids[i])&&!v.checked),'checkbox serials');
    const removed=ids.filter((_,i)=>i%2===0);
    for(const box of boxes)if(removed.includes(Number(box.dataset.slpPick)))box.click();
    const remove=q('#slp-remove');
    check(!remove.disabled,'selection did not unlock removal');
    remove.click(); remove.click();
    await wait(()=>q('#slp-result-path'),'save removal result');
    check(q('#slp-path').title===before&&before!==q('#slp-result-path').title,'both paths');
    check(!q('#slp-remove')&&q('#sc-back:enabled'),'single submission and return');
    const dialog=q('.dialog');
    check(dialog.scrollWidth<=dialog.clientWidth+1 && dialog.scrollHeight<=dialog.clientHeight+1,'placement dialog overflow');
    q('#sc-back').click();
    await wait(()=>q('#ss-back:enabled'),'return session');
    q('#ss-back').click();
    check(!q('#save-structures').inert,'returned to selection');
    check(!window.__CTW_ERRORS?.length,'runtime errors');
    Object.assign(result,{ids,removed,ok:true});
  }
  document.addEventListener('DOMContentLoaded',()=>run()
    .catch(e=>{result.error=String(e?.message||e).slice(0,500);})
    .finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(result);}),{once:true});
})();
