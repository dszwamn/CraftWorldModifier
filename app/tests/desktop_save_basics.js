// Actual Tauri commands and a private profile. No runtime edit commands.
(() => {
  if(window!==window.top)return;
  const q=s=>document.querySelector(s),b=k=>q('#sp-'+k);
  const result={ok:false,checks:0};
  const status=()=>b('status')?.textContent||'';
  const check=(v,msg)=>{if(!v)throw Error(msg+' '+status());result.checks++;};
  async function wait(test,msg){
    const t=performance.now();
    while(!test()){
      if(performance.now()-t>16000)throw Error(msg+' '+status());
      await new Promise(done=>setTimeout(done,55));
    }
  }
  const click=async selector=>{
    await wait(()=>q(selector)&&!q(selector).disabled,selector);
    q(selector).click();
    await wait(()=>b('basics')&&!b('basics').disabled,'finish '+selector);
  };
  async function run(){
    await wait(()=>window.CTWLive&&window.__TAURI__?.core?.invoke,'init');
    const invoke=window.__TAURI__.core.invoke,slots=(await invoke('get_save_manager_catalog')).slots;
    let chosen;
    for(const [i,s] of slots.entries()){
      const d=await invoke('get_offline_save_data',{profile:s.profile,slot:s.slot,file:'game1.sav',include_zero:true});
      if(!d.ok||!d.technology?.length)continue;
      const source={profile:s.profile,slot:s.slot,file:d.file,sha256:d.sha256};
      const r=await invoke('plan_save_basics',{source,changes:[]});
      if(r.ok&&r.people.length>1&&r.cycle&&r.gold<1999999900&&r.mana>0&&r.thresholds?.length===40&&r.level<40&&r.production<9999&&r.people.some(p=>p.satiety<10)){
        chosen={i,r,d,source};break;
      }
    }
    check(chosen,'sample');
    const {i,r,d,source}=chosen;
    const item=d.entries.find(x=>x.id!=='money'&&x.quantity<1000000);
    const first=await invoke('preview_inventory_copy',{source,changes:[{id:item.id,before:item.quantity,after:item.quantity+1}]});
    check(first.ok&&first.verified_rollback,'inventory');
    const meta=slots[i].files.find(v=>v.name===source.file);
    const args={slot:source.slot,profile:source.profile,file:source.file,size:meta.size,modified_ms:meta.modified_ms};
    const map=await invoke('get_offline_save_map',args);
    check(map.ok&&map.sha256===source.sha256,'map');
    const grid=await invoke('preview_save_map_copy',{source:{...args,sha256:map.sha256},
      steps:[{layer:'explored',left:0,right:0,top:0,bottom:0,filter:'any',target:1-map.environment.explored[0]}]});
    check(grid.ok&&grid.project.cells===1,'exploration');
    window.CTWProjectPart(source,'map',grid.project);
    window.CTWProjectPart(source,'inventory',first.project);
    window.navigate('saves');await window.CTWLive.refresh();
    await wait(()=>q('[data-live-slot="'+i+'"]'),'slot');
    q('[data-live-slot="'+i+'"]').click();
    window.navigate('saves','inventory');
    await wait(()=>q('#offline-basics:enabled'),'world selection');
    await click('#offline-basics');
    await wait(()=>q('#sb-person'),'people');
    const fits=()=>q('.dialog').scrollHeight<=q('.dialog').clientHeight+1&&q('.dialog').scrollWidth<=q('.dialog').clientWidth+1;
    check(q('#sb-person').options.length===r.people.length&&b('check').disabled&&!q('#sb-list'),'default');
    check(fits(),'layout');
    await click('#sb-growth');
    const stage=async(field,n,op)=>{
      if(op)q('#sb-'+field+'-op').value=op;
      q('#sb-'+field).value=String(n);
      await click('[data-sb="'+field+'"][data-op="input"]');
    };
    check(fits()&&q('#sb-level')&&q('#sb-education'),'growth layout');
    await stage('maximum',r.mana/2,'set');
    await click('#sb-growth');
    const pairedReset='[data-sb="maximum"][data-op="reset"]';
    check(q(pairedReset)?.title.includes('一并恢复'),'lower cap offers paired reset');
    await click(pairedReset);
    check(!q('#sb-list')&&fits(),'restore both after clamping');
    await click('#sb-growth');
    await stage('maximum',r.maximum+37,'sync');
    check(q('#sb-list')?.textContent.includes('2 项')&&b('basic-view').textContent.includes('当前法力 '+(r.maximum+37)),'synchronized cap');
    await click('#sp-undo');check(!q('#sb-list'),'undo both');
    await click('#sp-redo');
    await click('[data-sb="level"][data-op="next"]');
    check(q('#sb-list').textContent.includes('4 项'),'level and xp');
    await stage('xp',50,'progress');
    for (const k of ['production','hardening','magic','education'])await stage(k,r[k]+1);
    check(q('#sb-list').textContent.includes('8 项')&&fits(),'progress and four skills');
    await click('#sb-growth');
    await click('[data-sb="gold"][data-value="100"]');
    check(q('#sp-basic-view').textContent.includes(String(r.gold+100))&&!b('check').disabled&&b('export').disabled,'gold draft');
    await click('[data-sb="mana"][data-op="zero"]');
    await click('[data-sb="time"][data-value="'+(r.time===360?300:360)+'"]');
    await click('[data-sb="satiety"][data-op="fill_all"]');
    const count=10+r.people.filter(p=>p.satiety<10).length;
    const changed=n=>q('#sb-list')?.textContent.includes(' '+n+' ');
    check(changed(count),'fields');
    await click('#sp-undo');check(changed(10),'undo group');
    await click('#sp-redo');check(changed(count),'redo group');
    q('#sb-list').click();
    check(q('#sp-basic-view tbody').rows.length===count&&fits(),'field table');
    q('#sb-list').click();
    b('tech').click();
    const idx=d.technology.findIndex(x=>x.state!==2);
    check(idx>=0,'tech node');
    q('[data-sp-row="'+idx+'"]').click();
    b('apply').click();
    check(b('changed').textContent.includes('1 项'),'tech staged');
    b('order').click();
    await wait(()=>b('recipes'),'saved definitions');
    check(!q('.sp-links')&&!b('recipes').checked,'links hidden by default');
    if(!b('recipes').parentElement.hidden){
      const staged=b('totals').textContent;
      b('show').value='all';
      b('show').dispatchEvent(new Event('change',{bubbles:true}));
      b('recipes').click();
      result.linked=document.querySelectorAll('.sp-links span').length;
      check(result.linked>0&&b('totals').textContent===staged,'links without changing targets');
      b('recipes').click();check(!q('.sp-links'),'collapse links');
    }
    b('back').click();
    check(!b('transfer').hidden,'matching origin');
    b('transfer').click();
    check(document.querySelectorAll('[data-sp-part]:checked').length===2&&fits(),'both parts');
    b('transfer-use').click();
    await wait(()=>!b('editor').hidden||b('transfer-hint')?.textContent.includes('变化'),'merged preview');
    check(b('map').textContent.includes('1 格')&&b('inventory').textContent.includes('1 项')&&!b('export').disabled,'combined');
    b('undo').click();
    check(b('map').disabled&&b('inventory').disabled&&b('changed').textContent.includes('1 项'),'undo both');
    b('redo').click();
    check(!b('map').disabled&&!b('inventory').disabled&&b('export').disabled,'redo both requires review');
    await click('#sp-check');
    check(!b('export').disabled,'preview');
    b('keep').click();
    await click('#sp-export');
    check(status().includes('save-project.json')&&status().includes('已保留原档')&&fits(),'publish');
    check((await invoke('plan_save_basics',{source,changes:[]})).gold===r.gold,'source unchanged');
    q('.dialog [data-action="close-dialog"]').click();
    window.navigate('saves');
    await wait(()=>q('[data-retained-project]:enabled'),'retained');
    q('[data-retained-project]').click();
    await wait(()=>b('choose'),'open');b('choose').click();
    await wait(()=>!b('choose').disabled,'load');
    check(b('summary').textContent.includes(d.sha256)&&!b('inspect').disabled,'retained digest');
    b('inspect').click();
    await wait(()=>q('#sc-kind')||!b('inspect').disabled,'compare');
    check(q('#sc-kind'),'compare result');
    q('#sc-kind').value='10';q('#sc-kind').dispatchEvent(new Event('change',{bubbles:true}));
    check(q('#sp-later tbody').textContent.includes('法力')&&q('#sp-later tbody').textContent.includes('饱食'),'daily outcome');
    check(['法力上限','等级','累计经验','生产率','硬化','法力技能','可教育性'].every(k=>q('#sp-later tbody').textContent.includes(k)),'growth comparison');
    q('#sc-kind').value='4';q('#sc-kind').dispatchEvent(new Event('change',{bubbles:true}));
    check(q('#sp-later tbody').rows.length===2&&q('#sp-later tbody').textContent.includes(String(r.gold+100)),'money counted once');
    for(const kind of [3,5]){
      q('#sc-kind').value=String(kind);q('#sc-kind').dispatchEvent(new Event('change',{bubbles:true}));
      check(q('#sp-later tbody').rows.length===1&&!q('#sp-later .empty-state'),'one map/tech row '+kind);
    }
    q('#sc-back').click();
    b('rehearse').click();await wait(()=>!b('choose').disabled,'rollback');
    check(status().includes('逐字节一致'),'rollback');
    check(!window.__CTW_ERRORS.length,'errors');
    result.changed=count;result.people=r.people.length;result.ok=true;
  }
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{result.error=String(e?.message||e).slice(0,260);})
    .finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(result);}),{once:true});
})();
