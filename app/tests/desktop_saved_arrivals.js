// Isolated real snapshots and desktop commands. No resident is generated.
(() => {
  'use strict';
  if(window!==window.top)return;
  const result={ok:false,checks:0};
  const q=s=>document.querySelector(s),el=k=>q('#an-'+k);
  const check=(ok,message)=>{if(!ok)throw Error(message);result.checks++;};
  const wait=async(condition,message)=>{
    const start=performance.now();
    while(!condition()){
      if(performance.now()-start>40000)throw Error(message+' '+(el('status')||q('#rp-status')||q('#ar-note'))?.textContent);
      await new Promise(done=>setTimeout(done,70));
    }
  };
  const set=(id,text)=>{
    const n=q(id);n.value=text;n.dispatchEvent(new Event('input',{bubbles:true}));
  };
  const fits=()=>[q('.dialog'),...document.querySelectorAll('.dialog .btn,.an-line')].every(n=>
    n.scrollWidth<=n.clientWidth+1&&n.scrollHeight<=n.clientHeight+1);
  async function run(){
    await wait(()=>window.CTWLive&&window.__TAURI__?.core?.invoke,'startup');
    const invoke=window.__TAURI__.core.invoke;
    window.navigate('creatures');await CTWLive.refresh();
    await wait(()=>q('[data-dwarf-catalog]:not([hidden])'),'catalog entry');
    q('[data-dwarf-catalog]').click();
    await wait(()=>q('#arrival-open'),'catalog');
    q('#arrival-open').click();
    set('#ar-gender','female');set('#ar-name','5');set('#ar-key0','miner');set('#ar-value0','22');
    q('#ar-files').click();
    await wait(()=>el('find')&&!el('find').disabled,'file list');
    check(!el('list').children.length&&el('use').disabled&&el('read').disabled,'no implicit roster access');
    el('find').click();
    await wait(()=>!el('find').disabled,'compare all');
    result.summary=el('status').textContent;
    check(fits()&&el('use').disabled,'no automatic selection');
    const entry=q('[data-an-pick]');
    if(!entry){
      check(result.summary.includes('仅当前 0 条')&&!result.summary.includes('未通过'),'no sample '+result.summary);
      result.empty=true;result.ok=true;return;
    }
    const first=[...document.querySelectorAll('[data-an-pick]')].find(b=>b.textContent.includes('相符'))||entry;
    first.click();
    check(!q('[data-an-skill]').checked&&el('use').disabled&&fits(),'hand select');
    const catalog=await invoke('get_save_manager_catalog');
    const rows=catalog.slots.flatMap(s=>window.CTWSaveWorlds(s).map(f=>({profile:s.profile,slot:s.slot,file:f.name,size:f.size,modified_ms:f.modified_ms})));
    const world=rows[Number(el('world').value)];
    const args={world,name:{gender:'female',index:5},skills:[{id:'miner',value:22}],selection:null};
    const r=await invoke('review_saved_arrival',args);
    const p=r.rows.find(v=>first.textContent.includes('#'+v.serial));
    check(!!p&&p.skills[0].changed&&!r.selection&&r.read_only&&r.same_world_confirmed===false,'arrival result');
    check(Array.isArray(p.arrival_days)&&el('detail').textContent.includes('日志中同姓名编号')===!!p.arrival_days.length,'arrival evidence');
    result.arrivalDays=p.arrival_days;
    const selection={serial:p.serial,stamp:r.stamp,fields:[0]};
    for(const bad of [{...selection,stamp:'broken'},{...selection,fields:[0,0]},{...selection,serial:0}]){
      check(!(await invoke('review_saved_arrival',{...args,selection:bad})).ok,'invalid selection');
    }
    check(!(await invoke('review_saved_arrival',{...args,selection,skills:[{id:'miner',value:23}]})).ok,'changed goal');
    const who={source:r.source,serial:p.serial};
    const state=await invoke('read_saved_resident_plan',who);
    const plan=await invoke('preview_saved_resident_plan',{...who,stamp:state.stamp,plan:{skills:[['miner',22]],equipment:[]}});
    check(plan.ok&&!!plan.copy&&plan.changes.length===1,'individual preview');
    q('[data-an-skill]').click();
    check(!el('use').disabled,'explicit review');
    el('use').click();
    await wait(()=>q('#rp-trial:not([hidden]):enabled'),'individual trial');
    check(Number(q('[data-rp-skill="miner"]').value)===22,'target skill');
    const doc=plan.copy.document;
    await window.checkTrialFlow({button:q('#rp-trial'),host:q('#resident-plan'),before:doc.source_sha256,after:doc.copy_sha256,
      count:1,check,wait,fits});
    q('#rp-back').click();
    await wait(()=>el('world')&&!el('world').disabled,'back to observations');
    check(el('world').value!==''&&el('use').disabled,'must re-read source');
    el('back').click();
    check(q('#ar-name').value==='5'&&q('#ar-key0').value==='miner'&&q('#ar-value0').value==='22','plan retained');
    check(!window.__CTW_ERRORS?.length,'no runtime errors');
    Object.assign(result,{ok:true,slot:world.slot,file:world.file,serial:p.serial,exact:p.exact,source:r.source.sha256,copy:doc.copy_sha256});
  }
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{result.error=String(e?.message||e).slice(0,405);})
    .finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(result);}),{once:true});
})();
