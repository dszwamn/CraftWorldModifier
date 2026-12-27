// Exercise the actual Tauri commands. This temporary instance has its own
// editor flag. Block any attempt to press the irreversible confirmation.
(()=>{
  if(window!==window.top)return;
  const result={ok:false,checks:0,plans:[]};
  const q=s=>document.querySelector(s),all=s=>Array.from(document.querySelectorAll(s));
  const check=(v,msg)=>{if(!v)throw Error(msg);result.checks++;};
  let attempted=false;
  window.addEventListener('click',e=>{
    if(!e.target.closest?.('[data-site-confirm]'))return;
    e.stopImmediatePropagation();e.preventDefault();attempted=true;
  },true);
  const wait=async(fn,label)=>{
    const start=performance.now();
    while(!fn()){
      if(performance.now()-start>14000)throw Error(label+' · '+(q('[data-site-status]')?.textContent||''));
      await new Promise(r=>setTimeout(r,45));
    }
    check(true,label);
  };
  async function run(){
    await wait(()=>window.CTWLive&&window.navigate,'init');
    navigate('map','structures');await CTWLive.refresh();
    check(q('.side-tools > span').textContent==='版本 '+window.__CTW_LIVE_VERSION,'revision');
    check(q('[data-structure-cleanup="list"]')&&!q('[data-v2="delete-structure"]'),'workbench');
    q('[data-structure-cleanup="list"]').click();
    await wait(()=>q('#structure-cleanup[data-phase="browse"] [data-site-index]'),'sites');
    const before=all('[data-site-index]').map(el=>el.textContent);
    result.rooms=before.length;
    for (const button of all('[data-site-index]')){
      button.click();
      const preview=q('[data-site-preview]');
      if(preview.disabled)continue;
      check(q('[data-site-confirm]').hidden,'no immediate removal');
      preview.click();
      await wait(()=>q('#structure-cleanup[data-phase="confirm"]'),'preflight '+button.dataset.siteIndex);
      check(!q('[data-site-confirm]').hidden&&q('[data-site-confirm]:enabled'),'ready for manual approval');
      result.plans.push(q('.sc-total').textContent);
      q('[data-site-cancel]').click();
      check(q('[data-site-confirm]').hidden,'cancel');
    }
    check(result.plans.length>0,'no usable structure');
    const s=all('[data-site-index]').find(x=>x.querySelector('small').textContent.startsWith('#'));
    s.click();
    const title=q('.sc-title').textContent;
    q('[data-site-locate]').click();
    await wait(()=>q('[data-structure-cleanup="map"]')&&q('#map-canvas')&&!q('#structure-cleanup'),'map jump');
    check(!!state.mapCell&&state.mapZoom>=100,'cell selected');
    q('[data-structure-cleanup="map"]').click();
    await wait(()=>q('#structure-cleanup[data-phase="browse"] [data-site-index]'),'map shortcut');
    check(q('.sc-title').textContent===title,'round trip to same structure');
    check(JSON.stringify(before)===JSON.stringify(all('[data-site-index]').map(el=>el.textContent)),'no room changed');
    q('.dialog [data-action="close-dialog"]').click();
    check(!attempted&&!window.__CTW_ERRORS?.length,'no write or script errors');
    result.ok=true;
  }
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{result.error=String(e?.message||e).slice(0,240);})
    .finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(result);}),{once:true});
})();
