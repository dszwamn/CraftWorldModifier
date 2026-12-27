// Real WebView2, with a test-only config root. No production event commands.
(() => {
  'use strict';
  if (window !== window.top) return;
  const q=s=>document.querySelector(s), list=s=>Array.from(document.querySelectorAll(s));
  const result={ok:false,checks:0};
  const check=(v,m)=>{if(!v)throw Error(m);result.checks++;};
  const wait=async(fn,label)=>{
    const start=performance.now();
    while(!fn()){
      if(performance.now()-start>20000) throw Error(label+' '+(q('#er-status,#xb-status')?.textContent||''));
      await new Promise(done=>setTimeout(done,80));
    }
  };
  const action=k=>q('[data-pq="'+k+'"]');
  const fits=s=>list(s).every(e=>e.clientHeight+1>=e.scrollHeight&&e.clientWidth+1>=e.scrollWidth);
  async function run(){
    await wait(()=>window.CTWLive&&window.__TAURI__?.core?.invoke,'boot');
    const invoke=window.__TAURI__.core.invoke;
    const catalog=await invoke('get_pandora_events');
    const duplicate=catalog.events.find(x=>x.key.endsWith('#2'));
    check(duplicate&&catalog.events.some(x=>x.key===duplicate.id),'duplicate');
    const expected=[duplicate.id,duplicate.key,duplicate.key,'airborne_assault'];
    window.navigate('world','pandora');
    await window.CTWLive.refresh();
    await wait(()=>q('#pandora-plan-size')?.textContent==='0 项'&&q('[data-live-pandora-event]'),'queue');
    check(action('review').disabled&&!q('#event-rehearsal'),'no automatic preview');
    for (const [i,key] of expected.entries()){
      q('[data-live-pandora-event="'+key+'"]').click();
      await wait(()=>!action('add').disabled,'selected');
      action('add').click();
      await wait(()=>q('#pandora-plan-size')?.textContent===(i+1)+' 项','queue update');
    }
    check(!action('review').disabled&&fits('.plan-bar,.plan-bar .btn'),'plan bar');
    action('review').click();
    check(q('#er-table').hidden&&!q('#er-queue').disabled&&!q('#er-single').disabled,'choice');
    q('#er-single').click();
    check(q('#er-single').disabled&&q('#er-queue').disabled,'reentry');
    await wait(()=>!q('#er-single').disabled,'single');
    check(q('#er-status').textContent.includes('本机事件文件'),q('#er-status').textContent);
    check(list('#er-table tbody tr').length===1&&q('#er-table').innerText.includes('airborne_assault'),'selected key');
    check(q('#er-table').innerText.includes('空中 → 不限')&&q('#er-table').innerText.includes('dlc_temples'),'condition changes');
    check(!q('#er-export').hidden&&q('#er-choice').hidden&&!q('#er-bundle').disabled,'single event export');
    q('#er-bundle').click();
    check(q('#er-bundle').textContent==='查看整合','single staged');
    q('#er-queue').click();
    check(q('#er-export').hidden&&q('#er-bundle').disabled,'disabled while replaying');
    await wait(()=>!q('#er-queue').disabled,'replay');
    const rows=list('#er-table tbody tr');
    check(rows.length===expected.length,'queue step count '+q('#er-status').textContent);
    rows.forEach((r,i)=>{
      check(r.querySelector('small').textContent===expected[i],'identity '+i);
      check(r.querySelector('.er-ok').textContent==='逐字节一致','restore '+i);
    });
    check(fits('.dialog,.dialog .btn,#er-table tbody td'),'fits');
    check(q('#er-checks').textContent.includes('冲突文件')&&q('#er-checks').textContent.includes('SHA-256'),'guards');
    result.digest=q('#er-checks').textContent.split(' ').at(-1);
    const choice=q('#er-choice'), stage=q('#er-bundle');
    check(!choice.hidden&&choice.value===''&&choice.options.length===5&&stage.disabled,'explicit queue choice');
    choice.value='1';choice.dispatchEvent(new Event('change'));
    check(!stage.disabled&&stage.textContent==='更新暂存'&&choice.selectedOptions[0].textContent.includes(duplicate.key),'select second occurrence');
    stage.click();
    check(stage.textContent==='查看整合'&&fits('#er-export,#er-bundle,.dialog'),'replace event only');
    stage.click();
    const el=k=>q('#xb-'+k);
    const click=async k=>{
      check(!el(k).disabled,'xml action '+k);
      el(k).click();await wait(()=>!el('open').disabled,'xml '+k);
    };
    check(el('total').textContent==='1 类 · 1 份 XML'&&el('export').disabled,'one preset');
    const show=()=>{q('#xb-list summary').click();return q('.xb-diff').innerText;};
    el('undo').click();
    check(show().includes('airborne_assault')&&q('.xb-diff').innerText.includes('dlc_temples'),'undo preset');
    el('redo').click();
    check(show().includes(duplicate.key)&&q('.xb-diff').innerText.includes('权重归零'),'redo preset');
    await click('review');await click('export');
    check(el('status').textContent.includes('xml-project.json')&&!el('recover').disabled,'saved');
    el('clear').click();await click('open');
    check(show().includes(duplicate.key)&&!el('recover').disabled,'reopen event');
    await click('recover');
    check(el('status').textContent.includes('已另存 1 份原件')&&fits('.dialog,.dialog .btn'),'recovered');
    result.preset=duplicate.key;
    q('.dialog-head [data-action="close-dialog"]').click();
    check(!q('#event-rehearsal'),'close');
    if(window.__CTW_TIMER_CHECK){
      check(q('[data-pt-review]')&&!q('[data-pt-review]').hidden,'active Steam world needed');
      q('[data-pt-review]').click();
      check(q('#pt-records').hidden&&q('[data-live-pandora-apply]').disabled,'no default timer preview');
      check(!q('#pt-target')&&!q('#pt-track'),'no simulated interval');
      q('#pt-start').click();
      check(q('#pt-start').disabled,'timer request guard');
      await wait(()=>!q('#pt-start').disabled,'current timer');
      const rows=list('#pt-records tbody tr');
      check(!q('#pt-records').hidden&&rows.length>0&&rows.length<=3,q('#pt-message').textContent);
      check(fits('#pt-review,#pt-records,.dialog,[data-pt-review]'),'timer preview fits');
      const rules=await invoke('get_timer_locks');
      check(rules.pandora_supported===false&&!rules.locks.pandora.enabled,'no active timer lock');
      result.clock=rows.map(r=>r.innerText);
      check(rows.every(row=>row.cells.length===3),'readings only');
      q('.dialog-head [data-action="close-dialog"]').click();
    }
    const queue=await invoke('get_pandora_queue');
    check(JSON.stringify(queue.keys)===JSON.stringify(expected),'queue unchanged');
    const stale=await invoke('rehearse_pandora_events',{expected:expected.slice(1),event_key:null});
    check(stale.ok===false&&stale.error.includes('变化'),'stale');
    check(!window.__CTW_ERRORS?.length,'page errors');
    result.keys=expected;result.ok=true;
  }
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{result.error=String(e?.message||e).slice(0,220);})
    .finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(result);}),{once:true});
})();
