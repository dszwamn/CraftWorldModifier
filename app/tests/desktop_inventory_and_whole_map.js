// Verify both stock views and all map controls in a real desktop WebView.
// Never submit quantity/lock changes or the final whole-world confirmation.
(()=>{
  if(window!==window.top)return;
  const result={ok:false,checks:0,items:[],plans:[]};
  const q=s=>document.querySelector(s),all=s=>Array.from(document.querySelectorAll(s));
  const check=(v,msg)=>{if(!v)throw Error(msg);result.checks++;};
  let attempted=false;
  window.addEventListener('click',e=>{
    if(!e.target.closest?.('[data-mr-confirm],[data-action="apply-item"],[data-action="apply-bulk"],[data-confirm-explore]'))return;
    attempted=true;e.preventDefault();e.stopImmediatePropagation();
  },true);
  const wait=async(fn,msg)=>{
    const start=performance.now();
    while(!fn()){
      if(performance.now()-start>16000)throw Error(msg+' · '+(q('#item-range')?.textContent||q('[data-mr-state]')?.textContent||''));
      await new Promise(r=>setTimeout(r,50));
    }
    check(true,msg);
  };
  const change=(selector,value,type='change')=>{
    const el=q(selector);
    el.value=value;el.dispatchEvent(new Event(type,{bubbles:true}));
  };
  const rows=()=>all('#items-body tr[data-item]');
  const cancel=()=>{
    check(!!q('[data-mr-confirm]'),'missing preview');
    const preview=q('.mr-confirmation').textContent;
    check(preview.includes('全图')&&preview.includes('格'),'full scope');
    result.plans.push(preview.replace(/\s+/g,' ').slice(0,145));
    q('.mr-confirmation [data-action="close-dialog"]').click();
  };
  async function run(){
    await wait(()=>window.CTWLive&&window.navigate,'init');
    result.version=window.__CTW_LIVE_VERSION;
    navigate('items');await CTWLive.refresh();
    await wait(()=>rows().length&&q('#item-status')?.value==='','stock');
    check(rows().length<=50,'initial visible stock');
    result.stock=q('#item-range').textContent;
    const start=performance.now();
    change('#item-status','all');
    await wait(()=>Number(q('#item-page').max)>1&&rows().length===50,'50 real rows');
    result.pageMs=Math.round(performance.now()-start);
    result.first=q('#item-range').textContent;
    result.pages=Number(q('#item-page').max);
    change('#item-page',result.pages,'input');
    q('[data-item-page="go"]').click();
    await wait(()=>Number(q('#item-page').value)===result.pages&&q('[data-item-page="next"]').disabled,'last');
    result.end=q('#item-range').textContent;
    check(rows().length>0&&rows().length<=50&&result.end!==result.first,'page size');
    for(const name of ['holey_boot','boot_prodigal_son']){
      change('#item-search',name,'input');
      await wait(()=>rows().some(r=>r.querySelector('.item-cell small')?.textContent===name),'find '+name);
      const row=rows().find(r=>r.querySelector('.item-cell small')?.textContent===name);
      row.querySelector('.item-cell b').click();
      await wait(()=>q('#item-inspector')?.textContent.includes(name)&&q('[data-action="apply-item"]:enabled'),'ready '+name);
      const n=Number(q('#item-amount').value);
      check(Number.isInteger(n)&&n>=0,'valid quantity');
      result.items.push([name,n]);
    }
    navigate('map');await CTWLive.refresh();
    await wait(()=>q('[data-map-write-toggle]:enabled')&&q('#map-canvas')?.width>0,'map');
    if(q('[data-map-write-toggle]').getAttribute('aria-checked')!=='true')q('[data-map-write-toggle]').click();
    await wait(()=>q('[data-mw-tab="area"]')?.offsetHeight>0,'range');
    q('[data-mw-tab="area"]').click();
    await wait(()=>q('[data-mr-scope="selection"][aria-pressed="true"]'),'selection first');
    q('[data-mr-scope="world"]').click();
    q('[data-mr-mode="clear"]').click();
    await wait(()=>q('[data-mr-apply]:enabled'),'clear preview');
    check(!q('[data-mr-layer="inner"]').checked,'independent layers');
    q('[data-mr-apply]').click();
    cancel();
    q('[data-mr-layer="inner"]').click();
    q('[data-mr-apply]').click();
    cancel();
    q('[data-map-explore-all]').click();
    check(q('[data-mr-water]').disabled,'water stays untouched');
    if(q('[data-mr-confirm]'))cancel();
    else check(q('[data-mr-apply]').disabled,'already explored');
    q('[data-mr-scope="selection"]').click();
    check(q('[data-mr-scope="selection"]').getAttribute('aria-pressed')==='true','back to local');
    check(!attempted&&!window.__CTW_ERRORS?.length,'no final submission or script error');
    result.ok=true;
  }
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{result.error=String(e?.message||e).slice(0,280);})
    .finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(result);}),{once:true});
})();
