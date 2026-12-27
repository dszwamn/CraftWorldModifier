// Production IPC, isolated local baseline files and a loaded read-only world.
(() => {
  'use strict';
  if (window!==window.top) return;
  const q=s=>document.querySelector(s),b=k=>q('[data-room-'+k+']');
  const result={ok:false,checks:0};
  const note=()=>b('message')?.textContent||'';
  const check=(v,msg)=>{if(!v) throw Error(msg); result.checks++;};
  const wait=async (test,msg)=>{
    const start=performance.now();
    while(!test()){
      if(performance.now()-start>18000) throw Error(msg+' '+note());
      await new Promise(resolve=>setTimeout(resolve,80));
    }
  };
  const run=async()=>{
    await wait(()=>window.CTWLive && window.__TAURI__?.core?.invoke,'init');
    const invoke=window.__TAURI__.core.invoke;
    const status=await invoke('connection_status');
    check([27313933,27408575,27501645].includes(status.read_only_build),'read-only world required');
    window.navigate('map','structures');
    await window.CTWLive.refresh();
    await wait(()=>q('[data-v2="scan-structures"]:enabled'),'scan button');
    q('[data-v2="scan-structures"]').click();
    await wait(()=>b('index'),'structure scan');
    check(!q('.scan-grid') && !b('export') && b('last').hidden,'explicit review only');
    const world=()=>q('[data-world-baseline]');
    const fits=()=>{
      const d=q('.dialog');
      result.fit=[d.clientWidth,d.scrollWidth,d.clientHeight,d.scrollHeight];
      return d.scrollWidth<=d.clientWidth+1 && d.scrollHeight<=d.clientHeight+1;
    };
    const first=Array.from(document.querySelectorAll('[data-room-index]')).find(el=>/逐层匹配|分段匹配/.test(el.innerText));
    check(world() && !world().disabled && !b('generation'),'independent capture');
    check(!!first,'sample with matched room required');
    world().click();
    await wait(()=>!world().disabled,'capture');
    check(note().includes('已保存全图基准') && note().includes('.json'),'file '+note());
    check(fits(),'scan layout after capture');
    first.click();
    await wait(()=>b('generation')&&b('export'),'choice');
    const key=b('export').dataset.roomExport;
    check(key.length===64,'current room');
    check(fits(),'selection fit');
    b('generation').click();
    const previous=()=>q('[data-world-last]');
    await wait(()=>previous(),'choose');
    check(!previous().hidden && !previous().disabled,'old map offered');
    check(!q('.room-history')&&q('.room-origin').textContent.includes('上次全图'),'opt in');
    const transfer=new DataTransfer();
    transfer.items.add(new File(['{}'],'broken.json',{type:'application/json'}));
    const input=q('[data-world-input]');
    input.files=transfer.files;input.dispatchEvent(new Event('change',{bubbles:true}));
    await wait(()=>!previous().disabled,'malformed import');
    check(q('[data-world-note]').textContent.includes('全图基准'),'malformed file');
    previous().click();
    await wait(()=>q('.room-history')||!previous()?.disabled,'comparison');
    const view=q('.room-history');
    check(!!view,'comparison '+q('[data-world-note]')?.textContent);
    check(view.hasAttribute('data-generation') && !q('[data-world-input]'),'matched mode');
    const text=view.innerText;
    result.layers=Number(text.match(/原有相同\s*(\d+)/)?.[1]);
    result.objects=Number(text.match(/匹配锚点\s*·\s*(\d+)/)?.[1]);
    check(result.layers>0 && text.includes('从空新增 0') && text.includes('材质变化 0'),'no false layer claims');
    check(result.objects>0 && text.includes('新增 0 · 重复 0'),'no false anchor claims');
    check(text.includes('临时副本演练')&&text.includes('不能证明结构归属'),'evidence limits');
    check(!view.querySelector('[data-v2="delete-structure"]'),'no execution');
    const c=view.querySelector('canvas');
    c.dispatchEvent(new KeyboardEvent('keydown',{key:'ArrowRight',bubbles:true}));
    check(b('coordinate').textContent.includes('内层'),'coordinate readout');
    check(fits(),'comparison layout');
    const rejected=await invoke('export_room_generation',{revision:'0'.repeat(64)});
    check(!rejected.ok && rejected.can_delete===false,'stale export');
    b('pair-export').click();
    await wait(()=>b('pair-note').textContent.includes('.json')||!b('pair-export').disabled,'export pair');
    check(b('pair-note').textContent.includes('回放核验'),'roundtrip '+b('pair-note').textContent);
    check(fits(),'export layout');
    b('return').click();
    await wait(()=>b('generation'),'back');
    check(b('export').dataset.roomExport===key && b('last').hidden,'room history remains independent');
    check(!window.__CTW_ERRORS?.length,'frontend errors');
    result.ok=true;
  };
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{result.error=String(e?.message||e).slice(0,240);})
    .finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(result);}),{once:true});
})();
