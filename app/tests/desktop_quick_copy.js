// Uses run_desktop's disposable config path. Never invoke game or save-slot writes.
(() => {
  'use strict';
  if (window !== window.top) return;
  const q=s=>document.querySelector(s), all=s=>Array.from(document.querySelectorAll(s));
  const ic=k=>q('#ic-'+k), msg=()=>ic('status')?.textContent||'';
  const button=()=>q('[data-inv-open="quick"]');
  const result={ok:false,checks:0};
  const check=(v,m)=>{if(!v)throw Error(m);result.checks++;};
  const wait=async(fn,m)=>{
    const start=performance.now();
    while(!fn()){
      if(performance.now()-start>24000) throw Error(m+' '+msg());
      await new Promise(done=>setTimeout(done,75));
    }
  };
  const close=()=>q('.dialog-head [data-action="close-dialog"]').click();
  const fits=()=>all('.dialog,.ic-row,.ic-row .btn,#quick-panel .bulkbar').every(e=>
      !e.clientWidth || e.scrollHeight<=e.clientHeight+1 && e.scrollWidth<=e.clientWidth+1);
  async function run(){
    await wait(()=>window.CTWLive&&window.__TAURI__?.core?.invoke,'boot');
    const invoke=window.__TAURI__.core.invoke;
    const catalog=await invoke('get_save_manager_catalog');
    const slots=catalog.slots.filter(s=>s.profile&&s.slot&&s.files?.some(f=>/^game\d+\.sav$/i.test(f.name)));
    const {profile,slot}=slots[0];
    const read=()=>invoke('get_offline_save_data',{profile,slot,include_zero:true});
    const orig=await read();
    check(orig.ok && orig.entries.length>3,'disk');
    const first=orig.entries.find(r=>r.quantity>0);
    const second=orig.entries.find(r=>!r.quantity&&r.id!==first.id);
    const settings=[{id:first.id,qty:0,lock:true},{id:second.id,qty:2026,lock:false}];
    const save=async row=>invoke('save_item_quick_setting',{name_en:row.id,qty:row.qty,lock:row.lock,title:row.id});
    for(const row of settings) check((await save(row)).ok,'temp settings');
    const source={profile,slot,file:orig.file,sha256:orig.sha256};
    const changes=orig.entries.filter(r=>settings.some(t=>t.id===r.id)).map(r=>
      ({id:r.id,before:r.quantity,after:settings.find(t=>t.id===r.id).qty}));
    const request={source,changes,quick:{all:true,entries:settings}};
    const preview=await invoke('preview_inventory_copy',request);
    check(preview.ok&&preview.verified_rollback,'whole quick '+preview.error);
    const floor={...request,quick:{...request.quick,minimum:true},changes:changes.filter(e=>e.after>e.before)};
    const floorReview=await invoke('preview_inventory_copy',floor);
    check(floorReview.ok&&floorReview.verified_rollback&&floorReview.project.changed===1&&
      floorReview.project.entries[0].id===second.id&&floorReview.project.entries[0].after===2026,'shortage only');
    check(!(await invoke('preview_inventory_copy',{...floor,changes})).ok,'floor rejects a reduction');
    const withOne={...floor,quick:{all:false,entries:[settings[1]]}};
    const exactReview=await invoke('preview_inventory_copy',withOne);
    const minReview=await invoke('preview_inventory_copy',{...withOne,quick:{...withOne.quick,minimum:true}});
    check(exactReview.ok&&minReview.ok&&exactReview.revision!==minReview.revision&&
      exactReview.project.copy_sha256===minReview.project.copy_sha256,'same output, different scopes');
    check(!(await invoke('export_inventory_copy',{...withOne,revision:minReview.revision})).ok,'stale floor and exact');
    check((await save({...settings[0],lock:false})).ok,'alter temp setting');
    const stale=await invoke('export_inventory_copy',{...request,revision:preview.revision});
    check(!stale.ok&&stale.error.includes('变化'),'stale lock rejection');
    check(!(await invoke('export_inventory_copy',{...floor,revision:floorReview.revision})).ok,'unchanged row still participates');
    check((await save(settings[0])).ok,'reset temp setting');
    const wrong=await invoke('preview_inventory_copy',{...request,changes:changes.slice(0,1)});
    check(!wrong.ok,'incomplete target set');
    window.navigate('items','quick');
    await window.CTWLive.refresh();
    await wait(()=>button()&&!button().disabled,'quick ready');
    check(button().textContent==='整份清单转副本' && fits(),'all route');
    const open=async (n,minimum=false)=>{
      button().click();
      await wait(()=>ic('source')?.options.length>1&&!ic('source').disabled,'choose slot');
      check(!ic('source').value&&ic('apply').disabled,'no implicit save');
      ic('source').value='1';ic('source').dispatchEvent(new Event('change',{bubbles:true}));
      await wait(()=>!ic('apply').disabled,'editable plan');
      check(all('[data-ic-row]').length===n && !q('[data-ic-row]:enabled') && ic('import').hidden,'scope');
      check(ic('mode').options.length===2&&ic('mode').value==='set'&&ic('qty').hidden&&fits(),'only reviewed target modes');
      if(minimum){
        check(all('[data-ic-gap="short"]').length===1 && all('[data-ic-gap="over"]').length===1,'target gaps');
        ic('mode').value='min';ic('mode').dispatchEvent(new Event('change',{bubbles:true}));
        check(msg().includes('需补 1 项')&&msg().includes('保留 1 项')&&fits(),'floor summary');
      }
      const expected=minimum?1:n;
      ic('apply').click();
      check(ic('changed').textContent==='变更 '+expected+' 项'&&ic('mode').disabled&&ic('export').disabled,'staged');
      ic('undo').click();
      check(ic('changed').textContent==='变更 0 项'&&ic('check').disabled,'undo');
      ic('redo').click();ic('check').click();
      await wait(()=>!ic('export').disabled,'review');
      check(all('tr.ic-edit').length===expected&&msg().includes('已复核 '+expected+' 项'),'approved scope');
      ic('export').click();
      await wait(()=>msg().includes('已导出 '+expected+' 项'),'export');
      check(ic('export').disabled&&fits(),'single export');
      close();
    };
    await open(2);
    await open(2,true);
    const select=all('[data-common-item]').find(r=>r.dataset.commonItem===second.id);
    select.click();
    check(button().textContent==='所选转副本（1）','selected route');
    await open(1);
    const after=await read();
    check(after.sha256===orig.sha256,'unchanged source');
    check(!window.__CTW_ERRORS?.length,'page errors');
    Object.assign(result,{ok:true,source:orig.sha256,targets:settings,total:orig.chain_length});
  }
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{result.error=String(e?.message||e).slice(0,230);})
    .finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(result);}),{once:true});
})();
