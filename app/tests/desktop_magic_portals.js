// Called from the isolated paired-portal trial. Never close a different
// portal that appeared while the WebView2 window was loading.
(() => {
  const expected=/*CHECKED_TRIAL*/null;
  if(!expected||window!==window.top) return;
  const q=s=>document.querySelector(s);
  const first=expected.portals[0], second=expected.portals[1];
  const ctl=(op,p=first)=>q('[data-live-portal-'+op+'="'+p.object+'"]');
  const box=()=>q('[data-portal-seconds="'+first.object+'"]');
  const verify=(pass,msg)=>{if(!pass) throw Error(msg);};
  const result={ok:false};
  const wait=async(test,msg)=>{
    const until=performance.now()+9000;
    while(!test()){
      if(performance.now()>until)throw Error(msg);
      await new Promise(r=>setTimeout(r,24));
    }
  };
  const read=async()=>{
    const s=await window.__TAURI__.core.invoke('get_portals');
    verify(s.ok && s.world_session===expected.world_session && s.pid===expected.pid,'当前世界已变化');
    return s;
  };
  const pair=async()=>{
    const s=await read();
    verify(s.portal_count===2 && expected.portals.every(t=>
      s.portals.some(r=>r.object===t.object&&r.serial===t.serial&&r.col===t.col&&r.row===t.row)),'测试门已变化');
    return [first,second].map(t=>s.portals.find(r=>r.serial===t.serial));
  };
  const run=async()=>{
    await wait(()=>window.CTWLive&&window.navigate,'界面未就绪');
    window.navigate('magic','portals');
    await window.CTWLive.refresh();
    await wait(()=>ctl('set')&&!ctl('set').disabled,'列表未加载');
    const initial=await pair();
    result.display=q('#portal-rows').innerText.slice(0,160);
    verify(expected.portals.every(t=>result.display.includes('('+t.col+', '+t.row+')')),'坐标未显示');
    box().value='132';
    box().dispatchEvent(new Event('input',{bubbles:true}));
    ctl('set').click();
    await wait(()=>ctl('add')&&!ctl('add').disabled,'设置超时');
    result.set=(await pair())[0].timer;
    verify(Math.abs(result.set-132)<1,'设置未生效');
    ctl('add').click();
    await wait(()=>ctl('lock')&&!ctl('lock').disabled,'加时超时');
    result.added=(await pair())[0].timer;
    verify(Math.abs(result.added-192)<1.5,'加时未生效');
    ctl('lock').click();
    await wait(()=>ctl('lock')?.getAttribute('aria-checked')==='true'&&!ctl('lock').disabled,'锁定未显示');
    const start=(await pair())[0].timer;
    await new Promise(r=>setTimeout(r,1150));
    const held=await pair();
    result.held=[start,held[0].timer];
    result.other=[initial[1].timer,held[1].timer];
    verify(held[0].locked && Math.abs(start-held[0].timer)<0.7,'锁定丢失');
    verify(!held[1].locked&&initial[1].timer-held[1].timer>0.7&&initial[1].timer-held[1].timer<5,'第二扇计时异常');
    ctl('lock').click();
    await wait(()=>ctl('lock')?.getAttribute('aria-checked')==='false'&&!ctl('lock').disabled,'解锁未显示');
    verify(!(await pair())[0].locked,'解锁未生效');
    q('[data-live-portal-close-all]').click();
    const confirm=q('[data-live-portal-close-all-confirm]');
    verify(confirm&&q('[role="dialog"]').innerText.includes('2 个魔法门'),'关闭名单有误');
    await pair();
    confirm.click();
    await wait(()=>q('#portal-rows .empty-state')?.textContent.includes('没有活动'),'关闭全部未清空');
    const done=await read();
    result.after=done.portal_count;
    verify(done.empty&&done.portal_count===0,'名单仍有测试门');
    result.ok=true;
  };
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{
    result.error=e.message;
    result.toast=q('#toast-root')?.innerText;
    result.place=q('#portal-list-status')?.textContent;
  }).finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(result);}),{once:true});
})();
