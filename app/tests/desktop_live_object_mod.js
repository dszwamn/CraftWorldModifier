// The edit switch belongs to the tool. Exercise only point selection, preview and cancellation.
(() => {
  if(window!==window.top)return;
  const result={checks:0,ok:false};
  const q=s=>document.querySelector(s),all=s=>Array.from(document.querySelectorAll(s));
  const check=(assertion,msg)=>{if(!assertion)throw Error(msg);result.checks++;};
  const toggleSelector='#entity-tools [data-map-write-toggle]';
  const closeDialog=()=>q('.dialog-head [data-action="close-dialog"]')?.click();
  let blocked=false;
  // Install this capture guard before the application's click handlers.
  window.addEventListener('click',event=>{
    if(!event.target.closest?.('[data-live-entity-run],[data-object-confirm]'))return;
    event.preventDefault();
    event.stopImmediatePropagation();
    blocked=true;
  },true);
  async function wait(pred,why){
    const t=performance.now();
    while(!pred()){
      if(performance.now()-t>15000)throw Error(why+' '+[q('[data-object-status]'),q('[data-object-result]'),q('#entity-tools-message')].map(n=>n?.textContent).join(' '));
      await new Promise(resolve=>setTimeout(resolve,55));
    }
  }
  function pickFreeCell(map,occupied,accept=()=>true){
    const canvas=q('[data-placement-map]'),box=canvas.getBoundingClientRect();
    const {width,height,front}=map;
    const free=(col,row)=>col>=0&&col<width&&row>=0&&row<height&&
      front[row*width+col]===65535&&!occupied.has(row*width+col);
    // Use a pixel that actually resolves to this tile even on a scaled-down map.
    for(let row=1;row<height-1;row++){
      const clientY=Math.round(box.top+(row+.5)*box.height/height);
      if(Math.floor((clientY-box.top)*height/box.height)!==row)continue;
      for(let col=1;col<width;col++){
        if(!free(col,row)||!accept(col,row,free))continue;
        const clientX=Math.round(box.left+(col+.5)*box.width/width);
        if(Math.floor((clientX-box.left)*width/box.width)!==col)continue;
        canvas.dispatchEvent(new MouseEvent('click',{bubbles:true,clientX,clientY}));
        return {col,row};
      }
    }
    throw Error('no visible unoccupied placement cell');
  }
  const atPoint=({col,row})=>q('#entity-col').valueAsNumber===col&&q('#entity-row').valueAsNumber===row;
  const previewCount=count=>q('[data-placement-note]').textContent.includes('已选 '+count+' 个落点');
  function checkPlacement(point,count,afterUp){
    check(atPoint(point)&&!q('[data-live-entity-run]').disabled&&previewCount(count),'invalid point preview');
    q('[data-placement-up]').click();
    const raised={...point,row:point.row-1};
    check(atPoint(raised),'move up');
    afterUp?.(raised);
    q('[data-placement-down]').click();
    check(atPoint(point)&&!q('[data-live-entity-run]').disabled,'move down');
  }
  function clickBatchControl(selector){
    const button=q(selector);
    check(button&&!button.disabled,'unavailable '+selector);
    button.click();
  }
  function checkFreeBatch(map,occupied){
    function verify(count,step){
      const points=all('[data-batch-point]');
      check(points.length===count&&points.every((p,i)=>p.dataset.batchPoint===String(i)),step+' point list');
      check(q('[data-live-entity-run]')?.disabled===(count===0)&&(!count||previewCount(count)),step+' preview');
    }
    function select(index,point){
      clickBatchControl('[data-batch-point="'+index+'"]');
      check(atPoint(point),'wrong batch point '+index);
    }
    check(q('[data-batch-mode="free"][aria-pressed="true"]')&&
      all('[data-batch-mode][aria-pressed="true"]').length===1,'free batch not selected by default');
    verify(0,'initial free');
    const first=pickFreeCell(map,occupied,(col,row,free)=>free(col,row-1));
    verify(1,'first free');
    // Separate the columns as well as the rows so falling objects cannot land together.
    const second=pickFreeCell(map,occupied,(col,row)=>Math.abs(col-first.col)>2&&Math.abs(row-first.row)>1);
    verify(2,'scattered free');
    select(1,second);
    select(0,first);
    checkPlacement(first,2,raised=>{
      select(1,second);
      select(0,raised);
    });
    select(1,second);
    // Recompute canvas coordinates after each change to the point list.
    const toggleFirst=()=>pickFreeCell(map,occupied,(col,row)=>col===first.col&&row===first.row);
    toggleFirst();
    verify(1,'repeat first');
    select(0,second);
    toggleFirst();
    verify(2,'append first');
    select(0,second);
    select(1,first);
    clickBatchControl('[data-batch-undo]');
    verify(1,'undo');
    select(0,second);
    toggleFirst();
    verify(2,'before clear');
    clickBatchControl('[data-batch-clear]');
    verify(0,'clear');
  }
  function checkBatchPresets(map,occupied){
    for(const [mode,count,spacing] of [['horizontal',2,2],['vertical',2,1],['grid',4,2],['diagonal',3,1]]){
      clickBatchControl('[data-batch-mode="'+mode+'"]');
      const active=all('[data-batch-mode][aria-pressed="true"]');
      check(active.length===1&&active[0].dataset.batchMode===mode,'wrong batch mode '+mode);
      for(const [selector,value] of [['#entity-count',count],['#entity-spacing',spacing]]){
        const input=q(selector);
        check(input&&!input.disabled,mode+' unavailable '+selector);
        input.value=String(value);
        input.dispatchEvent(new Event('input',{bubbles:true}));
      }
      const origin={col:q('#entity-col').valueAsNumber,row:q('#entity-row').valueAsNumber};
      const point=pickFreeCell(map,occupied,(col,row,free)=>
        (col!==origin.col||row!==origin.row)&&(mode!=='horizontal'||free(col+spacing,row)));
      check(atPoint(point)&&q('#entity-count').valueAsNumber===count&&
        q('#entity-spacing').valueAsNumber===spacing,mode+' origin or parameters');
      if(mode==='horizontal'){
        checkPlacement(point,count);
      }else{
        // A valid rule can still produce a blocked preview, e.g. two drops in one column.
        const note=q('[data-placement-note]');
        check(q('[data-live-entity-run]').disabled
          ?note.hasAttribute('data-invalid')&&note.textContent.trim()
          :previewCount(count),mode+' preview');
      }
    }
  }
  const available=selector=>{
    const node=q(selector);
    return node&&!node.hidden&&!node.disabled&&node.getClientRects().length>0;
  };
  async function clickObjectControl(selector){
    await wait(()=>available(selector),'unavailable '+selector);
    q(selector).click();
  }
  const byId=new Map();
  const spawnable=r=>r.live_type===true&&r.live_spawn===true&&r.available===true&&r.supported!==false;
  const batchable=r=>spawnable(r)&&r.batch_allowed===true&&!r.single_only;
  const registered=o=>Number.isSafeInteger(o.serial)&&o.serial>0&&o.registered===true&&o.item_id===o.id;
  const copyable=o=>registered(o)&&spawnable(byId.get(o.id))&&byId.get(o.id).live_copy&&!byId.get(o.id).single_only;
  const removable=o=>registered(o)&&o.removable===true&&byId.get(o.id).live_remove===true;
  function checkCatalog(data){
    const cards=()=>all('#entity-grid [data-entity-card]');
    check(data.rows.length===57&&cards().length===data.rows.length,'catalog size');
    for(const row of data.rows){
      const {id}=row;
      check(!byId.has(id)&&row.group&&['live_type','live_copy','single_only','can_fall','breaks_on_fall']
        .every(k=>typeof row[k]==='boolean')&&typeof row.warning==='string'&&typeof row.disabled_reason==='string',
        'catalog fields '+id);
      byId.set(id,row);
      const card=cards().find(n=>n.dataset.entityCard===id);
      check(card&&card.querySelector('h3').textContent===row.name&&card.scrollWidth<=card.clientWidth+1,'card '+id);
      const create=card.querySelector('[data-entity-create]'),batch=card.querySelector('[data-entity-batch]');
      check(!!create===spawnable(row)&&!!batch===batchable(row)&&(!create||create.disabled)&&(!batch||batch.disabled),
        'edit gate '+id);
      check(!!card.querySelector('[data-object-type]')===(row.live_count>0),'location count '+id);
      if(row.disabled_reason)check(card.textContent.includes(row.disabled_reason),'missing reason '+id);
      if(row.warning)check(card.textContent.includes(row.warning),'missing warning '+id);
      if(row.single_only)check(!batch&&!row.live_copy,'single-only capabilities '+id);
      if(['home','portal'].includes(id)&&row.live_count)
        check(!create&&!row.live_remove&&!row.live_copy,'protected world anchor '+id);
    }
    for(const [scope,predicate] of [['available',spawnable],['existing',r=>r.live_count>0],['all',()=>true]]){
      q('[data-entity-scope="'+scope+'"]').click();
      const expected=data.rows.filter(predicate).map(r=>r.id);
      check(cards().length===expected.length&&cards().every(n=>expected.includes(n.dataset.entityCard)),'filter '+scope);
    }
    const longest=data.rows.reduce((a,b)=>a.id.length>b.id.length?a:b);
    const search=q('#entity-filter');
    search.value=longest.id;
    search.dispatchEvent(new Event('input',{bubbles:true}));
    check(cards().length===1&&cards()[0].dataset.entityCard===longest.id,'long ID search');
    search.value='';
    search.dispatchEvent(new Event('input',{bubbles:true}));
    result.catalog={total:byId.size,available:data.rows.filter(spawnable).length,existing:data.rows.filter(o=>o.live_count>0).length};
  }
  async function checkManagement(types,entities){
    await clickObjectControl('[data-object-manage]');
    await wait(()=>q('.object-groups summary')&&q('[data-object-refresh]')?.disabled===false,'management groups');
    const groups=all('.object-groups details');
    const groupId=g=>g.querySelector('summary .help')?.textContent;
    check(q('[data-object-scope]').value==='all'&&groups.every(g=>types.includes(groupId(g))),'unexpected management scope');
    for(const id of types){
      const count=entities.filter(o=>o.id===id).length;
      if(!count)continue;
      const group=groups.find(g=>groupId(g)===id);
      check(group,'missing management group '+id);
      if(!group.open)group.querySelector('summary').click();
      // Coordinate rows are created by the details toggle listener.
      await wait(()=>group.querySelectorAll('[data-object-focus]').length===count,'management list '+id);
    }
    for(const o of entities.filter(o=>types.includes(o.id)&&Number.isSafeInteger(o.serial)&&o.serial>0)){
      const pair=objectPair(o.serial);
      check(pair&&!!pair.querySelector('[data-object-copy-one]')===copyable(o)&&
        !!pair.querySelector('[data-object-remove-one]')===removable(o),'instance capabilities #'+o.serial);
    }
  }
  const objectPair=serial=>all('[data-object-focus]').find(n=>n.textContent.trim().endsWith('#'+serial))?.closest('.object-pair');
  async function expectSelection(serials){
    await wait(()=>q('[data-object-selected]')?.textContent.includes('已选 '+serials.length+' 项')&&
      all('[data-object-pick]:checked').length===serials.length,'selection count '+serials.length);
    check(serials.every(s=>objectPair(s)?.querySelector('[data-object-pick]')?.checked),'wrong selected serials');
  }
  async function changeAction(action,serials){
    await wait(()=>available('[data-object-action]'),'object action');
    const select=q('[data-object-action]');
    select.value=action;
    select.dispatchEvent(new Event('change',{bubbles:true}));
    await wait(()=>q('[data-object-action]')?.value===action&&q('[data-object-apply]')?.hidden&&
      q('[data-object-destination]')?.hidden===(action==='remove'),'switch to '+action);
    await expectSelection(serials);
  }
  const copyTarget=point=>'→ ('+point.col+', '+point.row+')';
  const atCopyPoint=point=>q('[data-object-left]')?.valueAsNumber===point.col&&q('[data-object-top]')?.valueAsNumber===point.row;
  async function cancelPreview(kind,sources,points){
    const serials=sources.map(o=>o.serial);
    const warnings=sources.map(o=>byId.get(o.id).warning).filter(Boolean);
    const visibleWarnings=()=>warnings.every(note=>available('[data-object-warning]')&&q('[data-object-warning]').textContent.includes(note));
    await wait(()=>available('[data-object-apply]')&&q('[data-object-result]')?.textContent.includes(kind),kind+' preview');
    const text=q('[data-object-result]').textContent;
    const lines=all('[data-object-result] .object-plan-items > div');
    check(text.includes('仅预览')&&text.includes(kind+' '+serials.length+' 项')&&lines.length===serials.length,'incorrect '+kind+' preview');
    for(const [i,serial] of serials.entries()){
      const line=lines.find(n=>n.textContent.match(/#(\d+)/)?.[1]===String(serial));
      check(line,'missing '+kind+' preview #'+serial);
      if(points)check(line.textContent.includes(copyTarget(points[i])),'wrong target #'+serial);
    }
    check(visibleWarnings(),'missing preview warning');
    // This opens the confirmation prompt. Only cancellation is allowed here.
    q('[data-object-apply]').click();
    await wait(()=>available('[data-object-cancel]')&&q('[data-object-confirm]')?.hidden===false,'open '+kind+' confirmation');
    check(!q('[data-object-confirm]').hidden&&!q('[data-object-cancel]').hidden&&visibleWarnings(),'confirmation or warning unavailable');
    q('[data-object-cancel]').click();
    await wait(()=>q('[data-object-confirm]')?.hidden&&q('[data-object-cancel]')?.hidden,'cancel '+kind);
    check(q('[data-object-confirm]').hidden&&!blocked,'confirmation not cancelled');
  }
  async function checkObjectSelections(objects,map,occupied){
    const bulk=objects.filter(o=>removable(o)&&!byId.get(o.id).single_only);
    const serials=bulk.map(o=>o.serial);
    const clear=async()=>{
      await clickObjectControl('[data-object-clear]');
      await expectSelection([]);
      check(q('[data-object-preview]').disabled&&q('[data-object-apply]').hidden,'clear left an active plan');
    };
    if(serials.length&&serials.length<=32){
      await clickObjectControl('[data-object-select-visible]');
      await expectSelection(serials);
      result.selectedVisible=serials.length;
      await clear();
    }
    const candidates=bulk.filter(copyable);
    if(candidates.length<2){result.individual=null;return;}
    const first=candidates[0],other=candidates.find(o=>o.id!==first.id)||candidates[1];
    const chosen=[first,other],selected=chosen.map(o=>o.serial);
    // Sample each tile center so the zoom outline can move independently.
    const marker=({col,row})=>{
      const canvas=q('[data-object-source-map]');
      const x=Math.floor((col+.5)*canvas.width/map.width),y=Math.floor((row+.5)*canvas.height/map.height);
      return canvas.getContext('2d').getImageData(x,y,1,1).data.join(',');
    };
    await wait(()=>available('[data-object-source-map]'),'source map');
    const unmarked=chosen.map(marker);
    for(const [i,serial] of selected.entries()){
      const pick=objectPair(serial)?.querySelector('[data-object-pick]');
      check(pick&&!pick.disabled&&!pick.checked,'cannot select #'+serial);
      pick.click();
      await expectSelection(selected.slice(0,i+1));
    }
    await wait(()=>available('[data-object-source-map]')&&chosen.every((o,i)=>marker(o)!==unmarked[i]),
      'selected objects not marked on source map');

    // Row shortcuts replace the selection. Keep both checkboxes through both previews.
    await changeAction('copy',selected);
    await clickObjectControl('[data-copy-layout="individual"]');
    await wait(()=>q('[data-copy-layout="individual"][aria-pressed="true"]')&&all('[data-copy-slot]').length===2&&
      available('[data-placement-map]'),'individual copy slots');
    const points=[],sourceDelta=chosen[1].col-chosen[0].col;
    for(const [i,serial] of selected.entries()){
      const slot='[data-copy-slot="'+i+'"]';
      await clickObjectControl(slot);
      await wait(()=>q(slot+'[aria-pressed="true"]')&&available('[data-placement-map]'),'activate slot '+i);
      check(q(slot).textContent.match(/#(\d+)/)?.[1]===String(serial),'wrong source for slot '+i);
      // Avoid a shared landing column and a translation of the original pair.
      const point=pickFreeCell(map,occupied,(col,row)=>
        (!byId.get(chosen[i].id).breaks_on_fall||map.front[(row+1)*map.width+col]!==65535)&&
        (i===0||(col!==points[0].col&&col-points[0].col!==sourceDelta)));
      points.push(point);
      // The picker can advance automatically, so read back the slot that was just filled.
      await wait(()=>q(slot)?.title.includes(copyTarget(point)),'point for slot '+i);
      if(i===0)check(q('[data-object-preview]').disabled,'incomplete copy enabled');
    }
    await clickObjectControl('[data-copy-slot="0"]');
    await wait(()=>q('[data-copy-slot="0"][aria-pressed="true"]')&&atCopyPoint(points[0]),'reselect first copy target');
    await expectSelection(selected);
    await wait(()=>previewCount(2)&&available('[data-object-preview]'),'two copy targets');
    await clickObjectControl('[data-object-preview]');
    await cancelPreview('复制',chosen,points);
    await changeAction('remove',selected);
    await clickObjectControl('[data-object-preview]');
    await cancelPreview('移除',chosen);
    await clear();
    result.individual={serials:selected,types:chosen.map(o=>o.id),points};
  }
  async function run(){
    await wait(()=>window.CTWLive&&window.navigate,'app not ready');
    check(window.__CTW_LIVE_VERSION==='2.2.0','wrong front-end version '+window.__CTW_LIVE_VERSION);
    const invoke=window.__TAURI__.core.invoke;
    if(!q('#world-preview'))window.navigate('overview');
    await wait(()=>q('#world-preview')?.lastMap&&q('#ov-map-state')?.textContent==='本局地图','automatic overview');
    const preview=q('#world-preview'),sample=preview.lastMap;
    const colors=new Set(new Uint32Array(preview.getContext('2d').getImageData(0,0,preview.width,preview.height).data.buffer));
    check(colors.size>2&&q('#ov-map-size').textContent===sample.width+' × '+sample.height,'empty terrain preview');
    result.overview={size:q('#ov-map-size').textContent,exploration:q('#ov-exploration').textContent,colors:colors.size};
    const before=await invoke('scan_map_world_objects',{precise:false});
    check(sample.pid===before.pid&&sample.signature===before.signature&&sample.world_session===before.world_session,'preview from previous world');
    check(before.ok&&before.build===27594712&&before.world_session?.length===64,before.error||'world not loaded');
    window.navigate('map','entities');
    await window.CTWLive.refresh();
    await wait(()=>q('#entity-grid .object-primary')&&q('#entity-tools-state')?.textContent!=='读取中','entity catalog');
    const data=await invoke('get_special_entity_catalog',{});
    check(data.ok&&data.live_scan_ok&&data.build===before.build&&data.pid===before.pid&&
      data.signature===before.signature&&data.world_session===before.world_session,'catalog identity');
    check(!('object_mod' in data)&&!q('[data-install-object-mod],[data-entity-prepare],[data-entity-locate]'),'obsolete setup flow');
    check(data.placement?.ready===true,data.placement?.message||'placement unavailable');
    check(q('#entity-tools').offsetWidth>0&&!/模组|安装|预选|独立测试世界/.test(
      q('#entity-tools').innerText+q('#entity-grid').innerText),'unexpected setup requirement');
    checkCatalog(data);
    const types=data.rows.filter(o=>o.live_type).map(o=>o.id);
    const objects=s=>s.entities.filter(o=>types.includes(o.id));
    const roster=objects(before),occupied=new Set(data.occupied_cells.map(([x,y])=>y*sample.width+x));
    check(roster.every(o=>occupied.has(o.row*sample.width+o.col)),'missing occupied cells');
    const eligible=roster.find(o=>copyable(o)&&removable(o));
    const fixed=data.rows.find(o=>batchable(o)&&!o.warning&&!o.can_fall);
    const falling=data.rows.find(o=>batchable(o)&&!o.warning&&o.can_fall&&!o.breaks_on_fall);
    check(fixed&&falling,'expected fixed and falling catalog examples');
    const toggle=q(toggleSelector);
    check(!toggle.disabled&&toggle.getAttribute('aria-checked')==='false','edit switch');
    toggle.click();
    try{
      await wait(()=>toggle.getAttribute('aria-checked')==='true'&&!toggle.disabled,'enable tool editing');
      for(const [i,{id}] of [fixed,falling].entries()){
        const batch=i===1;
        const open=q('[data-entity-'+(batch?'batch':'create')+'="'+id+'"]');
        check(open&&!open.disabled,'placement unavailable for '+id);
        open.click();
        const run=q('[data-live-entity-run]');
        check(run?.dataset.entityId===id&&run.dataset.liveBatch===String(i)&&q('[data-placement-zoom]'),'wrong placement dialog');
        if(batch){
          checkFreeBatch(sample,occupied);
          checkBatchPresets(sample,occupied);
        }else{
          checkPlacement(pickFreeCell(sample,occupied,(col,row,free)=>free(col,row-1)),1);
          check(!q('[data-placement-note]').textContent.includes('下落')&&q('[data-placement-ground]').hidden,'fixed object gravity');
        }
        closeDialog();
        check(!q('[data-live-entity-run]')&&!blocked,'placement not cancelled');
      }
      const risky=data.rows.find(r=>batchable(r)&&r.warning&&!r.breaks_on_fall);
      const trap=data.rows.find(r=>batchable(r)&&r.breaks_on_fall);
      check(risky&&trap,'missing risk or support example');
      for(const [row,mode] of [[risky,'create'],[risky,'batch'],[trap,'create']]){
        await clickObjectControl('[data-entity-'+mode+'="'+row.id+'"]');
        pickFreeCell(sample,occupied,(col,y,free)=>free(col,y+1));
        check(q('[data-entity-warning]')?.textContent.includes(row.warning)&&
          !q('[data-entity-ack]').checked&&q('[data-live-entity-run]').disabled,'risk acknowledgement '+row.id);
        if(row.breaks_on_fall)check(q('[data-placement-note]').textContent.includes('实心支撑'),'unsupported trap');
        closeDialog();
      }
      await checkManagement(types,before.entities);
      await checkObjectSelections(roster,sample,occupied);
      closeDialog();
      await wait(()=>!q('.world-objects'),'close management');
      if(eligible){
        await clickObjectControl('[data-object-type="'+eligible.id+'"]');
        await wait(()=>all('[data-object-focus]').length===roster.filter(o=>o.id===eligible.id).length,'coordinate list');
        check(q('[data-object-kind]').value===eligible.id&&all('.object-groups details').length===1&&
          q('.object-groups details').open,'exact type filter');
        const pair=objectPair(eligible.serial);
        check(pair?.querySelector('[data-object-remove-one]')&&pair.querySelector('[data-object-copy-one]'),'missing object controls');
        pair.querySelector('[data-object-copy-one]').click();
        await wait(()=>available('[data-placement-map]')&&q('[data-object-action]')?.value==='copy','single copy map');
        const point=pickFreeCell(sample,occupied,(col,row)=>
          !byId.get(eligible.id).breaks_on_fall||sample.front[(row+1)*sample.width+col]!==65535);
        check(atCopyPoint(point),'wrong copy target');
        await clickObjectControl('[data-object-preview]');
        await cancelPreview('复制',[eligible],[point]);
        objectPair(eligible.serial).querySelector('[data-object-remove-one]').click();
        await cancelPreview('移除',[eligible]);
      }
    }finally{
      closeDialog();
      const edit=q(toggleSelector);
      if(edit?.getAttribute('aria-checked')==='true'){
        edit.click();
        await wait(()=>edit.getAttribute('aria-checked')==='false'&&!edit.disabled,'return state');
      }
    }
    const after=await invoke('scan_map_world_objects',{precise:false});
    check(after.ok&&after.pid===before.pid&&after.signature===before.signature&&after.world_session===before.world_session&&
      objects(before).length===objects(after).length&&objects(before).every(e=>objects(after).some(o=>
        o.serial===e.serial&&o.id===e.id&&o.address===e.address&&o.col===e.col&&o.row===e.row)),'roster changed');
    check(!blocked&&!window.__CTW_ERRORS?.length,'unexpected submission or page error');
    Object.assign(result,{ok:true,pid:before.pid,objects:roster.length,confirmed:false,
      focus:eligible?.serial??null,placement:data.placement.ready});
  }
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{result.error=String(e?.message||e).slice(0,360)})
    .finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(result)}),{once:true});
})();
