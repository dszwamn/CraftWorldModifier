(() => {
  if(window!==window.top)return;
  const q=s=>document.querySelector(s),el=k=>q('#sr-'+k),saved=k=>q('#saved-'+k),result={ok:false,checks:0};
  const check=(v,m)=>{if(!v)throw Error(m);result.checks++;};
  const wait=async(f,m)=>{const t=performance.now();while(!f()){if(performance.now()-t>18000)throw Error(m+' '+el('foot')?.textContent);await new Promise(r=>setTimeout(r,60));}};
  const change=(b,v)=>{b.value=v;b.dispatchEvent(new Event('change',{bubbles:true}));};
  async function run(){
    await wait(()=>window.CTWLive&&window.__TAURI__?.core?.invoke,'init');
    const invoke=window.__TAURI__.core.invoke;
    window.navigate('saves','maps');await window.CTWLive.refresh();
    const catalog=await invoke('get_save_manager_catalog');
    await wait(()=>saved('slot')?.options.length===catalog.slots.length,'slots');
    let chosen=null;
    for(const [idx,s] of catalog.slots.entries()){
      const f=s.files.find(f=>f.name==='game1.sav');if(!f)continue;
      const map=await invoke('get_offline_save_map',{profile:s.profile,slot:s.slot,file:f.name,size:f.size,modified_ms:f.modified_ms});
      if(!map.ok)continue;
      const source={profile:s.profile,slot:s.slot,file:f.name,size:f.size,modified_ms:f.modified_ms,sha256:map.sha256};
      const r=await invoke('get_save_structure_review',source);
      const gate=r?.report?.objects.find(o=>o.id==='portal');if(!gate)continue;
      const v=await invoke('review_saved_gate',{source,serial:gate.serial});
      check(v.ok&&v.gate.parts.length===5&&v.live===false&&v.read_only&&v.game_active===null,'gate response');
      if(!chosen||v.project)chosen={idx,s,f,source,v};if(v.project)break;
    }
    check(!!chosen,'need portal');
    const {idx,f,source,v}=chosen;
    change(saved('slot'),idx);change(saved('file'),f.name);saved('load').click();
    await wait(()=>!saved('structures').disabled,'map');saved('structures').click();
    await wait(()=>el('main')&&!el('main').hidden,'structure detail');
    q('[data-sr-mode="objects"]').click();change(el('filter'),'gate');
    q('#sr-list [data-sr-object]').click();
    check(el('gate-review')&&!el('gate-save'),'on demand');el('gate-review').click();
    await wait(()=>q('#sr-gate table'),'gate panel');
    check(q('#sr-gate tbody').children.length===5&&!el('gate').innerText.includes('undefined'),'parts');
    check(el('detail').scrollWidth<=el('detail').clientWidth+1,'gate fits');
    result.parts=v.installed;result.full=!!v.project;result.stock=v.inventory;
    if(v.project){
      check(!el('gate-keep').checked&&el('gate-approval').hidden,'explicit retain');
      el('gate-save').click();el('gate-cancel').click();
      check(el('gate-approval').hidden&&!el('gate-save').hidden,'cancel');
      const bad=await invoke('export_saved_gate_copy',{source,serial:v.gate.serial,revision:'changed',keep_original:false});
      check(!bad.ok,'stale revision');
      el('gate-save').click();el('gate-keep').click();el('gate-confirm').click();
      await wait(()=>el('foot').innerText.includes('副本已导出'),'export');
      check(el('gate-save').hidden&&!el('gate-check').disabled,'saved once');
      const again=await invoke('review_saved_gate',{source,serial:v.gate.serial});
      check(v.revision===again.revision,'source unchanged');
    }
    check(!window.__CTW_ERRORS.length,'runtime');result.ok=true;
  }
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{result.error=String(e?.message||e).slice(0,250);})
    .finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(result);}),{once:true});
})();
