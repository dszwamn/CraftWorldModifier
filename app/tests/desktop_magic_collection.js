// Live opt-in test. The Rust harness checks game, world, terrain and
// inventory first. One local cast followed by one full-map cast, no retry.
(() => {
  const trial=/*CHECKED_TRIAL*/null;
  if(!trial || window!==window.top) return;
  const result={ok:false};
  const q=s=>document.querySelector(s);
  const button=action=>q('[data-live-magic-collect-'+action+']');
  const wait=async(predicate,label)=>{
    const deadline=performance.now()+15000;
    while(!predicate()){
      if(performance.now()>deadline) throw Error(label);
      await new Promise(r=>setTimeout(r,25));
    }
  };
  const ensureWorld=async()=>{
    const world=await window.__TAURI__.core.invoke('get_portals');
    if(!world.ok||world.pid!==trial.pid||world.world_session!==trial.token||world.read_only)
      throw Error('世界不匹配');
  };
  const receipt=()=>q('#toast-root')?.innerText.trim()||'';
  async function run(){
    await wait(()=>window.CTWLive&&window.navigate,'界面未加载');
    window.navigate('magic');
    await window.CTWLive.refresh();
    await wait(()=>button('open')&&!button('open').disabled,'按坐标收集未就绪');
    await ensureWorld();
    button('open').click();
    q('#magic-collect-col').value=trial.x;
    q('#magic-collect-row').value=trial.y;
    const start=performance.now();
    button('run').click();
    await wait(()=>!button('full').disabled && !!receipt(),'坐标收集没有返回');
    result.local=receipt();
    result.localMs=Math.round(performance.now()-start);
    if(!/坐标 .*入库 [1-9]\d* 件/.test(result.local)||q('#magic-collect-col'))throw Error('局部入库未确认');
    await ensureWorld();
    const second=performance.now();
    button('full').click();
    await wait(()=>!button('full').disabled&&receipt()!==result.local&&!!receipt(),'全图收集没有返回');
    result.full=receipt();
    result.fullMs=Math.round(performance.now()-second);
    if(!/全图收集 · 入库 [1-9]\d* 件/.test(result.full))throw Error('全图入库未确认');
    result.ok=true;
  }
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{
    result.error=e.message;
    result.toast=receipt();
    result.page=window.designState?.page;
  }).finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(result);}),{once:true});
})();
