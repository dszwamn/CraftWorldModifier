// Desktop verification reads the actual inventory and cancels both entry points.
// Never submit a disassembly or any quantity change in the user's world.
(()=>{
 if(window!==window.top)return;
 const result={ok:false,checks:0};
 const q=s=>document.querySelector(s);
 const wait=async(fn,msg)=>{
   const start=performance.now();
   while(!fn()){
     if(performance.now()-start>14000)throw Error(msg+' '+(q('#inventory-dismantle')?.innerText||'').slice(0,136));
     await new Promise(r=>setTimeout(r,40));
   }
 };
 const check=(ok,msg)=>{if(!ok)throw Error(msg);result.checks++;};
 let attempted=false;
 window.addEventListener('click',e=>{
   if(!e.target.closest('[data-ds-confirm],[data-confirm-items],[data-action="apply-item"]'))return;
   attempted=true;e.stopImmediatePropagation();e.preventDefault();
 },true);
 async function run(){
   await wait(()=>window.CTWLive&&window.navigate,'init');
   navigate('items');await CTWLive.refresh();
   result.version=window.__CTW_LIVE_VERSION;
   await wait(()=>q('#items-body tr[data-item]')&&q('[data-dismantle-open="batch"]'),'inventory');
   const api=window.__TAURI__.core.invoke;
   const current=await api('read_items',{});
   const rows=current.items.filter(r=>r.qty>0).map(({name_en,qty,slot})=>({name_en,slot,before:qty}));
   const ctx={pid:current.pid,world_session:current.world_session,catalog_token:current.catalog_token};
   const raw=await api('preview_inventory_dismantle',{...ctx,rows});
   check(raw.ok&&raw.rows.length===rows.length&&raw.max_step===32,raw.error||'rules');
   const eligible=raw.rows.filter(r=>r.allowed);
   result.total=rows.length;result.eligible=eligible.length;
   const chosen=['ladder','rusty_sceleton_saber','rusty_sceleton_heavy_mace','holey_boot']
     .map(name=>eligible.find(r=>r.name_en===name)).filter(Boolean);
   if(!chosen.length && eligible.length)chosen.push(eligible[0]);
   check(chosen.length>0,'need one in-stock dismantlable item');
   const blocked=raw.rows.find(r=>r.name_en==='coal')||raw.rows.find(r=>!r.allowed);
   if(blocked)chosen.push(blocked);
   const filter=q('#item-search');
   for(const r of chosen){
     filter.value=r.name_en;
     filter.dispatchEvent(new Event('input',{bubbles:true}));
     const find=()=>Array.from(document.querySelectorAll('#items-body tr[data-item]')).find(el=>el.querySelector('.item-cell small')?.textContent===r.name_en);
     await wait(find,'filter '+r.name_en);
     const line=find();line.querySelector('input[data-check]').click();
     if(r===chosen[0]){
       line.querySelector('.item-cell b').click();
       await wait(()=>q('[data-dismantle-open="single"]:enabled'),'single');
       q('[data-dismantle-open="single"]').click();
       await wait(()=>q('[data-ds-qty]'),'per item');
       check(document.querySelectorAll('[data-ds-qty]').length===1,'single row');
       check(q('[data-ds-qty]').value==='1','default');
       q('.ds-footer [data-ds-close]').click();
       await wait(()=>!q('#inventory-dismantle'),'close single');
     }
   }
   const bulk=q('[data-dismantle-open="batch"]');
   check(!bulk.disabled&&bulk.offsetWidth>0,'bulk button');
   bulk.click();
   await wait(()=>q('#inventory-dismantle [data-ds-confirm]:enabled'),'multi item');
   check(document.querySelectorAll('[data-ds-qty]').length===chosen.filter(o=>o.allowed).length,'across filters');
   if(blocked)check(!!q('.ds-skipped'),'exclusion');
   const dialog=q('#inventory-dismantle');
   check(dialog.clientWidth>=dialog.scrollWidth,'no horizontal overflow');
   q('[data-ds-set="all"]').click();
   for(const input of dialog.querySelectorAll('[data-ds-qty]'))check(input.value===input.max,'fill');
   result.preview=Array.from(dialog.querySelectorAll('.ds-item')).map(el=>el.innerText.replace(/\s+/g,' ').slice(0,102));
   q('#inventory-dismantle .ds-footer [data-ds-close]').click();
   await wait(()=>!q('#inventory-dismantle'),'close multi');
   check(!attempted&&!window.__CTW_ERRORS?.length,'no action or JS errors');
   result.ok=true;
 }
 document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{result.error=String(e?.message||e).slice(0,300);}).finally(()=>{
   document.title='CTW_TEST_RESULT:'+JSON.stringify(result);
 }),{once:true});
})();