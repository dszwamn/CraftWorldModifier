// Tauri test with a real read-only world and a temporary nickname book.
(() => {
  'use strict';
  if (window!==window.top) return;
  const result={ok:false,checks:0};
  const q=s=>document.querySelector(s);
  const t=s=>q(s)?.textContent||'';
  const check=(v,msg)=>{if(!v) throw Error(msg);result.checks++;};
  const wait=async (fn,msg)=>{
    const start=performance.now();
    while(!fn()){
      if (performance.now()-start>12000) throw Error(msg+' '+t('#alias-status')+' '+t('#history-tail'));
      await new Promise(done=>setTimeout(done,80));
    }
  };
  const change=v=>{
    q('#alias-value').value=v;
    q('#alias-value').dispatchEvent(new Event('input',{bubbles:true}));
  };
  async function run(){
    await wait(()=>window.CTWLive && window.__TAURI__?.core?.invoke,'initialization');
    const invoke=window.__TAURI__.core.invoke;
    window.navigate('creatures');
    await window.CTWLive.refresh();
    const status=await invoke('connection_status');
    check([27313933,27408575,27501645].includes(status.read_only_build),'need a read-only world');
    const before=await invoke('read_dwarves');
    const roster=before.dwarves;
    check(!before.skipped && roster.length>1 && roster.every(r=>r.name_key?.length===64),'incomplete roster');
    result.roster=roster.length;
    check(before.pid===status.pid && [before.world_session,before.roster_key].every(v=>/^[a-f0-9]{64}$/.test(v)),'missing roster identity');
    check(['heal','feed'].every(name=>q('[data-action="'+name+'"]')?.disabled),'read-only bulk care');
    check(['edit-dwarf','heal-one','feed-one'].every(name=>!q('[data-action="'+name+'"]')?.getClientRects().length),'read-only personal care');
    const row=roster[0], alias='验收昵称 · 甲';
    const open='[data-local-alias]';
    const title='#creature-inspector .dwarf-title h2';
    const undo='footer [data-action="undo"]',redo='footer [data-action="redo"]';
    const hist=()=>invoke('get_operation_history_state');
    await wait(()=>q(open)&&!q(open).disabled,'no nickname command');
    q('tr[data-dwarf="0"]').click();
    check(t(title)===row.native_name,'native name');
    q(open).click();
    check(!q('[data-action="edit-dwarf-confirm"]') && q('#alias-save').disabled,'isolated form');
    change(roster[1].native_name);
    check(q('#alias-save').disabled && t('#alias-status').includes('使用'),'conflict');
    change('长'.repeat(49));
    check(q('#alias-save').disabled && t('#alias-status').includes('48'),'length');
    change(alias);
    check(!q('#alias-save').disabled,'valid alias');
    q('#alias-save').click();
    await wait(()=>!q('#dwarf-alias') && t(title)===alias && !q(undo).disabled,'initial save');
    const updated=await invoke('read_dwarves');
    check(updated.roster_key===before.roster_key && updated.world_session===before.world_session,'alias changed roster identity');
    const after=updated.dwarves;
    check(after[0].native_name===row.native_name && after[0].name===alias,'unexpected name');
    check(after.slice(1).every(r=>r.name===r.native_name),'wrong worker');
    check((await hist()).history_count===1,'history count');
    for (const [identity,expected] of [[row.name_key,''],[roster[1].name_key,alias]]) {
      const stale=await invoke('set_dwarf_name',{index:row.index,identity,expected,name:'wrong worker'});
      check(!stale.ok,'stale alias accepted');
    }
    check((await hist()).history_count===1,'history after rejected requests');
    q(undo).click();
    await wait(()=>t(title)===row.native_name && !q(redo).disabled,'undo');
    const undone=await hist();
    check(undone.history_count===1 && undone.redo?.kind==='name' && !undone.undo,'nested history on undo');
    q(redo).click();
    await wait(()=>t(title)===alias && !q(undo).disabled,'redo');
    const redone=await hist();
    check(redone.history_count===1 && redone.undo?.kind==='name' && !redone.redo,'nested history on redo');
    q(open).click();
    check(q('#alias-value').value===alias,'prefill alias');
    q('#alias-reset').click();
    check(q('#alias-value').value==='' && !q('#alias-save').disabled,'reset form');
    q('#alias-save').click();
    await wait(()=>!q('#dwarf-alias') && t(title)===row.native_name,'return to native');
    check((await hist()).history_count===2,'restore history');
    check(!window.__CTW_ERRORS?.length,'page errors');
    check((await invoke('connection_status')).read_only_build===status.read_only_build,'read-only changed');
    result.ok=true;
  }
  document.addEventListener('DOMContentLoaded',()=>{
    run().catch(e=>{result.error=String(e?.message||e).slice(0,180);})
      .finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(result);});
  },{once:true});
})();
