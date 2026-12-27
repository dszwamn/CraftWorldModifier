// Real IPC and isolated world files. The running roster is never requested.
(() => {
  'use strict';
  if(window!==window.top)return;
  const q=s=>document.querySelector(s),all=s=>Array.from(document.querySelectorAll(s)),el=k=>q('#rp-'+k);
  const result={ok:false,checks:0},status=()=>el('status')?.textContent||q('#srd-status')?.textContent||'';
  const check=(b,m)=>{if(!b)throw Error(m+' '+status());result.checks++;};
  const set=(node,v,kind='change')=>{node.value=String(v);node.dispatchEvent(new Event(kind,{bubbles:true}));};
  const fits=()=>[q('.dialog'),...all('.dialog .btn,.dialog .rp-line,.srd-toolbar')].every(n=>n.scrollWidth<=n.clientWidth+1&&n.scrollHeight<=n.clientHeight+1);
  const wait=async(f,m)=>{
    const start=performance.now();
    while(!f()){
      if(performance.now()-start>17000)throw Error(m+' '+status());
      await new Promise(done=>setTimeout(done,60));
    }
  };
  async function run(){
    await wait(()=>window.CTWLive&&window.__TAURI__?.core?.invoke,'initialization');
    const invoke=window.__TAURI__.core.invoke;
    const catalog=await invoke('get_save_manager_catalog');
    const i=catalog.slots.findIndex(s=>s.files.some(f=>f.name==='game2.sav'));
    check(i>=0,'need a multi-world save');
    const {profile,slot}=catalog.slots[i];
    const get=file=>invoke('get_offline_save_data',{profile,slot,file,include_zero:true});
    const main=await get('game1.sav'),data=await get('game2.sav');
    const source={profile,slot,file:data.file,sha256:data.sha256};
    const roster=await invoke('read_saved_residents',{source});
    check(roster.ok&&roster.rows.length>=2&&roster.read_only&&roster.file===data.file,'secondary roster');
    const current=roster.rows.find(r=>r.skills.length);
    check(current&&current.equipment.length===8,'eligible resident');
    check(!(await invoke('read_saved_residents',{source:{...source,sha256:main.sha256}})).ok,'wrong source digest');
    const args={source,serial:current.serial};
    const before=await invoke('read_saved_resident_plan',args);
    check(before.ok&&before.pid===null&&before.name_key===current.name_key&&before.frame.slots.length===8,'save identity');
    check(!(await invoke('read_saved_resident_plan',{...args,serial:0})).ok,'unknown person');
    window.navigate('saves');
    await window.CTWLive.refresh();
    await wait(()=>q('[data-live-slot="'+i+'"]'),'slot');
    q('[data-live-slot="'+i+'"]').click();
    window.navigate('saves','inventory');
    await wait(()=>q('#offline-residents:enabled'),'entry');
    check(!q('#saved-residents')&&q('#offline-world').value==='game1.sav','deferred roster');
    set(q('#offline-world'),data.file);
    check(q('#offline-residents').disabled,'clear previous world');
    await wait(()=>q('#offline-residents:enabled'),'new world');
    q('#offline-residents').click();
    await wait(()=>q('[data-srd-pick]'),'load roster');
    check(all('[data-srd-pick]').length===roster.rows.length&&q('#srd-world').textContent.includes(data.file),'file');
    check(!q('#srd-details header')&&q('#srd-plan').disabled&&fits(),'no implicit selection');
    q('#srd-history').click();
    await wait(()=>q('#rd-kind:enabled'),'adjacent census');
    check(q('#rd-total').textContent.includes('当前 '+roster.rows.length+' 人')&&q('#rd-use').disabled&&fits(),'no implicit backup selection');
    q('#rd-back').click();
    await wait(()=>q('#srd-plan')&&q('[data-srd-pick]'),'back from adjacent census');
    const saved=await invoke('read_saved_inhabitants',{source});
    check(saved.ok&&saved.read_only&&!saved.live&&saved.file===data.file&&saved.source_sha256===data.sha256,'secondary inhabitants');
    check(!(await invoke('read_saved_inhabitants',{source:{...source,sha256:main.sha256}})).ok,'refuse stale census');
    set(q('#srd-search'),'#'+current.serial,'input');
    check(all('[data-srd-pick]').length===1,'exact serial match');
    q('[data-srd-pick="'+current.serial+'"]').click();
    q('#srd-world-records').click();
    await wait(()=>q('#si-body')&&!q('#si-body').hidden,'world records');
    check(fits()&&q('#si-world').textContent.includes(data.file)&&q('#si-only').disabled===!saved.backup.ok,'inhabitants layout');
    check(['pets','houses','doors'].every((k,j)=>Number(all('#si-totals b')[j].textContent)===saved.data[k].length),'record counts');
    q('#si-back').click();
    await wait(()=>q('[data-srd-pick][aria-pressed=true]'),'back from world records');
    check(q('#srd-search').value==='#'+current.serial&&fits(),'saved search preserved');
    q('[data-srd-pick="'+current.serial+'"]').click();
    check(q('#srd-details header').textContent.includes(current.name)&&all('.srd-gear>div').length===8,'detail');
    set(q('#srd-search'),'no_such_resident_#########','input');
    check(q('#srd-plan').disabled&&!q('#srd-details header')&&!q('[data-srd-pick]'),'stale selection');
    set(q('#srd-search'),current.skills[0].id,'input');
    q('[data-srd-pick="'+current.serial+'"]').click();
    check(fits(),'details fit');q('#srd-plan').click();
    await wait(()=>el('refresh')&&!el('refresh').disabled,'frame');
    check(el('observe').hidden&&el('copy').hidden&&el('verify').hidden&&el('review').disabled&&all('[data-rp-slot]').length===8,'no action yet');
    const skill=q('[data-rp-skill]:enabled');
    const id=skill.dataset.rpSkill,target=Number(skill.value)===0?12.5:0;
    const plan={skills:[[id,target]],equipment:[]};
    const input={...args,plan,stamp:before.stamp};
    const preview=await invoke('preview_saved_resident_plan',input);
    check(preview.ok&&preview.copy.verified_rollback&&preview.changes.length===1,'verified copy');
    check(preview.copy.document.source_sha256===data.sha256&&preview.copy.document.serial===current.serial,'source and serial');
    const mixed=await invoke('preview_saved_resident_plan',{...input,plan:{skills:[[id,null]],equipment:[]}});
    check(mixed.ok&&mixed.copy?.document.format==='ctw-resident-copy/3'&&mixed.changes[0].op==='remove'&&
      mixed.copy.document.length_delta===-13-id.length&&mixed.copy.document.changes[0].after===null,'whole skill removal copy');
    check(!(await invoke('preview_saved_resident_plan',{...input,stamp:'stale'})).ok,'changed source stamp');
    check(!(await invoke('export_saved_resident_copy',{...input,revision:preview.revision,copy_revision:'stale'})).ok,'stale copy');
    const checkCopy=async()=>{
      await wait(()=>el('copy')&&!el('copy').hidden&&!el('copy').disabled,'copy preview');
      check(el('observe').hidden&&el('verify')&&!el('verify').disabled&&!el('trial').hidden&&!el('trial').disabled&&fits(),'copy layout');
      check(!el('keep').checked&&!el('keep').disabled&&el('keep').getClientRects().length===1,'keep original opt-in');
    };
    const testSlot=(doc,count)=>window.checkTrialFlow({button:el('trial'),host:q('#resident-plan'),
      before:doc.source_sha256,after:doc.copy_sha256,count,check,wait,fits});
    set(skill,target,'input');
    el('review').click();await checkCopy();
    el('export').click();await wait(()=>status().includes('方案已保存'),'plan saved');
    el('copy').click();await wait(()=>status().includes('已另存技能副本'),'exported');
    el('verify').click();await wait(()=>status().includes('副本与预览一致'),'verified');
    el('reset').click();
    check(el('copy').hidden&&el('verify').hidden&&el('trial').hidden&&el('export').disabled,'cleared');
    const transfer=new DataTransfer();
    transfer.items.add(new File([JSON.stringify(preview.copy.document)],'resident-project.json',{type:'application/json'}));
    el('file').files=transfer.files;el('file').dispatchEvent(new Event('change',{bubbles:true}));
    await checkCopy();
    check(Number(q('[data-rp-skill="'+id+'"]').value)===target,'replay target');
    q('[data-rp-toggle="'+id+'"]').click();
    check(el('copy').hidden,'changed edit');
    el('review').click();await checkCopy();
    check(!el('export').disabled&&q('[data-rp-skill="'+id+'"]').disabled,'removed skill can be exported');
    await testSlot(mixed.copy.document,1);
    el('keep').click();
    el('copy').click();await wait(()=>status().includes('已另存技能副本'),'export removed skill');
    check(status().includes('已保留原档'),'removal baseline');
    result.removed=mixed.copy.document.copy_sha256;
    el('reset').click();
    check(!el('keep').checked&&el('keep').parentElement.hidden,'reset retention');
    check(!q('[data-rp-skill="'+id+'"]').disabled&&el('review').disabled,'undo removal');
    const offered=Array.from(el('choose').options,o=>o.value);
    const known=key=>roster.rows.some(r=>r.skills.some(s=>s.id===key));
    const absent=offered.find(key=>!known(key));
    if(absent){
      check(Array.from(el('choose').options).find(o=>o.value===absent).text.includes('仅方案'),'show missing reference before preview');
      set(el('choose'),absent);el('add').click();el('review').click();
      await wait(()=>status().includes('已核对'),'missing skill reference');
      check(el('copy').hidden&&!el('export').disabled&&el('help').textContent.includes('没有可参考'),'plan only when missing reference');
      el('reset').click();
    }
    for(const key of offered.filter(known)){
      const plan={skills:[[key,0]],equipment:[]};
      const added=await invoke('preview_saved_resident_plan',{...input,plan});
      if(!added.copy)continue;
      check(Array.from(el('choose').options).find(o=>o.value===key).text.includes('可核对'),'show available reference before preview');
      check(added.copy.document.length_delta===13+key.length&&added.copy.document.changes[0].before===null,'addition length');
      set(el('choose'),key);el('add').click();set(q('[data-rp-skill="'+key+'"]'),0,'input');
      el('review').click();await checkCopy();
      el('reset').click();
      const replay=new DataTransfer();
      replay.items.add(new File([JSON.stringify(added.copy.document)],'resident-project.json',{type:'application/json'}));
      el('file').files=replay.files;el('file').dispatchEvent(new Event('change',{bubbles:true}));
      await checkCopy();
      check(q('[data-rp-skill="'+key+'"]').value==='0','new zero skill after import');
      el('copy').click();await wait(()=>status().includes('已另存技能副本'),'export added skill');
      result.added={key,digest:added.copy.document.copy_sha256};
      break;
    }
    check(result.added&&absent,'secondary sample with both available and missing skills');
    el('back').click();
    await wait(()=>q('[data-srd-pick][aria-pressed="true"]'),'return to selected');
    check(q('[data-srd-pick][aria-pressed="true"]').dataset.srdPick===String(current.serial),'preserve identity');
    check(q('#srd-search').value===current.skills[0].id&&fits(),'preserve search');
    q('.dialog [data-action="close-dialog"]').click();
    set(q('#offline-world'),main.file);
    await wait(()=>q('#offline-residents:enabled'),'primary ready');
    const primary={profile,slot,file:main.file,sha256:main.sha256};
    const mainList=await invoke('read_saved_residents',{source:primary});
    const item=(r,key)=>r.equipment.find(g=>g.key===key).id;
    const wearer=mainList.rows.find(r=>item(r,'item_1')!==item(r,'item_2'));
    check(wearer&&wearer.name_key!==current.name_key,'primary accessories');
    const owner={source:primary,serial:wearer.serial};
    const frame=await invoke('read_saved_resident_plan',owner);
    check(frame.frame.pack?.carried===wearer.carried.length&&frame.frame.pack?.base===wearer.capacity.base,'source capacity');
    const left=item(wearer,'item_1')||null,right=item(wearer,'item_2')||null;
    const exchange={skills:[],equipment:[['item_1',right],['item_2',left]]};
    const gear=await invoke('preview_saved_resident_plan',{...owner,stamp:frame.stamp,plan:exchange});
    check(gear.ok&&gear.copy?.document.format==='ctw-resident-copy/2'&&gear.copy.verified_rollback,'gear copy '+JSON.stringify(gear.copy_blocked));
    check(!gear.copy.document.inventory&&gear.rehearsal.stock.every(s=>s.available===s.remaining&&s.reuse===1),'zero stock cost');
    const gearDoc=JSON.stringify(gear.copy.document);
    check(!(await invoke('preview_saved_resident_plan',{...args,stamp:before.stamp,document:gearDoc})).ok,'refuse other world');
    const bad=JSON.parse(gearDoc);
    bad.inventory=[{id:left||right,before:0,after:1}];
    check(!(await invoke('preview_saved_resident_plan',{...owner,stamp:frame.stamp,document:JSON.stringify(bad)})).ok,'refuse unearned stock');
    q('#offline-residents').click();
    await wait(()=>q('[data-srd-pick="'+wearer.serial+'"]'),'primary roster');
    q('[data-srd-pick="'+wearer.serial+'"]').click();q('#srd-plan').click();
    await wait(()=>el('swap')&&!el('swap').hidden&&!el('swap').disabled,'swap');
    const slotValue=key=>q('[data-rp-slot="'+key+'"]').value||null;
    check(slotValue('item_1')===left&&slotValue('item_2')===right,'initial accessories');
    check(el('pack').textContent.includes('已带 '+wearer.carried.length+' · 预计容量 '+(wearer.capacity.total??'待核对'))&&fits(),'personal capacity');
    result.capacity=wearer.capacity;
    const bags=Object.keys(frame.frame.pack.bonuses).filter(id=>frame.frame.pack.bonuses[id]>0&&frame.frame.items[id]?.class==='item');
    check(bags.length>0&&!el('bags').hidden,'identified capacity gear');
    el('bags').click();
    for(const key of ['item_1','item_2']){
      const opts=all('[data-rp-slot="'+key+'"] option');
      check(opts.every(o=>!o.value||o.value===item(wearer,key)||bags.includes(o.value))&&
        bags.every(id=>opts.some(o=>o.value===id&&o.text.includes('容量 +'+frame.frame.pack.bonuses[id])&&
          o.text.includes('库存 '+(frame.equipment_stock[id]??'待核对')))),'filtered capacity stock '+key);
    }
    check(el('review').disabled&&slotValue('item_1')===left&&slotValue('item_2')===right&&fits(),'filter preserves current gear');
    result.bags=bags.map(id=>[id,frame.frame.pack.bonuses[id],frame.equipment_stock[id]]);
    el('swap').click();
    check(slotValue('item_1')===right&&slotValue('item_2')===left&&el('copy').hidden,'swapped, unconfirmed');
    check(!el('pack').textContent.includes('→'),'moving equipment does not add space');
    el('bags').click();
    check(slotValue('item_1')===right&&slotValue('item_2')===left,'show all preserves swap');
    el('review').click();await checkCopy();
    check(el('copy').textContent==='导出居民副本'&&el('help').textContent.includes('净变动 0 种'),'gear controls');
    el('stock').click();
    check(all('[data-rp-balance]').length===gear.rehearsal.stock.length&&fits(),'balanced swap');
    await testSlot(gear.copy.document,2);
    check(slotValue('item_1')===right&&slotValue('item_2')===left&&all('[data-rp-balance]').length===gear.rehearsal.stock.length,'gear plan retained');
    el('swap').click();
    check(el('copy').hidden&&el('review').disabled,'swap back');
    const importGear=new DataTransfer();
    importGear.items.add(new File([gearDoc],'resident-project.json',{type:'application/json'}));
    el('file').files=importGear.files;el('file').dispatchEvent(new Event('change',{bubbles:true}));
    await checkCopy();
    check(slotValue('item_1')===right&&slotValue('item_2')===left,'imported accessories');
    el('copy').click();await wait(()=>status().includes('已另存居民副本'),'exported gear');
    result.gear={serial:wearer.serial,original:main.sha256,copy:gear.copy.document.copy_sha256,left,right};
    q('.dialog [data-action="close-dialog"]').click();
    const found=new Set();
    for(const [pos,s] of catalog.slots.entries()){
      const disk=await invoke('get_offline_save_data',{slot:s.slot,profile:s.profile,include_zero:true,file:'game1.sav'});
      if(!disk.ok)continue;
      const sample=await invoke('read_saved_inhabitants',{source:{profile:s.profile,slot:s.slot,sha256:disk.sha256,file:'game1.sav'}});
      if(!sample.ok)continue;
      const which=['pets','houses','doors'].filter(k=>sample.data[k].length&&!found.has(k));
      if(!which.length)continue;
      window.navigate('saves');await window.CTWLive.refresh();
      await wait(()=>q('[data-live-slot="'+pos+'"]'),'slot with records');
      q('[data-live-slot="'+pos+'"]').click();
      window.navigate('saves','inventory');
      await wait(()=>q('#offline-residents:enabled'),'visible records');
      q('#offline-residents').click();
      await wait(()=>q('#srd-world-records:enabled'),'inhabitants button');
      q('#srd-world-records').click();
      await wait(()=>q('#si-body')&&!q('#si-body').hidden,'nonempty census');
      check(q('#si-world').title===disk.sha256&&fits(),'correct sample');
      for(const k of which){
        const obj=sample.data[k][0];
        set(q('#si-kind'),k);
        set(q('#si-find'),'#'+obj.serial,'input');
        check(q('.si-grid').textContent.includes(obj.id)&&q('.si-grid').textContent.includes(obj.col+', '+obj.row)&&fits(),'nonempty '+k);
        found.add(k);
      }
      q('.dialog [data-action="close-dialog"]').click();
      if(found.size===3)break;
    }
    result.nonempty=[...found];
    adjacent:for(const [pos,s] of catalog.slots.entries()){
      for(const file of s.files.filter(f=>/^game\d+\.sav$/i.test(f.name))){
        const disk=await invoke('get_offline_save_data',{slot:s.slot,profile:s.profile,include_zero:true,file:file.name});
        const ref={profile:s.profile,slot:s.slot,sha256:disk.sha256,file:file.name};
        const pair=await invoke('compare_saved_residents',{source:ref});
        if(!pair.ok)continue;
        const index=pair.residents.changes.findIndex(r=>r.kind==='skill'&&r.before!=null&&r.after!=null);
        if(index<0)continue;
        const row=pair.residents.changes[index];
        const who={source:ref,serial:row.serial};
        const snapshot=await invoke('read_saved_resident_plan',who);
        const proposal=await invoke('preview_saved_resident_plan',{...who,stamp:snapshot.stamp,document:null,
          plan:{skills:[[row.key,row.before]],equipment:[]}});
        if(!proposal.copy)continue;
        window.navigate('saves');await window.CTWLive.refresh();
        await wait(()=>q('[data-live-slot="'+pos+'"]'),'backup slot');
        q('[data-live-slot="'+pos+'"]').click();window.navigate('saves','inventory');
        await wait(()=>q('#offline-residents:enabled'),'backup residents');
        if(q('#offline-world').value!==file.name)set(q('#offline-world'),file.name);
        await wait(()=>q('#offline-residents:enabled'),'changed world');
        q('#offline-residents').click();await wait(()=>q('#srd-history:enabled'),'comparison button');
        q('#srd-history').click();await wait(()=>q('#rd-kind:enabled'),'census available');
        set(q('#rd-search'),'#'+row.serial,'input');set(q('#rd-kind'),'skill');
        const picked=q('[data-rd-pick="'+index+'"]');
        check(picked&&!picked.checked&&q('#rd-total').title.includes(pair.backup_sha256),'exact backup');
        picked.click();check(!q('#rd-use').disabled&&fits(),'select one');
        q('#rd-use').click();await checkCopy();
        check(Number(q('[data-rp-skill="'+row.key+'"]').value)===row.before,'backup target');
        await testSlot(proposal.copy.document,1);
        result.adjacent={file:file.name,serial:row.serial,field:row.key,from:row.after,to:row.before};
        q('.dialog [data-action="close-dialog"]').click();
        break adjacent;
      }
    }
    window.navigate('saves');
    await wait(()=>q('[data-retained-project]:enabled'),'archive entry');
    q('[data-retained-project]').click();
    await wait(()=>q('#sp-choose'),'archive dialog');
    q('#sp-choose').click();
    await wait(()=>!q('#sp-choose').disabled,'reopen resident');
    const summary=q('#sp-summary').textContent;
    check(summary.includes('居民 1 人')&&summary.includes(data.file)&&summary.includes(result.removed)&&
      !/地图|库存|科技/.test(summary)&&!q('#sp-rehearse').disabled,'resident review '+q('#sp-status').textContent);
    q('#sp-rehearse').click();
    await wait(()=>!q('#sp-choose').disabled,'temporary resident rollback');
    check(q('#sp-status').textContent.includes('逐字节一致')&&fits(),'rehearsal '+q('#sp-status').textContent);
    q('#sp-inspect').click();
    await wait(()=>q('#sc-back')||!q('#sp-choose').disabled,'inspect removed skill');
    check(q('#sc-back')&&all('[data-sc-state="0"]').length===1&&all('[data-sc-state]').length===1&&
      q('[data-sc-state]').textContent.includes(id),'matched skill '+q('#sp-status').textContent);
    check((await get(data.file)).sha256===data.sha256&&(await get(main.file)).sha256===main.sha256,'no changes to either source');
    check(!window.__CTW_ERRORS?.length,'IPC errors');
    result.ok=true;result.file=data.file;result.original=data.sha256;result.copy=preview.copy.document.copy_sha256;
    result.serial=current.serial;result.id=id;result.value=target;
  }
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{result.error=String(e?.message||e).slice(0,300);})
    .finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(result);}),{once:true});
})();
