// Opt-in Tauri test only. Uses the application IPC directly, without mock data.
(() => {
  'use strict';
  if (window !== window.top) return;
  const result = {ok:false, checks:0, passed:0};
  let step='boot';
  const el=selector=>document.querySelector(selector);
  const count=selector=>document.querySelectorAll(selector).length;
  const check=(condition,label)=>{
    result.checks++;
    if (!condition) throw new Error(label);
    result.passed++;
  };
  const wait=async (ready,label)=>{
    const start=performance.now();
    while (!ready()) {
      if (performance.now()-start>16000) throw new Error(label);
      await new Promise(done=>setTimeout(done,90));
    }
  };
  const text=selector=>el(selector)?.innerText||'';
  const change=(selector,value)=>{
    const field=el(selector);
    field.value=value;
    field.dispatchEvent(new Event('input',{bubbles:true}));
  };
  // Read every page before comparing totals or prices. Keep plain values, not detached table rows.
  const readPages=(name,total,read)=>{
    const online=name==='item', pages=Math.max(1,Math.ceil(total/50));
    const pager=el('#'+name+'-pages'), rows=[];
    const button=action=>pager.querySelector('[data-'+(online?'item':'list')+'-page="'+action+'"]');
    const field=online&&el('#item-page');
    check(Number.isInteger(total)&&total>=0&&pager?.offsetWidth>0&&pager.textContent.includes('每页 50 项'),name+' pager');
    const verify=number=>{
      const start=(number-1)*50,end=Math.min(number*50,total);
      const label=name+' page '+number;
      check(text('#'+name+'-range')===(total?start+1:0)+'–'+end+' / '+total+' 项',label+' range');
      check(text('#'+name+'-page-count')===(online?'/ '+pages:'第 '+number+' / '+pages+' 页'),label+' count');
      if(online)check(field.valueAsNumber===number&&Number(field.max)===pages&&
        field.disabled===(pages===1)&&button('go').disabled===(pages===1),label+' jump');
      for(const action of online?['prev','next']:['first','prev','next','last']){
        const boundary=action==='prev'||action==='first'?1:pages;
        check(button(action)?.offsetWidth>0&&button(action).disabled===(number===boundary),label+' '+action);
      }
      const part=read(start);
      check(part.length===end-start,label+' rows');
      return part;
    };
    for(let n=1;n<=pages;n++){
      if(n>1)button('next').click();
      rows.push(...verify(n));
    }
    check(rows.length===total,name+' full count');
    if(pages>1){
      button('prev').click();verify(pages-1);
      for(const [action,n] of [['last',pages],['first',1]]){
        if(online){field.value=n;button('go').click();}else button(action).click();
        const page=verify(n);
        check(JSON.stringify(page)===JSON.stringify(rows.slice((n-1)*50,n*50)),name+' '+action+' rows');
      }
    }
    return rows;
  };
  const readOffline=(source,total)=>{
    check(source.length===total,'offline source count');
    return readPages('offline',total,start=>Array.from(document.querySelectorAll('[data-offline-item]'),(row,i)=>{
      const index=start+i, id=(row.querySelector('small')||row.querySelector('b')).textContent;
      check(row.dataset.offlineItem===String(index)&&row.querySelector('[data-offline-select]').dataset.offlineSelect===String(index)&&
        id===source[index]?.id,'offline item '+index);
      return id;
    })).length;
  };
  const visited=new Set();
  const go=async (page,sub='')=>{
    step=page+(sub?'/'+sub:'');
    visited.add(step);
    window.navigate(page,sub);
    await window.CTWLive.refresh();
    check(text('.top-mode')==='只读模式','wrong build indicator');
  };
  const run=async()=>{
    await wait(()=>window.__TAURI__?.core?.invoke && window.CTWLive,'IPC unavailable');
    const invoke=window.__TAURI__.core.invoke;
    const connection=await invoke('connection_status');
    check(connection.connected && [27313933,27408575,27501645].includes(connection.read_only_build),'not the read-only version');
    result.pid=connection.pid;
    result.build=connection.read_only_build;
    await go('tools','diagnostics');
    await wait(()=>text('#diagnostic-summary').includes('4 / 4 项可读'),'world diagnostics');
    check(text('#diagnostic-summary').includes('6 / 6'),'diagnostic checks');
    const closeDialog=()=>el('.dialog-head [data-action="close-dialog"]').click();
    const preflight=await invoke('get_connection_preflight_report');
    check(preflight.ok && preflight.doctor.checked_pid===connection.pid && preflight.fingerprint.runtime_read_only,'preflight mismatch');
    check(preflight.fingerprint.recognized && !preflight.fingerprint.native_recognized &&
      preflight.fingerprint.build_id===String(connection.read_only_build) &&
      preflight.fingerprint.edition==='Steam '+connection.read_only_build+' · 只读','game and disk build mismatch');
    result.gold=preflight.doctor.basics.gold;
    result.mana=preflight.doctor.basics.mana_current;
    result.level=preflight.doctor.basics.level;
    check([result.gold,result.mana,result.level].every(Number.isFinite),'basic values missing');
    check(!el('.diag-tools,#diagnostic-extra,[data-diag-source],#ipc-panel'),'removed internal tools');
    result.preflightCounts=[preflight.doctor.sample.roster.confirmed,preflight.doctor.sample.roster.skipped,
      preflight.doctor.sample.roster.on_map,preflight.doctor.sample.inventory.stocked];
    step='diagnostics/export';
    const exports=new Set();
    for(let n=0;n<2;n++) {
      el('[data-preflight-export]').click();
      await wait(()=>!el('[data-preflight-export]').disabled && text('[data-report-result]').includes('.txt'),'preflight export');
      const paths=text('[data-report-result]');
      check(paths.includes('.json') && paths.includes('pid'+connection.pid) && !exports.has(paths),'report pair');
      exports.add(paths);
    }
    check(!el('[data-baseline-check],[data-reserve-check]'),'no baseline tools');
    await go('overview');
    result.map=text('#ov-map-size');
    check(/^\d+ × \d+$/.test(result.map),'dimensions');
    check(Number(text('#ov-dwarves'))>0,'roster');
    await go('basics');
    check(el('[data-action="apply-mana"]')?.disabled && /Lv\.\d+/.test(text('#main')),'basic resources');
    await go('basics','rules');
    check(el('[data-v2=apply-reserve]')?.disabled && /Lv\.\d+/.test(text('#live-xp-balance')),'xp and mana controls');
    check(Number.isFinite(Number(text('#rule-mana-current'))) && text('#gold-rule-current')!=='—','resources');
    await go('items');
    const stocked=Number(text('.catalog-layout .catalog-toolbar .count').split(' ')[0]);
    const items=readPages('item',stocked,()=>Array.from(document.querySelectorAll('tr[data-item]'),r=>r.dataset.item));
    check(new Set(items).size===stocked,'distinct inventory rows');
    result.stocked=items.length;
    check(result.stocked>0 && !el('[data-action="apply-item"]') && el('[data-inv-open="single"]:enabled'),'inventory');
    await go('items','quick');
    check(el('#resource-min')?.disabled && el('[data-quick-apply-all]')?.disabled && text('#common-help').includes('只读'),'quick controls');
    await go('items','hidden');
    const hiddenTotal=Number(text('#hidden-count').replaceAll(',','').split(' ')[0]);
    const readHidden=total=>readPages('hidden',total,()=>{
      check(!count('[data-hidden-check]'),'read-only hidden rows');
      check(el('.hidden-scroll').scrollWidth<=el('.hidden-scroll').clientWidth+1,'hidden layout');
      return Array.from(document.querySelectorAll('[data-hidden-row]'),row=>({
        index:row.dataset.hiddenRow,id:row.querySelector('small').textContent,
        pack:row.cells[1].textContent,price:row.cells[2].textContent,stock:row.cells[3].dataset.hiddenStock
      }));
    });
    const hiddenRows=readHidden(hiddenTotal);
    result.hidden=hiddenRows.length;
    check(new Set(hiddenRows.map(r=>r.index)).size===hiddenTotal&&text('#hidden-total').includes('项'),'hidden item status');
    check(text('#hidden-tech').includes('已完成'),'combined technology read');
    result.hiddenStock=Object.fromEntries(['stocked','empty','unknown'].map(k=>[k,hiddenRows.filter(r=>r.stock===k).length]));
    check(!el('#hidden-scope').disabled&&Object.values(result.hiddenStock).reduce((a,b)=>a+b,0)===result.hidden,'separate stock states');
    check(result.hiddenStock.unknown<result.hidden&&text('#hidden-summary').includes('有库存 '+result.hiddenStock.stocked),'stock summary');
    for(const [key,n] of Object.entries(result.hiddenStock)){
      el('#hidden-scope').value=key;
      el('#hidden-scope').dispatchEvent(new Event('change',{bubbles:true}));
      const filtered=readHidden(n), expected=hiddenRows.filter(r=>r.stock===key);
      check(JSON.stringify(filtered)===JSON.stringify(expected),'filter '+key);
    }
    el('#hidden-scope').value='all';el('#hidden-scope').dispatchEvent(new Event('change',{bubbles:true}));
    check(text('#hidden-page-count')==='第 1 / '+Math.ceil(result.hidden/50)+' 页','reset hidden filter');
    await go('items','shop');
    const catalog=await invoke('get_procurement_catalog',{include_all:true});
    result.prices=catalog.total;
    check(count('[data-shop-product]')===50 && !el('#shop-entry-name'),'paged shop');
    check(catalog.ok && catalog.pid===connection.pid && catalog.rows.length===catalog.total && catalog.total>50,'complete catalog');
    const marked=new Map(catalog.rows.map(row=>[row.id,row]));
    result.hiddenPrices=hiddenRows.filter(r=>r.price!=='—').length;
    check(result.hiddenPrices>0&&hiddenRows.every(r=>r.price==='—'||
        (marked.get(r.id)?.pack===Number(r.pack.replaceAll(',',''))&&marked.get(r.id).price===Number(r.price.replaceAll(',','')))),
      'hidden prices and pack quantities agree with current catalog');
    check(el('.shop-scroll')?.clientHeight>100 && el('#main').scrollHeight<=el('#main').clientHeight+1,'shop layout');
    el('[data-shop-page="1"]').click();
    check(text('#shop-pages').includes('2 /') && count('[data-shop-product]')===50,'second page');
    const shopTarget=catalog.rows.at(-1);
    change('#shop-filter',shopTarget.id);
    const shopMatch=Array.from(document.querySelectorAll('[data-shop-product]')).find(n=>n.dataset.shopProduct===shopTarget.id);
    check(!!shopMatch,'catalog search');
    shopMatch.click();
    check(text('#shop-entry-id')===shopTarget.id && el('#shop-entry-price').valueAsNumber===shopTarget.price &&
      el('#shop-entry-qty').valueAsNumber===shopTarget.pack,'price and quantity');
    check(el('[data-live-shop-entry-save]').disabled && el('#shop-entry-price').disabled &&
      el('#shop-entry-qty').disabled && !el('[data-shop-copy]').disabled,'read-only shop');
    check(!el('[data-shop-tab],#cart-rows,[data-live-cart-add]'),'single item editor only');
    await go('items','recipes');
    change('#recipe-filter','梯子 ladder');
    await wait(()=>count('#craft-grid [data-craft-cell]')===9,'recipe grid');
    check(el('[data-v2="save-runtime-recipe"]').disabled && count('#craft-grid [title="wood"]')===2,'recipe details');
    await go('items','tech');
    result.tech=count('[data-tech-node]');
    check(result.tech>0 && el('[data-v2="complete-tech"]').disabled,'technology');
    await wait(()=>el('[data-tech-order-status]'),'current node read');
    const liveTree=await invoke('get_tech_tree');
    if(liveTree.graph_known)check(count('.tb-links g')===liveTree.nodes.reduce((n,r)=>n+r.children.length,0),'live arrows');
    const ordinary=liveTree.nodes.findIndex(n=>!n.id.toLowerCase().startsWith('library_'));
    check(ordinary>=0,'technology sample');
    const active=liveTree.nodes[ordinary];
    const detail=await invoke('get_tech_node_detail',{node_key:active.id});
    check(detail.ok&&detail.node.group===active.group&&detail.node.index===active.index&&
      detail.node.runtime_state===active.state,'technology identity');
    if(liveTree.graph_known)check(detail.prerequisites.every(p=>active.parents.includes(p.id))&&
      detail.next_nodes.every(p=>active.children.includes(p.id)),'world edge membership');
    check(detail.node.definition_known?detail.matching_trees===1:detail.node.recipes.length===0,'unambiguous definitions');
    result.techMatch={file:detail.node.definition_file,match:detail.matching_trees,recipes:detail.node.recipes.length};
    el('[data-tech-node="'+ordinary+'"]').click();
    await wait(()=>el('[data-tech-detail-status]')?.textContent===detail.scope,'definition source visible');
    check(!text('.tech-side').includes('前置节点'),'no assumed unlock condition');
    await go('creatures');
    result.dwarves=count('tr[data-dwarf]');
    check(result.dwarves>0,'dwarf list');
    if([27408575,27501645].includes(result.build)){
      const roster=await invoke('read_dwarves');
      result.personalCounts=roster.dwarves.filter(d=>Number.isInteger(d.kill_count)&&d.kill_count>=0).length;
      check(result.personalCounts===roster.count&&!!el('[data-worker-count]'),'individual count scope');
      check(/^击败 [0-9]+$/.test(text('[data-worker-count]')),'counter rendered');
    }
    await wait(()=>count('.equip-slot')===8,'equipment');
    const fitsCrew=()=>{
      const main=el('main'), inspector=el('#creature-inspector');
      return [main,inspector].every(n=>n.scrollHeight<=n.clientHeight+1 && n.scrollWidth<=n.clientWidth+1) &&
        el('[data-view-equipment]').getBoundingClientRect().bottom<=inspector.getBoundingClientRect().bottom;
    };
    check(fitsCrew() && !el('.creature-batch').offsetHeight,'crew panel overflow');
    el('[data-view-equipment]').click();
    await wait(()=>count('[data-equip-entry]')>0,'equipment directory');
    const index=el('[data-equip-entry]').dataset.equipEntry;
    result.equipment=count('[data-equip-entry]');
    const sourceEquipment=await invoke('get_dwarf_equipment_catalog');
    check(sourceEquipment.ok && sourceEquipment.pid===connection.pid &&
      result.equipment===Object.keys(sourceEquipment.by_index).length,'equipment catalog source');
    const knownIds=new Set(Object.values(sourceEquipment.by_index).map(row=>row.id));
    result.localDefinitions=sourceEquipment.class_count;
    result.fileOnly=sourceEquipment.file_only.length;
    check(knownIds.size===sourceEquipment.matched_definitions &&
      knownIds.size+result.fileOnly===result.localDefinitions,'equipment counts');
    if (result.fileOnly) {
      el('#equip-class').value='files';
      el('#equip-class').dispatchEvent(new Event('change',{bubbles:true}));
      check(!count('[data-equip-entry]') && count('[data-file-equipment]')===result.fileOnly &&
        sourceEquipment.file_only.every(row=>!knownIds.has(row.id) && text('#equip-rows').includes(row.id)),'unmatched equipment');
      el('#equip-class').value='';
    }
    change('#equip-search','#'+index);
    check(count('[data-equip-entry]')===1 && text('#equip-rows').includes(sourceEquipment.by_index[index].id),'equipment lookup');
    change('#equip-search','');
    el('#equip-class').value='current';
    el('#equip-class').dispatchEvent(new Event('change',{bubbles:true}));
    check(count('[data-equip-entry]')<=8 && !el('[data-action="confirm-equip-edit"]'),'equipped items only');
    closeDialog();
    el('[data-dwarf-catalog]').click();
    await wait(()=>el('#dwarf-catalog-search'),'names');
    const options=await invoke('get_dwarf_spawn_options',{catalog_only:true});
    for (const id of ['male','female','skills']) {
      el('[data-name-tab="'+id+'"]').click();
      check(count('#dwarf-catalog-rows>div')===(id==='skills'?options.skills:options.names[id]).length,'catalog '+id);
    }
    check(!count('[data-live-dwarf-spawn-confirm]'),'catalog only');
    closeDialog();
    await go('items','tech');
    el('[data-v2="edit-skills"]').click();
    await wait(()=>count('[data-read-skills] b')===4,'global skills');
    closeDialog();
    await go('creatures');
    el('[data-backpack-cap]').click();
    await wait(()=>el('[data-read-pack] b'),'read backpack');
    const checkPack=()=>{
      const pair=text('[data-read-pack] b').match(/^(\d+) \/ (\d+)$/);
      check(pair && Number(pair[1])===count('[data-read-pack] li') &&
        [...document.querySelectorAll('[data-read-pack] li')].every(node=>node.innerText.trim()),
        'inventory count and labels');
      return Number(pair[1]);
    };
    result.bagItems=checkPack();
    closeDialog();
    if (result.dwarves>1) {
      step='creatures/switch';
      const rows=await invoke('read_dwarves');
      const next=rows.dwarves[1];
      check(rows.ok && rows.pid===connection.pid && next,'second worker');
      el('tr[data-dwarf="1"]').click();
      await wait(()=>text('#creature-inspector .dwarf-title h2')===next.name &&
        count('#creature-inspector .equip-slot')===8 && !text('#creature-inspector').includes('技能读取中'),'details after selection');
      check(!count('[data-retry-detail]') && !count('[data-edit-skill]:enabled'),'read-only worker details');
      el('[data-backpack-cap]').click();
      await wait(()=>el('[data-read-pack] b'),'read second backpack');
      check(text('[data-read-pack] .detail-key span').startsWith(next.name+' ·'),'second backpack owner');
      result.bagItems+=checkPack();
      closeDialog();
    }
    await go('creatures','training');
    await wait(()=>count('[data-live-training-target]')>0 && count('[data-live-training-equip=helmet] option')>2,'outfit slots');
    check(!count('.preview-summary') && el('#backpack-cap').disabled,'automatic training preview');
    el('[data-v2="training-select-all"]').click();
    const helmet=el('[data-live-training-equip=helmet]');
    helmet.selectedIndex=2;helmet.dispatchEvent(new Event('change',{bubbles:true}));
    el('[data-v2="preview-training"]').click();
    await wait(()=>el('.preview-summary'),'training diff');
    check(count('.preview-pane .diff-line')>0 && el('[data-v2="apply-training"]').disabled,'preview only');
    await go('creatures','pets');
    result.pets=count('.pet-card');
    result.houses=count('.house-reading');
    check(text('#live-pet-total')===result.pets+' 只','pet count');
    await go('magic');
    result.spells=count('.spell-card');
    check(result.spells>0,'spell list');
    await go('magic','portals');
    result.doors=count('[data-portal-row]');
    check(text('#portal-count')===result.doors+' 个活动对象','activity count');
    await go('world');
    check(text('#world-build').includes(String(connection.read_only_build)) && count('.world-layout .switch:disabled')===9,'world indicators');
    await go('world','rates');
    check(text('[data-live-enhancement-status]').includes('未验证') && !count('[data-rate-apply]:enabled,.rates-bottom .switch:enabled'),'rates unavailable');
    await go('world','director');
    check(el('#director-canvas').hidden && el('[data-v2="wave-time"]').disabled,'automatic director preview');
    if([27408575,27501645].includes(result.build)){
      const wave=await invoke('get_monster_portal_event_state');
      check(!el('#director-stats').hidden&&el('#director-end').hidden,'read-only director');
      check(wave.pid===connection.pid&&wave.detail.build===result.build&&wave.read_only,'wave owner');
      check(text('#director-enabled')===(wave.detail.enabled===1?'已启用':'未启用'),'switch separate from phase');
      if(wave.detail.enabled===1 && wave.detail.state===0)
        check(text('#director-event-state')==='等待下一波','waiting is not active');
      // In an active wave the second IPC call may observe another spawn.
      // The replay suite compares each exact value from a single capture.
      for(const [k,v] of Object.entries(wave.detail.counters)){
        const shown=text('[data-wave-stat="'+k+'"]');
        check(v==null?shown==='—':/^[0-9]+$/.test(shown),k);
      }
      result.wave=wave.state;
      result.waveCounters=wave.detail.counters;
    }
    const terrain=await invoke('get_portal_director_grid_map');
    const valid=terrain.surface_rows.map((r,x)=>r>=0?x:-1).filter(x=>x>=0);
    const col=valid[Math.floor(valid.length/2)];
    check(terrain.pid===connection.pid && valid.length>0,'terrain');
    el('#director-strategy').value='单门测试';
    el('#director-strategy').dispatchEvent(new Event('change',{bubbles:true}));
    change('#director-x',String(col));
    el('[data-v2="preview-director"]').click();
    await wait(()=>el('#director-canvas').offsetWidth>0,'terrain preview');
    check(text('#director-points')==='1 · ('+col+', '+terrain.surface_rows[col]+')' &&
      el('[data-v2="generate-director"]').disabled,'terrain coordinate');
    await go('world','pandora');
    await wait(()=>count('[data-live-pandora-event]')>1 && text('#pandora-plan-size')==='0 项','isolated queue');
    const events=[...document.querySelectorAll('[data-live-pandora-event]')];
    result.events=events.length;
    check(!el('#pandora-plan').open && text('#pandora-selected')==='未选择事件','event selection');
    const keys=events.slice(0,2).map(row=>row.dataset.livePandoraEvent);
    for (const [i,key] of keys.entries()) {
      el('[data-live-pandora-event="'+key+'"]').click();
      await wait(()=>el('[data-pq="add"]:enabled'),'queue add');
      el('[data-pq="add"]').click();
      await wait(()=>text('#pandora-plan-size')===(i+1)+' 项','queue length');
    }
    el('[data-pq="up"][data-index="1"]').click();
    await wait(()=>el('[data-pq="reload"]:enabled'),'queue reorder');
    result.localPlan=(await invoke('get_pandora_queue')).keys;
    check(result.localPlan.join(',')===[keys[1],keys[0]].join(','),'queue order');
    check(el('[data-pq="dispatch"]').disabled && el('[data-live-pandora-force]').disabled && el('[data-live-pandora-apply]').disabled,'local plan only');
    await go('map');
    check(el('#map-canvas')?.width>0 && el('[data-map-write-toggle]')?.disabled,'map');
    step='map/materials';
    el('[data-map-names]').click();
    await wait(()=>count('[data-map-mat]')>0 || text('#map-names-note').includes('没有可对照'),'map dictionary');
    result.materials=count('[data-map-mat]');
    if (result.materials) {
      const id=el('[data-map-mat]').dataset.mapMat;
      change('#map-names-query','#'+id);
      check(count('[data-map-mat]')===1,'material search');
      el('[data-map-mat]').click();
      await wait(()=>count('[data-map-hit]')>0,'map material not found');
      check(el('#map-resource-id').value===id,'material id');
      el('[data-map-hit]').click();
      await wait(()=>text('#map-selection-details').length>0,'selection details');
      check(!count('[data-room-overlay]') && el('[data-map-write-toggle]').disabled,'map selection');
    } else closeDialog();
    await go('map','structures');
    check(!count('#structure-canvas') && !count('.scan-grid'),'automatic preview');
    el('[data-v2="scan-structures"]').click();
    await wait(()=>count('.structure-report summary')>0,'structure scan');
    result.rooms=count('.structure-report summary');
    check(!el('[data-v2="delete-structure"],[data-site-confirm]'),'no direct structure deletion');
    check(!count('.scan-grid'),'scan opened a preview by itself');
    const entries=()=>[...document.querySelectorAll('[data-room-index]')];
    const candidate=entries().find(node=>/个候选|图层接近/.test(node.innerText));
    if (candidate) {
      step='map/candidate';
      candidate.click();
      await wait(()=>el('.scan-object-summary'),'candidate detail');
      check(!!el('.scan-changes') && el('.scan-object-list').hidden,'candidate preview');
      check(el('[data-focus-room]').getBoundingClientRect().bottom<=el('.scan-detail').getBoundingClientRect().bottom,'locate hidden');
      result.candidates=count('.scan-review select option');
      if (result.candidates>1) {
        const sel=el('.scan-review select');
        sel.selectedIndex=1;
        sel.dispatchEvent(new Event('change',{bubbles:true}));
        check(sel.selectedIndex===1 && el('.scan-object-list').hidden,'candidate switch');
      }
      if (!el('.scan-object-summary').disabled) {
        el('.scan-object-summary').click();
        check(el('.scan-object-list').offsetHeight>0 && count('[data-review-state]')>0,'object review');
        el('[data-review-state]').click();
        check(text('.scan-cell').includes(', ') && !count('[data-room-overlay]'),'local cell check');
      }
    }
    const match=entries().find(node=>/逐层匹配|分段匹配/.test(node.innerText));
    if (match) {
      step='map/registration';
      match.click();
      await wait(()=>el('.scan-detail')?.dataset.current===match.dataset.roomIndex && el('.scan-grid'),'room details');
      check(text('.scan-detail').includes('匹配图层'),'layer match');
      el('[data-focus-room]').click();
      await wait(()=>el('[data-room-overlay]'),'location recheck');
      check(el('[data-map-write-toggle]').disabled,'room read only');
      result.overlay=true;
    } else closeDialog();
    await go('map','entities');
    await wait(()=>el('#entity-grid .entity-card'),'entity catalog');
    result.presentTypes=count('[data-object-type]');
    check(!count('[data-entity-create],[data-entity-batch]'),'entity controls');
    if (result.presentTypes) {
      (el('[data-object-type="portal"]')||el('[data-object-type]')).click();
      await wait(()=>el('.object-groups summary'),'object groups');
      check(count('.object-groups summary')===1 && !count('[data-object-focus]'),'group initially folded');
      el('.object-groups summary').click();
      await wait(()=>el('[data-object-focus]'),'coordinates');
      const point=text('[data-object-focus]');
      el('[data-object-focus]').click();
      await wait(()=>text('#coordinate-text').includes(point),'object location');
      check(text('#map-selection-details b').includes('· 1 格'),'single cell');
    }
    await go('saves');
    result.saves=count('[data-live-slot]');
    check(result.saves>0 && el('[data-v2="restore-snapshot"]')?.disabled,'saves');
    await go('saves','maps');
    check(el('#saved-canvas').hidden && el('#saved-file option'),'automatic save map preview');
    el('#saved-load').click();
    await wait(()=>count('[data-grid-mat]')>0,'save map material grid');
    result.saveMaterials=count('[data-grid-mat]');
    check(el('#saved-canvas').width>0 && /\d+ × \d+/.test(text('#saved-size')),'save map size');
    const mat=el('[data-grid-mat]').dataset.gridMat;
    change('#saved-filter','#'+mat);
    check(count('[data-grid-mat]')===1,'save material lookup');
    el('[data-grid-mat]').click();
    check(!count('[data-v2="prepare-offline"]'),'editing controls on read-only map');
    await go('saves','inventory');
    await wait(()=>count('[data-offline-item]')>0,'save inventory');
    check(el('#offline-qty')?.disabled,'save read only');
    const slots=await invoke('get_save_manager_catalog');
    const slot=slots.slots[state.slot],file=el('#offline-world').value;
    const disk=await invoke('get_offline_save_data',{slot:slot.slot,profile:slot.profile,file,include_zero:true});
    check(disk.ok&&disk.slot===slot.slot&&disk.file===file,'offline source');
    result.offlineItems=readOffline(disk.entries,disk.chain_length);
    el('[data-offline-select]').click();
    check(el('[data-v2="prepare-offline"]').disabled,'save editing');
    el('[data-offline-tab="tech"]').click();
    result.offlineTech=readOffline(disk.technology,disk.technology_count);
    check(result.offlineTech>0,'offline technology');
    await go('tools');
    check(count('[data-tool-view]')===4,'tools');
    await go('tools','data');
    await wait(()=>text('#embedded-data-status').includes('网格已核验'),'embedded catalog');
    check(!!el('#local-data-source').value && text('#embedded-data-status').includes('1367'),'game directory');
    await go('tools','updates');
    await wait(()=>text('#main').includes('当前版本 v'),'version information');
    check(el('[data-v2="stage-update"]').disabled && el('[data-v2="apply-staged-update"]').disabled,'release channel');
    await go('tools','history');
    await wait(()=>el('[data-log-export]'),'history page');
    result.history=count('[data-log-row]');
    if (!result.history) check(el('[data-log-export]').disabled,'empty history export');
    await go('features');
    check(count('.launch-card')===Number(text('#launcher-count')),'player directory');
    check(!el('[data-v2=export-features],[data-port-status]'),'no engineering reports');
    result.views=visited.size;
    check(result.views===30,'views opened '+result.views);
    check(!window.__CTW_ERRORS?.length,'frontend exception');
    check((await invoke('connection_status')).pid===connection.pid,'game changed');
    result.ok=true;
  };
  document.addEventListener('DOMContentLoaded',()=>{
    run().catch(error=>{
      result.step=step;
      result.error=String(error.message || error).slice(0,150);
    }).finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(result);});
  },{once:true});
})();
