// Tauri, private save tree, no game input. Check both ways into the dialog.
(() => {
  'use strict';
  if(window!==window.top)return;
  const q=s=>document.querySelector(s),all=s=>[...document.querySelectorAll(s)],el=k=>q('#gd-'+k);
  const out={ok:false,checks:0};
  const note=()=>el('note')?.textContent||q('#sb-choose [role=status]')?.textContent||'';
  const check=(v,msg)=>{if(!v)throw Error(msg+' / '+note());out.checks++;};
  const wait=async(fn,msg)=>{
    const t=performance.now();
    while(!fn()){
      if(performance.now()-t>25000)throw Error(msg+' / '+note());
      await new Promise(resolve=>setTimeout(resolve,65));
    }
  };
  const set=(e,v,event='change')=>{e.value=String(v);e.dispatchEvent(new Event(event,{bubbles:true}));};
  const fits=()=>{
    const bad=all('.dialog,.gd-row,.dialog .btn,#gd-scroll,.offline-query,.spell-toolbar').filter(n=>n.clientWidth&&
      (n.scrollWidth>n.clientWidth+1||n.id!=='gd-scroll'&&n.scrollHeight>n.clientHeight+1));
    if(bad.length)out.bad=bad.map(n=>[n.id||n.className,n.clientWidth,n.scrollWidth,n.clientHeight,n.scrollHeight]);
    return !bad.length;
  };
  const ready=async(label,valid=true)=>{
    await wait(()=>q('#saved-drops:not([inert])'),label);
    if(valid)check(!el('note').classList.contains('gold')&&!el('panel').hidden&&fits(),label);
  };
  async function run(){
    await wait(()=>window.CTWLive&&window.__TAURI__?.core?.invoke,'startup');
    const invoke=window.__TAURI__.core.invoke;
    const catalog=await invoke('get_save_manager_catalog');
    let best=null;
    const worlds=catalog.slots.flatMap((s,i)=>window.CTWSaveWorlds(s).filter(f=>f.name==='game1.sav').map(f=>({s,i,f})));
    for(const {s,i,f} of worlds.sort((a,b)=>b.f.size-a.f.size)){
      const d=await invoke('get_offline_save_data',{slot:s.slot,profile:s.profile,file:f.name,include_zero:true});
      if(!d.ok)continue;
      const source={slot:s.slot,profile:s.profile,file:f.name,sha256:d.sha256};
      const r=await invoke('read_saved_drops',{source});
      if(!r.ok||r.data.ready<2)continue;
      if(!best||best.r.data.rows.length<r.data.rows.length)best={source,r,i};
      if(r.data.rows.length>3000)break;
    }
    check(best,'nonempty dynamic resource sample');
    const {source,r,i}=best,rows=r.data.rows;
    Object.assign(out,{size:rows.length,available:r.data.ready,radius:r.radius,slot:source.slot,source:source.sha256});
    window.navigate('magic');await window.CTWLive.refresh();
    await wait(()=>q('#saved-collect-open:enabled'),'magic');
    check(fits(),'spell toolbar');
    q('#saved-collect-open').click();
    await wait(()=>q('#sb-source:enabled'),'slot selection');
    const picker=q('#sb-source'),option=[...picker.options].find(o=>o.title===source.profile&&
      o.text.startsWith('槽位 '+source.slot.slice(4)+' ·')&&o.text.includes(source.file));
    check(option&&picker.value===''&&!q('#saved-drops'),'world is explicit');
    set(picker,option.value);q('#sb-choose .primary').click();
    await ready('read drops');
    check(el('world').title===source.sha256&&el('check').disabled&&el('export').hidden,'source, no initial selection');
    const first=rows.find(row=>!row.reason),selected=[first];
    set(el('query'),'#'+first.serial,'input');
    check(all('[data-gd-id]').length===1,'one result');
    q('[data-gd-id]').click();
    set(el('query'),'','input');
    if(rows.length>48){
      el('next').click();
      const box=all('[data-gd-id]:enabled').find(b=>!b.checked);
      if(box){
        selected.push(rows.find(r=>r.serial===Number(box.dataset.gdId)));box.click();
        check(el('selected').textContent.includes('2 条'),'cross page');
      }
    }
    el('backup').click();await ready('compare');
    check(el('scroll').dataset.view==='compare'&&el('overview').textContent.includes('同号冲突'),'backup');
    el('return').click();check(!el('check').disabled,'restore choices');
    el('check').click();await ready('picked preview');
    check(el('overview').textContent.includes('移入 '+selected.length+' 件')&&!el('export').hidden,'explicit selection');
    el('return').click();set(el('query'),'#'+first.serial,'input');
    q('[data-gd-pos]').click();
    check(el('mode').value==='circle'&&Number(el('x').value)===first.col&&Number(el('y').value)===first.row,'center on entry');
    if(r.radius)check(Number(el('radius').value)===r.radius,'local XML');
    set(el('radius'),5,'input');
    out.circle=rows.filter(row=>!row.reason&&(row.col-first.col)**2+(row.row-first.row)**2<=25).length;
    el('check').click();await ready('circle');
    check(el('overview').textContent.includes('移入 '+out.circle+' 件'),'circle with filter');
    el('return').click();
    q('.dialog [data-action=close-dialog]').click();
    window.navigate('saves');await window.CTWLive.refresh();
    const slot='[data-live-slot="'+i+'"]';await wait(()=>q(slot),'slot');
    q(slot).click();window.navigate('saves','inventory');await wait(()=>q('#offline-drops:enabled'),'offline entry');
    check(fits(),'offline toolbar');q('#offline-drops').click();await ready('load same file');
    check(el('world').title===source.sha256&&el('check').disabled,'same hash, independent choices');
    set(el('mode'),'world');
    el('check').click();await ready('all preview');
    check(el('overview').textContent.includes('移入 '+r.data.ready+' 件')&&fits(),'world');
    out.types=all('#gd-scroll tbody tr').length;
    el('export').click();await ready('publish');
    check(el('export').hidden&&el('note').textContent.includes('applied'),'independent copy');
    el('open').click();await ready('reopen');
    check(el('return').hidden&&el('export').hidden&&el('world').title===source.sha256&&
      el('overview').textContent.includes('移入 '+r.data.ready+' 件'),'retained');
    const stale=await invoke('export_saved_collection',{source,scope:{kind:'world'},revision:'f'.repeat(64)});
    check(!stale.ok,'stale preview');
    check(!window.__CTW_ERRORS?.length,'runtime errors');
    out.ok=true;
  }
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{out.error=String(e?.message||e).slice(0,390);})
    .finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(out);}),{once:true});
})();
