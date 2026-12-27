// Real WebView. Exercise both selectors, preview and cancel; never issue a
// request that would install a component, activate a gate or edit the world.
(()=>{
  if(window!==window.top)return;
  const result={ok:false,checks:0},q=s=>document.querySelector(s);
  const part=k=>q('#structure-gates [data-gate-'+k+']');
  const check=(ok,msg)=>{if(!ok)throw Error(msg);result.checks++;};
  let attempted=false;
  window.addEventListener('click',e=>{
    if(!e.target.closest?.('[data-gate-confirm],[data-place-confirm],[data-site-confirm]'))return;
    e.stopImmediatePropagation();e.preventDefault();attempted=true;
  },true);
  const wait=async(fn,msg)=>{
    const start=performance.now();
    while(!fn()){
      if(performance.now()-start>12000)throw Error(msg+' · '+(part('status')?.textContent||''));
      await new Promise(r=>setTimeout(r,45));
    }
    check(true,msg);
  };
  const frame=()=>new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve)));
  async function run(){
    await wait(()=>window.CTWLive&&window.navigate,'init');
    navigate('map');await CTWLive.refresh();
    result.version=window.__CTW_LIVE_VERSION;
    check(q('.side-tools > span').textContent==='版本 '+result.version,'revision');
    const open=q('[data-structure-gates="map"]');
    check(open&&!open.disabled,'map shortcut');
    open.click();
    await wait(()=>part('serial')&&part('map')?.width>0,'gate list');
    const enable=Array.from(document.querySelectorAll('[data-gate-serial]'));
    result.gates=enable.length;
    const item=enable.find(btn=>btn.dataset.state==='ready')||enable[0];
    await frame();
    check(!q('[data-gate-serial][aria-pressed="true"]'),'manual selection');
    check(part('preview').disabled,'no automatic apply');
    const match=item.textContent.match(/\((\d+),\s*(\d+)\)/);
    check(match,'gate coordinates');
    const [,col,row]=match.map(Number);
    const c=part('map'),r=c.getBoundingClientRect();
    const dimensions=part('size').textContent;
    const size=dimensions.match(/(\d+)\s*[×x]\s*(\d+)/i);
    check(size,'map dimensions '+dimensions);
    const x=r.left+(col+.5)/Number(size[1])*r.width,y=r.top+(row+.5)/Number(size[2])*r.height;
    c.dispatchEvent(new MouseEvent('click',{bubbles:true,clientX:x,clientY:y}));
    await wait(()=>q('[data-gate-serial][aria-pressed="true"]'),'selection on map');
    result.serial=q('[data-gate-serial][aria-pressed="true"]').dataset.gateSerial;
    check(result.serial===item.dataset.gateSerial,'same object');
    check(document.querySelectorAll('[data-gate-part]').length===5,'5 parts');
    result.position=[col,row];
    result.parts=part('total').textContent;
    part('zoom-in').click();await frame();
    check(part('zoom').textContent!=='100%','zoom');
    part('fit').click();await frame();
    check(part('zoom').textContent==='100%','fit');
    if(item.dataset.state==='ready'){
      check(!part('preview').disabled,'preview');
      part('preview').click();
      await wait(()=>q('#structure-gates[data-phase="confirm"]'),'review');
      check(!part('confirm').hidden&&!part('confirm').disabled,'approval');
      result.review=part('status').textContent;
      part('cancel').click();
      check(part('confirm').hidden,'cancel');
    }
    part('locate').click();
    await wait(()=>!q('#structure-gates')&&state.mapCell?.col===col&&state.mapCell?.row===row,'main map');
    check(state.mapZoom>=400,'focused');
    open.isConnected ? open.click() : q('[data-structure-gates="map"]').click();
    await wait(()=>q('[data-gate-serial][aria-pressed="true"]')?.dataset.gateSerial===result.serial,'return to gate');
    q('.dialog [data-action="close-dialog"]').click();
    navigate('map','structures');await CTWLive.refresh();
    check(q('[data-v2="activate-structure-portal"]:enabled'),'workbench shortcut');
    await wait(()=>q('#structure-category')?.options.length>1,'groups');
    result.groups=q('#structure-category').options.length-1;
    const files=()=>Array.from(document.querySelectorAll('[data-live-structure]')).map(el=>el.dataset.liveStructure);
    result.catalog=files().length;
    check(files().indexOf('aliens_room_2.map')<files().indexOf('aliens_room_10.map'),'natural order');
    const list=q('#structure-category');
    list.value='异星房间';list.dispatchEvent(new Event('change',{bubbles:true}));
    await wait(()=>files().length>0&&files().length<result.catalog,'filter');
    result.inGroup=files().length;
    q('[data-v2="activate-structure-portal"]').click();
    await wait(()=>part('serial'),'reopen from workbench');
    check(part('confirm').hidden,'no stale confirmation');
    check(!!q('[data-gate-serial="'+result.serial+'"]'),'same gate usable');
    check(!attempted&&!window.__CTW_ERRORS?.length,'no write or script errors');
    result.ok=true;
  }
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{
    result.error=String(e?.message||e).slice(0,310);
  }).finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(result);}),{once:true});
})();
