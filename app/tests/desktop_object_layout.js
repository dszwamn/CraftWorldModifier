(() => {
  if(window!==window.top)return;
  const q=s=>document.querySelector(s),el=k=>q('#sr-'+k),ot=k=>q('#ot-'+k),saved=k=>q('#saved-'+k),result={ok:false,checks:0};
  const check=(v,m)=>{if(!v)throw Error(m);result.checks++;};
  const wait=async(f,m)=>{const t=performance.now();while(!f()){if(performance.now()-t>18000)throw Error(m+' '+(ot('status')?.innerText||el('status')?.textContent||el('foot')?.textContent));await new Promise(r=>setTimeout(r,60));}};
  const change=(b,v,kind='change')=>{b.value=v;b.dispatchEvent(new Event(kind,{bubbles:true}));};
  const fit=()=>q('.dialog').scrollWidth<=q('.dialog').clientWidth+1&&q('.dialog').scrollHeight<=q('.dialog').clientHeight+1;
  async function live(){
    window.navigate('map','entities');await window.CTWLive.refresh();
    const open=()=>q('[data-entity-layout="dragon_egg"]');
    await wait(open,'live entry');
    check(!q('[data-entity-create]')&&!q('[data-entity-batch]'),'no live spawn');
    open().click();await wait(()=>el('entity')&&!el('entity').disabled,'live');
    check(el('entity').value==='dragon_egg'&&el('entity').options.length===57,'catalog');
    const act=()=>q('[data-sr-plan="layout"]');
    change(el('x'),0,'input');change(el('y'),0,'input');change(el('count'),4,'input');act().click();
    await wait(()=>!act().disabled,'live trial');result.live=el('result').textContent;
    check(result.live.includes('未生成')&&fit()&&q('#sr-body tbody').children.length===4,'live trial '+el('status').innerText);
    change(el('entity'),'portal','input');act().click();await wait(()=>!act().disabled,'single only');
    check(el('status').textContent.includes('单个'),'singleton');
    el('read').click();await wait(()=>!el('reload').disabled,'re-read');
    check(el('diff').getAttribute('aria-pressed')==='true','anchor delta');
    q('[data-action="close-dialog"]').click();
  }
  async function saveLayout(n){
    const ss=k=>q('#ss-'+k),ready=m=>wait(()=>q('#ss-back:enabled'),m);
    const note=()=>ss('message')?.innerText||'';
    check(!ot('session').hidden&&ot('session').textContent.includes(n+' 个'),'ready '+n);
    const editor=q('#save-structures'),before=ot('list').innerText;
    ot('session').click();await ready('new layout');
    check(editor.inert&&ss('heading').innerText.includes('批量排布')&&ss('placement').hidden&&ss('export').hidden&&fit(),'layout '+note());
    ss('inspect').click();await ready('inspect');
    const rows=[...document.querySelectorAll('[data-layout-record]')];
    check(rows.length===n&&new Set(rows.map(v=>v.dataset.layoutRecord)).size===1,'same sample '+note());
    check(document.querySelectorAll('[data-layout-skipped="越界"]').length===4-n&&fit(),'skips');
    check(q('.ss-compare p').innerText.includes('计划 4 个'),'original request');
    q('#sc-back').click();
    ss('next').click();await ready('apply');
    check(!ss('undo').disabled&&ss('next').disabled&&ss('working').textContent.endsWith('objects.json'),'applied '+note());
    if(window.__diskOnly){
      check(!ss('placement').hidden&&ss('reopen-placement').hidden,'explicit world review');
      ss('placement').click();await ready('placement check');
      if(n===1)check(note().includes('跳过')&&!q('#slp-export')&&!ss('undo').disabled,'mixed layout '+note());
      else {
        check(q('#slp-export')&&fit(),'preview '+note());
        const copies=()=>[...document.querySelectorAll('[data-added-object]')].map(tr=>Number(tr.dataset.addedObject));
        const ids=copies();result.placed=ids;
        check(ids.length===4&&ids.every((v,i)=>v===ids[0]+i),'reserved IDs');
        check(q('.ss-placement .slp-info').textContent.includes('未验证')&&!q('#slp-path'),'no automatic export');
        q('#slp-export').click();
        await wait(()=>!q('#sc-back').disabled,'world pair');
        const saved=q('#slp-path')?.title;
        check(saved?.endsWith('game1.sav')&&q('#slp-export').hidden&&fit(),'export '+q('#slp-note').innerText);
        q('#sc-back').click();
        ss('list').click();await ready('retained');
        ss('reopen-placement').click();await ready('reopen world');
        check(q('#slp-path')?.title===saved&&q('#slp-export').hidden&&String(ids)===String(copies())&&fit(),'rebuild '+note());
        q('#sc-back').click();
      }
    }
    ss('list').click();await ready('list');
    const entry=[...document.querySelectorAll('[data-session]')].find(b=>b.closest('tr').textContent.includes('1 / 1'));
    check(entry?.closest('tr').innerText.includes('批量排布'),'reopen');
    entry.click();await ready('reopen');
    check(!ss('undo').disabled&&ss('export').hidden,'layout and slot export separate');
    ss('undo').click();await ready('undo');
    check(ss('next').textContent==='重做一步'&&ss('undo').disabled&&ss('placement').hidden,'undo '+note());
    ss('next').click();await ready('redo');
    ss('restore').click();await ready('restore');
    check(ss('undo').disabled&&ss('next').textContent==='重做一步','restore '+note());
    ss('back').click();
    check(!editor.inert&&ot('list').innerText===before&&document.activeElement===ot('session'),'preserved');
    result.layouts.push(n);
  }
  async function run(){
    await wait(()=>window.CTWLive&&window.__TAURI__?.core?.invoke,'init');
    const invoke=window.__TAURI__.core.invoke;
    if(!window.__diskOnly)await live();
    result.layouts=[];
    window.navigate('saves','maps');await window.CTWLive.refresh();
    const catalog=await invoke('get_save_manager_catalog');
    await wait(()=>saved('slot')?.options.length===catalog.slots.length,'slots');
    let selected;
    for(const [i,s] of catalog.slots.entries()){
      const f=s.files.find(v=>v.name==='game1.sav');if(!f)continue;
      const map=await invoke('get_offline_save_map',{profile:s.profile,slot:s.slot,file:f.name,size:f.size,modified_ms:f.modified_ms});
      if(!map.ok)continue;
      const source={profile:s.profile,slot:s.slot,file:f.name,size:f.size,modified_ms:f.modified_ms,sha256:map.sha256};
      const v=await invoke('plan_saved_objects',{source,batch:null});
      const proto=v.types?.find(t=>t.examples&&!t.single&&(!window.__diskOnly||t.id==='dragon_egg'));
      if(proto){selected={map,source,i,f,proto};break;}
    }
    check(selected,'no prototypes');const {i,f,map,source,proto}=selected;
    change(saved('slot'),i);change(saved('file'),f.name);saved('load').click();
    await wait(()=>!saved('structures').disabled,'map');saved('structures').click();
    await wait(()=>el('main')&&!el('main').hidden,'structures');
    q('[data-sr-mode="objects"]').click();el('spawn').click();
    await wait(()=>ot('kind')?.options.length===57,'catalog');
    change(ot('kind'),'portal','input');check(ot('count').disabled&&ot('session').hidden,'single');
    change(ot('kind'),proto.id,'input');change(ot('count'),4,'input');
    change(ot('x'),map.width-1,'input');change(ot('y'),map.height-1,'input');
    ot('try').click();await wait(()=>!ot('try').disabled,'edge');
    result.edge=ot('status').textContent;
    check(ot('list').children.length===4&&q('#ot-list button[disabled]')&&ot('list').textContent.includes('越界'),'edge results '+result.edge);
    await saveLayout(1);
    change(ot('x'),0,'input');change(ot('y'),0,'input');check(!ot('list').children.length&&ot('session').hidden,'stale cleared');
    ot('try').click();await wait(()=>!ot('try').disabled,'whole');
    result.batch=ot('status').textContent;
    check(result.batch.includes('逐字节回退')&&ot('list').innerText.includes('显示框')&&fit(),'batch '+result.batch);
    await saveLayout(4);
    change(ot('spacing'),2,'input');
    check(ot('session').hidden&&!ot('list').children.length,'spacing invalidates session');
    ot('close').click();
    const p=(await invoke('get_save_structure_review',source)).report;
    const idx=p.objects.findIndex(o=>o.id===proto.id&&o.on_map&&!o.moving);
    q('[data-sr-pick="'+idx+'"]').click();el('nearest').click();
    check(!el('copy').disabled,'find nearest');el('copy').click();
    await wait(()=>!el('copy').disabled,'copy trial');
    check(el('whole-rehearsal')&&fit(),'whole '+el('foot').textContent);
    result.copy=el('whole-rehearsal').innerText;
    check(!window.__CTW_ERRORS.length,'runtime');result.ok=true;
  }
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{result.error=String(e?.message||e).slice(0,280);})
    .finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(result);}),{once:true});
})();
