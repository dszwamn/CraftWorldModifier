// Test personal plans with a real read-only world. Output is redirected to a temp dir.
(() => {
  'use strict';
  if(window!==window.top)return;
  const q=s=>document.querySelector(s),all=s=>Array.from(document.querySelectorAll(s)),el=k=>q('#rp-'+k);
  const message=()=>el('status')?.textContent||'';
  const info={ok:false,checks:0};
  const check=(v,m)=>{if(!v)throw Error(m);info.checks++;};
  const wait=async(fn,m)=>{
    const start=performance.now();
    while(!fn()){
      if(performance.now()-start>18000) throw Error(m+' '+message());
      await new Promise(done=>setTimeout(done,75));
    }
  };
  const change=(node,v,kind='change')=>{node.value=String(v);node.dispatchEvent(new Event(kind,{bubbles:true}));};
  const fits=()=>q('.dialog').scrollHeight<=q('.dialog').clientHeight+1 && q('.dialog').scrollWidth<=q('.dialog').clientWidth+1;
  async function run(){
    await wait(()=>window.CTWLive && window.__TAURI__?.core?.invoke,'initialization');
    const invoke=window.__TAURI__.core.invoke;
    check([27313933,27408575,27501645].includes((await invoke('connection_status')).read_only_build),'read-only world required');
    window.navigate('creatures');
    await window.CTWLive.refresh();
    await wait(()=>q('[data-resident-plan]:enabled'),'plan button');
    q('tr[data-dwarf="0"]').click();
    const roster=await invoke('read_dwarves');
    const row=roster.dwarves[0];
    const args={name_key:row.name_key};
    check(!roster.skipped && args.name_key.length===64,'worker identity');
    const before=await invoke('read_resident_plan',args);
    check(before.ok && before.read_only && before.name_key===row.name_key,'current frame '+before.error);
    check(before.frame.slots.length===8 && before.skill_options.length===14,'expected option catalog');
    const strip=q('.worker-actions');
    check(strip.scrollWidth<=strip.clientWidth+1 && all('.worker-actions .btn').every(n=>n.scrollWidth<=n.clientWidth+1),'buttons clipped');
    check(!q('#resident-plan'),'no automatic planning');
    q('[data-resident-plan]').click();
    await wait(()=>el('refresh') && !el('refresh').disabled,'read');
    check(all('[data-rp-slot]').length===8,'slots '+message());
    check(el('export').disabled && el('review').disabled && el('transfer').hidden && !q('#rp-diff div'),'unconfirmed initially');
    const first=q('[data-rp-skill]:enabled');
    check(!!first,'need a known skill');
    const id=first.dataset.rpSkill;
    const toggle=()=>q('[data-rp-toggle="'+id+'"]');
    toggle().click();
    check(q('[data-rp-skill="'+id+'"]').disabled && toggle().textContent==='恢复','remove');
    toggle().click();
    check(el('review').disabled,'undo removal');
    const extra=el('choose').value;
    el('add').click();
    check(!Array.from(el('choose').options).some(o=>o.value===extra),'duplicate prevention');
    const field=()=>q('[data-rp-skill="'+extra+'"]');
    change(field(),100001,'input');
    check(el('review').disabled,'upper limit');
    change(field(),0,'input');
    toggle().click();
    const gear=all('[data-rp-slot]:enabled').find(s=>s.options.length>=3);
    check(!!gear,'available equipment');
    const item=Array.from(gear.options).find(o=>o.value && o.value!==gear.value);
    const entry=before.frame.items[item.value];
    check(entry.class===before.frame.slots.find(s=>s.key===gear.dataset.rpSlot).class,'wrong equipment type');
    change(gear,item.value);
    check(!el('review').disabled && el('export').disabled && !q('#rp-diff div'),'staged only');
    el('review').click();
    await wait(()=>!el('refresh').disabled,'review');
    check(!el('export').disabled && all('#rp-diff div').length===3,'review '+message());
    check(el('apply').hidden && el('confirm').hidden,'current world stays read-only');
    check(['添加','移除','换装'].every(s=>el('diff').innerText.includes(s)),'action summary');
    check(fits(),'diff clipped '+q('.dialog').scrollHeight+'/'+q('.dialog').clientHeight);
    check(el('help').innerText.includes('副本已回退')&&!el('tabs').hidden,'resident rehearsal');
    const catalog=await invoke('get_dwarf_equipment_catalog');
    const matching=Object.values(catalog.by_index).filter(i=>i.id===item.value);
    check(matching.length===1 && Number.isInteger(matching[0].quantity),'stock in read-only catalog');
    const qty=matching[0].quantity;
    el('stock').click();
    const target=all('[data-rp-balance]').find(e=>e.dataset.rpBalance===item.value);
    check(target?.innerText.includes('库存 '+qty)&&target.innerText.includes('需取 1'),'selected stock '+target?.innerText);
    check(target.innerText.includes(qty?'预计余 '+(qty-1):'缺 1 件')&&fits(),'stock estimate');
    info.estimate={id:item.value,qty,balances:all('[data-rp-balance]').length};
    el('observe').click();
    await wait(()=>!el('refresh').disabled,'observe');
    check(all('[data-rp-result="1"]').length===3 && message().includes('仍为原值 3'),'read-only comparison '+message());
    check(fits()&&!el('export').disabled,'observed unchanged');
    el('changes').click();
    change(field(),12.5,'input');
    check(el('export').disabled && el('diff').hidden,'invalidate previous review');
    el('review').click();
    await wait(()=>!el('export').disabled,'second review');
    el('export').click();
    await wait(()=>!el('refresh').disabled,'export');
    check(message().includes('.json') && el('export').disabled,'plan file '+message());
    check(fits(),'export clipped');
    el('reset').click();
    check(!field() && el('review').disabled && el('export').disabled,'reset independent of game');
    const transfer=new DataTransfer();
    transfer.items.add(new File(['{"format":"broken"}'],'invalid.json',{type:'application/json'}));
    el('file').files=transfer.files;
    el('file').dispatchEvent(new Event('change',{bubbles:true}));
    await wait(()=>!el('refresh').disabled,'invalid import');
    check(message().includes('无效') && el('export').disabled && !field(),'reject malformed file');
    // Hand off goals in memory to an explicitly selected copy. Derive an
    // independent expected file using the destination's own stock balance.
    const saves=await invoke('get_save_manager_catalog');
    let chosen;
    for(const s of saves.slots){
      const data=await invoke('get_offline_save_data',{slot:s.slot,profile:s.profile,file:'game1.sav',include_zero:true});
      if(!data.ok)continue;
      const source={slot:s.slot,profile:s.profile,sha256:data.sha256,file:data.file};
      const roster=await invoke('read_saved_residents',{source});
      const person=roster.rows?.find(x=>x.skills.some(a=>before.skill_options.some(([key])=>key===a.id)));
      if(!person)continue;
      const dest={source,serial:person.serial};
      const frame=await invoke('read_saved_resident_plan',dest);
      if(!frame.ok)continue;
      const skill=person.skills.find(a=>before.skill_options.some(([key])=>key===a.id)).id;
      for(const slot of frame.frame.slots){
        const live=before.frame.slots.find(v=>v.key===slot.key);
        if(slot.unavailable||!live||live.unavailable||frame.reserved_slots.includes(slot.key))continue;
        const item=data.entries.find(v=>v.quantity>0&&v.id!==slot.current&&v.id!==live.current&&
          frame.frame.items[v.id]?.class===slot.class&&before.frame.items[v.id]?.class===slot.class);
        if(!item&&(!slot.current||!live.current))continue;
        const plan={skills:[[skill,777]],equipment:[[slot.key,item?.id||null]]};
        const proof=await invoke('preview_saved_resident_plan',{...dest,stamp:frame.stamp,plan,document:null});
        if(!proof.ok||!proof.copy?.document.inventory?.length||proof.changes.length!==2)continue;
        chosen={s,skill,slot,plan,person,proof,source};break;
      }
      if(chosen)break;
    }
    check(!!chosen,'need a resident and a compatible equipment change in one world');
    const {s,skill,slot,plan,person,proof,source}=chosen;
    const value=()=>q('[data-rp-skill="'+skill+'"]');
    if(!value()){change(el('choose'),skill);el('add').click();}
    change(value(),777,'input');change(q('[data-rp-slot="'+slot.key+'"]'),plan.equipment[0][1]||'');
    check(el('transfer').hidden,'no transfer before review');
    el('review').click();
    await wait(()=>!el('transfer').hidden&&!el('transfer').disabled,'confirmed for transfer');
    check(fits()&&all('#rp-diff div').length===2,'transfer button fits');
    const choose=async()=>{
      el('transfer').click();await wait(()=>q('#sb-source:enabled'),'choose target save');
      check(q('#sb-source').value===''&&q('#sb-choose .primary').disabled&&fits(),'no inferred world');
    };
    await choose();q('#sb-return').click();
    await wait(()=>el('transfer')&&!el('transfer').hidden&&!el('transfer').disabled,'restored live plan');
    check(value().value==='777'&&all('#rp-diff div').length===2,'return without adding targets');
    await choose();
    const opt=all('#sb-source option').find(o=>o.title===source.profile&&o.text.includes(source.file)&&
      o.text.startsWith('槽位 '+s.slot.slice(4)+' ·'));
    check(!!opt,'target in catalog');
    change(q('#sb-source'),opt.value);q('#sb-choose .primary').click();
    await wait(()=>q('[data-srd-pick="'+person.serial+'"]'),'select destination');
    check(q('#srd-world').title===source.sha256&&q('#srd-plan').disabled&&!q('[data-srd-pick][aria-pressed="true"]')&&
      q('#srd-world-records').hidden&&fits(),'no inferred correspondence');
    q('[data-srd-pick="'+person.serial+'"]').click();q('#srd-plan').click();
    await wait(()=>el('trial')&&!el('trial').hidden&&!el('trial').disabled,'destination review');
    check(!el('transfer')&&el('observe').hidden&&value().value==='777'&&all('#rp-diff div').length===2&&fits(),'only selected edits');
    el('stock').click();
    for(const r of proof.rehearsal.stock){
      const balance=all('[data-rp-balance]').find(e=>e.dataset.rpBalance===r.id);
      check(balance?.innerText.includes('库存 '+r.available)&&balance.innerText.includes('预计余 '+r.remaining),'destination stock');
    }
    const doc=proof.copy.document;
    await window.checkTrialFlow({button:el('trial'),host:q('#resident-plan'),before:source.sha256,
      after:doc.copy_sha256,count:2+doc.inventory.length,check,wait,fits});
    info.transfer={file:source.file,skill,gear:slot.key,inventory:doc.inventory.length};
    const after=await invoke('read_resident_plan',args);
    check(before.stamp===after.stamp,'worker changed');
    check(!window.__CTW_ERRORS?.length,'frontend exceptions');
    info.catalog=Object.keys(before.frame.items).length;
    info.unresolved=before.frame.unresolved;
    info.ok=true;
  }
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{info.error=String(e?.message||e).slice(0,280);})
    .finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(info);}),{once:true});
})();
