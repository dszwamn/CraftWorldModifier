// Use only the temporary snapshot roots installed by desktop_read_test.
(() => {
  'use strict';
  if(window!==window.top)return;
  const result={ok:false,checks:0,worlds:0,secondary:0,rows:0,backups:0,changes:0,waves:0,pandora:0,people:0,matched:0};
  const q=s=>document.querySelector(s),el=k=>q('#sc-'+k);
  const check=(ok,msg)=>{if(!ok)throw Error(msg);result.checks++;};
  const wait=async(fn,msg)=>{
    const t=performance.now();
    while(!fn()){
      if(performance.now()-t>20000)throw Error(msg+' '+el('status')?.textContent);
      await new Promise(done=>setTimeout(done,60));
    }
  };
  const set=(k,v,event='change')=>{el(k).value=String(v);el(k).dispatchEvent(new Event(event,{bubbles:true}));};
  const count=()=>Number(el('count').textContent.match(/共 (\d+) 条/)[1]);
  const fits=()=>[q('.dialog'),...document.querySelectorAll('.sc-tools,.sc-tools .btn')].every(n=>
    n.scrollWidth<=n.clientWidth+1&&n.scrollHeight<=n.clientHeight+1);
  async function run(){
    await wait(()=>window.CTWLive&&window.__TAURI__?.core?.invoke,'init');
    const invoke=window.__TAURI__.core.invoke,c=await invoke('get_save_manager_catalog');
    window.navigate('saves');await CTWLive.refresh();
    const entry=()=>q('[data-chronicle-log="slot"]');
    await wait(()=>entry()&&q('[data-live-slot="0"]'),'source');
    q('[data-live-slot="0"]').click();
    await wait(()=>!entry().disabled,'slot');
    entry().click();
    await wait(()=>el('world')&&!el('world').disabled,'worlds');
    const worlds=c.slots.flatMap(s=>CTWSaveWorlds(s).map(f=>({profile:s.profile,slot:s.slot,file:f.name,size:f.size,modified_ms:f.modified_ms})));
    check(el('world').options.length===worlds.length+1&&el('world').value==='1'&&el('body').hidden,'explicit read');
    for(const [i,world] of worlds.entries()){
      set('world',i+1);
      check(el('body').hidden&&!el('list').children.length&&el('world').selectedOptions[0].title===world.profile,'reset');
      el('read').click();
      await wait(()=>!el('read').disabled,'read');
      check(!el('body').hidden,el('status').textContent);
      const report=await invoke('read_saved_chronicle',{world});
      const {current,backup,common}=report;
      check(report.ok&&report.read_only&&!report.live&&!report.same_world_confirmed&&report.source.sha256===current.sha256,'evidence');
      check(count()===current.rows.length&&el('note').textContent.includes(current.sha256.slice(0,10))&&fits(),'layout and totals');
      result.rows+=count();result.worlds++;result.matched+=Number(current.roster_matches===true);
      if(world.file!=='game1.sav')result.secondary++;
      if(count()){
        check(Number(q('[data-sc-row]').dataset.scRow)===count(),'latest row');
        set('find','#1','input');
        check(count()===1&&q('[data-sc-row="1"]').textContent.includes(current.rows[0].id),'ordinal');
        set('find','','input');
      }
      for(const group of ['people','waves','pandora']){
        set('kind',group);
        const ids=report.types.filter(t=>t.group===group);
        const expected=current.rows.filter(e=>ids.some(t=>t.id===e.id&&t.standard===e.standard)).length;
        check(count()===expected&&el('list').querySelectorAll('[data-sc-row]').length===Math.min(50,expected),group);
        result[group]+=count();
      }
      set('kind','');
      if(backup){
        result.backups++;
        set('view','backup');check(count()===backup.rows.length&&el('note').textContent.includes(backup.sha256.slice(0,10)),'backup');
        set('view','changes');check(count()===current.rows.length+backup.rows.length-2*common,'tails');
        result.changes+=count();
      }
    }
    const stale=await invoke('read_saved_chronicle',{world:{...worlds[0],size:worlds[0].size+1}});
    check(!stale.ok&&stale.error.includes('变化'),'stale');
    el('refresh').click();await wait(()=>!el('refresh').disabled,'refresh');
    check(el('body').hidden&&!window.__CTW_ERRORS?.length,'clean refresh');
    result.ok=true;
  }
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{result.error=String(e?.message||e).slice(0,300);})
    .finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(result);}),{once:true});
})();
