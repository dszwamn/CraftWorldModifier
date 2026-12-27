// Desktop acceptance in a disposable WebView profile. Config writes go to
// the temporary directory set by run_desktop_at. Never execute a game edit.
(()=>{
  if(window!==window.top)return;
  const result={ok:false,checks:0};
  const q=s=>document.querySelector(s), all=s=>[...document.querySelectorAll(s)];
  const check=(ok,msg)=>{if(!ok)throw Error(msg);result.checks++};
  const wait=async(fn,msg)=>{
    const start=performance.now();
    while(!fn()){
      if(performance.now()-start>16000)throw Error(msg+' '+(q('#shell-error')?.textContent||'').slice(0,120));
      await new Promise(r=>setTimeout(r,45));
    }
  };
  const input=(el,value)=>{el.value=value;el.dispatchEvent(new Event('input',{bubbles:true}));};
  let attempted=false;
  window.addEventListener('click',e=>{
    if(!e.target.closest('[data-ds-confirm],[data-action="apply-item"],[data-v2="apply-tech-node"],[data-v2="complete-tech"],[data-install-confirm]'))return;
    attempted=true;e.stopImmediatePropagation();e.preventDefault();
  },true);
  async function run(){
    await wait(()=>window.CTWLive&&window.navigate,'init');
    result.version=window.__CTW_LIVE_VERSION;
    const api=window.__TAURI__.core.invoke;
    const status=await api('connection_status',{});
    check(status.connected&&status.writable&&status.world_session&&!status.issue,'game is not ready '+status.reason);
    navigate('items','tech');await CTWLive.refresh();
    await wait(()=>q('.tb-links g')&&q('#tech-source').value==='live','technology board');
    const tree=await api('get_tech_tree',{});
    const edges=tree.nodes.reduce((sum,n)=>sum+n.children.length,0);
    check(tree.graph_known&&all('.tb-links g').length===edges,'wrong number of edges');
    check(all('[data-tech-node]').length===tree.nodes.length,'wrong node count');
    const card=n=>q('[data-tech-node="'+n+'"]');
    for(const [i,n] of tree.nodes.entries()){
      check(n.x+1===Number(card(i).style.gridColumnStart)&&n.y+1===Number(card(i).style.gridRowStart),'position '+n.id);
      for(const id of n.children){
        const j=tree.nodes.findIndex(v=>v.id===id);
        check(q('.tb-links [data-from="'+i+'"][data-to="'+j+'"]'),'link '+n.id+' -> '+id);
      }
    }
    const idx=tree.nodes.findIndex(n=>n.id==='basic_illuminating');
    const next=tree.nodes.findIndex(n=>n.id==='basic_iron_works');
    if(idx>=0&&next>=0){
      card(idx).click();
      await wait(()=>q('[data-tech-neighbor="'+next+'"]'),'upward dependency');
      check(card(idx).getBoundingClientRect().left===card(next).getBoundingClientRect().left,'vertical');
      q('[data-tech-neighbor="'+next+'"]').click();
      await wait(()=>card(next).classList.contains('selected')&&q('[data-tech-neighbor="'+idx+'"]'),'jump');
    }
    await wait(()=>all('.tb-art [data-item-art]').some(n=>n.shadowRoot?.querySelector('img')?.naturalWidth>0),'technology art');
    const grid=q('.tech-tree-grid');
    const dims=()=>['#main','.tech-layout','.tech-canvas','.tech-tree-grid','.tb-board'].map(s=>{
      const n=q(s);return [s,n.clientWidth,n.scrollWidth,n.clientHeight,n.scrollHeight];
    });
    result.sizes=[window.innerWidth,window.innerHeight,...dims()];
    result.fourRows=grid.scrollHeight<=grid.clientHeight+2&&grid.scrollWidth>grid.clientWidth;
    result.board=[tree.count,edges,all('.tb-art [data-item-art]').filter(n=>n.shadowRoot?.querySelector('img')).length];
    navigate('items','');await CTWLive.refresh();
    const stock=await api('read_items',{});
    const rows=stock.items.filter(r=>r.qty>0).map(({name_en,qty,slot})=>({name_en,slot,before:qty}));
    const preview=await api('preview_inventory_dismantle',{pid:stock.pid,world_session:stock.world_session,catalog_token:stock.catalog_token,rows});
    const allowed=preview.rows.filter(r=>r.allowed);
    check(allowed.length,'need a dismantlable item');
    const one=allowed.find(r=>r.name_en==='ladder')||allowed[0],two=rows.find(r=>r.name_en!==one.name_en);
    const ids=[one,two].map(r=>r.name_en.toLowerCase());
    const find=id=>all('#items-body [data-item]').find(el=>el.querySelector('.item-cell small')?.textContent.toLowerCase()===id);
    for(const name of ids){
      input(q('#item-search'),name);
      await wait(()=>find(name),'find '+name);
      find(name).querySelector('input[data-check]').click();
    }
    q('[data-ds-save="checked"]').click();
    navigate('items','dismantle');await CTWLive.refresh();
    await wait(()=>all('[data-tray-check]').length===2&&q('[data-tray-check]:enabled'),'saved list');
    check(q('[data-tray-preview]').disabled&&all('[data-tray-check]:checked').length===0,'no inherited selection');
    const select=()=>all('[data-tray-check]').find(el=>el.dataset.trayCheck===ids[0]).click();
    select();
    q('[data-tray-preview]').click();
    await wait(()=>q('#inventory-dismantle [data-ds-qty]'),'dismantle preview');
    check(all('#inventory-dismantle [data-ds-qty]').length===1&&!q('#inventory-dismantle .ds-skipped'),'only one item');
    result.preview=ids[0];
    q('#inventory-dismantle .ds-footer [data-ds-close]').click();
    await wait(()=>!q('#inventory-dismantle'),'cancel');
    navigate('items','');navigate('items','dismantle');
    await wait(()=>q('[data-tray-check]'),'reopen');
    check(!q('[data-tray-check]:checked')&&all('[data-tray-check]').length===2,'reopen unselected');
    q('[data-tray-remove]').click();
    check(all('[data-tray-check]').length===1,'remove from list only');
    navigate('items','');await CTWLive.refresh();
    const id=ids[0];
    input(q('#item-search'),id);
    await wait(()=>find(id),'find category item');
    find(id).querySelector('[data-edit-category]').click();
    await wait(()=>q('#bulk-category-select'),'category dialog');
    const combo=q('#bulk-category-select');combo.value='create';combo.dispatchEvent(new Event('change',{bubbles:true}));
    input(q('#category-inline'),'临时分类甲');q('[data-save-category]').click();
    await wait(()=>find(id)?.querySelector('.item-type')?.textContent==='临时分类甲','category read-back');
    const custom=await api('get_category_catalog',{});
    check(custom.overrides[id]==='临时分类甲'&&custom.counts['临时分类甲']===1,'category count');
    input(q('#item-search'),'');
    const filter=q('#item-category-filter');filter.value='临时分类甲';filter.dispatchEvent(new Event('change',{bubbles:true}));
    check(find(id)&&all('#items-body [data-item]').length===1,'custom filter');
    find(id).querySelector('[data-edit-category]').click();
    await wait(()=>q('#bulk-category-select'),'restore category');
    q('#bulk-category-select').value='auto';q('[data-save-category]').click();
    await wait(()=>!q('#category-editor')&&find(id)?.querySelector('.item-type')?.textContent!=='临时分类甲','restore category read-back');
    const restored=await api('get_category_catalog',{});
    check(!restored.overrides[id]&&restored.custom.includes('临时分类甲'),'restored auto');
    result.category=id;
    navigate('tools','diagnostics');
    await wait(()=>q('#diag-status')?.textContent!=='检查中'&&q('[data-diag-real]'),'diagnostics');
    check(!q('#ipc-panel,.diag-tools,#diagnostic-extra,[data-diag-source],[data-baseline-check]'),'no diagnostics tests');
    check((await api('connection_status',{})).world_session===status.world_session,'game changed');
    check(!attempted&&!window.__CTW_ERRORS?.length,'no live mutation or JS errors');
    result.status=q('#diag-status').innerText;
    const diagnosis=q('#diagnostic-summary').innerText;
    check(result.status==='通过'&&!q('#connection-alert'),'healthy diagnostic report');
    check(diagnosis.includes('已连接 · PID '+status.pid),'diagnostics follow the connected process');
    check(diagnosis.includes(String(status.build))&&diagnosis.includes('可编辑'),'matching version and capabilities');
    check(result.fourRows,'four visible lanes');
    result.ok=true;
  }
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{result.error=String(e?.message||e).slice(0,300);}).finally(()=>{
    document.title='CTW_TEST_RESULT:'+JSON.stringify(result);
  }),{once:true});
})();
