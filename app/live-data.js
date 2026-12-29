/* 科技树右栏固定：左边滚动时右侧不动 */
(function injectLayoutFixes() {
  if (document.getElementById('dsh-layout-fixes')) return;
  const style = document.createElement('style');
  style.id = 'dsh-layout-fixes';
  style.textContent = [
    '.magic-layout .spell-toolbar{gap:8px;flex-wrap:wrap;margin-bottom:12px}',
    '.magic-layout .spell-toolbar .help{margin-left:auto}',
    '.magic-layout .spell-toolbar [data-live-magic-collect]{margin-left:0!important}',
    '.magic-layout .spell-card-top{padding-right:14px}',
    '.magic-layout .spell-icon.real-art{grid-template:100% / 100%}.magic-layout .spell-icon.real-art img{min-width:0;min-height:0}',
    '.magic-layout .spell-card p span{font-variant-numeric:tabular-nums}',
    '@media(min-width:1251px) and (max-height:930px){.magic-layout .spell-grid{gap:9px}.magic-layout .spell-card{min-height:0;padding:10px 13px}.magic-layout .spell-card-top{margin-bottom:5px}.magic-layout .spell-icon.real-art{width:32px;height:32px}.magic-layout .spell-card p{line-height:1.55}}',
    '@media(min-width:1251px) and (max-height:820px){#main:has(.magic-layout){padding-block:14px}#main:has(.magic-layout) .page-heading{margin-bottom:12px}#main:has(.magic-layout) .secondary-nav{margin-bottom:12px}.magic-layout .spell-card{padding-block:7px}.magic-layout .spell-card-top{margin-bottom:4px}}',
    '.tech-layout{align-items:start}',
    '.tech-side{align-self:start;max-height:max(260px,calc(100vh - 335px));overflow-y:auto}',
    '.tech-canvas{min-height:0;overflow:visible}',
    '.recipe-layout{align-items:start}',
    '.recipe-main,.recipe-list,.recipe-side{align-self:stretch}',
      // 物品页：左表滚动时右侧详情固定
      '.catalog-layout{align-items:start}',
      '.creature-toolbar [hidden],.creature-batch[hidden],.heading-actions [hidden]{display:none!important}',
      '.creature-table td.mono{font-size:11px;overflow-wrap:anywhere}',
      '#item-inspector{position:sticky;top:16px;align-self:start;max-height:calc(100vh - 190px);overflow-y:auto}',
      '#items-body button[aria-pressed=true],#item-inspector button[aria-pressed=true]{color:var(--gold);background:rgba(200,151,66,.16)}',
      '#items-body button.tiny-state{cursor:pointer;padding:4px;white-space:nowrap;border-radius:5px;color:var(--muted)}',
      '#items-body button.tiny-state[aria-pressed=true]{color:var(--gold)}',
      '#items-body td:last-child{white-space:nowrap;width:122px}',
      '.data-table:has(#items-body) th:nth-child(2){width:30%}#items-body .item-cell{overflow-wrap:anywhere}',
      '.no-icons .pixel-item,.no-ids .item-cell small,.no-prices tr>:nth-child(5),.no-flags tr>:nth-child(6){display:none}',
      '.bulkbar:has(#bulk-label){flex-wrap:wrap;gap:6px;position:sticky;bottom:0;z-index:1}',
      '.bulkbar:has(#bulk-label) .input-line{margin-left:auto;flex-wrap:wrap;gap:6px}',
      '#bulk-label{font-size:14px}.bulkbar [hidden]{display:none}',
      '#bulk-review{max-height:42vh;overflow:auto;margin:12px 0;overflow-wrap:anywhere}',
      // 地图右侧检查面板：内容比视口长，要能滚
      '.map-inspector{max-height:100%;overflow-y:auto}.map-stage{min-height:130px}.map-floating{pointer-events:none}',
      '#map-canvas{touch-action:none}.map-toolbar{flex-wrap:wrap}.map-toolbar select{width:auto;height:29px}',
      '#map-favs{display:flex;gap:5px;overflow:auto;flex:1}.material-palette{padding:8px 12px}',
      '#map-dwarves,#map-results{max-height:120px;overflow:auto}.map-inspector .chip{margin:3px 3px 0 0}',
      '#map-resource-id{min-width:0;flex:1}.map-inspector .input-line .btn{flex-shrink:0}',
    '.director-layout .director-runtime{margin:0 0 12px;gap:12px}.director-layout .director-status,.director-layout .director-controls,.director-layout .director-map-panel{padding:14px}',
    '.director-layout .director-status h3{margin:0}.director-runtime .director-status{display:flex;flex-direction:column;gap:7px;justify-content:space-between}.director-runtime .director-status .big-time{line-height:1.05;font-size:27px}',
    '.director-layout>div{display:flex;flex-direction:column;min-width:0}.director-layout .director-map-panel{flex:1}.director-layout .director-scene{margin:0;display:grid;place-items:center;min-height:110px;height:clamp(120px,calc(100vh - 583px),320px)}',
    '.director-layout .director-scene canvas{position:absolute;inset:0;margin:auto;width:auto;height:auto;max-width:100%;max-height:100%;image-rendering:pixelated}.director-layout [hidden]{display:none!important}.director-layout .panel-head{margin-bottom:9px}',
    '#director-empty{padding:16px;text-align:center}.director-layout .director-controls .field{margin-bottom:9px}.director-controls .v2-form-grid{grid-template-columns:1fr 1fr;gap:10px}',
    '.director-controls .field>span{margin-bottom:5px}.director-controls input,.director-controls select{height:32px;min-width:0}.director-controls .btn.full,#director-hint{margin-top:9px}#director-hint{line-height:1.5}',
    '.director-map-panel #director-points{margin-top:9px;flex:0 0 36px;min-height:36px;flex-wrap:nowrap;overflow:auto}#director-points .point-chip{white-space:nowrap;flex:none}.director-status .inline-buttons{gap:5px}',
    '.director-layout .director-map-panel{display:flex;flex-direction:column}.director-layout .director-scene{flex:1 1 auto}.director-layout .director-status{min-width:0}.director-layout #director-event-detail{text-wrap:balance}',
    '@media(max-height:800px){#main:has(.director-layout){padding-block:12px}#main:has(.director-layout) .page-heading,#main:has(.director-layout) .secondary-nav{margin-bottom:12px}.director-layout .director-controls .field{margin-bottom:7px}.director-layout .director-controls .field>span{margin-bottom:4px}}',
    '@media(max-height:710px){.director-layout .director-controls,.director-layout .director-map-panel,.director-layout .director-status{padding:11px}.director-layout .director-runtime{margin-bottom:10px}.director-layout .director-scene{min-height:90px;height:96px}.director-layout .director-controls .field{margin-bottom:6px}}',
    '.diag-grid .panel-pad{padding:14px 18px}.diag-grid .panel-head{margin-bottom:9px}',
    '.diag-grid .detail-key{margin:7px 0;line-height:1.45;font-size:12px;gap:8px}.diag-grid summary{cursor:pointer}',
    '.diag-grid details>summary{font-size:12px;color:var(--muted)}.diag-grid details{margin-top:8px}',
    '.diag-grid .diag-problem b{color:var(--gold)}.diag-grid .help{margin:8px 0 0}.diag-grid+[data-report-result]:empty{display:none}',
    '.diag-actions{display:flex;gap:8px;flex-wrap:wrap;margin-top:12px}.diag-actions .btn{flex:1;white-space:nowrap}',
    '.diag-policy{max-height:32vh;overflow:auto}.diag-policy summary{cursor:pointer}.diag-policy details{padding:8px 0;border-bottom:1px solid var(--line);overflow-wrap:anywhere}',
    '.diag-policy p{margin:6px 0}.diag-filter{display:flex;flex-wrap:wrap;gap:8px;margin:8px 0}.diag-filter input{min-width:140px;flex:1}.diag-filter select{max-width:150px}',
    '[data-slot-editor] .slot-save-actions{display:flex;gap:8px;justify-content:flex-end;margin-top:12px}',
    '[data-slot-editor] .slot-save-actions .btn{margin:0}',
    '[data-slot-editor] .slot-save-actions .primary{min-width:118px}',
    '.dwarf-spawn-dialog [data-dwarf-spawn-result]:empty{display:none}',
    '.craft-cell{overflow:hidden}',
    '.craft-cell b{display:block;max-width:100%;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;font-size:10px;line-height:1.25}'
  ].join('\n');
  document.head.appendChild(style);
})();
/* 桌面运行时的数据入口。列表、详情、点击和刷新共享同一份真实快照。
   设计稿只提供布局；这里替换它的四个数据渲染函数，不再观察 DOM 后补值。 */
(function () {
  'use strict';
    const rawInvoke = window.__TAURI__?.core?.invoke;
    // Reads used by navigation and refresh carry page/version checks. Let
    // them finish even while a write or an unrelated slow read is pending.
    // Keep mutations, stateful jobs and unknown commands in the ordered lane.
    const independentReads=new Set([
      'read_weather_control','stop_weather_control','get_vital_locks','item_icons','map_block_catalog','map_block_tiles','map_scenery','compare_map_materials','get_map_pins','get_map_favorite_blocks','map_find_resource','map_dwarf_markers',
      'get_structure_preview','scan_map_structures',
      'connection_status','read_time','read_basics','read_gold','get_xp_control_state',
      'get_timer_locks','get_gold_economy_state','get_operation_history','get_operation_history_state',
      'get_save_manager_catalog','get_recent_play_record','get_offline_save_data','read_dwarves','get_creature_list','get_pet_houses','get_pet_limit_state',
      'read_items','get_category_catalog','get_item_states','get_locked_items','get_item_quick_settings',
      'get_resource_tech_control_state','get_recipe_editor_catalog','get_tech_tree','get_tech_definitions',
      'get_procurement_catalog','get_magic_items','get_portals',
      'get_magic_portal_duration_multiplier','get_other_features','get_ctw_enhancement_state',
      'get_monster_portal_event_state','get_wave_countdown_state','get_wave_catalog','get_pandora_status',
      'get_pandora_events','get_pandora_override_status','get_portal_director_presets','get_skills',
    ]);
    let invokeQueue = Promise.resolve();
    const invoke = rawInvoke ? function (command, args) {
      const run = () => rawInvoke(command, args);
      if(independentReads.has(command))return Promise.resolve().then(run);
      const job = invokeQueue.then(run, run);
      invokeQueue = job.then(() => undefined, () => undefined);
      return job;
    } : function () {
      return Promise.reject(new Error('未在桌面外壳中运行'));
    };

  // Keep the action identifier available for a report without interrupting navigation.
  function reportIpc(what,error){
    const message=error?.message||String(error||'未知错误');
    console.error('[IPC]',what,message);
    if(window.showToolError)window.showToolError('操作未完成',message,String(what),what);
    else toast(message);
  }
  function clearIpcNotice(command){
    const bar=document.getElementById('shell-error');
    if(bar?.dataset.command===command)bar.remove();
  }
  const resources = {
    dwarves: { command: 'read_dwarves' },
    creatures: { command: 'get_creature_list', ttl: 5000 },
    pets: { command: 'get_pet_houses', ttl: 1800 },
    petLimit: { command: 'get_pet_limit_state', ttl: 15000 },
    items: { command: 'read_items', ttl: 5000 },
    categories: { command: 'get_category_catalog', ttl: 15000 },
    itemStates: { command: 'get_item_states' },
    itemLocks: { command: 'get_locked_items' },
    recipes: { command: 'get_recipe_editor_catalog', ttl: 60000 },
    tech: { command: 'get_tech_tree', ttl: 10000 },
    techFiles: { command: 'get_tech_definitions', ttl: 120000 },
    shop: { command: 'get_procurement_catalog', ttl: 30000, args:{include_all:true} },
    magic: { command: 'get_magic_items', ttl: 60000 },
    portals: { command: 'get_portals', ttl: 2000 },
    entities: { command: 'get_special_entity_catalog', ttl: 5000 },
    hidden: { command: 'get_resource_tech_control_state', ttl: 15000 },
    patches: { command: 'get_other_features' },
    map: { command: 'map_scan' },
    mapFavorites: { command: 'get_map_favorite_blocks', ttl: 30000 },
    quick: { command: 'get_item_quick_settings' },
    gold: { command: 'read_gold' },
    basics: { command: 'read_basics' },
    xpControl: { command: 'get_xp_control_state', ttl: 5000 },
    time: { command: 'read_time' },
    locks: { command: 'get_timer_locks' },
    vitalLocks: { command: 'get_vital_locks', ttl:1500 },
    goldRule: { command: 'get_gold_economy_state' },
    history: { command: 'get_operation_history_state', ttl: 5000 },
    historyList: { command: 'get_operation_history' },
    saves: { command: 'get_save_manager_catalog', ttl: 30000 },
    skills: { command: 'get_skills' }
  };
  for (const entry of Object.values(resources)) {
    Object.assign(entry, { value: null, error: '', loading: false, version: 0, pending: null, time: 0 });
  }
  // The build identifier is also sent by writable Steam builds. An explicit
  // capability from Rust takes precedence over the legacy read-only marker.
  function restrictedBuild(status){
    if(!status?.connected || status.writable===true)return null;
    return status.read_only_build || (status.writable===false ? status.build || '未识别' : null);
  }
  let session = null, epoch = 0, connectionVersion = 0, connectionPending = null;
  let connection = { connected: false, issue:'checking', reason: '正在检查游戏连接' };
  const waitingForWorld=()=>connection.issue==='world_pending';
  const temporarilyBlocked=()=>!connection.connected||waitingForWorld();
  const localDataState = { version: 0, value: null, error: '', message: '', loading: false, pending: null };
  const embeddedDataState = { value: null, error: '', loading: false, pending: null };
  let portalClosePending = null;
  let xpBusy = false;
  let xpUnconfirmed = null;
  const portalBusy = new Set();
  let entityCategory = '', entityGroup = '', entityScope = 'all';
  const entityUI={pending:false,receipt:null,dialog:null};
  let selectedDwarf = null, selectedItem = null, dwarfSearch = '';
  let techDetail = { key: '', value: null, loading: false, error: '' };
  let techStateSelection = null;
  let techBusy = false;
  const techConfirmations=new WeakMap();
  const techIdentity=tree=>JSON.stringify([tree?.pid,tree?.world_session,tree?.tree_key,
    tree?.nodes?.map(n=>[n.id,n.group,n.index,n.state,n.progress,n.address])]);
  function techBatchSource(){
    const tree=resources.tech.value, ctx=liveWorld(tree);
    return ctx && /^[a-f0-9]{64}$/.test(tree?.tree_key||'') ?
      {expected_pid:ctx.pid,expected_world_session:ctx.world_session,expected_tree_key:tree.tree_key}:null;
  }
  const initialShopView=()=>({query:'',category:'',page:0,id:'',direct:false,pending:false,restore:null});
  const shopView=initialShopView();
  const portalPresetState = { value: null, loading: false, error: '', pending: null };
  let portalPresetSelected = '';
  const directorRuntimeState = { event: null, loading: false, error: '', pending: null };
  const waveCatalogState = { value: null, loading: false, error: '', pending: null, component: '' };
  const dwarfChecks = new Set(), itemChecks = new Set(), creatureChecks = new Set();
  const escape = value => String(value ?? '').replace(/[&<>"']/g, c => ({
    '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;'
  }[c]));
  const number = value => typeof value === 'number' && Number.isFinite(value);
  const fixed = value => number(value) ? value.toFixed(1) : '—';
  const integer = value => number(value) ? value.toLocaleString('en-US') : '—';
  const isCreaturePage = () => state.page === 'creatures' && !state.v2View;
  const isItemPage = () => state.page === 'items' && !state.v2View && state.itemTab === '库存';
  const dwarves = () => resources.dwarves.value?.dwarves || [];
  const foodLimit = d => number(d?.max_satiety)&&d.max_satiety>0&&d.max_satiety<=100 ? d.max_satiety : 10;
  const dwarfRole = d => d.hero?.id ? '英雄 · '+(d.gender||'—')+' · #'+d.hero.serial : d.gender||'—';
  const trayActive = () => state.page === 'items' && state.v2View === 'dismantle';
  const inventory = () => resources.items.value?.items || [];
  const dwarfKey = d => d.address;
  const itemArt=window.CTWItemIcons({invoke,escape,fallback:pixelItem});
  const itemPicture=itemArt.markup;

  // 设计稿原本只在矮人页签保留示例表格。运行时页签也必须走同一份
  // Rust 扫描结果，避免切换到怪物或其他后退成静态占位内容。
  window.addEventListener('click', event => {
    const tab = event.target.closest('[data-creature-tab]');
    if (!tab || !isCreaturePage()) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    const next = tab.dataset.creatureTab || '矮人';
    if (next==='宠物') {
      creatureChecks.clear();focusedCreature=null;dwarfSearch='';
      navigate('creatures','pets');
      return;
    }
    if (state.creatureTab === next) return;
    state.creatureTab = next;
    creatureChecks.clear();
    dwarfSearch = '';
    focusedCreature = null;
    render();
    if (!resources.creatures.value) refreshActive(true);
  }, true);
  const itemKey = item => JSON.stringify([item.slot, item.name_en]);
  let itemFilter = '', showEmptyInventory = false, itemBatchBusy = false, flagBusy = false, itemLockBusy = false;
  const itemId = item => item.name_en.trim().toLowerCase();
  const noteOf = item => resources.itemStates.value?.proof?.[itemId(item)] || '';
  const marked = (item, flag) => resources.itemStates.value?.[flag]?.includes(itemId(item)) || false;
  const itemLock = item => resources.itemLocks.value?.locked?.find(row => row.name.toLowerCase() === item.name_en.toLowerCase());
  const stockQty=n=>Number.isInteger(n) && n>=0 && n<=99999;
  const stockSlot=s=>typeof s==='string' && /^0x[0-9a-f]{1,8}$/i.test(s) && Number(s)>0;
  const stockBusy=()=>itemBatchBusy || itemLockBusy || quickBusy;
  function stockSource(key='items') {
    const data=resources[key].value, ctx=liveWorld(data), locks=resources.itemLocks.value;
    if (!ctx || !data.ok || !/^[a-f0-9]{64}$/.test(data.catalog_token||'') || !locks?.ok ||
        locks.pid!==ctx.pid || !Array.isArray(locks.locked) || (locks.locked.length &&
        (locks.world_session!==ctx.world_session || locks.catalog_token!==data.catalog_token))) return null;
    return {...ctx,catalog_token:data.catalog_token};
  }
  function stockCurrent(version,key,ctx) {
    return !!ctx && worldCurrent(version,key,ctx) && resources[key].value.catalog_token===ctx.catalog_token;
  }
  function stockReply(r,ctx) {
    return worldReply(r,ctx) && r.catalog_token===ctx.catalog_token;
  }
  function stockVerified(r,ctx,settings) {
    const entries=Object.entries(settings);
    if (!stockReply(r,ctx) || r.readback_ok!==true || !Array.isArray(r.missing) || r.missing.length ||
        r.applied!==entries.length || !Array.isArray(r.verified) || r.verified.length!==entries.length ||
        r.changed_values!==entries.filter(([,v])=>v.before!==v.qty).length ||
        r.locked!==entries.filter(([,v])=>v.lock).length) return false;
    const pending=new Map(entries.map(([name,v])=>[name.toLowerCase(),v]));
    for (const row of r.verified) {
      const id=typeof row?.name_en==='string'?row.name_en.toLowerCase():'', goal=pending.get(id);
      if (!goal || !stockSlot(row.slot) || Number(goal.slot)!==Number(row.slot) ||
          goal.before!==row.before || goal.qty!==row.qty) return false;
      pending.delete(id);
    }
    return pending.size===0;
  }
  function refreshStock() {
    const keys=['items','itemLocks','history'];
    if (resources.quick.value || quickActive()) keys.push('quick');
    if (resources.gold.value || resources.basics.value) keys.push('gold','basics');
    return Promise.all(keys.map(k=>load(k,true)));
  }
  function stockRowReady(row) {
    return !!row && stockSlot(row.slot) && stockQty(row.qty) &&
      inventory().filter(v=>itemId(v)===itemId(row)).length===1;
  }
  async function requestStockRow(row,toggle) {
    const ctx=stockSource(),version=epoch, lock=row&&itemLock(row);
    if (stockBusy() || !ctx || !stockRowReady(row)) return;
    const enabled=toggle&&!lock;
    const qty=toggle && lock ?lock.qty:quantityInput(document.getElementById('item-amount'));
    if (qty===null) return toast('请输入 0 至 99999 的整数');
    if (lock && lock.qty!==qty) return toast('请先解除该物品的数量锁定');
    const args={...ctx,name_en:row.name_en,qty};
    if (toggle) args.enabled=enabled;
    if (!toggle || enabled) Object.assign(args,{slot:row.slot,before:row.qty});
    const command=toggle?'toggle_item_lock':'modify_item_qty';
    itemLockBusy=true;paintLists();
    try {
      const result=toggle?await invoke('toggle_item_lock',args):await invoke('modify_item_qty',args);
      if (!stockCurrent(version,'items',ctx)) return;
      const setting={slot:row.slot,before:row.qty,qty,lock:enabled};
      const valid=toggle && !enabled ? stockReply(result,ctx) && !result.enabled &&
        result.name_en===row.name_en && result.qty===qty : stockVerified(result,ctx,{[row.name_en]:setting}) &&
        result.before===row.qty && result.after===qty && result.changed===(row.qty!==qty);
      if (!valid || (toggle && result.enabled!==enabled))
        throw new Error(result?.error || '物品、数量或锁定回读不符，请刷新核对');
      clearIpcNotice(command);
      toast(toggle?(enabled?'已锁定在 '+qty+'，每 0.5 秒核对':'已取消锁定'):
        result.changed?row.name_cn+' '+result.before+' → '+result.after:'数量没有变化');
    } catch(e) {
      if (stockCurrent(version,'items',ctx)) reportIpc(command,e);
    } finally {
      try { if (stockCurrent(version,'items',ctx)) await refreshStock(); }
      finally { itemLockBusy=false;paintLists();paintQuick(); }
    }
  }
  function quantityInput(input) {
    const qty = input?.valueAsNumber;
    return Number.isInteger(qty) && qty >= 0 && qty <= 99999 ? qty : null;
  }
  const selected = (key, list, getKey) => list.find(row => getKey(row) === key);
  function setHtml(node, html) {
    if (node && node.innerHTML !== html) node.innerHTML = html;
  }
  function text(selector, value) {
    const node = document.querySelector(selector);
    if (node && node.textContent !== String(value)) node.textContent = value;
  }
  function empty(entry, noun, columns) {
    const message = entry.error ? '读取失败：' + entry.error :
      entry.loading || !entry.value ? '正在读取' + noun + '…' : '当前没有' + noun;
    return `<tr><td colspan="${columns}"><div class="empty-state" role="status">${escape(message)}</div></td></tr>`;
  }
  function localDataFiles(data) {
    const files = data?.files || {};
    return {
      resources: files.resource_files ?? files.resources ?? 0,
      recipes: files.recipe_files ?? files.recipes ?? 0,
      other: files.other_xml_files ?? 0,
      modDirs: files.mod_dirs ?? files.mods ?? 0,
      modFiles: files.mod_files ?? files.mod_resources ?? 0,
    };
  }
  // A late response from the previous directory must never replace a fresh catalog.
  function acceptLocalSource(result, refresh) {
    const root = localDataState.value?.game_root || resources.recipes.value?.game_root;
    const changed = root !== result?.game_root;
    localDataState.value = result;
    if (!refresh && !changed) return;
    localDataState.version++;
    for (const key of ['recipes','techFiles']) {
      const entry = resources[key];
      entry.version++;
      Object.assign(entry,{value:null,pending:null,loading:false,error:'',failed:false,time:0});
    }
    document.querySelector('#template-preview,#item-links,#quest-browser,#quest-log')?.closest('.dialog-overlay')?.remove();
    if (changed) {
      techMode=''; techFileIndex=0;
      Object.assign(recipePanel,{key:'',query:'',file:'',material:'',recipePage:0,materialPage:0});
    }
    recipePanel.data=null;
    if (changed) recipeDrafts.clear();
    resetRecipeGrid(!changed);
    if (recipeActive()) load('recipes',true);
    if (techPage()) load('techFiles',true);
  }
  function loadLocalData(force = false) {
    if (!invoke || localDataState.pending) return localDataState.pending || Promise.resolve();
    if (!force && localDataState.value) return Promise.resolve(localDataState.value);
    localDataState.loading = true;
    localDataState.error = '';
    localDataState.message = '';
    paintLocalData();
    const requestEpoch = epoch;
    const job = Promise.resolve().then(() => invoke('sync_local_data', {})).then(result => {
      if (requestEpoch !== epoch) return null;
      if (!result?.ok) throw new Error(result?.error || '没有定位到本地游戏目录');
      acceptLocalSource(result, force);
      return result;
    }).catch(error => {
      if (requestEpoch !== epoch) return null;
      acceptLocalSource(null, true);
      localDataState.error = String(error?.message || error);
      return null;
    }).finally(() => {
      localDataState.loading = false;
      localDataState.pending = null;
      paintLocalData();
    });
    localDataState.pending = job;
    return job;
  }
  function loadEmbeddedData(force = false) {
    if (!invoke || embeddedDataState.pending) return embeddedDataState.pending || Promise.resolve();
    if (!force && embeddedDataState.value) return Promise.resolve(embeddedDataState.value);
    embeddedDataState.loading = true;
    embeddedDataState.error = '';
    paintLocalData();
    const job = Promise.resolve().then(() => invoke('read_embedded_data', {})).then(result => {
      if (!result?.ok) throw new Error(result?.error || '内嵌目录校验失败');
      embeddedDataState.value = result;
      return result;
    }).catch(error => {
      embeddedDataState.error = String(error?.message || error);
      return null;
    }).finally(() => {
      embeddedDataState.loading = false;
      embeddedDataState.pending = null;
      paintLocalData();
    });
    embeddedDataState.pending = job;
    return job;
  }
  function paintLocalData() {
    if (state.page !== 'tools' || state.v2View !== 'data') return;
    if (!localDataState.value && !localDataState.error && !localDataState.message && !localDataState.loading) loadLocalData();
    if (!embeddedDataState.value && !embeddedDataState.error && !embeddedDataState.loading) loadEmbeddedData();
    xmlBundle.refresh();
    const source = document.getElementById('local-data-source');
    const status = document.getElementById('local-data-status');
    const embedded = document.getElementById('embedded-data-status');
    const sync = document.querySelector('[data-v2="sync-local"]');
    const choose = document.querySelector('[data-v2="choose-game-folder"]');
    const read = document.querySelector('[data-v2="read-embedded"]');
    if (source) source.value = localDataState.value?.game_root || (localDataState.loading ? '正在自动识别…' : '未找到有效游戏目录');
    if (status) {
      if (localDataState.loading) status.textContent = '正在统计资源、配方和 Mod 文件…';
      else if (localDataState.error) status.textContent = `读取失败：${localDataState.error}`;
      else if (localDataState.value) {
        const files = localDataFiles(localDataState.value);
        status.textContent = `${localDataState.value.source || '本地目录'} · 资源 ${files.resources} · 配方 ${files.recipes} · 其它 XML ${files.other} · Mod 目录 ${files.modDirs}`;
      } else status.textContent = localDataState.message || '尚未定位本地游戏目录';
    }
    const current = localDataState.value, files = current?.files;
    const auto = document.querySelector('[data-v2="auto-game-folder"]');
    if (auto) {
      auto.hidden = !current?.manual_directory;
      auto.disabled = localDataState.loading;
    }
    const mode = current?.source === '手动选择' || current?.source === '已保存的游戏目录' ? '手动目录' : '自动识别';
    text('#local-data-mode', mode + (current?.build_id ? ` · Steam ${current.build_id}` : ''));
    text('#local-data-counts', files ? [
      `本体翻译 ${files.translations ?? '—'} · 科技树 ${files.tech_trees ?? '—'} · 结构模板 ${files.structure_templates ?? '—'}`,
      `Mod 资源 ${files.mod_resources ?? '—'} · 配方 ${files.mod_recipes ?? '—'} · 翻译 ${files.mod_translations ?? '—'}`
    ].join('\n') : '');
    text('#local-data-warning', [
      !localDataState.loading && localDataState.message,
      current?.saved_missing && '原目录不可用，临时使用当前目录，已保存的选择保持不变。',
      current?.different_installation && '文件目录与当前游戏不同，本局状态以运行中的游戏为准。'
    ].filter(Boolean).join(' '));
    const tasks = document.querySelector('#main [data-world-diag]');
    if (tasks) tasks.disabled = localDataState.loading || !current || !!tasks.dataset.pending;
    if (embedded) {
      const data = embeddedDataState.value;
      if (embeddedDataState.loading) embedded.textContent = '正在校验内嵌目录…';
      else if (embeddedDataState.error) embedded.textContent = `读取失败：${embeddedDataState.error}`;
      else if (data) embedded.textContent = `功能 ${data.features ?? 0} · 翻译 ${data.translations ?? 0} · 结构 ${data.structures ?? 0}（网格已核验 ${data.valid_structures ?? 0}） · 科技树 ${data.tech_trees ?? 0} · 潘多拉 ${data.pandora_events ? '已载入' : '缺失'}`;
      else embedded.textContent = '尚未读取内嵌目录';
    }
    if (sync) sync.disabled = Boolean(localDataState.loading);
    if (choose) choose.disabled = Boolean(localDataState.loading);
    if (read) read.disabled = Boolean(embeddedDataState.loading);
  }
  function reconcile() {
    const ds = dwarves(), its = inventory();
    if (!selected(selectedDwarf, ds, dwarfKey)) selectedDwarf = ds[0] ? dwarfKey(ds[0]) : null;
    // 同一批库存会随多个界面请求重复绘制，只在收到新列表时重建索引。
    if (itemIndex.source !== its) {
      itemIndex.source = its;
      itemIndex.byKey.clear();
      its.forEach((item, i) => itemIndex.byKey.set(itemKey(item), i));
      for (const key of itemChecks) if (!itemIndex.byKey.has(key)) itemChecks.delete(key);
    }
    const current = its[itemIndex.byKey.get(selectedItem)];
    if (!current || (!showEmptyInventory && itemFilter !== 'checked' && current.qty <= 0)) {
      const preferred = its.find(item => showEmptyInventory || item.qty > 0) || its[0];
      selectedItem = preferred ? itemKey(preferred) : null;
    }
    const knownDwarves = new Set(ds.map(dwarfKey));
    for (const key of dwarfChecks) if (!knownDwarves.has(key)) dwarfChecks.delete(key);
    state.creature = ds.findIndex(d => dwarfKey(d) === selectedDwarf);
    state.selectedItem = itemIndex.byKey.get(selectedItem) ?? -1;
  }

  const categoryForTab = () => ({'怪物': 'monster', '其他': 'other'})[state.creatureTab];
  const creatureKey = row => JSON.stringify([row.category, row.entry, row.object, row.id, row.creature_token]);
  const hasCreatureCell = row => Number.isInteger(row?.col) && Number.isInteger(row?.row);
  const creatureLocation = row => hasCreatureCell(row) ? row.col + ', ' + row.row : '未定位';
  const canSelectCreature = row => row?.editable !== false && !row?.observation_only && number(row?.hp) && row.hp > 0;
  function creatureRestriction(row){
    if(canSelectCreature(row))return '';
    if(!number(row?.hp)||row.hp<=0)return '生命值无效或个体已退场，请刷新名单。';
    const id=row.species_id||row.id;
    if(id==='scorpio_sphinx')return '仅独立放置且身份已核实的斯芬克斯可批量操作。请检查神庙底座或刷新名单。';
    if(['altar_shaman','altar_shaman_mods'].includes(id))return '有祭坛或萨满身份未核实时仅可查看，请刷新名单。';
    if(id==='big_plant')return '未能同时核实灌木的场景对象与生命值，请刷新名单。';
    return '本局未确认位置、身份或生命值，仅可查看。';
  }
  let focusedCreature = null, creatureTab = '', creatureBusy = false;
  function visibleCreatures() {
    const query = dwarfSearch.trim().toLowerCase();
    return (resources.creatures.value?.creatures || []).filter(row => row.category === categoryForTab()
      && (!mapView.filter || mapSelection.contains(mapView.area,row))
      && [row.name,row.id,row.species_name,row.species_id,row.entry,row.serial,'#'+row.serial,creatureLocation(row)].join(' ').toLowerCase().includes(query));
  }
  function creatureRowsLive() {
    if (state.creatureTab !== '矮人') {
      const entry = resources.creatures;
      if (!Array.isArray(entry.value?.creatures)) {
        if (entry.value?.creatures_error) return empty({error: entry.value.creatures_error}, '生物', 5);
        return empty(entry, '生物', 5);
      }
      const list = visibleCreatures();
      if (!list.length) return '<tr><td colspan="5"><div class="empty-state">没有符合条件的' +
        escape(state.creatureTab) + '</div></td></tr>';
      return list.map(row => {
        const active = creatureKey(row) === focusedCreature;
        const checked = creatureChecks.has(creatureKey(row));
        const reason = creatureRestriction(row);
        return `<tr class="row ${active ? 'selected' : ''}" data-creature-entry="${escape(row.entry)}" tabindex="0" aria-selected="${active}">
          <td><input type="checkbox" data-creature-entry-check="${escape(row.entry)}" ${reason?'disabled title="'+escape(reason)+'"':'' } ${checked ? 'checked' : ''} aria-label="选择${escape(row.species_name||row.name)}"></td>
          <td><div class="item-cell"><div><b>${escape(row.species_name||row.name)}</b><small>${escape(row.species_id||row.id)}</small></div></div></td>
          <td>${fixed(row.hp)}</td><td>${escape(state.creatureTab)}${reason?' <small title="'+escape(reason)+'">仅查看</small>':''}</td>
          <td class="mono" title="条目 ${escape(row.entry)}">${creatureLocation(row)}</td></tr>`;
      }).join('');
    }
    const rows = dwarves().map((d, i) => ({ d, i })).filter(({ d }) => {
      if (!inMapArea(d)) return false;
      if (![d.name, d.native_name, d.gender, d.address, d.hero?.id, d.hero?.serial, d.hero?.title, d.hero?'英雄':''].join(' ').toLowerCase()
        .includes(dwarfSearch.toLowerCase())) return false;
      // 状态筛选：只用真实读到的 hp / max_hp / satiety。
      // 读不到的值不归入任何筛选项，避免把「未知」当成「健康」。
      const mode = state.creatureStatus || '全部状态';
      if (mode === '全部状态') return true;
      const ratio = number(d.hp) && number(d.max_hp) && d.max_hp > 0 ? d.hp / d.max_hp : null;
      if (mode === '健康') return ratio !== null && ratio >= 1;
      if (mode === '受伤') return ratio !== null && ratio < 1;
      if (mode === '饥饿') return number(d.satiety) && d.satiety < 3;
      return true;
    });
    if (!rows.length) return (dwarfSearch || mapView.filter || state.creatureStatus && state.creatureStatus !== '全部状态') && resources.dwarves.value ?
      '<tr><td colspan="5"><div class="empty-state">没有找到符合条件的矮人</div></td></tr>' :
      empty(resources.dwarves, '矮人', 5);
    return rows.map(({ d, i }) => {
      const active = dwarfKey(d) === selectedDwarf;
      // 生命上限是游戏里真实存的值（v1 在 edi+0x1C0，双副本 + 1~100 校验），
      // 不是固定的 100。读不到就显示「—」，进度条也不画。
      const ratio = number(d.hp) && number(d.max_hp) && d.max_hp > 0
        ? Math.max(0, Math.min(1, d.hp / d.max_hp))
        : null;
      const hpBar = ratio === null ? '' :
        `<div class="progress ${ratio > 0.5 ? 'green' : ''}"><i style="width:${ratio * 100}%"></i></div>`;
      const satiety = number(d.satiety) ? `<div class="progress"><i style="width:${Math.max(0, Math.min(100, d.satiety * 100 / foodLimit(d)))}%"></i></div>` : '';
      const stateText = ratio === null ? '—' : (ratio > 0.5 ? '工作中' : '需要休息');
      const stateColor = ratio === null ? '' : (ratio > 0.5 ? 'var(--green)' : 'var(--gold)');
      return `<tr class="row ${active ? 'selected' : ''}" data-dwarf="${i}" tabindex="0" aria-selected="${active}">
        <td><input type="checkbox" data-creature-check ${dwarfChecks.has(dwarfKey(d)) ? 'checked' : ''} aria-label="选择${escape(d.name)}"></td>
        <td><div class="item-cell">${dwarfAvatar(i)}<div><b>${escape(d.name || '未命名')}</b><small style="font-family:inherit">${escape(aliasOf(d)&&d.native_name?'原名 '+d.native_name:dwarfRole(d))}</small></div></div></td>
        <td><div class="bar-stat">${fixed(d.hp)} / ${fixed(d.max_hp)}${hpBar}</div></td>
        <td><div class="bar-stat">${fixed(d.satiety)} / ${foodLimit(d)}${satiety}</div></td>
        <td><span class="tiny-state"${stateColor ? ` style="color:${stateColor}"` : ''}>${stateText}</span></td></tr>`;
    }).join('');
  }
  /* 技能/装备都是异步读的，但档案面板每次重画都会重建 HTML。
     缓存「数据」、渲染时生成 HTML，就不会每次重画都重插 DOM（那会让区块一直抽动）。 */
  // 记录上次尝试时间而不是永久 pending：首屏 paint 时 IPC 可能还没就绪，
  // promise 永不 settle，用 Set 挡着就再也不会重试了。
  const skillData = new Map();
  const skillAttempt = new Map();
  const equipData = new Map();
  const equipAttempt = new Map();

  function creatureInspectorLive() {
    if (categoryForTab()) {
      const row = visibleCreatures().find(item => creatureKey(item) === focusedCreature);
      if (!row) return '<div class="empty-state">请选择列表中的生物</div>';
      return `<div class="inspector-header"><span class="inspector-label">${escape(state.creatureTab)}档案</span></div>
        <h2>${escape(row.species_name||row.name)}</h2>
        <div class="detail-key"><span>生物 ID</span><b>${escape(row.species_id||row.id)}</b></div>
        <div class="detail-key"><span>生命值</span><b>${fixed(row.hp)}</b></div>
        <div class="detail-key"><span>地图格</span><b>${creatureLocation(row)}</b></div>
        ${row.serial ? '<div class="detail-key"><span>个体编号</span><b>#'+escape(row.serial)+'</b></div>':''}
        ${!connection.read_only_build && isSphinx(row)?'<button type="button" class="btn soft" data-sphinx-manage>管理斯芬克斯</button>':''}
        ${hasCreatureCell(row)?'<button type="button" class="btn" data-locate-creature>'+icon('map')+' 地图定位</button>':''}
        ${!canSelectCreature(row)?'<p class="help">'+escape(creatureRestriction(row))+'</p>':''}
        <p class="help">仅处理当前列表中勾选的生物。筛选时自动移除不在结果中的勾选。</p>`;
    }
    const d = state.creatureTab === '矮人' && selected(selectedDwarf, dwarves(), dwarfKey);
    if (!d) return '<div class="empty-state">选择已读取的矮人查看档案</div>';
    const workerCount=[27408575,27594712].includes(connection.build)
      ? ` · <span data-worker-count title="矮人的个人击败数，与当前波次的死亡记录分开统计">击败 ${Number.isSafeInteger(d.kill_count)&&d.kill_count>=0?d.kill_count:'—'}</span>` : '';
    if (connection.read_only_build) {
      return `<div class="worker-read">
        <div class="dwarf-title">${dwarfAvatar(state.creature)}
          <div><h2 title="${escape(d.name)}">${escape(d.name || '未命名')}</h2>
          <small>${escape(dwarfRole(d))} · ${fixed(d.x)}, ${fixed(d.y)}${workerCount}</small></div>
          <button class="textbtn" data-action="locate-dwarf">地图定位 ${icon('target')}</button>
        </div>
        <div class="health-cards">
          <div><small>生命值</small><b class="green">${fixed(d.hp)} / ${fixed(d.max_hp)}</b></div>
          <div><small>饱食度</small><b>${fixed(d.satiety)} / ${foodLimit(d)}</b></div>
        </div>
        <div class="detail-section">
          <div class="row-between"><h3>能力与技能</h3>
            </div>
          ${skillData.has(d.address) ? skillsHtml(skillData.get(d.address),d.address) : detailStatus(d,'skills')}
        </div>
        <div class="detail-section">
          <div class="row-between"><h3>装备与背包</h3>
            <button class="textbtn" data-backpack-cap="1">查看背包 ${icon('chevronRight')}</button></div>
          <div class="equip">${equipData.has(d.address) ? equipSlotsHtml(equipData.get(d.address)) : detailStatus(d,'slots')}</div>
        </div>
        <div class="detail-section worker-actions">
          <button class="btn" data-local-alias ${canName(d)?'':'disabled title="需先确认完整名单和地图"'}>本地昵称</button>
          <button class="btn soft" data-view-equipment>装备目录</button>
          <button class="btn soft" data-resident-plan ${canName(d)&&window.CTWResidentPlan?'':'disabled'}>个人方案</button></div>
      </div>`;
    }
    // 结构与设计稿一致：地图定位按钮、两栏健康卡（含恢复/喂饱）、
    // 能力与技能、装备与背包、坐标与任务、编辑属性。未接入的字段填「—」，
    // 不删区块，也不编数值。
    return `<div class="inspector-header"><span class="inspector-label">矮人档案</span>
        <button class="textbtn" data-action="locate-dwarf">地图定位 ${icon('target')}</button></div>
      <div class="dwarf-title">${dwarfAvatar(state.creature)}<div><h2>${escape(d.name || '未命名')}</h2><small>${escape(dwarfRole(d))}${workerCount}</small></div></div>
      <div class="health-cards">
        <div><small>生命值</small><b class="green">${fixed(d.hp)} / ${fixed(d.max_hp)}</b><button class="textbtn" data-action="heal-one">恢复满血</button></div>
        <div><small>饱食度</small><b>${fixed(d.satiety)} / ${foodLimit(d)}</b><button class="textbtn" data-action="feed-one">喂饱</button></div>
      </div>
      <div class="detail-section"><div class="row-between"><h3>能力与技能</h3>
        <button class="textbtn" data-personal-slots="${escape(d.address)}" ${vitalSource()&&window.CTWPersonalSkills?'':'disabled'}>编辑技能槽 ${icon('chevronRight')}</button></div>
        ${skillData.has(d.address) ? skillsHtml(skillData.get(d.address), d.address) : detailStatus(d,'skills')}
        </div>
      <div class="detail-section"><div class="row-between"><h3>装备与背包</h3>
        <button class="textbtn" data-resident-plan ${canName(d)&&window.CTWResidentPlan?'':'disabled'}>个人方案 ${icon('chevronRight')}</button></div>
        <div class="equip" style="flex-wrap:wrap;gap:6px">${equipData.has(d.address) ? equipSlotsHtml(equipData.get(d.address)) : detailStatus(d,'slots')}</div></div>
      <div class="detail-section">
        <div class="detail-key"><span>所在坐标</span><b>${fixed(d.x)}, ${fixed(d.y)}</b></div>
        <div class="detail-key"><span>当前任务</span><b style="font-family:inherit">—</b></div></div>
      ${btn('编辑属性', 'edit-dwarf', 'full', 'sliders')}`;
  }
  /* 设计稿的六个筛选标签 → 后端的分类名 */
  const CATEGORY_TABS = {
    '矿物': ['资源/材料', '金属/锭'],
    '材料': ['半成品'],
    '食物': ['食物/饮品', '种子/农业', '药水/消耗'],
    '工具': ['工具'],
    '武器': ['武器', '弹药'],
    '装备': ['防具/装备', '配件/饰品', '装备/物品'],
    '建筑': ['建筑/设施'],
    '家具': ['家具/装饰'],
    '魔法': ['魔法/符文'],
    '其它': ['货币', '任务/特殊', '技能书', '其它']
  };

  const inventoryColumns = {icons: '物品图标', ids: '英文 ID', prices: '商店单价', flags: '状态标记'};
  const inventoryPrefsKey = 'ctw.inventory.hiddenColumns';
  let hiddenColumns = new Set();
  try {
    const stored = JSON.parse(localStorage.getItem(inventoryPrefsKey));
    if (Array.isArray(stored)) hiddenColumns = new Set(stored.filter(id => Object.hasOwn(inventoryColumns, id)));
  } catch { /* 本机设置不可用时保留全部列 */ }
  function paintInventoryColumns() {
    const table = document.getElementById('items-body')?.closest('table');
    for (const key of Object.keys(inventoryColumns)) table?.classList.toggle('no-' + key, hiddenColumns.has(key));
  }
  window.addEventListener('click', event => {
    const control = event.target.closest('[data-action="item-options"],[data-inventory-column]');
    if (!control || !isItemPage()) return;
    event.preventDefault(); event.stopImmediatePropagation();
    const id = control.dataset.inventoryColumn;
    if (!id) {
      dialog('列表显示', Object.entries(inventoryColumns).map(([key, title]) => {
        const on = !hiddenColumns.has(key);
        return `<div class="toggle-row"><b>${title}</b><button class="switch ${on ? 'on' : ''}" data-inventory-column="${key}" aria-label="${title}" role="switch" aria-checked="${on}"></button></div>`;
      }).join(''));
      return;
    }
    const on = hiddenColumns.delete(id);
    if (!on) hiddenColumns.add(id);
    control.classList.toggle('on', on);
    control.setAttribute('aria-checked', String(on));
    paintInventoryColumns();
    try { localStorage.setItem(inventoryPrefsKey, JSON.stringify([...hiddenColumns])); }
    catch { toast('当前设置只在本次打开期间有效'); }
  }, true);

  const itemPageSize = 50;
  const itemIndex = {source: null, byKey: new Map()};
  let itemPage = 1, itemPageKey = '', itemPageReset = false;
  function filteredItemsLive() {
    if(itemFilter==='temporary')return [];
    const query = (state.itemSearch || '').trim().toLowerCase();
    const allowed = categoryTypes();
    const rows = [];
    inventory().forEach((item, i) => {
      if (!showEmptyInventory && itemFilter !== 'checked' && item.qty <= 0) return;
      if (allowed && !allowed.includes(categoryOf(item))) return;
      if (itemFilter === 'checked' ? !itemChecks.has(itemKey(item))
        : itemFilter === 'proof' ? !noteOf(item) : itemFilter && !marked(item, itemFilter)) return;
      if (query && ![item.name_cn, item.name_en, item.slot, noteOf(item)].join(' ').toLowerCase().includes(query)) return;
      rows.push({item, i});
    });
    return rows;
  }

  // 临时资源排在前面，共用本页额度，但始终不进入勾选与写入集合。
  function inventoryPage() {
    const source = resources.items.value;
    const key = JSON.stringify([epoch, source?.pid, source?.world_session, source?.catalog_token,
      itemFilter, showEmptyInventory, state.itemCategory, state.itemSearch]);
    const rows = filteredItemsLive(), local = localInventoryRows();
    const total = rows.length + local.length, pages = Math.max(1, Math.ceil(total / itemPageSize));
    if (key !== itemPageKey || itemPage > pages) {
      itemPage = key !== itemPageKey ? 1 : pages;
      itemPageKey = key;
      itemPageReset = 'top';
    }
    const start = (itemPage - 1) * itemPageSize, end = Math.min(start + itemPageSize, total);
    return {total, pages, start, end, temporary: local.length, local: local.slice(start, end),
      rows: rows.slice(Math.max(0, start - local.length), Math.max(0, end - local.length))};
  }

  function paintInventoryPager(page) {
    const pager = document.getElementById('item-pages');
    if (!pager) return;
    const source = resources.items.value;
    text('#item-range', source ? `${page.total ? page.start + 1 : 0}–${page.end} / ${page.total} 项` +
      (page.temporary ? ` · 临时 ${page.temporary} 项` : '') : resources.items.error ? '读取失败' : '等待读取');
    pager.title = source ? `每页 50 项 · 共 ${source.stocked} 项有库存 · ${source.slots} 个槽 · 到边界后继续滚动可翻页` : '';
    const notice = document.getElementById('item-skipped');
    if (notice) {
      notice.hidden = !source?.skipped;
      notice.textContent = source?.skipped ? '已跳过 ' + source.skipped + ' 项' : '';
      notice.title = source?.inventory_warning || '';
      notice.onclick = notice.hidden ? null : () => dialog('库存读取说明',
        '<p class="help" id="item-skip-detail">' + escape(notice.title) + '</p>');
    }
    text('#item-page-count', '/ ' + page.pages);
    const field = pager.querySelector('#item-page');
    if (itemPageReset || document.activeElement !== field) field.value = itemPage;
    field.max = page.pages;
    field.disabled = pager.querySelector('[data-item-page="go"]').disabled = page.pages === 1;
    pager.querySelector('[data-item-page="prev"]').disabled = itemPage <= 1;
    pager.querySelector('[data-item-page="next"]').disabled = itemPage >= page.pages;
    const scroll = document.querySelector('.inventory-scroll');
    if (itemPageReset && scroll) {
      scroll.scrollTop = itemPageReset === 'bottom' ? scroll.scrollHeight : 0;
      scroll.edge = null;
      itemPageReset = false;
    }
    if (scroll && !scroll.onwheel) scroll.onwheel = inventoryWheel;
  }

  function turnItemPage(action, fromWheel = false) {
    const field = document.getElementById('item-page');
    if (!field || !isItemPage()) return;
    const requested = action === 'go' ? field.valueAsNumber : itemPage + (action === 'next' ? 1 : -1);
    const next = Number.isInteger(requested) ? Math.max(1, Math.min(Number(field.max), requested)) : itemPage;
    field.value = next;
    if (itemPage === next) return;
    itemPage = next;
    itemPageReset = fromWheel && action === 'prev' ? 'bottom' : 'top';
    paintLists();
  }

  function inventoryWheel(event) {
    const box = event.currentTarget, dy = event.deltaY;
    if (event.ctrlKey || event.shiftKey || !dy || Math.abs(event.deltaX) >= Math.abs(dy)) return;
    const action = dy > 0 ? 'next' : 'prev';
    const edge = dy > 0 ? box.scrollTop + box.clientHeight >= box.scrollHeight - 1 : box.scrollTop <= 1;
    const now = performance.now();
    if (!edge || now < box.cooldown || document.querySelector(`[data-item-page="${action}"]`)?.disabled) {
      box.edge = null;
      return;
    }
    // 到边界后再继续滚动才翻页，忽略触控板尾部的微小惯性和单次大滚动。
    const delta = Math.min(80, Math.abs(dy) * (event.deltaMode === 1 ? 16 : event.deltaMode === 2 ? box.clientHeight : 1));
    if (!box.edge || box.edge.action !== action || now - box.edge.time > 550)
      box.edge = {action, time: now, distance: 0};
    box.edge.distance += delta;
    if (box.edge.distance < 140) return;
    event.preventDefault();
    box.cooldown = now + 400;
    turnItemPage(action, true);
  }
  /* 物品页三列的真实数据源：
     分类 = 配置里的手工覆盖（没有就归「其它」）
     单价 = CraftResource::ShopCost（0 表示没标价）
     状态 = 收藏 / 世界专属 / 报废 三个标记 */
  function categoryOf(item) {
    return item.category || '其它';
  }

  function priceOf(item) {
    const price = Number(item.shop_price) || 0;
    return price > 0 ? integer(price) : '—';
  }

    /* 物品标记：原来是只读标签，改成可点的开关。
       三个标记都列出来，已激活的高亮，点一下切换。 */
    const ITEM_FLAGS = [
      ['fav', '收藏'],
      ['world', '世界'],
      ['scrap', '报废']
    ];

    function flagsOf(item) {
      const disabled = flagBusy || !resources.itemStates.value;
      const name = escape(item.name_en || '');
      return ITEM_FLAGS.map(([flag, label]) => {
        const on = marked(item, flag);
        return '<button class="tiny-state ' + (on ? 'on' : '') + '" data-flag-toggle="' + flag + '"'
          + (disabled ? ' disabled' : '') + ' aria-pressed="' + on + '" data-flag-item="' + name + '" title="' + (on ? '取消' : '设为') + label + '">' + label + '</button>';
      }).join(' ');
    }

  function itemRowsLive(page = inventoryPage()) {
    const rows = page.rows, temporary = temporaryRows(page.local);
    if(!rows.length&&temporary)return temporary;
    if(!rows.length&&itemFilter==='temporary')return '<tr><td colspan="6"><div class="empty-state">当前没有匹配的临时资源</div></td></tr>';
    if (!rows.length && itemFilter && itemFilter !== 'checked' && resources.items.value && !resources.itemStates.value)
      return empty(resources.itemStates, '标记', 6);
    if (!rows.length) return (state.itemSearch || itemFilter || state.itemCategory !== '全部' || showEmptyInventory) && resources.items.value ?
      '<tr><td colspan="6"><div class="empty-state">没有找到符合条件的物品</div></td></tr>' :
      empty(resources.items, '有库存的物品', 6);
    return temporary+rows.map(({ item, i }) => {
      const active = itemKey(item) === selectedItem;
      return `<tr class="row ${active ? 'selected' : ''}" data-item="${i}" tabindex="0" aria-selected="${active}">
        <td><input type="checkbox" data-check="${i}" ${itemChecks.has(itemKey(item)) ? 'checked' : ''} aria-label="选择${escape(item.name_cn)}"></td>
        <td><div class="item-cell">${itemPicture(item.name_en,item.name_cn,i)}<div><b>${escape(item.name_cn || item.name_en)}</b><small>${escape(item.name_en)}</small></div></div></td>
        <td><button type="button" class="item-type" data-edit-category="${escape(itemKey(item))}" title="修改分类">${escape(categoryOf(item))}</button></td><td class="number">${integer(item.qty)}</td><td class="number">${priceOf(item)}</td><td>${flagsOf(item)}</td></tr>`;
    }).join('');
  }
  function itemInspectorLive(item = selected(selectedItem, inventory(), itemKey)) {
    if (!item&&itemFilter==='temporary')return '<div class="empty-state">临时显示的资源库存为零。点行内“编辑副本”可为存档副本设置数量，移除只会恢复列表显示。</div>';
    if (!item) return '<div class="empty-state">选择已读取的物品查看详情</div>';
    const index = Math.max(0, inventory().indexOf(item));
    const starred = marked(item, 'fav'), label = starred ? '取消收藏' : '收藏物品';
    const lock = itemLock(item), note = noteOf(item);
    const copy=!!connection.read_only_build&&!!window.CTWInventoryCopy;
    // 结构与设计稿一致：收藏按钮、物品大图、ID/单价/库存、修改库存（输入+快捷+锁定+应用）、
    // 说明、高级信息。分类来自手工覆盖，单价来自 ShopCost，状态来自三个标记。
    return `<div class="inspector-header"><span class="inspector-label">物品详情</span>
        <button class="iconbtn" data-action="favorite-item" title="${label}" aria-label="${label}" aria-pressed="${starred}" ${flagBusy || !resources.itemStates.value ? 'disabled' : ''}>${icon('star')}</button></div>
      <div class="item-hero"> ${itemPicture(item.name_en,item.name_cn,index)}<div><h2>${escape(item.name_cn || item.name_en)}</h2><button type="button" class="textbtn item-type-edit" data-edit-category="${escape(itemKey(item))}">${escape(categoryOf(item))} · 改分类</button></div></div>
      <div class="detail-key"><button class="textbtn" data-item-links="${escape(item.name_en)}">来源与用途</button><b>${escape(item.name_en)}</b></div>
      <div class="detail-key"><button class="textbtn" data-shop-target="${escape(item.name_en)}" title="在商店中查看此商品">商店单价</button><b>${priceOf(item)}</b></div>
      <div class="detail-key"><span>当前库存</span><div class="ds-single"><b>${integer(item.qty)}</b>${copy?'':'<button type="button" class="textbtn" data-dismantle-open="single">分解…</button>'}</div></div>
      <div class="detail-section"><h3>${copy?'库存副本':'修改库存'}</h3>
        <label class="field"><span>目标数量</span><input class="big-input" id="item-amount" type="number" min="0" max="${copy?2000000000:99999}" value="${copy?item.qty:(lock?.qty ?? item.qty)}" aria-label="目标数量"></label>
        <div class="chips">${[100, 500, 1000].map(n => `<button class="chip" ${copy?'data-copy-increment':'data-item-add'}="${n}">+${n}</button>`).join('')}</div>
        <div class="toggle-row" style="padding:5px 0 8px;border:0;${copy?'display:none':''}" ${copy?'hidden':''}><div><b>锁定数量</b><small>${lock ? '已锁定在 ' + integer(lock.qty) : resources.itemLocks.error ? '无法读取锁定状态' : '使用后自动补回目标数量'}</small></div><button class="switch ${lock ? 'on' : ''}" aria-label="锁定数量" role="switch" aria-checked="${!!lock}" ${itemLockBusy || !resources.itemLocks.value ? 'disabled' : ''}></button></div>
        ${copy?'<button class="btn primary full" data-inv-open="single">编辑单项副本</button>':btn('应用修改', 'apply-item', 'primary full', 'check')}</div>
      <div class="inline-note">${icon('shield')}${copy?'只带入当前物品，按存档中的数量核对。不会启用锁定。':'写入前检查库存状态，完成后核对结果并保留撤销记录。'}</div>
      <div class="item-extras">
        <button type="button" class="btn soft" data-ds-save="single" ${disassembly.has(itemId(item))?'disabled':''}>${disassembly.has(itemId(item))?'已加入分解清单':'加入分解清单'}</button>
        <button class="btn soft" data-category-manage="1">分类与翻译</button>
        <button class="btn soft" data-rename-item="1">改中文名</button>
        <button class="btn soft" data-quick-add="1">加入常用物资</button>
        <button class="btn soft" data-item-note ${flagBusy || !resources.itemStates.value ? 'disabled' : ''}>${note ? '编辑备注' : '添加备注'}</button>
      </div>
      ${note ? '<p class="help" style="white-space:pre-wrap;overflow-wrap:anywhere" data-note-text>' + escape(note) + '</p>' : ''}`;
  }

  function paintLists() {
    reconcile();
    if (isCreaturePage()) {
      const spawn=document.querySelector('#main [data-action="spawn-dwarf"]');
      showCreatureSpawnAction(spawn);
      const catalog=document.querySelector('#main [data-dwarf-catalog]');
      if (spawn && catalog) {
        spawn.hidden=!!connection.read_only_build || !connection.connected;
        catalog.hidden=!spawn.hidden;
      }
      if (creatureTab !== state.creatureTab) {
        creatureChecks.clear();
        if (creatureTab) mapView.filter=false;
        dwarfSearch = '';
        focusedCreature = null;
        creatureTab = state.creatureTab;
      }
      if (categoryForTab()) {
        const shown = visibleCreatures();
        const keys = new Set(shown.map(creatureKey));
        const selectable = new Set(shown.filter(canSelectCreature).map(creatureKey));
        for (const key of creatureChecks) if (!selectable.has(key)) creatureChecks.delete(key);
        if (!keys.has(focusedCreature)) focusedCreature = keys.values().next().value || null;
      }
      setHtml(document.getElementById('dwarf-body'), creatureRowsLive());
      paintWorkerDetails();
      if (state.creatureTab==='矮人') {
        ensureWorkerDetails('skills');
        ensureWorkerDetails('slots');
      }
      const foot = document.querySelector('#dwarf-body')?.closest('.panel')?.querySelector('.table-foot span');
      if (foot) {
        if (state.creatureTab === '矮人') {
          foot.textContent = resources.dwarves.error ? '读取失败'
            : resources.dwarves.value?.skipped ? `已确认 ${dwarves().length} 位 · ${resources.dwarves.value.skipped} 条记录未确认`
            : resources.dwarves.value ? `共 ${dwarves().length} 位矮人` : '等待读取';
          foot.title=resources.dwarves.value?.warning || '';
        } else {
          // 宠物/怪物/其他来自 get_creature_list 的 creatures 数组，
          // 这些已经能读了，不再是「尚未接入」。
          const entry = resources.creatures.value;
          const all = entry && Array.isArray(entry.creatures) ? entry.creatures : null;
          const wanted = state.creatureTab === '宠物' ? 'pet'
            : state.creatureTab === '怪物' ? 'monster' : 'other';
          if (!all) {
            foot.textContent = resources.creatures.error || entry?.creatures_error ? '读取失败' : '等待读取';
          } else {
            const visible=visibleCreatures();
            const unavailable=visible.filter(row=>!canSelectCreature(row)).length;
            foot.textContent = `显示 ${visible.length} / ${all.filter(row => row.category === wanted).length} 个${state.creatureTab}` +
              (unavailable?' · '+unavailable+' 项仅查看':'')+
              (entry.unclassified_count ? ` · 另有 ${entry.unclassified_count} 个未分类对象` : '');
          }
        }
      }
      paintCreatureBulk();
      text('#dwarf-selected', categoryForTab() ? creatureChecks.size : dwarfChecks.size);
      paintBagEntry();
      const all = document.querySelector('[data-creature-checkall]');
      const visible = [...document.querySelectorAll('[data-creature-check],[data-creature-entry-check]:enabled')];
      if (all) {
        if(categoryForTab()){
          all.disabled=visible.length===0;
          all.title='选择可核实的生物，共 '+visible.length+' 个';
        }else{
          all.disabled=false;all.removeAttribute('title');
        }
        all.checked = !!visible.length && visible.every(input => input.checked);
        all.indeterminate = visible.some(input => input.checked) && !all.checked;
      }
      const search = document.getElementById('dwarf-search');
      if (search) search.value = dwarfSearch;
      const creatureRows = (() => {
        const entry = resources.creatures.value;
        const all = entry && Array.isArray(entry.creatures) ? entry.creatures : null;
        return all;
      })();
      const countOf = (category) => {
        if (!creatureRows) return '—';
        return String(creatureRows.filter(row => row.category === category).length);
      };
      for (const tab of document.querySelectorAll('[data-creature-tab]')) {
        const count = tab.querySelector('small');
        if (!count) continue;
        const name = tab.dataset.creatureTab;
        if (name === '矮人') {
          count.textContent = resources.dwarves.value ? dwarves().length+(resources.dwarves.value.skipped?'*':'') : '—';
          count.title=resources.dwarves.value?.warning || '';
        } else if (name === '宠物') {
          // 宠物来自 get_creature_list 的 pets 数组（EnemyManager 双 vtable 校验）。
          const pets = resources.creatures.value && resources.creatures.value.pets;
          count.textContent = Array.isArray(pets) ? String(pets.length) : '—';
        } else if (name === '怪物') {
          count.textContent = countOf('monster');
        } else if (name === '其他') {
          count.textContent = countOf('other');
        } else {
          count.textContent = '—';
        }
      }
      const unidentified = document.querySelector('[data-v2="unidentified-creatures"] small');
      if (unidentified) unidentified.textContent = '—';
    }
    if (isItemPage()) {
      paintInventoryColumns();
      paintCategoryFilter();
      const page = inventoryPage(), visible = page.rows;
      const focus = visible.find(({item}) => itemKey(item) === selectedItem) ||
        (itemPageReset === 'bottom' ? visible.at(-1) : visible[0]);
      const row = focus?.item ?? null;
      selectedItem = row ? itemKey(row) : null;
      state.selectedItem = focus?.i ?? -1;
      const favorite = document.querySelector('[data-action="item-favorites"]');
      if (favorite) {
        favorite.setAttribute('aria-pressed', String(itemFilter === 'fav'));
        setHtml(favorite, icon('star') + (itemFilter === 'fav' ? '退出收藏' : '打开收藏'));
      }
      const status = document.getElementById('item-status');
      const temporary = page.local.length;
      if (status) {
        status.querySelector('[value="temporary"]').hidden=!localHidden.shown.size;
        status.value = itemFilter || (showEmptyInventory ? 'all' : '');
      }
      const tableBody=document.getElementById('items-body'),markup=itemRowsLive(page);
      if(tableBody&&tableBody.renderedItems!==markup){
        tableBody.innerHTML=markup;tableBody.renderedItems=markup;
      }
      const panel = document.getElementById('item-inspector');
      const detail = itemInspectorLive(row);
      if (panel && panel.renderedItem !== detail) {
        panel.innerHTML = detail;
        panel.renderedItem = detail;
      }
      const canApply=!!stockSource() && stockRowReady(row) && !stockBusy();
      const canDismantle=Number(connection.build)===27594712&&!connection.read_only_build;
      const singleBreak=panel?.querySelector('[data-dismantle-open="single"]');
      if(singleBreak){singleBreak.hidden=!canDismantle;singleBreak.disabled=!canApply||row.qty<=0;}
      for(const control of panel?.querySelectorAll('[data-action="apply-item"],.switch[aria-label="锁定数量"]')||[]) {
        control.disabled=!canApply;
        if(!canApply && !stockBusy()) control.title='请刷新本局库存，确认来源、原数量和锁定状态';
        else control.removeAttribute('title');
      }
      text('.catalog-toolbar .count', resources.items.value ? page.total + ' 项' :
        resources.items.error ? '读取失败' : '正在读取…');
      paintInventoryPager(page);
      setHtml(document.getElementById('bulk-label'), `已选 <span class="gold">${itemChecks.size}</span> 项`);
      const clear = document.querySelector('[data-clear-checked]');
      if (clear) clear.hidden = !itemChecks.size;
      const apply = document.querySelector('[data-action="apply-bulk"]');
      if (apply) {
        apply.disabled = !stockSource() || !itemChecks.size || stockBusy();
        apply.hidden = !!connection.read_only_build && !!window.CTWInventoryCopy;
        let split=document.querySelector('.bulkbar [data-dismantle-open="batch"]');
        if(!split){
          split=document.createElement('button');split.type='button';split.className='btn small soft';
          split.dataset.dismantleOpen='batch';split.textContent='分解所选…';
          split.title='勾选库存物品后，预览分解数量和返还材料';
          document.getElementById('bulk-label')?.after(split);
        }
        split.hidden=!canDismantle;
        split.disabled=apply.disabled;
        const copy = document.querySelector('[data-inv-open="selected"]');
        if (copy) {
          copy.hidden = !apply.hidden;
          copy.disabled = !itemChecks.size || itemBatchBusy;
          copy.title = '选择一份磁盘存档，仅在副本内编辑勾选的物品';
        }
      }
      paintQuickAdd();
      const all = document.getElementById('select-all-items');
      if (all) {
        all.disabled=!visible.length;
        all.title = temporary ? '全选本页可勾选物品，不含临时资源' : '全选本页物品';
        all.checked = !!visible.length && visible.every(({ item }) => itemChecks.has(itemKey(item)));
        all.indeterminate = visible.some(({ item }) => itemChecks.has(itemKey(item))) && !all.checked;
      }
      for (const filter of document.querySelectorAll('[data-category]')) {
        filter.classList.toggle('active', filter.dataset.category === state.itemCategory);
      }
    }
  }

  let goldApplying=false;
  const goldValid=n=>Number.isInteger(n) && n>=0 && n<=2000000000;
  function liveWorld(data) {
    if (!connection.connected || connection.read_only_build || !connection.pid || data?.pid!==connection.pid ||
        !/^[a-f0-9]{64}$/.test(data?.world_session||'')) return null;
    return {pid:connection.pid,world_session:data.world_session};
  }
  function worldCurrent(version,key,ctx) {
    const now=liveWorld(resources[key].value);
    return version===epoch && !!now && now.pid===ctx.pid && now.world_session===ctx.world_session;
  }
  function worldReply(result,ctx) {
    return result?.ok===true && result.pid===ctx.pid && result.world_session===ctx.world_session;
  }
  function refreshGold() {
    const keys=['basics','gold','locks','history'];
    if (resources.items.value || state.page==='items') keys.push('items');
    if (goldPage()) keys.push('goldRule');
    return Promise.all(keys.map(k=>load(k,true)));
  }
  async function submitGold(key,command,args,verify,accepted,failed) {
    const version=epoch, ctx=liveWorld(resources[key].value);
    if (goldApplying || goldBusy || !ctx) return;
    goldApplying=true;
    const repaint=()=>{paintNumbers();paintGoldRule();paintLocks();paintOverview();};
    repaint();
    try {
      const result=await invoke(command,{...ctx,...args});
      if (!worldCurrent(version,key,ctx)) return;
      if (!worldReply(result,ctx) || !verify(result)) throw new Error(result?.error||'本局金币结果未确认，请重新读取');
      accepted(result);
    } catch(error) {
      if (worldCurrent(version,key,ctx)) {
        if (failed) failed(error);
        else reportIpc(command,error);
      }
    } finally {
      try {if (worldCurrent(version,key,ctx)) await refreshGold();}
      finally {goldApplying=false;repaint();}
    }
  }
  function toggleGoldLock(notify=toast,failed) {
    const state=resources.locks.value?.locks?.gold;
    if (typeof state?.enabled!=='boolean' || !liveWorld(resources.basics.value) || !goldValid(resources.basics.value?.gold))
      return notify('请先在基础页读取金币和锁定状态');
    const enabled=!state.enabled;
    return submitGold('basics','toggle_gold_lock',{enabled},
      r=>r.kind==='gold' && r.enabled===enabled && (!enabled || goldValid(r.value)),
      r=>notify(enabled?'金币已锁定在 '+integer(r.value):'金币已解锁'),failed);
  }
  function goldDraft(field,r) {
    field.dataset.draft=String(epoch);
    field.dataset.world=r.world_session;
    field.dataset.balance=String(r.gold);
  }
  function goldAmount(before,op,v) {
    if (!goldValid(before) || !Number.isFinite(v) || Math.abs(v)>2000000000 || (op!=='add' && v<0) ||
        (['add','set'].includes(op) && !Number.isInteger(v))) return null;
    const n={set:v,add:before+v,multiply:before*v,percent:before*v/100}[op];
    return Number.isFinite(n)?Math.round(Math.max(0,Math.min(2000000000,n))):null;
  }
  function paintGoldInput(field,r,canUse) {
    const mode=document.getElementById('gold-mode');
    const restore=document.querySelector('[data-action="restore-gold"]');
    const ctx=liveWorld(r);
    if (field.dataset.draft!==String(epoch) || !ctx || field.dataset.world!==ctx.world_session ||
        field.dataset.balance!==String(r.gold)) {
      delete field.dataset.draft;
      mode.value='set';
    }
    mode.hidden=!ctx;
    mode.disabled=!canUse;
    const op=mode.value;
    field.min=op==='add'?'-2000000000':'0';
    field.step=['set','add'].includes(op)?'1':'any';
    const label={set:'目标数量',add:'增减数量',multiply:'当前数量 × 倍率',percent:'当前数量 × 百分比'}[op];
    const amount=goldAmount(r.gold,op,field.valueAsNumber);
    text('#gold-label',op==='set' || amount===null ? label : '目标 '+integer(amount));
    field.setAttribute('aria-label','金币'+label);
    restore.hidden=!ctx || !goldValid(r.gold) || !goldValid(r.gold_restore) || r.gold_restore===r.gold;
    document.getElementById('gold-hint').hidden=!restore.hidden;
    if (!restore.hidden) text('[data-action="restore-gold"]','恢复至 '+integer(r.gold_restore)+' G');
  }
  document.addEventListener('input',event=>{
    if (event.target.matches('#level-target')) event.target.dataset.draft=String(epoch);
    if (!event.target.matches('#gold-target,#gold-mode')) return;
    const r=resources.basics.value, field=document.getElementById('gold-target');
    if (!field || field.disabled || !liveWorld(r)) return;
    if (event.target.id==='gold-mode')
      field.value={set:r.gold,add:0,multiply:1,percent:100}[event.target.value];
    goldDraft(field,r);
    paintGoldInput(field,r,true);
  });
  function paintNumbers() {
    // 总览页的金币由 paintOverview 填 #ov-gold。
    // 这里原来会把整个 .stat-value 换掉，正好冲掉那个 span。
    const r = resources.basics.value || {};
    const writable=connection.connected && !connection.read_only_build;
    const range=number(r.xp) && number(r.xp_next) && number(r.level_start_xp) &&
      r.level_start_xp>=0 && r.level_start_xp<=r.xp && r.xp<r.xp_next;
    text('#basics-wave',number(r.timer_seconds)?mmss(r.timer_seconds):'—');
    const speed=resources.time.value?.active_speed ?? resources.time.value?.speed;
    text('#basics-speed',number(speed)?(speed===0?'已暂停':showRate(speed)):'—');
    text('#basics-remaining',range?integer(r.xp_next-r.xp)+' EXP':'—');
    text('#basics-message',!connection.connected?'未连接游戏':resources.basics.error ||
      (r.errors||[]).join('，') || (connection.read_only_build?'当前版本只读':xpNeedsReview(resources.xpControl.value)?
        '上次升级需要核对。确认游戏等级后点「刷新数据」。':'使用刷新数据重新读取本局数值'));
    for (const card of document.querySelectorAll('.resource-card')) {
      const title = card.querySelector('.resource-title h2')?.textContent.trim();
      const value = card.querySelector('.resource-number');
      const ready=title==='金币'?number(r.gold):title==='法力'?number(r.mana_max)&&number(r.mana_current):number(r.level)&&number(r.xp);
      const label=card.querySelector('.panel-head .status');
      if (label) {
        label.textContent=ready?'已读取':'未读取';
        label.style.color=ready?'var(--green)':'var(--muted)';
      }
      const field=card.querySelector('#gold-target,#level-target,#mana-max');
      if (field) {
        const canUse=writable && ready && (title!=='法力'||(!manaRuleBusy && !!liveWorld(r) && validMana(r))) && (title!=='金币'||(!goldApplying && !!liveWorld(r) && goldValid(r.gold))) && (field.id!=='level-target'||!!directLevelSource(r));
        if (field.id==='level-target') xpSource(field,r);
        if (field.id==='gold-target') paintGoldInput(field,r,canUse);
        field.disabled=!canUse;
        for(const btn of card.querySelectorAll('[data-add-gold],[data-action]')) btn.disabled=!canUse;
        if (!ready) delete field.dataset.draft;
        if (field.id!=='mana-max' && field.dataset.draft!==String(epoch))
          field.value=ready?(field.id==='gold-target'?r.gold:r.level+1):'';
      }
      if (title === '金币') setHtml(value, integer(r.gold) + ' <small>G</small>');
      if (title === '法力') {
        setHtml(value, fixed(r.mana_current) + ' <small>/ ' + fixed(r.mana_max) + '</small>');
        const bar = card.querySelector('.progress i');
        if (bar) bar.style.width = number(r.mana_current) && r.mana_max > 0 ?
          Math.max(0, Math.min(100, r.mana_current / r.mana_max * 100)) + '%' : '0%';
        paintManaInput(r);
      }
      if (title?.includes('经验')) {
        setHtml(value, 'Lv.' + integer(r.level) + ' <small>· ' + integer(r.xp) + ' / ' + integer(r.xp_next) + '</small>');
        const start = r.level_start_xp;
        const valid = number(start) && start >= 0 && number(r.xp) && number(r.xp_next) &&
          start <= r.xp && r.xp < r.xp_next;
        const percent = valid ? (r.xp - start) * 100 / (r.xp_next - start) : null;
        const bar = card.querySelector('.progress i');
        if (bar) bar.style.width = (percent ?? 0) + '%';
        const helps = card.querySelectorAll('.row-between .help');
        if (helps[0]) helps[0].textContent = valid ?
          '本级 ' + integer(r.xp - start) + ' / ' + integer(r.xp_next - start) + ' EXP' : '本级经验区间未确认';
        if (helps[1]) helps[1].textContent = percent === null ? '—' : Math.round(percent) + '%';
      }
    }
  }
  // Only game actions are restricted. File catalogs, map navigation and local settings remain available.
  const readOnlySelectors = [
    ...('apply-item apply-bulk apply-mana restore-mana apply-gold restore-gold apply-level apply-reserve quick-gold heal feed heal-one feed-one fill-mana spawn-dwarf edit-dwarf-confirm confirm-skills confirm-equip-edit confirm-skill-value confirm-backpack-all confirm-backpack-cap apply-portal-multiplier'.split(' ').map(key=>'[data-action="'+key+'"]')),
    ...('apply-v2-level apply-progress next-xp next-level apply-reserve stop-reserve apply-gold-rule stop-gold-rule apply-gold-direct apply-training apply-common show-hidden restore-hidden hidden-select-all complete-tech apply-tech-node wave-plus wave-lock wave-time generate-director end-wave spawn-pets heal-pets place-structure activate-structure-portal save-runtime-recipe apply-portal-multiplier'.split(' ').map(key=>'[data-v2="'+key+'"]')),
    '[data-v2="backpack-selected"]','[data-v2="backpack-all"]','[data-v2="confirm-backpack-all"]',
    '[data-action="backpack-selected"]','[data-action="backpack-all"]',
    '[data-action="custom-time"]','[data-action="show-hidden"]','[data-action="restore-hidden"]','[data-v2="whole-inventory"]','[data-live-whole-apply]',
    '[data-live-shop-entry-save]','[data-entity-create]','[data-entity-batch]','[data-live-entity-run]',
    '[data-spawn-dwarf]',
    '[data-vital-lock]','[data-action="edit-dwarf"]','#mana-sync','[data-add-gold]','[data-mana-percent]','[data-map-write-toggle]','[data-live-pandora-apply]','[data-resource-lock]','[data-speed-lock]',
    '[data-manamax-lock]','[data-live-portal-set]','[data-live-portal-add]','[data-live-portal-lock]',
    '[data-live-portal-close]','[data-live-portal-close-all]','[data-live-portal-close-all-confirm]','[data-quick-apply-all]','[data-speed]','[data-time]','.lock-strip .switch',
    '[data-native-skill-upgrade]','[data-live-complete-tech-confirm]','[data-edit-skill]','[data-v2-gold-quick]',
    '[data-live-magic-collect-open]','[data-live-magic-collect-full]','[data-live-magic-collect-dialog-full]',
    '[data-live-dwarf-spawn-confirm]','[data-v2^="pet-heal-"]','[data-v2="pet-limit"]','[data-v2="pet-auto"]','[data-live-pet-health]','[data-live-pet-rule]','[data-pet-remove]','[data-pet-confirm]','[data-pet-refill-toggle]',
    '[data-live-magic-collect-run]','[data-magic-apply]','[data-pet-edit]','[data-item-add]','.switch[aria-label="锁定数量"]'
  ].join(',');
  function paintReadOnly() {
    if (!connection.read_only_build && !temporarilyBlocked()) return;
    for (const b of document.querySelectorAll(readOnlySelectors)) {
      if (!b.disabled) {
        if (!b.hasAttribute('data-read-guard')) b.dataset.readGuard=b.title || '';
        b.disabled=true;
        b.title=temporarilyBlocked()?'连接游戏并进入地图后可用':'当前游戏构建仅支持读取';
      }
    }
  }
  window.addEventListener('click',event=>{
    if ((!connection.read_only_build&&!temporarilyBlocked()) || !event.target.closest(readOnlySelectors)) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    toast(temporarilyBlocked()?'请先连接游戏并进入地图':'当前构建只支持读取本局数据');
  },true);
  const connectionPanel=window.CTWConnectionPanel({
    escape,icon,gotoBtn,refresh:()=>refreshActive(true),
    diagnose:()=>paintDiagnostics(true)
  });
  function paintChrome() {
    const actualReadOnlyBuild=connection.actual_read_only_build;
    for (const [page, entry, count] of [
      ['creatures', resources.dwarves, dwarves().length],
      ['items', resources.items, resources.items.value?.stocked ?? inventory().filter(item => Number(item.qty) > 0).length],
      ['magic', resources.magic, resources.magic.value?.items?.length ?? 0]
    ]) {
      const value = entry.value ? String(count)+(page==='creatures' && entry.value.skipped?'*':'') : '—';
      const definition = pages.find(p => p[0] === page);
      if (definition) definition[3] = value;
      text(`#navigation [data-page="${page}"] em`, value);
    }
    const report=diagCache.epoch===epoch ? diagCache.rows?.[0] : null;
    const sameProcess=connection.connected && report?.connection?.pid===connection.pid && report?.connection?.connected;
    const failed=['gold','basics','items','dwarves','map','tech','time'].some(key=>{
      const entry=resources[key];
      return entry.value?.ok===false || (!entry.value && entry.failed===true);
    });
    const checking=connection.issue==='checking', awaiting=waitingForWorld();
    const warning=connection.connected && (failed || resources.dwarves.value?.skipped>0 ||
      connection.issue==='world_unavailable' || (sameProcess && report.ok===false && state.page==='tools'&&state.v2View==='diagnostics'));
    const status=checking?'连接中':!connection.connected?'未连接':awaiting?'等待载入':warning?'读取受限':actualReadOnlyBuild?'仅可读取':'编辑模式';
    const hint=[actualReadOnlyBuild && `Steam ${actualReadOnlyBuild} · 当前构建未开放本局编辑，可使用文件副本功能`,
      connection.reason, resources.dwarves.value?.warning, sameProcess && report.runtime_capabilities_state,
      warning && '可在设置与工具中查看版本与读取状态'].filter(Boolean).join(' · ');
    const badge = document.querySelector('.top-mode');
    if (badge) {
      if(badge.textContent!==status)badge.textContent = status;
      badge.style.color = warning ? '#eec17a' : connection.connected ? '#8fd5b3' : '#efa0a0';
      badge.title = (hint?hint+' · ':'')+'查看连接诊断';
    }
    const pill = document.querySelector('.connection .online');
    if (pill) {
      const dot = pill.querySelector('.dot');
      const label=checking?'检查连接中':connection.connected?'进程已连接':'未连接游戏';
      if (pill.lastChild?.nodeType === 3 && pill.lastChild.textContent!==label) pill.lastChild.textContent=label;
      pill.title = hint;
      if (dot) dot.style.background = warning ? '#eec17a' : connection.connected ? '#8fd5b3' : '#6b7683';
    }
    const footer = document.querySelector('.footer .spacer')?.nextElementSibling;
    if (footer) footer.textContent = checking?'连接中':awaiting?'等待进入地图':!connection.connected ? '未连接游戏' :
      failed && report?.ok ? '部分数据不可读' :
      sameProcess && report.runtime_capabilities_state ? report.runtime_capabilities_state :
      warning ? '部分数据不可读' : '已连接进程';
    paintReadOnly();
    // #footer-recent 由 paintHistory 负责（paintChrome 在它之后跑，别覆盖）
    // 撤销/重做的可用性由 paintHistory 决定，这里不要一律禁用
    const active = activeResource();
    connectionPanel.paint({status:connection,resources,page:state.page,view:state.v2View,active,report:diagCache.epoch===epoch?report:null});
    const entry = resources[active];
    const refresh = document.querySelector('#main .heading-actions [data-action="refresh"]');
    if (refresh && entry) {
      refresh.setAttribute('aria-busy', String(entry.loading));
      refresh.title = entry.error || (entry.loading ? '正在读取最新数据' : '重新读取游戏数据');
    }
  }
  /* ── 昼夜时间 ──────────────────────────────────────────────────────────
     滑块位置跟着 current/cycle 走，也可以直接拖动改时间。
     时钟按「一天从黎明 06:00 起算」换算：游戏周期以黎明为起点，直接用
     current/cycle×24h 会得到与相位相反的钟点。悬停能看到原始秒数便于核对。 */
  const DAY_START_HOUR = 6;
  let dragging = false;
  let dragWriting = false;
  let clockBusy = false;
  const DRAG_COMMIT_INTERVAL_MS = 110;

  function mmss(seconds) {
    if (!number(seconds)) return '—';
    const total = Math.max(0, Math.round(seconds));
    return String(Math.floor(total / 60)).padStart(2, '0') + ':' + String(total % 60).padStart(2, '0');
  }
  function clockText(current, cycle) {
    if (!number(current) || !number(cycle) || cycle <= 0) return '—';
    const elapsed=Math.floor(current/cycle*1440 + 0.0001);
    const minutes=(DAY_START_HOUR*60 + (current<cycle?Math.min(1439,elapsed):elapsed) + 1440) % 1440;
    return String(Math.floor(minutes/60)).padStart(2,'0')+':'+String(minutes%60).padStart(2,'0');
  }
  function nextPhase(r) {
    const b = r.bounds || {};
    const marks = [[b.day_end, '黄昏'], [b.night_begin, '夜晚'], [b.night_end, '黎明'], [b.cycle, '白天']];
    for (const [at, name] of marks) {
      if (number(at) && number(r.current) && r.current < at) return { at, name };
    }
    return null;
  }
  const clockKeys=['day_end','sunset_mid','night_begin','night_end','sunrise_mid','cycle'];
  const validRate=v=>number(v) && v>=0.25 && v<=20;
  const speedReady=r=>!!(r?.ok && connection.connected && r.pid===connection.pid &&
    /^[a-f0-9]{64}$/.test(r.world_session||'') && validRate(r.speed) &&
    (r.active_speed===0 || validRate(r.active_speed)));
  function validDay(r) {
    const b=r?.bounds;
    return r?.ok && Number.isSafeInteger(r.day_count) && r.day_count>=0 && number(r.current) &&
      r.cycle>1 && r.cycle===b?.cycle && clockKeys.every((k,i)=>number(b[k]) && b[k]>0 &&
        (!i || b[k]>=b[clockKeys[i-1]]));
  }
  function sameCycle(a,b) {
    return validDay(a) && validDay(b) && clockKeys.every(k=>a.bounds[k]===b.bounds[k]);
  }
  function sameDay(a,b) {
    return sameCycle(a,b) && a.day_count===b.day_count;
  }
  function clockReady(kind,r,allowBusy=false) {
    const status=resources.locks.value;
    const lock=status?.locks?.[kind];
    const source=liveWorld(r), lockSource=liveWorld(status);
    const sameWorld=source && (!status || !lockSource ||
      (lockSource.pid===source.pid && lockSource.world_session===source.world_session));
    // The write endpoint also owns the active-lock check. Keep the control
    // usable when the lock response is briefly missing a timer field, while
    // still blocking a lock that is explicitly enabled.
    return (!clockBusy || allowBusy) && !!source && !!sameWorld && lock?.enabled!==true &&
      (kind==='game_time'?validDay(r):speedReady(r));
  }
  function clockSource(kind,read,allowBusy=false) {
    const r=resources.time.value;
    const ready=clockReady(kind,r,allowBusy);
    return ready && !!timerContext(r,read) && (kind==='game_time'?sameDay(r,read):
      speedReady(read) && read.speed===r.speed && (read.active_speed===0)===(r.active_speed===0));
  }
  const showRate=n=>String(+n.toFixed(3))+'×';
  function clockPreset(r,name) {
    if (!validDay(r)) return null;
    const b=r.bounds;
    const [start,mid,end]=({
      '白天':[0,b.day_end/2,b.day_end],
      '黄昏':[b.day_end,b.sunset_mid,b.night_begin],
      '午夜':[b.night_begin,(b.night_begin+b.night_end)/2,b.night_end],
      '黎明':[b.night_end,b.sunrise_mid,b.cycle]
    })[name]||[];
    if (!(end>start)) return null;
    const target=Math.fround(mid>=start && mid<end?mid:(start+end)/2);
    return target<end ? target : start;
  }
  async function sendClock(kind,read,target) {
    const isTime=kind==='game_time', ctx=liveWorld(read);
    const args=isTime?{seconds:target,expected_day:read.day_count,expected_bounds:read.bounds}:
      {speed:target,expected_speed:read.speed,expected_paused:read.active_speed===0};
    const result=await invoke(isTime?'write_time':'write_speed',{...ctx,...args});
    if (!worldReply(result,ctx) || !validDay(result) ||
        (isTime?(!sameDay(result,read) || Math.fround(result.current)!==target):
          (!speedReady(result) || Math.fround(result.speed)!==target || (result.active_speed===0)!==args.expected_paused)))
      throw new Error(result?.error || '时刻或速度结果未确认，请刷新核对');
    return result;
  }
  function acceptClockReading(result) {
    // 写入响应已经逐项核对。让此前派发的轮询失效，避免旧读数覆盖新时刻。
    const entry=resources.time;
    if (entry.pending) {entry.version++;entry.pending=null;entry.loading=false;}
    Object.assign(entry,{value:result,time:Date.now(),failed:false,error:''});
  }
  async function changeClock(kind,read,value) {
    const isTime=kind==='game_time', target=Math.fround(value);
    if (!number(value) || !(isTime?target>=0 && target<read?.cycle:validRate(value)))
      return toast(isTime?'请输入本日范围内的秒数':'请输入 0.25 至 20 之间的倍率');
    if (!clockSource(kind,read)) return toast('本局读数或锁定状态已变化，请刷新核对');
    const ctx=liveWorld(read), stamp=epoch, command=isTime?'write_time':'write_speed';
    stopClockDrag();
    let readingUpdated=false;
    clockBusy=true;
    paintTime();paintLocks();
    try {
      let result;
      try {
        result=await sendClock(kind,read,target);
      } catch(e) {
        if (!isTime || !/天数或昼夜周期已变化/.test(String(e?.message||e)) || !worldCurrent(stamp,'time',ctx)) throw e;
        await load('time',true);
        const fresh=resources.time.value;
        if (!worldCurrent(stamp,'time',ctx) || !clockReady(kind,fresh,true) ||
            !sameCycle(read,fresh) || fresh.day_count!==read.day_count+1) throw e;
        result=await sendClock(kind,fresh,target);
      }
      if (!worldCurrent(stamp,'time',ctx)) return false;
      // 倍率按速度和暂停状态确认。自然跨天时保留确认结果，再单独读取新日时刻。
      if (sameDay(result,resources.time.value)) {
        acceptClockReading(result);
        readingUpdated=true;
      } else if (isTime) return false;
      clearIpcNotice(command);
      toast(isTime?'已核对 '+clockText(result.current,result.cycle):
        '已设为 '+showRate(result.speed)+(read.active_speed===0?' · 游戏仍在暂停':''));
      return true;
    } catch(e) {
      if (worldCurrent(stamp,'time',ctx)) reportIpc(command,e);
      return false;
    } finally {
      if (!readingUpdated && worldCurrent(stamp,'time',ctx)) await load('time',true);
      clockBusy=false;
      paintTime();paintNumbers();paintLocks();
    }
  }
  function openTimeChoice(read) {
    if (!validDay(read) || !liveWorld(read)) return;
    const stamp=epoch;
    dialog('跳转游戏时间',`<section id="clock-choice">
      <p class="help">第 ${read.day_count} 天 · 一天 ${read.cycle} 秒，从 06:00 开始。跳转保留天数。</p>
      <div class="grid2">
        <label class="field"><span>时刻</span><input type="time" id="clock-hm" value="${clockText(read.current,read.cycle)}"></label>
        <label class="field"><span>本日秒数</span><input type="number" id="clock-sec" min="0" step="any" value="${read.current}"></label>
      </div><div class="row-between"><output role="status"></output>
        <button class="btn primary" id="clock-apply">跳转时间</button></div></section>`);
    const box=document.getElementById('clock-choice'), hm=box.querySelector('#clock-hm'),
      sec=box.querySelector('#clock-sec'), apply=box.querySelector('button'), out=box.querySelector('output');
    const valid=n=>number(n) && n>=0 && Math.fround(n)<read.cycle;
    const check=()=>{
      const n=sec.valueAsNumber, ready=stamp===epoch && clockSource('game_time',read,true);
      out.textContent=!ready?'本局已变化，请重新打开':valid(n)?'目标 '+clockText(n,read.cycle):'秒数应在 0 至 '+read.cycle+' 之间，不含上限';
      apply.disabled=!ready || !valid(n);
    };
    sec.oninput=()=>{
      hm.value=valid(sec.valueAsNumber)?clockText(sec.valueAsNumber,read.cycle):'';
      check();
    };
    hm.oninput=()=>{
      const minutes=hm.valueAsNumber/60000;
      sec.value=number(minutes)?String(((minutes+1440-DAY_START_HOUR*60)%1440)*read.cycle/1440):'';
      check();
    };
    check();
    apply.onclick=async()=>{
      check();
      if (apply.disabled) return;
      apply.disabled=hm.disabled=sec.disabled=true;
      const saved=await changeClock('game_time',read,sec.valueAsNumber);
      if (!box.isConnected) return;
      if (saved) box.closest('.dialog').querySelector('[data-action="close-dialog"]').click();
      else {hm.disabled=sec.disabled=false;check();}
    };
  }
  window.addEventListener('click',event=>{
    const control=event.target.closest('[data-speed],[data-time],[data-action="custom-time"]');
    if (!control || state.page!=='basics') return;
    event.preventDefault();event.stopImmediatePropagation();
    if (control.disabled) return;
    const read=resources.time.value;
    if (control.dataset.speed) void changeClock('game_speed',read,parseFloat(control.dataset.speed));
    else if (control.dataset.time) void changeClock('game_time',read,clockPreset(read,control.dataset.time));
    else openTimeChoice(read);
  },true);
  window.addEventListener('click',event=>{
    const button=event.target.closest('#speed-preview');
    if(!button||button.disabled)return;
    event.preventDefault();event.stopImmediatePropagation();
    const read=resources.time.value,stamp=epoch;
    if(!clockReady('game_speed',read))return;
    dialog('自定游戏速度',`<section id="speed-draft">
      <div>当前设定 <b>${showRate(read.speed)}</b>　实际 <b>${showRate(read.active_speed)}</b></div>
      <div class="sb-row"><input id="speed-next" aria-label="速度倍率" type="number" min="0.25" max="20" step="any" value="${read.speed}">
      <button class="btn primary" data-speed-apply>应用倍率</button></div>
      <output role="status"></output><div class="help">范围 0.25 至 20 倍。暂停时调整倍率会保留暂停状态。</div></section>`);
    const view=document.querySelector('#speed-draft'),out=view.querySelector('output'),input=view.querySelector('input');
    const apply=view.querySelector('[data-speed-apply]');
    const current=()=>stamp===epoch&&view.isConnected&&button.isConnected&&clockSource('game_speed',read);
    input.oninput=()=>{out.textContent='';};
    input.onkeydown=e=>{if(e.key==='Enter'){e.preventDefault();apply.click();}};
    apply.onclick=async()=>{
      if(apply.disabled)return;
      if(!current()){out.textContent='本局或速度已变化，请重新打开。';return;}
      const target=input.valueAsNumber;
      if(!validRate(target)){out.textContent='请输入 0.25 至 20 之间的倍率。';return;}
      input.disabled=apply.disabled=true;
      try{
        const success=await changeClock('game_speed',read,target);
        if(success&&view.isConnected)view.closest('.dialog').querySelector('[data-action="close-dialog"]').click();
        else out.textContent='速度未确认，请重新核对。';
      }finally{if(current())input.disabled=apply.disabled=false;}
    };
  },true);
  function stopClockDrag() {
    const drag=dragging;
    if (!drag) return;
    dragging=false;
    clearTimeout(drag.timer);
    cancelAnimationFrame(drag.frame);
    if (drag.id!=null && drag.bar.hasPointerCapture?.(drag.id)) drag.bar.releasePointerCapture(drag.id);
  }
  function currentDrag(drag) {
    const now=resources.time.value;
    if (dragging!==drag || drag.stamp!==epoch || !drag.bar.isConnected || state.page!=='basics' ||
        !clockReady('game_time',now) || !timerContext(now,drag.read) || !sameCycle(now,drag.read) ||
        (now.day_count!==drag.read.day_count && now.day_count!==drag.read.day_count+1)) return false;
    drag.read=now;
    return true;
  }
  function paintTime() {
    const bar = document.querySelector('.day-cycle');
    if (dragging && (dragging.bar!==bar || !currentDrag(dragging))) stopClockDrag();
    if (!bar) return;
    const entry = resources.time;
    const r = entry.value;
    const speed = number(r?.speed) ? r.speed : null;
    // The backend owns lock and concurrency checks. A valid current reading
    // must keep the controls enabled even when the auxiliary lock response is
    // delayed or incomplete.
    const live=!!liveWorld(r), editable=live&&validDay(r)&&clockReady('game_time',r),
      canSet=live&&speedReady(r)&&clockReady('game_speed',r);
    const customSpeed=document.getElementById('speed-preview');
    if(customSpeed)customSpeed.disabled=!canSet;
    text('#clock-rate',speedReady(r)?'设定 '+showRate(speed)+' · '+(r.active_speed===0?'已暂停':'实际 '+showRate(r.active_speed)):'等待读取速度');
    for (const chip of document.querySelectorAll('[data-speed]')) {
      const value = parseFloat(chip.dataset.speed);
      chip.classList.toggle('active', speed !== null && Math.abs(value - speed) < 0.001);
      chip.disabled=!canSet;
    }
    for (const chip of document.querySelectorAll('[data-time]')) {
      chip.disabled=!editable || clockPreset(r,chip.dataset.time)===null;
    }
    const custom=document.querySelector('[data-action="custom-time"]');
    if (custom) custom.disabled=!editable;
    bar.style.cursor=editable?'pointer':'default';
    bar.setAttribute('aria-disabled',String(!editable));
    if (dragging) return paintDrag(dragging);
    if (!r?.ok || !number(r.current) || !number(r.cycle)) {
      bar.title=entry.error || '等待读取时间';
      text('#time-clock', '—');
      text('#time-day-phase', entry.error ? '读取失败' : '等待读取');
      text('#time-next', entry.error || '');
      bar.style.setProperty('--cycle-pos', '0%');
      return;
    }
    const ratio = number(r.cycle) && r.cycle > 0 ? Math.max(0, Math.min(1, r.current / r.cycle)) : 0;
    bar.style.setProperty('--cycle-pos', (ratio * 100).toFixed(2) + '%');
    text('#time-clock', clockText(r.current, r.cycle));
    text('#time-day-phase', '第 ' + r.day_count + ' 天 · ' + r.phase);
    const mark = nextPhase(r);
    text('#time-next', mark ? '距离' + mark.name + '还有 ' + mmss(mark.at - r.current) : '—');
    bar.title = '当前 ' + r.current.toFixed(1) + ' / ' + r.cycle.toFixed(1) + ' 秒 · '+(editable?'可拖动改时间':'只读');

  }
  function dragSeconds(rect,cycle,x) {
    const ratio=Math.max(0,Math.min(1,(x-rect.left)/rect.width));
    // 末端必须在 f32 取整后仍小于当天长度。
    return Math.fround(Math.min(cycle-Math.max(0.001,cycle*1e-7),ratio*cycle));
  }
  function paintDrag(drag) {
    if (dragging!==drag) return;
    const {bar,read,target}=drag, b=read.bounds;
    const phase=target<b.day_end?'白天':target<b.night_begin?'黄昏':target<b.night_end?'夜晚':'黎明';
    bar.style.setProperty('--cycle-pos',(target/read.cycle*100).toFixed(2)+'%');
    text('#time-clock',clockText(target,read.cycle));
    text('#time-day-phase','第 '+read.day_count+' 天 · '+phase);
    text('#time-next',drag.released?'正在确认时刻…':'正在同步 · 可继续拖动');
  }
  function queueDragCommit(drag) {
    if (!drag || dragWriting || drag.timer!=null) return;
    if (!currentDrag(drag)) {
      if (dragging===drag) {stopClockDrag();paintTime();}
      return;
    }
    // IPC 中的 f32 可能用较短的小数字符串表示。与发送值对齐精度，避免重发。
    if (sameDay(drag.confirmed,drag.read) && Math.fround(drag.confirmed.current)===drag.target &&
        (!drag.released || Math.fround(drag.read.current)===drag.target)) {
      if (drag.released) {stopClockDrag();paintTime();}
      return;
    }
    const delay=drag.released?0:DRAG_COMMIT_INTERVAL_MS-(performance.now()-drag.lastCommitAt);
    if (delay>0) {
      drag.timer=setTimeout(()=>{
        drag.timer=null;
        if (dragging===drag) queueDragCommit(drag);
      },delay);
    } else void flushClockDrag(drag);
  }
  async function flushClockDrag(drag) {
    dragWriting=true;
    try {
      // 取最新目标前核对连接与锁。已有本局读数时，慢速 read_time 不阻塞拖动。
      await invokeQueue;
      await connectionPending;
      await resources.locks.pending;
      if (!currentDrag(drag)) return;
      const {read,target}=drag;
      drag.sentDay=read.day_count;
      drag.lastCommitAt=performance.now();
      const result=await sendClock('game_time',read,target);
      if (!currentDrag(drag) || !sameDay(result,drag.read)) return;
      drag.confirmed=result;
      drag.retried=false;
      acceptClockReading(result);
      clearIpcNotice('write_time');
    } catch(e) {
      if (!currentDrag(drag)) return;
      if (!drag.retried && /天数或昼夜周期已变化/.test(String(e?.message||e))) {
        drag.retried=true;
        await load('time',true);
        if (!currentDrag(drag)) return;
        if (drag.read.day_count===drag.sentDay+1) return;
      }
      stopClockDrag();
      reportIpc('write_time',e);
      paintTime();
      void load('time',true);
    } finally {
      dragWriting=false;
      queueDragCommit(dragging);
    }
  }
  function enableTimeSlider() {
    const style=document.createElement('style');
    style.textContent='.basics-bottom .day-cycle{touch-action:none;user-select:none}'+
      '.basics-bottom .day-cycle::after{top:50%;transform:translate(-50%,-50%)}'+
      '.basics-bottom .day-cycle::before{content:"";position:absolute;inset:-7px 0}';
    document.head.appendChild(style);
    let clickGuard=null;
    const matches=e=>dragging && !dragging.released && (e.pointerId??null)===dragging.id;
    function begin(e) {
      if (e.button!==0 || e.isPrimary===false || (dragging && !dragging.released)) return;
      const bar=e.target.closest('.day-cycle'), read=resources.time.value;
      if (!bar || state.page!=='basics' || !clockReady('game_time',read)) return;
      const rect=bar.getBoundingClientRect();
      if (!rect.width) return;
      e.preventDefault();
      stopClockDrag();
      clickGuard={bar,id:e.pointerId??null};
      const drag=dragging={bar,rect,read,stamp:epoch,id:e.pointerId??null,released:false,
        target:dragSeconds(rect,read.cycle,e.clientX),lastCommitAt:-Infinity,timer:null,frame:0};
      if (drag.id!=null) {
        // 部分 WebView2 输入源不支持捕获，仍可由文档接收移动和释放事件。
        try {bar.setPointerCapture?.(drag.id);} catch (_) {}
      }
      bar.removeAttribute('title');
      paintDrag(drag);
      queueDragCommit(drag);
    }
    function update(e,release) {
      if (!matches(e)) return;
      const drag=dragging;
      if (!drag.rect) drag.rect=drag.bar.getBoundingClientRect();
      if (!drag.bar.isConnected || !drag.rect.width) return cancel();
      if (!release && e.isTrusted && e.buttons===0) release=true;
      else drag.target=dragSeconds(drag.rect,drag.read.cycle,e.clientX);
      if (release) {
        drag.released=true;
        clearTimeout(drag.timer);
        drag.timer=null;
        cancelAnimationFrame(drag.frame);
        paintDrag(drag);
      } else if (!drag.frame) {
        drag.frame=requestAnimationFrame(()=>{drag.frame=0;paintDrag(drag);});
      }
      queueDragCommit(drag);
    }
    function cancel() {
      if (!dragging || dragging.released) return;
      stopClockDrag();
      paintTime();
    }
    function expireClickGuard(e) {
      const guard=clickGuard;
      if (guard && guard.id===(e.pointerId??null))
        setTimeout(()=>{if (clickGuard===guard) clickGuard=null;},0);
    }
    for (const prefix of ['pointer','mouse']) {
      document.addEventListener(prefix+'down',begin,true);
      document.addEventListener(prefix+'move',e=>update(e,false),true);
      document.addEventListener(prefix+'up',e=>{update(e,true);expireClickGuard(e);},true);
    }
    // pointerup 会自动释放捕获并生成 click，两者均不得取消或覆盖最后一笔。
    for (const name of ['pointercancel','lostpointercapture'])
      document.addEventListener(name,e=>{if (matches(e)) cancel();},true);
    document.addEventListener('keydown',e=>{if (e.key==='Escape') cancel();},true);
    window.addEventListener('blur',cancel);
    for (const name of ['resize','scroll'])
      window.addEventListener(name,()=>{if (dragging) dragging.rect=null;},true);
    window.addEventListener('click',e=>{
      const bar=e.target.closest('.day-cycle'), handled=bar===clickGuard?.bar;
      clickGuard=null;
      if (!bar || handled || dragging || state.page!=='basics') return;
      // 只收到 click 的 WebView2 仍支持点击跳转。
      const read=resources.time.value, rect=bar.getBoundingClientRect();
      if (rect.width && clockReady('game_time',read))
        void changeClock('game_time',read,dragSeconds(rect,read.cycle,e.clientX));
    },true);
  }

  // Timer actions require a source and a lock snapshot from the same loaded world.
  const timerKinds=['game_time','game_speed','countdown','pandora'];
  function timerContext(status,reading) {
    const a=liveWorld(status), b=liveWorld(reading);
    return a && b && a.world_session===b.world_session ? a : null;
  }
  function timerSource(kind) {
    if(kind==='pandora'&&state.page==='world'&&state.v2View==='pandora')return pandoraStatus;
    return kind==='game_time' || kind==='game_speed'?resources.time.value:resources.basics.value;
  }
  async function setTimerLock(ctx,kind,enabled,target) {
    if (!ctx || !liveWorld(ctx)) throw new Error('计时来源已变化，请重新读取');
    const result=await invoke('set_timer_lock',{...ctx,kind,enabled,target:enabled?target:null});
    const pending=enabled && kind==='pandora' && result?.pending===true;
    if (!worldReply(result,ctx) || result.kind!==kind || result.enabled!==(enabled&&!pending) ||
        (!enabled && result.pending) || (enabled && !pending && !number(result.target))) {
      throw new Error(result?.error||'计时状态未确认');
    }
    return result;
  }
  const LOCK_LABELS = {
    '锁定金币数量':'gold', '锁定当前法力':'mana', '锁定法力上限':'mana_max', '锁定经验数值':'xp',
    '锁定游戏时刻': 'game_time',
    '锁定游戏速度': 'game_speed',
    '锁定红门倒计时': 'countdown',
    '锁定潘多拉倒计时': 'pandora'
  };
  function paintLocks() {
    const buttons = document.querySelectorAll('.lock-strip .switch');
    if (!buttons.length) return;
    const status=resources.locks.value;
    const locks=status?.locks || null;
    let note='';
    for (const button of buttons) {
      const kind=LOCK_LABELS[button.getAttribute('aria-label') || ''];
      if (!kind) continue;
      const state=locks?.[kind];
      const isTimer=timerKinds.includes(kind);
      const isMana=kind==='mana' || kind==='mana_max';
      const ready=kind==='xp'?!!timerContext(status,resources.xpControl.value):!!timerContext(status,timerSource(kind));
      const known=typeof state?.enabled==='boolean';
      const enabled=known && state.enabled && ready;
      const pending=kind==='pandora' && ready && state?.pending===true;
      const unsupported=kind==='pandora' && !status?.pandora_supported && !enabled && !pending;
      button.disabled=!known || !connection.connected || !!connection.read_only_build || !!button.dataset.pending ||
        !ready || unsupported || (isTimer && clockBusy && ['game_time','game_speed'].includes(kind)) || (kind==='xp' && (xpBusy || (!enabled && (!xpWindow(resources.xpControl.value) || xpNeedsReview(resources.xpControl.value))))) ||
        (isMana && (manaRuleBusy || (!enabled && (!validMana(resources.basics.value) ||
          (kind==='mana' && status?.mana_reserve?.enabled))))) ||
        (kind==='gold' && (goldApplying || goldBusy || !liveWorld(resources.basics.value) || !goldValid(resources.basics.value?.gold)));
      button.setAttribute('aria-checked',String(enabled));
      button.classList.toggle('on',enabled);
      if (kind==='pandora') {
        const node=button.parentElement.querySelector('span');
        const label=pending?'核对中 · 取消':button.closest('.event-director')?'锁定':'潘多拉倒计时';
        text('#basics-pandora',pending?'核对中':enabled&&number(state.target)?mmss(state.target):unsupported?'暂不可用':'');
        if (node && node.textContent!==label) node.textContent=label;
      }
      if (pending) note='无盒倒计时核对中，再点一次可取消';
      else if (!note && ready && isTimer && state?.error) note=state.error;
      if (kind==='mana' && status?.mana_reserve?.enabled && !connection.read_only_build) {
        button.title='请先停用法力保留';
        continue;
      }
      button.title=connection.read_only_build?'当前版本只读':!known?'未读取锁定状态':
        !ready?'本局来源未确认，请刷新':pending?'正在核对三次连续读数，点击取消':
        unsupported?'当前版本未确认潘多拉计时支持':enabled?'已锁定在 '+state.target:
        state?.error || (kind==='pandora'?'无盒且连续递减三次后锁定当前值':'点击锁定当前值');
    }
    text('#timer-lock-note',note);
    const message=document.getElementById('timer-lock-note');
    if(message)message.hidden=!note;
    const oldReserve=status?.mana_reserve?.enabled===true && !!timerContext(status,resources.basics.value);
    let stop=document.querySelector('[data-cancel-old-reserve]');
    if(!oldReserve)stop?.remove();
    else{
      if(!stop){
        stop=document.createElement('button');
        stop.className='textbtn';
        stop.dataset.cancelOldReserve='';
        stop.textContent='停用旧法力保留，恢复手动锁定';
        document.getElementById('timer-lock-note')?.insertAdjacentElement('afterend',stop);
      }
      stop.disabled=manaRuleBusy;
    }
  }

  const goldPage=()=>state.page==='basics' && state.v2View==='rules';
  let goldBusy=false;
  function goldRuleInputs() {
    const label=document.getElementById('v2-gold-mode').value;
    const fixed=label==='固定目标值', range=label==='上下限区间';
    const target=document.getElementById('v2-gold-floor').valueAsNumber;
    const cap=document.getElementById('v2-gold-ceiling');
    const ceiling=range && cap.value!==''?cap.valueAsNumber:null;
    if (!goldValid(target) || (range && ceiling===null) ||
        (ceiling!==null && (!goldValid(ceiling) || ceiling<target))) return null;
    return {mode:fixed?'fixed':'floor',floor:fixed?null:target,ceiling,fixed:fixed?target:null};
  }

  function goldLabel(rule) {
    if (!rule) return '未启用';
    const fixed=rule.mode==='fixed', target=fixed?rule.fixed:rule.floor;
    if (!['fixed','floor'].includes(rule.mode) || !goldValid(target) || (fixed?rule.floor:rule.fixed)!=null ||
        (rule.ceiling!=null && (!goldValid(rule.ceiling) || (!fixed && rule.ceiling<target)))) return '';
    return (fixed?'固定 ':'保底 ')+integer(target)+(fixed || rule.ceiling==null?'':' · 上限 '+integer(rule.ceiling));
  }

  function goldRangeMode() {
    const cap=document.getElementById('v2-gold-ceiling');
    const range=document.getElementById('v2-gold-mode').value==='上下限区间';
    cap.disabled=!range;
    cap.placeholder=range?'请填上限':'不限制';
    if (!range && cap.value!=='') cap.value='';
  }

  function fillGold(rule,dirty=true) {
    if (!rule || !goldLabel(rule) || !goldPage()) return;
    const mode=document.getElementById('v2-gold-mode');
    mode.value=rule.mode==='fixed'?'固定目标值':rule.ceiling!=null?'上下限区间':'低于保底时补回';
    mode.dirty=dirty;
    document.getElementById('v2-gold-floor').value=rule.mode==='fixed'?rule.fixed:rule.floor;
    document.getElementById('v2-gold-ceiling').value=rule.ceiling??'';
    goldRangeMode();
  }
  window.addEventListener('input',event=>{
    if (event.target.matches('#v2-gold-mode,#v2-gold-floor,#v2-gold-ceiling'))
      document.getElementById('v2-gold-mode').dirty=true;
    if (event.target.id==='v2-gold-mode') goldRangeMode();
  },true);

  function paintGoldRule() {
    if (!goldPage() || !document.getElementById('gold-rule-current')) return;
    const {value:data,error}=resources.goldRule;
    const mode=document.getElementById('v2-gold-mode');
    const direct=document.getElementById('v2-gold-direct-target');
    const context=liveWorld(data);
    if (!mode) {
      const basics=resources.basics.value;
      const owner=liveWorld(basics);
      const balance=connection.connected&&goldValid(basics?.gold)?basics.gold:null;
      const source=owner&&balance!=null?[epoch,owner.pid,owner.world_session,balance].join('/'):'';
      if(direct && direct.dataset.goldSource!==source){
        direct.value='';
        direct.dataset.goldSource=source;
      }
      text('#gold-rule-current',integer(balance));
      const unavailable=goldBusy || goldApplying || !source;
      for (const chip of document.querySelectorAll('[data-v2-gold-quick]')) chip.disabled=unavailable;
      if (direct) direct.disabled=unavailable;
      const directButton=document.querySelector('[data-v2="apply-gold-direct"]');
      if (directButton) directButton.disabled=unavailable;
      return;
    }
    if (mode.dataset.world && mode.dataset.world!==context?.world_session) {
      mode.dirty=false;
      mode.selectedIndex=0;
      document.getElementById('v2-gold-floor').value='';
      goldRangeMode();
    }
    mode.dataset.world=context?.world_session||'';
    text('#gold-rule-current',integer(connection.connected ? data?.current : null));
    text('#rule-gold-preview',data?goldLabel(data.rule)||'格式异常':error||'—');
    if (data?.rule && !document.getElementById('v2-gold-mode').dirty) fillGold(data.rule,false);
    for (const chip of document.querySelectorAll('[data-gold-preset]'))
      chip.disabled=!data?.builtins?.[chip.dataset.goldPreset];
    document.querySelector('[data-v2="save-rule-profile"]').disabled=!data || goldBusy;
    const unavailable=goldBusy || goldApplying || !context || !goldValid(data?.current);
    for (const chip of document.querySelectorAll('[data-v2-gold-quick]')) chip.disabled=unavailable;
    if (direct) direct.disabled=unavailable;
    const directButton=document.querySelector('[data-v2="apply-gold-direct"]');
    if (directButton) directButton.disabled=unavailable;
    document.querySelector('[data-v2="apply-gold-rule"]').disabled=unavailable;
    document.querySelector('[data-v2="stop-gold-rule"]').disabled=unavailable || !data?.rule;
  }

  function goldLibrary() {
    const presets=resources.goldRule.value?.presets;
    if (!presets || goldBusy) return;
    const options=Object.entries(presets).map(([name,rule])=>
      `<option value="${escape(name)}">${escape(name)} · ${escape(rule && goldLabel(rule)||'格式异常')}</option>`).join('');
    const draft=goldRuleInputs();
    dialog('金币规则预设',`<div id="gold-library">
      <p>表单 · ${draft?goldLabel(draft):'请先在规则卡填写有效的目标与上限'}</p>
      <label class="field"><span>已有预设</span><select id="gold-choice" ${options?'':'disabled'}>${options||'<option value="">暂无预设</option>'}</select></label>
      <label class="field"><span>新名称</span><input id="gold-preset-name" placeholder="1 至 40 个字符，请勿重名"></label>
      <div class="inline-buttons"><button class="btn primary" data-preset-op="save" ${draft?'':'disabled'}>保存表单</button>
      <button class="btn soft" data-preset-op="load">填入表单</button>
      <button class="btn" data-preset-op="copy">复制</button><button class="btn" data-preset-op="rename">重命名</button></div>
      <p class="help" id="gold-notice" role="status">保存或填入只更新预设与表单，启用规则需另行操作。</p></div>`);
    const host=document.getElementById('gold-library'), choice=host.querySelector('select');
    const notice=host.querySelector('#gold-notice');
    choice.onchange=()=>{
      for (const button of host.querySelectorAll('[data-preset-op]:not([data-preset-op="save"])'))
        button.disabled=!choice.value || !presets[choice.value] || !goldLabel(presets[choice.value]);
    };
    choice.onchange();
    host.onclick=async event=>{
      const op=event.target.closest('[data-preset-op]')?.dataset.presetOp;
      if (!op || goldBusy || !goldPage()) return;
      const from=choice.value, name=host.querySelector('input').value.trim();
      if (op==='load') {
        fillGold(presets[from]);
        host.closest('.dialog-overlay').remove();
        return;
      }
      if (!name || Array.from(name).length>40 || Object.hasOwn(presets,name)) {
        notice.textContent='请填写 1 至 40 个字符且未使用过的名称';
        return;
      }
      const command={save:'save_gold_economy_preset',copy:'copy_gold_economy_preset',rename:'rename_gold_economy_preset'}[op];
      goldBusy=true;
      try {
        const result=await invoke(command,op==='save'?{name,...draft}:{from,to:name});
        if (!result?.ok) throw new Error(result?.error||'预设保存失败');
        host.closest('.dialog-overlay')?.remove();
        await load('goldRule',true);
        toast('已保存本地预设 · '+name);
      } catch(e) {notice.textContent=String(e?.message||e);}
      finally {goldBusy=false;paintGoldRule();}
    };
  }

  /* 「编辑矮人属性」弹窗里的姓名框：设计稿写的是 dwarfs[state.creature][0]，
     现在是占位符。打开时用当前选中矮人的真实名字填一次。 */
  /* 只负责把技能数据取进缓存；HTML 由 skillsHtml 在渲染时生成，
     所以数据一更新只需要重画，不用重读。 */
  function skillsHtml(skills, address) {
    if (!skills || !skills.length) {
      return '<div class="empty-state" style="padding:6px 0">没有个人技能</div>';
    }
    // 进度条按列表最大值做相对刻度：游戏没有暴露技能上限字段
    const peak = skills.reduce((max, skill) => Math.max(max, skill.value), 0) || 1;
    // 每行都能点开改数值。record 是真实地址，写之前后端会再复核技能定义。
    return skills.map(skill =>
      `<button class="skill" data-edit-skill="1" data-skill-address="${escape(address || '')}"` +
      ` data-skill-id="${escape(skill.id)}" data-skill-title="${escape(skill.title)}"` +
      ` data-skill-value="${skill.value}"` +
      ` title="点一下改数值（原始值 ${skill.value.toFixed(1)}，进度条为相对刻度）"><span>${escape(skill.title)}</span>` +
      `<div class="progress"><i style="width:${Math.max(0, Math.min(100, skill.value / peak * 100))}%"></i></div>` +
      `<span class="mono">${skill.value.toFixed(1)}</span></button>`).join('');
  }

  /* 待提交的技能编辑。dialog() 只接两个参数、btn() 也不带 data 属性，
     所以编辑上下文只能走闭包，不能塞进按钮。 */
  let pendingSkillEdit=null, pendingEquipment=null, pendingPack=null;
  function captureResident(dwarf){
    const owner=vitalSource();
    if(!dwarf||!owner)return null;
    return {owner,version:epoch,address:dwarf.address,idx:dwarf.index,identity:workerIdentity(dwarf)};
  }
  function currentResident(request){
    const row=request&&dwarves().find(d=>d.index===request.idx);
    return !!row && sameVitals(request.owner,request.version) && workerIdentity(row)===request.identity;
  }
  function confirmedResident(result,request) {
    return currentResident(request) && worldReply(result,request.owner) &&
      result.roster_key===request.owner.roster_key && result.readback_ok===true &&
      result.address?.toLowerCase()===request.address.toLowerCase();
  }
  function clearResidentDialogs(){
    pendingSkillEdit=pendingEquipment=pendingPack=null;
    for(const el of document.querySelectorAll('#skill-target,[data-slot-editor],#backpack-cap-input,[data-action="confirm-equip-edit"]'))
      el.closest('.dialog-overlay')?.remove();
  }

  // 保留行内改值。编辑整组时重新读取本人，空列表也能增加技能。
  function sameSlotValues(rows, expected) {
    return Array.isArray(rows) && rows.length === expected.length && rows.every((row,i) =>
      row?.id === expected[i].id && Number.isFinite(row.value) &&
      Math.fround(row.value) === Math.fround(expected[i].value));
  }
  const validSkillLimit=limit=>Number.isInteger(limit) && limit>=0 && limit<=3;
  function skillRecordNote(result) {
    if (result?.reentry_available===true) return '，已记录技能快照';
    return result?.reentry_available===false ? '，'+escape(result.reentry_note || '本次未记录技能快照') : '';
  }
  function skillCleanupWarning(reply) {
    const note=typeof reply.cleanup_warning==='string'?reply.cleanup_warning.trim():'';
    return note?'。'+escape(note):'';
  }
  function skillLimitError(count,limit,note,existing=0) {
    if(!validSkillLimit(limit))
      return count>existing?'尚未核对可用技能项数，请重新读取。':'';
    if(count<=limit)return '';
    const reason=typeof note==='string' && !/安装|请.*启用|配方/.test(note)?note.trim():'';
    return '本局最多可选 '+limit+' 项技能，当前已选 '+count+' 项。'+reason;
  }
  async function openSkillSlots(button) {
    const dwarf = dwarves().find(d=>d.address===button.dataset.personalSlots);
    const request = captureResident(dwarf);
    if (!request || connection.read_only_build || !currentResident(request)) return toast('请刷新后重新选择居民');
    const {address,owner} = request;
    dialog('编辑个人技能', '<div data-slot-editor><div class="row-between"><strong>'+escape(dwarf.name||'未命名')+
      '</strong><small data-slot-limit></small></div><div data-slot-form style="margin:12px 0"></div>'+
      '<p class="help" data-slot-feedback role="status">正在读取技能…</p>'+
      '<div class="slot-save-actions"><button class="btn" type="button" data-action="close-dialog">取消</button>'+
      '<button class="btn" type="button" data-reload-slots hidden>重新读取</button>'+
      '<button class="btn primary" type="button" data-submit-slots disabled>保存技能</button></div></div>');
    const box = document.querySelector('[data-slot-editor]');
    const status = box.querySelector('[data-slot-feedback]');
    const submit = box.querySelector('[data-submit-slots]');
    const reload = box.querySelector('[data-reload-slots]');
    const cancel = box.querySelector('[data-action="close-dialog"]');
    const current = () => box.isConnected && currentResident(request) && isCreaturePage() &&
      !connection.read_only_build && selectedDwarf===address;
    const message = text => { status.textContent=text; status.hidden=!text; };
    const readSlots=async ()=>{
      const data=await invoke('read_dwarf_skills',{address});
      if(!current())throw Error('居民已变化，请重新选择');
      if(!worldReply(data,owner) || !sameDwarfRead(data,dwarf) || !Array.isArray(data.skills) ||
          data.skills.some(skill=>!skill?.id || !Number.isFinite(skill.value)) ||
          !Array.isArray(data.catalog) || !data.catalog.length || !data.slot_revision || data.slot_edit!==true)
        throw Error(data?.error || data?.slot_error || '当前无法核对技能槽，请刷新');
      return data;
    };
    try {
      let data=await readSlots();
      const expected=data.skills.map(({id,value})=>({id,value}));
      let busy=false;
      const refresh=()=>{
        if(busy || !reload.hidden)return;
        const valid=picker.isValid();
        const next=valid?picker.values():[];
        const error=skillLimitError(next.length,data.slot_limit,data.growth_note,expected.length);
        submit.disabled=!valid || !!error || sameSlotValues(next,expected) || !current();
        box.querySelector('[data-slot-limit]').textContent=validSkillLimit(data.slot_limit)?'最多 '+data.slot_limit+' 项':'';
        if(valid)submit.textContent=next.length?'保存技能':'确认清空';
        const expand=data.growth_mode==='native' && Number.isInteger(data.slot_capacity) &&
          data.slot_capacity>=0 && next.length>data.slot_capacity;
        message(error || (expand?'保存时会自动增加技能槽。':''));
      };
      const picker=window.CTWPersonalSkills.mount(box.querySelector('[data-slot-form]'),
        {catalog:data.catalog,initial:expected,mode:'edit',onChange:refresh});
      refresh();
      // 不自动重发写入。只在同一居民的原技能仍一致时，沿用草稿和新读到的修订号。
      reload.onclick=async ()=>{
        if(busy || reload.hidden || !current())return;
        busy=reload.disabled=true;
        message('正在重新读取技能…');
        try {
          const latest=await readSlots();
          skillAttempt.delete(address);
          skillData.set(address,latest.skills);
          paintWorkerDetails();
          const draft=picker.values();
          if(sameSlotValues(latest.skills,draft))
            return message('当前技能已与草稿一致，无需重复保存。');
          if(!sameSlotValues(latest.skills,expected) ||
             !draft.every(skill=>latest.catalog.some(item=>item.id===skill.id)))
            return message('实际技能或目录已变化，草稿已保留。请关闭后核对居民档案。');
          data=latest;
          reload.hidden=true;
          cancel.textContent='取消';
          picker.setBusy(false);
        }catch(e){
          message(String(e?.message||e)+'，草稿已保留。');
        }finally{
          busy=reload.disabled=false;
          refresh();
        }
      };
      submit.onclick=async ()=>{
        if(busy || !reload.hidden)return;
        if(!current())return message('居民已变化，请重新选择');
        refresh();
        if(submit.disabled)return;
        const skills=picker.values();
        busy=true;
        submit.disabled=cancel.disabled=true;
        picker.setBusy(true);
        message('正在核对并保存…');
        try {
          const reply=await invoke('save_dwarf_personal_skill_slots',{address,owner,skills,expected,revision:data.slot_revision});
          if(!confirmedResident(reply,request) || !sameSlotValues(reply.skills,skills) ||
              (reply.slot_capacity!=null && (!Number.isInteger(reply.slot_capacity) || reply.slot_capacity<skills.length)))
            throw Error(reply?.error || '技能读回与所选内容不同，请重新查看');
          if(box.isConnected)box.closest('.dialog-overlay')?.remove();
          skillAttempt.delete(address);
          skillData.set(address,reply.skills);
          if(isCreaturePage() && selectedDwarf===address)paintWorkerDetails();
          const saved=skills.length?'已保存 '+skills.length+' 项个人技能':'已清空个人技能';
          const growth=reply.expanded===true?'，已自动增加技能槽':'';
          toast(saved+growth+skillCleanupWarning(reply)+skillRecordNote(reply));
        } catch(e) {
          reload.hidden=false;
          if(currentResident(request)){
            skillData.delete(address);
            skillAttempt.delete(address);
            if(isCreaturePage() && selectedDwarf===address)ensureWorkerDetails('skills');
          }
          if(box.isConnected)message(String(e?.message||e)+'。草稿已保留，请重新读取后核对。');
          else if(currentResident(request))reportIpc('save_dwarf_personal_skill_slots',e);
          cancel.textContent='关闭';
        } finally {
          busy=false;
          cancel.disabled=false;
        }
      };
    } catch(e) {
      if(box.isConnected) message(String(e?.message||e));
    }
  }
  window.addEventListener('click',event=>{
    const button=event.target.closest('[data-personal-slots]');
    if(!button||button.disabled)return;
    event.preventDefault();
    event.stopImmediatePropagation();
    openSkillSlots(button);
  },true);

  /* 已有技能仍可点击单行调整。 */
  window.addEventListener('click', event => {
    const row = event.target.closest('[data-edit-skill]');
    if (!row) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    const address = row.dataset.skillAddress || '';
    const id = row.dataset.skillId || '';
    const title = row.dataset.skillTitle || id;
    const current = Number(row.dataset.skillValue || 0);
    if (!address || !id) {
      if (typeof toast === 'function') toast('这一行没有可写地址');
      return;
    }
    dialog('改技能数值',
      `<p class="help">「${escape(title)}」当前 ${current.toFixed(2)}。` +
      '写入会同时更新两处副本并读回校验，不一致会自动回滚。</p>' +
      `<label class="field"><span>目标数值</span>` +
      `<input id="skill-target" type="number" step="0.1" min="0" max="100000" value="${current.toFixed(1)}"></label>` +
      `<div class="inline-note">要增加或删除技能槽，请在居民档案中选择「编辑技能槽」。</div>` +
      btn('应用', 'confirm-skill-value', 'primary'));
    pendingSkillEdit=captureResident(dwarves().find(d=>d.address===address));
    if(pendingSkillEdit)Object.assign(pendingSkillEdit,{id,expected:current});
  }, true);

  window.addEventListener('click', event => {
    const trigger = event.target.closest('[data-action="confirm-skill-value"]');
    if (!trigger) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    const box = trigger.closest('.dialog') || document;
    const input = box.querySelector('#skill-target');
    const request=pendingSkillEdit, target=input?.valueAsNumber;
    if(trigger.disabled || !currentResident(request))return toast('居民或存档已变化，请刷新后重试');
    if(!Number.isFinite(target)||target<0||target>100000){
      input?.focus();
      return toast('请输入 0 至 100000 的技能数值');
    }
    const {address,id,expected,owner}=request;
    trigger.disabled=true;
    invoke('save_dwarf_skills',{address,owner,skills:[{id,value:target,expected}]}).then(result=>{
      if(pendingSkillEdit!==request||!currentResident(request))return;
      const item=result?.written?.[0];
      if(!confirmedResident(result,request) || result.written?.length!==1 ||
          item?.id!==id || !number(item.value) || Math.fround(item.value)!==Math.fround(target))
        throw new Error(result?.failures?.[0]?.error || result?.error || '技能数值读回不符，请刷新核对');
      pendingSkillEdit=null;
      trigger.closest('.dialog-overlay')?.remove();
      skillData.delete(address);
      skillAttempt.delete(address);
      toast('技能已更新，读回 '+item.value.toFixed(2));
      paint();
    }).catch(error=>{
      if(pendingSkillEdit===request)reportIpc('save_dwarf_skills',error);
    }).finally(()=>{trigger.disabled=false;});
  }, true);

  function detailStatus(worker,kind) {
    const problem=(kind==='skills'?skillAttempt:equipAttempt).get(worker.address)?.error;
    const label=kind==='skills'?'技能':'装备';
    return problem ? `<span class="help" role="status" title="${escape(problem)}">${label}未确认</span>
      <button class="textbtn" data-retry-detail="${kind}">重新读取</button>` :
      `<span class="help">${label}读取中…</span>`;
  }
  // Updating a single inspector must not destroy the open dialog or reset
  // unrelated pages when the user has already switched away.
  function paintWorkerDetails() {
    if (!isCreaturePage()) return;
    setHtml(document.getElementById('creature-inspector'), creatureInspectorLive());
    paintEquipmentButton();
    paintBackpackCapacity();
    paintReadOnly();
    paintVitals();
  }
  function ensureWorkerDetails(kind) {
    const dwarf=selected(selectedDwarf,dwarves(),dwarfKey);
    if (!dwarf || state.creatureTab!=='矮人' || !isCreaturePage()) return;
    const skills=kind==='skills';
    const data=skills?skillData:equipData;
    const attempts=skills?skillAttempt:equipAttempt;
    const address=dwarf.address;
    if (data.has(address) || attempts.has(address)) return;
    const request={epoch};
    attempts.set(address,request);
    const owns=()=>request.epoch===epoch && attempts.get(address)===request &&
      workerIdentity(dwarf)===workerIdentity(selected(address,dwarves(),dwarfKey));
    const visible=()=>isCreaturePage() && state.creatureTab==='矮人' && selectedDwarf===address;
    request.pending=invoke(skills?'read_dwarf_skills':'read_dwarf_equipment',{address}).then(result=>{
      if (!owns()) return;
      if (!result?.ok) throw new Error(result?.error || '读取失败');
      if (!sameDwarfRead(result,dwarf)) throw new Error('矮人身份已变化，请刷新');
      const rows=result[kind];
      const key=skills?'id':'key';
      if (!Array.isArray(rows) || (!skills && rows.length===0) ||
          rows.some(row=>typeof row?.[key]!=='string' || !row[key] ||
            (skills ? !Number.isFinite(row.value) : !Number.isInteger(row.value) || row.value < -1)) ||
          new Set(rows.map(r=>r[key])).size!==rows.length)
        throw new Error(skills?'技能数据不完整':'装备数据不完整');
      data.set(address,rows);
      attempts.delete(address);
      if (visible()) paintWorkerDetails();
      if (!skills && !equipCatalog) equipmentCatalog();
    }).catch(error=>{
      if (!owns()) return;
      request.error=String(error?.message||error||'读取失败');
      if (visible()) paintWorkerDetails();
    });
  }
  window.addEventListener('click',event=>{
    const button=event.target.closest('[data-retry-detail]');
    if (!button || !isCreaturePage() || !selectedDwarf) return;
    event.preventDefault(); event.stopImmediatePropagation();
    const kind=button.dataset.retryDetail;
    (kind==='skills'?skillAttempt:equipAttempt).delete(selectedDwarf);
    paintWorkerDetails();
    ensureWorkerDetails(kind);
  },true);

  /* 八个装备槽：先读槽位、立刻用编号渲染；目录（编号→名字）单独异步取，
     到了再重画一次。两者解耦，目录再慢也挡不住槽位显示。 */
  let equipCatalog = null;
  let equipCatalogPromise = null;
  let equipmentVersion = 0;

  function clearWorkerCatalog() {
    equipmentVersion++;
    equipCatalog = equipCatalogPromise = null;
    document.querySelector('.worker-pack,.equip-catalog')?.closest('.dialog-overlay')?.remove();
  }

  // Validate before caching so that the inspector and directory use the same
  // mapping. Several indices may resolve to the same definition in the game.
  function validEquipmentCatalog(catalog) {
    const table=catalog.by_index, files=catalog.file_only??[];
    if (!table || typeof table!=='object' || Array.isArray(table) || !Array.isArray(files)) return false;
    const rows=Object.entries(table);
    const valid=row=>typeof row?.id==='string' && row.id.trim() &&
      typeof row.class==='string' && row.class.trim();
    if ((!rows.length && !files.length) || rows.some(([index,row])=>!valid(row) ||
        !Number.isSafeInteger(row.value) || row.value<0 || index!==String(row.value))) return false;
    const ids=new Set(rows.map(([,row])=>row.id));
    if (files.some(row=>!valid(row) || ids.has(row.id) || row.value!=null) ||
        new Set(files.map(row=>row.id)).size!==files.length) return false;
    return (catalog.matched_definitions==null || catalog.matched_definitions===ids.size) &&
      (catalog.class_count==null || catalog.class_count===ids.size+files.length);
  }

  function equipmentCatalog() {
    if (!equipCatalogPromise) {
      const source = epoch, version=equipmentVersion;
      equipCatalogPromise = invoke('get_dwarf_equipment_catalog').then(catalog=>{
        if (source!==epoch || version!==equipmentVersion) return null;
        if (catalog?.pid!=null && catalog.pid!==connection.pid) throw new Error('装备目录所属进程已变化，请刷新');
        if (!catalog?.ok || !validEquipmentCatalog(catalog)) {
          equipCatalogPromise=null;
          return {ok:false,error:catalog?.error || '本局装备目录不完整，请刷新后重试'};
        }
        equipCatalog=catalog;
        if (isCreaturePage() && state.creatureTab==='矮人') paintWorkerDetails();
        return catalog;
      }).catch(error => {
        if (source !== epoch || version!==equipmentVersion) return null;
        reportIpc('get_dwarf_equipment_catalog', error);
        equipCatalogPromise = null;
        return null;
      });
    }
    return equipCatalogPromise;
  }

  function equipSlotsHtml(slots) {
    if (!slots || !slots.length) return '<span class="help">没有装备槽</span>';
    const byIndex = (equipCatalog && equipCatalog.by_index) || null;
    return slots.map(slot => {
      const known = byIndex ? byIndex[slot.value] : null;
      const label = slot.value < 0 ? '—' : (known ? known.name || known.id : slot.value);
      const hint = known ? ` · ${known.id}` : '';
      return `<span class="equip-slot" title="${escape(slot.title)} · 编号 ${slot.value}${escape(hint)}" ` +
        `style="display:inline-flex;flex-direction:column;align-items:center;gap:2px;` +
        `padding:6px 8px;border:1px solid rgba(255,255,255,.12);border-radius:6px;min-width:56px">` +
        `<small style="opacity:.6;font-size:10px">${escape(slot.title)}</small>` +
        `<b style="font-size:11px;text-align:center">${escape(String(label))}</b></span>`;
    }).join('');
  }

  /* 「矮人属性」抽屉：设计稿用的是 `dwarfs[state.creature]` 的占位值，
     打开时用真实数据填一次。抽屉是 .v2-drawer，不是 .dialog。 */
  const DWARF_DRAWER_FIELDS = {
    'X 坐标': d => d.x,
    'Y 坐标': d => d.y,
    '生命值': d => d.hp,
    '饱食度': d => d.satiety
  };
  function fillDwarfNameDialog() {
    const root = document.getElementById('overlay-root');
    if (!root) return;
    const drawer = root.querySelector('.v2-drawer, .dialog');
    if (!drawer) return;
    const dwarf = selected(selectedDwarf, dwarves(), dwarfKey);
    if (!dwarf) return;
    if (drawer.getAttribute('data-filled') === '1') return;
    let touched = false;
    for (const label of drawer.querySelectorAll('label.field')) {
      const span = label.querySelector('span');
      const input = label.querySelector('input');
      if (!span || !input) continue;
      const name = span.textContent.trim();
      if (name.indexOf('显示名') >= 0) {
        input.value = dwarf.name || dwarf.native_name || '';
        touched = true;
      } else if (DWARF_DRAWER_FIELDS[name]) {
        const value = DWARF_DRAWER_FIELDS[name](dwarf);
        input.value = number(value) ? String(value) : '';
        touched = true;
      }
    }
    if (touched) drawer.setAttribute('data-filled', '1');
  }
  // 顶栏显示最近更新的槽位，地图尺寸仅代表当前已加载世界。
  window.addEventListener('click', event => {
    const btn = event.target.closest('[data-action="save-info"]');
    if (!btn) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    if (typeof dialog !== 'function') return;
    const saves = resources.saves.value;
    const slot = saves && saves.ok && Array.isArray(saves.slots)
      ? recentSave(saves)
      : null;
    const slotText = slot
      ? `${slotLabel(slot)} · ${(slot.files || []).length} 个文件 · `
        + `${(Number(slot.total_bytes || 0) / 1048576).toFixed(1)} MB`
      : '未读到存档信息';
    const sessionAtOpen=epoch;
    const render = (mapSize, version, recent) => {
      if (sessionAtOpen!==epoch) return;
      dialog('最近更新的存档',
        `<p>存档槽位：${escape(slotText)}<br>` +
        `本局地图规格：${escape(mapSize)}<br>` +
        `游戏版本：${escape(version)}<br>` +
        `存档难度：${escape(difficultyLabel(slot?.difficulty))}<br>` +
        `最近备份：${escape(recent)}</p>` +
        '<div class="inline-note" style="margin-top:15px">' +
        '最近存档按文件更新时间确定，可能与游戏当前世界不同。</div>');
    };
    Promise.all([
      connection.connected ? invoke('map_metadata').catch(() => null) : null,
      connection.connected ? invoke('get_native_layout_profile').catch(() => null) : null,
      slot ? invoke('list_save_snapshots',slotArgs(slot)).catch(() => null) : null,
    ]).then(([meta, layout, backups]) => {
      const width = meta && meta.ok ? Number(meta.width) : NaN;
      const height = meta && meta.ok ? Number(meta.height) : NaN;
      const mapSize = Number.isFinite(width) && Number.isFinite(height)
        ? `${width} × ${height}` : '未读取';
      const version = !connection.connected ? '未连接游戏' : connection.build && connection.writable===true
        ? 'Steam '+connection.build+' · 可编辑' : layout && (layout.recognized || layout.read_recognized)
        ? (layout.label || layout.key || '已收录版本') : '未收录版本';
      render(mapSize, version, !backups?.ok ? '读取失败' : backups.snapshots?.length ? snapshotWhen(backups.snapshots[0]) : '暂无快照');
    }).catch(() => render('未读取', '未读取', '读取失败'));
  }, true);

  window.addEventListener('click',event=>{
    const b=event.target.closest('[data-find-inventory]');
    if(!b)return;
    event.preventDefault();event.stopImmediatePropagation();
    const q=document.getElementById('v2-command-search')?.value.trim();
    if(!q)return;
    state.itemSearch=q;state.itemCategory='全部';itemFilter='';showEmptyInventory=true;
    navigate('items','');
  },true);

  // 未加载地图前不要保留示例尺寸和选区。
  let worldMapHonestyPage = '';
  function paintWorldMapHonesty() {
    const page = state.page;
    if (page !== 'map') { worldMapHonestyPage = ''; return; }
    // 按页记录，不用 DOM 属性：render() 会重建整页把属性抹掉，
    // 那样每次重画都会重新改 DOM，触发 MutationObserver 形成死循环。
    const pageKey = `${page}:${state.v2View || ''}`;
    if (worldMapHonestyPage === pageKey) return;
    worldMapHonestyPage = pageKey;

    const map = resources.map.value;
    const width = map && map.ok ? Number(map.width) : NaN;
    const height = map && map.ok ? Number(map.height) : NaN;
    const size = Number.isFinite(width) && Number.isFinite(height)
      ? width + ' × ' + height : '尺寸未读取';

    // 只处理叶子节点：整块替换父节点会把里面的图标和按钮一起弄丢。
    for (const node of document.querySelectorAll('#main *')) {
      if (node.children.length) continue;
      const raw = node.textContent;
      if (!raw || !raw.trim()) continue;
      const text = raw.trim();
      let next = null;
      if (page === 'map') {
        if (raw.includes('512 × 256') || raw.includes('已探索 38%')) {
          next = raw.replace(/512 × 256/g, size).replace(/已探索 38%/g, '探索率未接入');
        } else if (raw.includes('96, 64') || raw.includes('127, 79')
            || text === '32 × 16' || text === '512 格') {
          // 目前只有单格游标（state.mapCell），没有矩形选区状态，
          // 这些坐标永远不可能是真实选区。
          next = '未选择区域';
        }
      }
      if (next !== null && raw !== next) node.textContent = next;
    }
  }

  function paintOverviewWorld() {
    const map=resources.map, tech=resources.tech, basics=resources.basics;
    const unavailable=entry=>!connection.connected?'未连接游戏':entry.loading?'读取中':
      entry.error || (entry.failed?'读取失败':'等待读取');
    const data=connection.connected&&map.value&&map.value.pid===connection.pid&&basics.value?.world_session&&map.value.world_session===basics.value.world_session?map.value:null;
    const nodes=tech.value?.nodes;
    const progress=Array.isArray(nodes) && nodes.length && nodes.every(n=>Number.isInteger(n.state));
    const completed=progress?nodes.filter(n=>n.state===2).length:0;
    text('#ov-completed',progress?String(completed):'—');
    text('#ov-total',progress?String(nodes.length):'—');
    text('#ov-tech-state',progress?'已完成 '+Math.round(100*completed/nodes.length)+'%':
      tech.value?'本局没有可读节点':unavailable(tech));
    const waiting=connection.connected&&!data&&!map.failed&&!basics.value?.world_session&&!basics.loading;
    text('#ov-map-state',data?'本局地图':!connection.connected?'未连接':map.failed?'读取失败':waiting?'等待进入世界':'加载中...');
    text('#ov-map-info',data?'地形、水位与探索进度':!connection.connected?'连接游戏后自动显示地图':
      map.failed?unavailable(map):waiting?'进入存档后自动显示地图':'正在读取本局地图...');
    text('#ov-map-size',data?data.width+' × '+data.height:'— × —');
    text('#ov-exploration',data?'已探索 '+data.exploration+'%':'已探索 —');
    const canvas=document.getElementById('world-preview');
    if(data)mapPalette.update(data);
    const visible = sceneVisibility(data) === true;
    if (canvas && (canvas.lastMap!==data || canvas.lastVisible!==visible || canvas.paletteRevision!==mapPalette.revision())) {
      canvas.lastVisible=visible;
      canvas.lastMap=data;
      canvas.paletteRevision=mapPalette.revision();
      if(data)paintRealTerrain(canvas.getContext('2d'),canvas.width,canvas.height,{home:true});
      else canvas.getContext('2d').clearRect(0,0,canvas.width,canvas.height);
    }
    const timer=basics.value?.timer_seconds;
    const valid=number(timer) && timer>=0;
    text('#ov-wave',valid?mmss(timer):'—');
    text('#ov-wave-note',valid?'游戏时间 · 分钟和秒':basics.value?'本局倒计时暂不可读':unavailable(basics));
    text('#ov-gold-status',resources.gold.value?.ok?'本局库存':unavailable(resources.gold));
    const browse=!!connection.read_only_build || !connection.connected;
    text('#ov-quick-note',connection.read_only_build?'Steam '+connection.read_only_build+' · 本局只读':
      browse?'连接后显示本局数据':'可撤销的操作会标在最近更改中');
    text('#ov-quick-title',browse?'快捷查看':'常用操作');
    for (const [selector,hidden] of [['#ov-actions',browse],['#ov-links',!browse]]) {
      const el=document.querySelector(selector);
      if (el && el.hidden!==hidden) el.hidden=hidden;
    }
    // Overview reads these sources. Opening the editor is independent, so
    // the optional terrain preview must never keep the whole overview busy.
    const entries=[resources.gold,basics,resources.dwarves,resources.time,tech];
    const missing=map.failed || entries.some(r=>r.failed || r.value?.ok===false) || (tech.value && !progress);
    text('#ov-read',!connection.connected?'未连接游戏':missing?'部分数据不可读':
      entries.some(r=>!r.value)?'读取中':'实时读取');
  }

  function paintOverview() {
    if (state.page !== 'overview') return;
    const gold = resources.gold.value;
    text('#ov-gold', gold && gold.ok ? integer(gold.value) : '—');
    const quick=document.querySelector('#ov-actions [data-action="quick-gold"]');
    if (quick) quick.disabled=goldApplying || goldBusy || !liveWorld(gold) || !goldValid(gold?.value);

    // 注意不能要求 basics.ok：波次对象未初始化时 read_basics 会返回 ok=false，
    // 但金币/法力这些基础字段仍然是有效读数（load() 里也是按这个约定放行的）。
    const basics = resources.basics.value || {};
    const mana = number(basics.mana_current) ? basics.mana_current : null;
    const manaMax = number(basics.mana_max) ? basics.mana_max : null;
    text('#ov-mana', number(mana) ? String(Math.round(mana)) : '—');
    text('#ov-mana-max', number(manaMax) ? String(Math.round(manaMax)) : '—');
    const bar = document.getElementById('ov-mana-bar');
    if (bar) {
      const ratio = number(mana) && number(manaMax) && manaMax > 0
        ? Math.max(0, Math.min(1, mana / manaMax)) : 0;
      bar.style.width = (ratio * 100).toFixed(1) + '%';
    }

    const time = resources.time.value;
    if (time && time.ok) {
      text('#ov-day', '第 ' + time.day_count + ' 天');
      const hours = ((6 + time.current / time.cycle * 24) % 24 + 24) % 24;
      const hh = String(Math.floor(hours)).padStart(2, '0');
      const mm = String(Math.floor((hours % 1) * 60)).padStart(2, '0');
      text('#ov-world-time', '第 ' + time.day_count + ' 天 · ' + hh + ':' + mm);
    } else {
      text('#ov-day', '第 — 天');
      text('#ov-world-time', '—');
    }
    paintOverviewWorld();

    const list = resources.dwarves.value;
    const dwarves = list && list.ok ? (list.dwarves || []) : null;
    text('#ov-dwarves', dwarves ? String(dwarves.length) : '—');
    if (dwarves) {
      // 生命低于上限一半算「需要照顾」，和列表里的状态一致
      let needy = 0, unknown = 0;
      for (const d of dwarves) {
        if (!number(d.hp) || !number(d.max_hp) || d.max_hp <= 0) {unknown++;continue;}
        if (d.hp / d.max_hp < 0.5) needy += 1;
      }
      text('#ov-healthy', String(dwarves.length - needy - unknown));
      text('#ov-unknown',(unknown?' · '+unknown+' 位未知':'')+(list.skipped?' · '+list.skipped+' 条未确认':''));
      text('#ov-needy', String(needy));
    } else {
      text('#ov-healthy', '—');
      text('#ov-unknown','');
      text('#ov-needy', '—');
    }
  }

  /* 底栏：会话记录条数、撤销/重做可用性、顶栏连接状态。 */
  function paintHistory() {
    const state_ = resources.history.value;
    const count = state_ && state_.ok ? (state_.history_count || 0) : null;
    text('#footer-recent', count === null ? '—' : (count ? count + ' 条记录' : '本次会话暂无修改'));
    const undo = document.querySelector('footer [data-action="undo"]');
    const redo = document.querySelector('footer [data-action="redo"]');
    const allowed=row=>state_?.ok && canHistoryChange(row);
    if (undo) undo.disabled = !allowed(state_?.undo);
    if (redo) redo.disabled = !allowed(state_?.redo);
    for (const button of document.querySelectorAll('[data-undo-entry]')) {
      const row=historyRowsCache.rows?.find(r=>r.id===Number(button.dataset.undoEntry));
      button.disabled=!row?.undoable || !canHistoryChange(row);
    }
    text('#top-mode', connection && connection.connected ? '已连接' : '未连接');
    paintLog();
    for (const b of document.querySelectorAll('[data-reentry-entry]')) b.disabled=logUI.busy || !connection.connected;
    text('#history-tail',count==null?'等待读取记录':count?'最近 '+count+' 条记录':'本次会话暂无修改');
  }

  /* 侧边栏「当前存档」卡：槽号、文件数、大小、难度都来自真实存档目录。
     世界名读不出来（在 game1.sav 的二进制里），所以显示槽位号，不编名字。 */
  const difficultyLabel = id => ({usual_medium:'普通', usual_easy:'简单', usual_hard:'困难'})[id] || id || '—';
  function recentSave(data) {
    return data?.slots?.find(row => row.slot === data.current && (!data.current_profile || data.current_profile === row.profile))
      || data?.slots?.[0];
  }
  function paintSaves() {
    const recent = recentSave(resources.saves.value);
    text('#recent-slot', recent ? '最近存档 · ' + slotLabel(recent) : '存档信息');
    const data = resources.saves.value;
    if (!data || !data.ok) {
      text('#save-slot', '—');
      text('#save-name', '未找到存档');
      text('#save-note', data ? '读取失败' : '读取中');
      return;
    }
    const current = recent;
    if (!current) {
      text('#save-slot', '—');
      text('#save-name', '没有存档');
      text('#save-note', '槽位为空');
      return;
    }
    const number = (current.slot || '').replace(/[^0-9]/g, '');
    text('#save-slot', number ? number.padStart(2, '0') : '—');
    text('#save-name', '槽位 ' + number);
    const mb = current.total_bytes ? (current.total_bytes / 1048576).toFixed(1) + ' MB' : '—';
    const files = (current.files || []).length;
    const difficulty = difficultyLabel(current.difficulty);
    text('#save-note', difficulty + ' · ' + files + ' 个文件 · ' + mb);
    text('#save-slot-count', (data.slots || []).length + ' 个');
  }

  // Slot names can repeat across local and Steam profiles.
  const slotKey = row => row ? JSON.stringify([row.profile, row.slot]) : '';
  const slotArgs = row => ({ slot: row.slot, profile: row.profile });
  const saveRows = () => resources.saves.value?.slots || [];
  const activeSlot = () => saveRows()[state.slot];
  const saveRunning = () => !!connection.connected || resources.saves.value?.game_running !== false;
  const slotLabel = row => {
    if (!row) return '未选择槽位';
    const account = String(row.profile || '').match(/userdata[\\/](\d+)/i);
    return '槽位 ' + row.slot.replace(/^slot/i, '') + ' · ' + (account ? 'Steam ' + account[1] : '本地');
  };
  const snapshotWhen = row => row.created_at_ms
    ? new Date(row.created_at_ms).toLocaleString('zh-CN', {hour12:false}) : row.created_at || row.snapshot_id;
  const snapshotKind = row => ({ manual:'手动备份', pre_edit:'编辑前备份', pre_restore:'恢复前备份' })[row.kind] || '备份';
  const snapshotCache = { key:'', version:0, rows:null, selected:'', error:'', verified:null, skipped:0 };
  let chosenSlot = '', saveBusy = false, preview = null;
  function resetSnapshots() {
    document.getElementById('snapshot-review')?.closest('.dialog-overlay')?.remove();
    snapshotCache.version++;
    Object.assign(snapshotCache, {key:'', rows:null, selected:'', verified:null, error:'', skipped:0});
    preview = null;
  }
  function syncSaveSlots() {
    const rows = saveRows();
    const index = rows.findIndex(row => slotKey(row) === chosenSlot);
    state.slot = index >= 0 ? index : Math.max(0, rows.indexOf(recentSave(resources.saves.value)));
    const key = slotKey(activeSlot());
    if (chosenSlot !== key) {
      chosenSlot = key;
      resetSnapshots();
      resetOffline();
    }
  }
  function refreshSaves() {
    resetSnapshots();
    resetStructureScan();
    structurePlacementUnconfirmed=false;
    document.querySelector('#item-links,#item-unlock')?.closest('.dialog-overlay')?.remove();
    resetOffline();
    load('saves', true);
  }
  function ensureSnapshots() {
    if (state.page !== 'saves' || state.v2View) return;
    const slot = activeSlot(), key = slotKey(slot);
    if (!key || snapshotCache.key === key || resources.saves.loading) return;
    const version = ++snapshotCache.version;
    snapshotCache.key = key;
    invoke('list_save_snapshots', slotArgs(slot)).then(result => {
      if (version !== snapshotCache.version) return;
      if (!result?.ok || !Array.isArray(result.snapshots)) throw new Error(result?.error || '读取快照失败');
      snapshotCache.rows = result.snapshots;
      snapshotCache.skipped = Number(result.skipped || 0);
    }).catch(error => {
      if (version === snapshotCache.version) snapshotCache.error = String(error?.message || error);
    }).finally(() => { if (version === snapshotCache.version) paintSnapshots(); });
  }
  function paintSnapshots() {
    const list = document.getElementById('snapshot-list');
    if (!list || state.page !== 'saves' || state.v2View) return;
    const slot = activeSlot(), rows = snapshotCache.rows, working = saveBusy || resources.saves.loading;
    text('#save-slot-count', saveRows().length + ' 个');
    text('#save-picked',slotLabel(slot));
    text('#save-runtime',connection.connected || resources.saves.value?.game_running ? '游戏正在运行 · 仅查看和备份'
      : saveRunning() ? '游戏状态未确认' : '游戏已退出');
    text('#save-snapshot-count', rows ? rows.length + ' 份独立快照' : '—');
    const slotList = document.getElementById('save-list');
    const slotMarkup = saveRows().map((s,i) =>
      `<button class="slot-card ${i === state.slot ? 'active' : ''}" data-live-slot="${i}" title="${escape(s.folder)}">` +
      `<b>${escape(slotLabel(s))}</b><small>${escape(difficultyLabel(s.difficulty))} · ${(s.files || []).length} 个文件 · ${(s.total_bytes / 1048576).toFixed(1)} MB</small></button>`).join('');
    setHtml(slotList, slotMarkup || '<p class="help">' + escape(resources.saves.loading ? '读取中…' : resources.saves.error || '未找到槽位') + '</p>');
    const selected = rows?.find(r => r.snapshot_id === snapshotCache.selected);
    if (preview && saveRunning()) preview = null;
    const confirm = document.querySelector('[data-save-confirm]');
    if (confirm) confirm.disabled = working || !preview || document.getElementById('restore-phrase')?.value !== 'RESTORE';
    const status = snapshotCache.error || (!slot ? '请选择存档槽位' : !rows ? '正在读取快照…' : '此槽位尚无备份');
    const markup = rows?.map(row => {
      const selected = row.snapshot_id === snapshotCache.selected;
      const bytes = Number(row.total_bytes);
      return `<button class="snapshot-row${selected ? ' selected' : ''}" data-snapshot-id="${escape(row.snapshot_id)}">` +
        `<span>${icon('backup')}</span><div><b>${escape(snapshotWhen(row))}</b><small>${snapshotKind(row)} · ${row.file_count} 个文件` +
        (Number.isFinite(bytes) ? ' · ' + (bytes / 1048576).toFixed(2) + ' MB' : '') +
        (row.profile ? '' : ' · 未记录来源') + '</small></div></button>';
    }).join('');
    setHtml(list, markup || '<div class="empty-state">' + escape(status) + '</div>');
    text('#save-skipped',snapshotCache.skipped ? '有 ' + snapshotCache.skipped + ' 份快照清单无法读取，请检查备份目录。' : '');
    text('#snapshot-title',selected ? snapshotWhen(selected) : '未选中快照');
    text('#snapshot-id',selected?.snapshot_id || '点击中间的快照查看文件');
    text('#snapshot-target',slot?.folder || '—');
    text('#snapshot-files',selected?.names?.join('、') || '—');
    const verified = snapshotCache.verified;
    text('#snapshot-state',!selected ? '—' : !verified ? '待校验' : verified.verified ? 'SHA-256 一致'
      : '校验失败 · ' + (verified.files || []).filter(f => !f.ok).map(f => f.name).join('、'));
    const disabled = (cmd, value) => {
      const button = document.querySelector('[data-v2="' + cmd + '"]');
      if (button) button.disabled = !!value;
    };
    disabled('refresh-saves',working);
    disabled('backup-slot',working || !slot);
    disabled('open-save-folder',working || !slot);
    disabled('verify-snapshot',working || !selected);
    disabled('compare-snapshot',working || !selected || !window.CTWSnapshotReview);
    disabled('restore-snapshot',working || !selected || saveRunning() || verified?.verified === false);
    const inventory = document.querySelector('.snapshots [data-view="inventory"]');
    if (inventory) inventory.disabled = working || !slot;
    const quests = document.querySelector('.snapshots [data-quest-log]');
    if(quests) quests.disabled=working||!slot||!window.CTWQuestLog;
    const history = document.querySelector('.snapshots [data-chronicle-log]');
    if(history) history.disabled=working||!slot||!window.CTWSavedChronicle;
  }

  function showRestore(plan, id, key) {
    const labels = {add:'新增',replace:'替换',remove:'移除',unchanged:'不变'};
    const changes = plan.changes.map(file =>
      `<div class="detail-key"><span>${escape(file.name)}</span><b>${escape(labels[file.action])} · ${file.before_size ?? '—'} → ${file.after_size ?? '—'} 字节</b></div>`).join('');
    preview = { key, id, token:plan.token };
    dialog('恢复快照前核对', `<p class="help" style="overflow-wrap:anywhere">快照 ${escape(id)}<br>目标 ${escape(plan.folder)}</p>` +
      changes + '<p class="inline-note">先自动备份当前槽位，再按以上清单替换文件。预览 10 分钟内有效，存档变化后需重新预览。</p>' +
      '<label class="field"><span>输入 RESTORE 确认恢复</span><input id="restore-phrase" autocomplete="off"></label>' +
      '<button class="btn primary full" data-save-confirm disabled>确认恢复到此槽位</button>');
  }
  window.addEventListener('input', event => {
    if (event.target.id === 'restore-phrase') {
      const button = document.querySelector('[data-save-confirm]');
      if (button) button.disabled = saveBusy || !preview || event.target.value !== 'RESTORE';
    }
  }, true);
  async function saveAction(button) {
    if (saveBusy || resources.saves.loading) return;
    if (button.dataset.v2 === 'refresh-saves') return refreshSaves();
    if (button.hasAttribute('data-live-slot')) {
      const row = saveRows()[Number(button.dataset.liveSlot)];
      if (!row || chosenSlot === slotKey(row)) return;
      chosenSlot = slotKey(row);
      resetSnapshots(); resetOffline(); syncSaveSlots(); ensureSnapshots(); paintSnapshots();
      return;
    }
    const row = activeSlot(), key = slotKey(row);
    if (!row) return;
    if (button.hasAttribute('data-snapshot-id')) {
      preview = null;
      snapshotCache.selected = button.dataset.snapshotId;
      snapshotCache.verified = null;
      paintSnapshots();
      return;
    }
    const id = snapshotCache.selected;
    const action = button.hasAttribute('data-save-confirm') ? 'confirm' : button.dataset.v2;
    if (action==='compare-snapshot') {
      if (!id || !snapshotCache.rows?.some(r=>r.snapshot_id===id)) return;
      const version=snapshotCache.version;
      preview=null;
      return window.CTWSnapshotReview({args:{...slotArgs(row),snapshot_id:id},label:slotLabel(row),
        dialog,escape,integer,invoke,
        isCurrent:()=>version===snapshotCache.version && state.page==='saves' && !state.v2View &&
          key===slotKey(activeSlot()) && snapshotCache.selected===id,
        onVerified:r=>{ snapshotCache.verified={verified:r.verified};paintSnapshots(); }});
    }
    const command = {'backup-slot':'backup_save_slot','verify-snapshot':'verify_save_snapshot',
      'restore-snapshot':'prepare_save_restore',confirm:'restore_save_snapshot','open-save-folder':'open_save_slot_folder'}[action];
    if (!command) return;
    let args = slotArgs(row);
    if (['verify-snapshot','restore-snapshot','confirm'].includes(action)) {
      if (!id || !snapshotCache.rows?.some(r => r.snapshot_id === id)) return;
      args.snapshot_id = id;
    }
    if (['restore-snapshot','confirm'].includes(action) && saveRunning()) return;
    if (action === 'confirm') {
      const phrase = document.getElementById('restore-phrase')?.value;
      if (!preview || preview.key !== key || preview.id !== id || phrase !== 'RESTORE') return;
      args = {snapshot_id:id,token:preview.token,phrase};
      preview = null;
      button.disabled = true;
    }
    const version = snapshotCache.version;
    saveBusy = true;
    paintSnapshots();
    try {
      const result = await invoke(command,args);
      if (!result?.ok) throw new Error(result?.error || '存档操作失败');
      if (action === 'backup-slot' || action === 'confirm') {
        toast(action === 'confirm' ? '已恢复并核对 ' + result.restored_count + ' 个文件' : '已备份 ' + result.file_count + ' 个文件');
        refreshSaves();
      } else if (version === snapshotCache.version && state.page === 'saves' && !state.v2View && key === slotKey(activeSlot())) {
        if (action === 'verify-snapshot') snapshotCache.verified = result;
        if (action === 'restore-snapshot' && !saveRunning() && result.token && Array.isArray(result.changes))
          showRestore(result,id,key);
      }
    } catch (error) {
      if (action === 'verify-snapshot') snapshotCache.verified = null;
      if (action === 'confirm') refreshSaves();
      reportIpc(command,error);
    } finally {
      if (action === 'confirm') button.closest('.dialog-overlay')?.remove();
      saveBusy = false;
      paintSnapshots();
    }
  }

  const techBoard=window.CTWTechBoard({escape,icon,itemPicture});
  const techPage=()=>state.page==='items' && state.v2View==='tech';
  const noTrees=[];
  const techTrees=()=>resources.techFiles.value?.trees||noTrees;
  let chosenTree='', techMode='', techMatches=[], techFileIndex=0;
  const techSource=t=>t.source+'/'+t.file;
  const liveTech=()=>connection.connected && resources.tech.value?.nodes?.length && !chosenTree;
  const currentTree=()=>chosenTree ? techTrees().find(t=>techSource(t)===chosenTree) : techTrees()[0];

  function paintTech() {
    if (!techPage()) return;
    const grid=document.querySelector('.tech-tree-grid'), menu=document.getElementById('tech-source');
    if (!grid || !menu) return;
    const trees=techTrees(), current=resources.tech.value, available=connection.connected && !!current?.nodes?.length;
    // Never silently promote a file selection to the live tree on a failed refresh.
    const live=!!liveTech(), tree=currentTree(), entry=resources.tech;
    const source=live?'live':tree?techSource(tree):'';
    const input=document.getElementById('tech-filter');
    if (techMode!==source) {
      techMode=source;
      techFileIndex=0;
      techStateSelection=null;
      techDetail={key:'',value:null,loading:false,error:''};
      document.querySelector('[data-live-complete-tech-confirm]')?.closest('.dialog-overlay')?.remove();
    }
    const menuStamp=JSON.stringify([available,trees.map(techSource),!!chosenTree && !tree]);
    if (menu.dataset.stamp!==menuStamp) {
      menu.dataset.stamp=menuStamp;
      menu.replaceChildren();
      if (available) menu.add(new Option('当前游戏','live'));
      for (const t of trees) menu.add(new Option((t.source==='local'?'本机 · ':'内嵌 · ')+t.file,techSource(t)));
      if (chosenTree && !tree) menu.add(new Option('原文件不可用，请重新选择',''));
      else if (!menu.length) menu.add(new Option('暂无可用来源',''));
    }
    menu.value=source;
    const rows=live?current.nodes:tree?.nodes||noTrees;
    const query=input.value.trim().toLowerCase();
    const stamp=JSON.stringify([source,query,resources.techFiles.error,live && entry.error,
      !rows.length&&(resources.techFiles.loading||entry.loading)]);
    const fresh=grid.rowsSource!==rows || grid.filesSource!==trees;
    const refocus=grid.dataset.stamp!==stamp;
    const legend=document.querySelector('.tech-legend');
    legend.hidden=!live;
    const notice=available?'':entry.loading?'正在读取游戏状态':connection.connected?'当前版本未读到科技进度':'未连接游戏';
    text('#tech-source-note',live?(current.graph_known?'连线与进度来自本局':'进度来自本局，连线仅显示匹配的定义'):(notice?notice+'。':'')+'仅显示文件定义。');
    if (grid.dataset.stamp===stamp && !fresh) return;
    grid.dataset.stamp=stamp;
    grid.rowsSource=rows;
    grid.filesSource=trees;
    const data=techBoard.model(rows,trees,live);
    techMatches=data.nodes.filter(n=>!query||techBoard.details(n).some(v=>v?.toLowerCase().includes(query))).map(n=>n.i);
    if(query&&live&&!data.file){
      const inferred=new Set(trees.flatMap(t=>t.nodes.filter(n=>n.recipes?.some(r=>[r.title,r.id].some(x=>x?.toLowerCase().includes(query)))).map(n=>n.id.toLowerCase())));
      techMatches=data.nodes.filter(n=>techMatches.includes(n.i)||inferred.has(n.id)).map(n=>n.i);
      text('#tech-source-note','配方来源未唯一匹配，搜索包含其他科技表。');
    }
    const empty=rows.length?'没有匹配的节点':resources.techFiles.error||(chosenTree&&!tree?'原文件不可用，请重新选择':'')||((resources.techFiles.loading||entry.loading)?'正在读取科技树…':'没有可用的科技定义');
    text('#tech-total',live&&!query?`${current.completed} / ${current.count} 已完成`:`${techMatches.length} / ${rows.length} 个节点`);
    if (techMatches.length && !techMatches.includes(live?state.techNodeIndex:techFileIndex)) {
      if (live) state.techNodeIndex=techMatches[0]; else techFileIndex=techMatches[0];
      techStateSelection=null;
    }
    if(techMatches.length){
      techBoard.render(grid,data,techMatches,live?state.techNodeIndex:techFileIndex,refocus);
    }else{
      techBoard.release();
      grid.techModel=null;
      grid.innerHTML='<div class="empty-state">'+escape(empty)+'</div>';
    }
  }

  function paintDefinition(side,tree) {
    const node=techMatches.length && tree?.nodes[techFileIndex];
    text('.tech-side h2',node?.title||node?.id||'未选择节点');
    text('.tech-side p.help',node?node.id+'\n第 '+(node.row+1)+' 列 · 路线 '+(node.column+1):'请选择可用的节点');
    const panel=side.querySelector('.detail-section');
    if (!node) {if (panel.childNodes.length) panel.replaceChildren();return;}
    const grid=document.querySelector('.tech-tree-grid');
    const key=techSource(tree)+'/'+techFileIndex;
    if(side.dataset.node!==key){side.scrollTop=0;side.dataset.node=key;}
    setHtml(panel,techBoard.side(grid,techFileIndex));
    techBoard.mark(grid,techFileIndex);
  }

  window.addEventListener('input',event=>{
    if (event.target.id!=='tech-filter') return;
    event.stopImmediatePropagation();
    paintTech();paintTechSide();
  },true);
  window.addEventListener('change',event=>{
    if (event.target.id!=='tech-source') return;
    chosenTree=event.target.value==='live'?'':event.target.value;
    document.getElementById('tech-filter').value='';
    paintTech();paintTechSide();
    document.querySelector('.tech-tree-grid').scrollTop=0;
  },true);

  const xmlBundle=window.CTWXmlBundle({dialog,escape,invoke,source:()=>localDataState.version,
    editRates:document=>rateCopies.open({document}),editWaves:document=>waveCopies.open({document})});
  const waveCopies=window.CTWWaveCopy({dialog,escape,invoke,xmlBundle,source:()=>localDataState.version,validWaveCatalog});
  const rateCopies=window.CTWRateCopy({dialog,escape,invoke,xmlBundle,source:()=>localDataState.version});
  const shopActive=()=>state.page==='items' && state.v2View==='shop';
  const shopCopies=window.CTWShopCopies({dialog,escape,invoke,xmlBundle,active:shopActive,query:()=>shopView.query});
  const shopAmount=(value,max)=>Number.isInteger(value) && value>=0 && value<=max;
  const validShopValues=(price,qty)=>shopAmount(price,100000000) && shopAmount(qty,1000000);

  async function readShopCatalog(entry,force) {
    const data=await invoke(entry.command,entry.args);
    if (!data?.ok) return data;
    if (!Array.isArray(data.rows) || data.rows.length!==data.total ||
        data.rows.some(row=>typeof row?.id!=='string' || !row.id.trim() || !validShopValues(row.price,row.pack) ||
          !Number.isSafeInteger(row.stock) || row.stock<0))
      throw Error('商店目录不完整，请刷新');
    const positions=new Map(data.rows.map((r,i)=>[r.id.trim().toLowerCase(),i]));
    if (positions.size!==data.total) throw Error('商店目录有重名商品，请刷新');
    // Old catalogs omitted unpriced entries. The current build includes
    // them in resource order, so opening the shop needs only one request.
    if(data.includes_unpriced===true||!data.pid||!data.world_session)return data;
    const stock=await load('items',force);
    if (!stock || stock.pid!==data.pid) return data;
    if (stock.world_session!==data.world_session) throw Error('库存和商店来自不同世界，请刷新目录');
    const counts=new Map(),rows=[];
    for (const item of stock.items) {
      const id=itemId(item);
      counts.set(id,(counts.get(id)||0)+1);
    }
    let next=0;
    for (const item of stock.items) {
      const id=itemId(item),position=positions.get(id);
      if (position!==undefined) {
        while (next<=position) rows.push(data.rows[next++]);
      } else if (id && counts.get(id)===1 && validShopValues(item.shop_price,item.shop_qty) &&
                 (item.shop_price===0 || item.shop_qty===0)) {
        rows.push({id:item.name_en,name:item.name_cn,category:categoryOf(item),stock:item.qty,
          price:item.shop_price,pack:item.shop_qty});
      }
    }
    while (next<data.total) rows.push(data.rows[next++]);
    return {...data,rows,total:rows.length};
  }

  function paintShopEditor(row) {
    const panel=document.getElementById('shop-editor'),data=resources.shop.value,source=liveWorld(data);
    const price=document.getElementById('shop-entry-price'),qty=document.getElementById('shop-entry-qty');
    const save=panel.querySelector('[data-live-shop-entry-save]'),restore=panel.querySelector('[data-shop-restore]');
    const status=document.getElementById('shop-entry-status');
    const key=JSON.stringify([epoch,data?.world_session,row?.id,row?.price,row?.pack]);
    if (key!==panel.key) {
      panel.key=key;
      price.value=row?.price??'';
      qty.value=row?.pack??'';
      status.textContent=!row?'':connection.read_only_build?'当前版本只读，可编辑本地副本。':
        !source?'未确认本局信息，请刷新目录。':'';
    }
    panel.row=row;
    const info=document.getElementById('shop-entry-info');
    text('#shop-entry-note',row?noteOf({name_en:row.id}):'');
    const html=row?`<div class="item-hero">${itemPicture(row.id,row.name,row.index)}<div><h2>${escape(row.name||row.id)}</h2><small id="shop-entry-id">${escape(row.id)}</small></div></div>
      <div class="detail-key"><span>${escape(row.category||'其它')}</span><b>库存 ${integer(row.stock)}</b></div>
      <div class="detail-key"><span>当前标价</span><b>${row.price&&row.pack?integer(row.price)+' G / '+integer(row.pack)+' 个':'无标价'}</b></div>`:
      '<p class="help">'+escape(resources.shop.error || (data?'没有匹配的商品':'等待读取商店目录'))+'</p>';
    if (info.rendered!==html) {info.innerHTML=html;info.rendered=html;}
    const previous=shopView.restore;
    restore.hidden=!source || !row || previous?.id!==row.id || previous.world_session!==source.world_session ||
      previous.after.price!==row.price || previous.after.qty!==row.pack;
    price.disabled=qty.disabled=save.disabled=restore.disabled=!source || !row || shopView.pending;
    panel.querySelector('[data-shop-refresh]').disabled=shopView.pending || resources.shop.loading;
  }

  function paintShop() {
    if (!shopActive()) return;
    shopCopies.refresh();
    const body=document.querySelector('#shop-panel tbody'),filter=document.getElementById('shop-filter');
    if (!body || !filter) return;
    const category=document.getElementById('shop-category');
    const entry=resources.shop,data=entry.value,all=data?.rows||[];
    if (category.population!==data) {
      const choices=Array.from(new Set(all.map(r=>r.category).filter(Boolean)));
      category.innerHTML='<option value="">全部分类</option>'+choices.map(label=>`<option>${escape(label)}</option>`).join('');
      if (!choices.includes(shopView.category)) shopView.category='';
      const count=document.getElementById('shop-count');
      const priced=all.filter(r=>r.price && r.pack).length;
      count.dataset.priced=String(priced);
      count.title=data?['有标价 '+priced+' 项 · 无标价 '+(all.length-priced)+' 项',data.inventory_warning].filter(Boolean).join(' · '):'';
      category.population=data;
    }
    category.value=shopView.category;
    if (filter.value!==shopView.query) filter.value=shopView.query;
    category.disabled=filter.disabled=!all.length || shopView.pending;
    const stamp=JSON.stringify([shopView.query,shopView.category,shopView.page,entry.error]);
    if (body.population!==data || body.stamp!==stamp) {
      const needle=shopView.query.trim().toLowerCase();
      const rows=shopView.direct ? all.filter(r=>r.id.trim().toLowerCase()===needle) :
        all.filter(r=>(!shopView.category || shopView.category===r.category) &&
        (!needle || [r.id,r.name].some(v=>String(v||'').toLowerCase().includes(needle))));
      const size=50,pages=Math.max(1,Math.ceil(rows.length/size));
      const target=rows.findIndex(r=>shopView.id ? r.id===shopView.id : shopView.id!==null && needle && r.id.toLowerCase()===needle);
      if (target>=0) shopView.page=Math.floor(target/size);
      shopView.page=Math.min(Math.max(0,shopView.page),pages-1);
      const first=shopView.page*size;
      body.rowsOnPage=rows.slice(first,first+size);
      const html=body.rowsOnPage.map(row=>`<tr data-shop-product="${escape(row.id)}">
        <td><div class="item-cell">${itemPicture(row.id,row.name,row.index)}<button data-shop-info="${escape(row.id)}" aria-controls="shop-editor"><b>${escape(row.name||row.id)}</b><small>${escape(row.id)}</small></button></div></td>
        <td class="mono">${integer(row.stock)}</td><td class="mono">${integer(row.pack)}</td>
        <td class="mono">${row.price&&row.pack?integer(row.price)+' G':'无标价'}</td></tr>`).join('') ||
        `<tr><td colspan="4"><div class="empty-state">${escape(entry.error || (!data?'正在读取商店目录…':'没有匹配的商品'))}</div></td></tr>`;
      if (body.rendered!==html) {body.innerHTML=html;body.rendered=html;body.selection=null;}
      if (body.stamp!==stamp) body.closest('.shop-scroll').scrollTop=0;
      body.stamp=JSON.stringify([shopView.query,shopView.category,shopView.page,entry.error]);
      body.population=data;
      shopView.id=rows[target]?.id || body.rowsOnPage[0]?.id || '';
      text('#shop-count',data?`匹配 ${rows.length} / ${all.length} 项`+(data.inventory_warning?' · 已跳过异常资源':''):connection.connected?'等待读取':'未连接游戏');
      const controls=document.getElementById('shop-pages');
      const nav=pages>1?`<button class="textbtn" data-shop-page="-1" ${first?'':'disabled'}>上一页</button>
        ${shopView.page+1} / ${pages}<button class="textbtn" data-shop-page="1" ${shopView.page+1>=pages?'disabled':''}>下一页</button>`:'';
      if (controls.rendered!==nav) {controls.innerHTML=nav;controls.rendered=nav;}
    }
    const row=body.rowsOnPage.find(r=>r.id===shopView.id);
    if (body.selection!==row) {
      for (const tr of body.querySelectorAll('[data-shop-product]')) {
        const active=tr.dataset.shopProduct===row?.id;
        tr.classList.toggle('selected',active);
        tr.querySelector('button').setAttribute('aria-pressed',String(active));
      }
      body.selection=row;
    }
    paintShopEditor(row);
  }

  async function saveShopEntry() {
    const panel=document.getElementById('shop-editor'),row=panel?.row,data=resources.shop.value;
    const source=liveWorld(data),version=epoch,status=document.getElementById('shop-entry-status');
    if (shopView.pending || !source || !row || row.id!==shopView.id || !data.rows.includes(row)) return;
    const price=document.getElementById('shop-entry-price').valueAsNumber;
    const qty=document.getElementById('shop-entry-qty').valueAsNumber;
    if (!validShopValues(price,qty)) {
      status.textContent='请输入有效整数。售价范围 0–100000000，数量范围 0–1000000。';
      return;
    }
    if (price===row.price && qty===row.pack) {status.textContent='标价和数量没有变化。';return;}
    const expected={...source,price:row.price,qty:row.pack};
    const current=()=>panel.isConnected && shopActive() && shopView.id===row.id && worldCurrent(version,'shop',source);
    shopView.pending=true;
    paintShop();
    status.textContent='正在核对商品…';
    try {
      const result=await invoke('modify_shop_entry',{name_en:row.id,price,qty,expected});
      if (!worldCurrent(version,'shop',source)) return;
      if (!worldReply(result,source) || result.verified!==true || result.id!==row.id.trim().toLowerCase() ||
          result.before?.price!==expected.price || result.before?.qty!==expected.qty ||
          result.after?.price!==price || result.after?.qty!==qty)
        throw Error(result?.error || '商品读回与目标不符，请刷新核对');
      clearIpcNotice('modify_shop_entry');
      shopView.restore={id:row.id,...source,before:result.before,after:result.after};
      resources.items.time=0;
      await load('shop',true);
      if (!current()) return;
      if (panel.row?.price!==price || panel.row?.pack!==qty)
        throw Error('写入已回读，但目录数值不符，请刷新核对。');
      status.textContent='已更新并回读。';
      toast('已更新 '+escape(row.name||row.id)+' · 每包 '+qty+' · '+price+' G');
    } catch (err) {
      if (!current()) return;
      status.textContent=String(err?.message||err);
      reportIpc('modify_shop_entry',err);
    } finally {
      if (version===epoch) {
        shopView.pending=false;
        paintShop();
      }
    }
  }

  document.addEventListener('input',event=>{
    const id=event.target.id;
    if (id==='shop-filter' || id==='shop-category') {
      const key=id==='shop-filter'?'query':'category';
      if (shopView[key]===event.target.value) return;
      shopView[key]=event.target.value;
      shopView.direct=false;
      shopView.page=0;
      shopView.id='';
      paintShop();
    }
  });
  window.addEventListener('click',event=>{
    const link=event.target.closest('[data-shop-target]');
    if (link) {
      event.preventDefault();event.stopImmediatePropagation();
      Object.assign(shopView,{query:link.dataset.shopTarget,category:'',page:0,id:'',direct:true});
      navigate('items','shop');
      return;
    }
    if (!shopActive() || event.target.closest('[data-item-art]')) return;
    const button=event.target.closest('[data-shop-product],[data-shop-page],[data-live-shop-entry-save],[data-shop-refresh],[data-shop-restore]');
    if (!button || button.disabled || shopView.pending) return;
    event.preventDefault();event.stopImmediatePropagation();
    if (button.hasAttribute('data-live-shop-entry-save')) return saveShopEntry();
    if (button.hasAttribute('data-shop-refresh')) return refreshActive(true);
    if (button.hasAttribute('data-shop-restore')) {
      if (button.hidden) return;
      const {before}=shopView.restore;
      document.getElementById('shop-entry-price').value=before.price;
      document.getElementById('shop-entry-qty').value=before.qty;
      text('#shop-entry-status','已填入修改前的值，应用后生效。');
      return;
    }
    if (button.dataset.shopPage) {
      shopView.page+=Number(button.dataset.shopPage);
      shopView.id=null;
    } else shopView.id=button.dataset.shopProduct;
    paintShop();
  },true);

  function loadTechDetail(node, force) {
    if (!node?.id || !invoke || !liveTech()) return;
    if (!force && techDetail.key === node.id && (techDetail.loading || techDetail.value || techDetail.error)) return;
    const request = techDetail = { key: node.id, value: null, loading: true, error: '' };
    paintTechSide();
    invoke('get_tech_node_detail', { node_key: node.id }).then(result => {
      if (techDetail !== request || !liveTech()) return;
      const detail=result?.node;
      const same=detail?.id?.toLowerCase()===node.id.toLowerCase()&&
        (detail?.group==null||detail.group===node.group&&detail.index===node.index&&detail.runtime_state===node.state);
      techDetail = result?.ok && same
        ? { key: node.id, value: result, loading: false, error: '' }
        : { key: node.id, value: null, loading: false, error: result?.error || (result?.ok?'节点位置或状态已变化，请刷新':'科技节点详情读取失败') };
      paintTechSide();
    }).catch(error => {
      if (techDetail !== request || !liveTech()) return;
      techDetail = { key: node.id, value: null, loading: false, error: String(error?.message || error) };
      paintTechSide();
    });
  }

  /* 科技树右栏：跟随选中节点，并显示本地依赖定义与当前运行时状态。 */
  function paintTechSide() {
    if (state.page !== 'items' || state.v2View !== 'tech') return;
    const data = resources.tech.value;
    const side = document.querySelector('.tech-layout .tech-side');
    if (!side) return;
    const live=!!liveTech(), editing=live && !!techMatches.length;
    const whole=document.querySelector('[data-v2="complete-tech"]');
    whole.disabled=!live || !techBatchSource() || techBusy || nodeLibraryBusy || resources.tech.loading;
    const allSkills=document.querySelector('.page-heading [data-v2="edit-skills"]');
    if(allSkills)allSkills.disabled=!live||nodeLibraryBusy||techBusy;
    const active=editing?data.nodes[state.techNodeIndex||0]:null;
    const isLibrary=libraryIndex(active)>=0;
    paintLibraryNode(side,active);
    document.getElementById('tech-source').disabled=techBusy || (!techTrees().length && !resources.tech.value?.nodes?.length);
    side.querySelector('[data-tech-editor]').hidden=!editing||isLibrary;
    side.querySelector('.inline-note').hidden=!editing||isLibrary;
    for (const button of side.querySelectorAll('[data-tech-editor] button')) button.disabled=!editing || techBusy;
    if (!editing) {
      techStateSelection=null;
      return paintDefinition(side,live?null:currentTree());
    }
    const index = Math.min(Math.max(0, state.techNodeIndex || 0), data.nodes.length - 1);
    const node = data.nodes[index];
    if (!node) return;
    if(!isLibrary)loadTechDetail(node, false);
    const title = side.querySelector('h2');
    if (title) title.textContent = node.title || node.id;
    const info = side.querySelector('p.help');
    if (info) {
      info.textContent = isLibrary?'图书馆 · 全体矮人共享':techDetail.loading
        ? `${node.state_text} · 正在读取节点详情…`
        : techDetail.error
          ? `${node.state_text} · ${techDetail.error}`
          : `${node.state_text} · 路线 ${node.group + 1} · 第 ${node.index + 1} 个节点`;
    }
    const chosenState = techStateSelection === null ? node.state : techStateSelection;
    for (const button of side.querySelectorAll('[data-tech-state]')) {
      const active = Number(button.dataset.techState) === chosenState;
      button.classList.toggle('active', active);
      button.setAttribute('aria-pressed', String(active));
      button.disabled = !!connection.read_only_build || techBusy;
    }
    const apply = side.querySelector('[data-v2="apply-tech-node"]');
    if (apply) apply.disabled = !!connection.read_only_build || techBusy || !techDetail.value || resources.tech.loading;
    const detailSection = side.querySelector('.detail-section');
    const grid=document.querySelector('.tech-tree-grid');
    if(side.dataset.node!=='live/'+index){side.dataset.node='live/'+index;side.scrollTop=0;}
    if(isLibrary){
      setHtml(detailSection,'<p class="help">等级调整会影响全体矮人，不改变个人技能。普通科技仍按连线研究。</p>');
      techBoard.mark(grid,index);
      return;
    }
    const noteText=techDetail.loading?'正在核对关联配方…':techDetail.error||techDetail.value?.scope||'';
    setHtml(detailSection,techBoard.side(grid,index,techDetail.value)+
      '<p class="help" data-tech-detail-status>'+escape(noteText)+'</p>'+gotoBtn('查看配方','items','recipes','full','book'));
    techBoard.mark(grid,index);
    const note = side.querySelector('.inline-note');
    if (note) note.textContent = connection.read_only_build ? '当前构建只读，可查看本局进度与节点详情。' :
      techBusy ? '正在等待游戏原生科技流程返回…' : '节点状态写入前会再次校验当前节点与关联配方。';
  }

  /* 常用物资子页：设计稿是 4 行写死的，这里换成配置里真实保存的清单。 */
  const quickChecked=new Set();
  const quickActive=()=>state.page==='items' && state.v2View==='quick';
  let quickBusy=false;
  const topUpOnly=()=>!!document.getElementById('common-top-up')?.checked;
  function quickTargets(request) {
    if (!request.top_up) return request.settings;
    return Object.fromEntries(Object.entries(request.settings).map(([id,row])=>
      [id,{...row,qty:Math.max(row.before,row.qty),lock:false}]));
  }
  function quickSettings(all) {
    const data=resources.quick.value;
    const ctx=stockSource('quick');
    if (!ctx) return null;
    const topUp=topUpOnly();
    const rows=data.items.filter(row=>all || quickChecked.has(row.id));
    if (!rows.length || (!all && rows.length!==quickChecked.size) ||
        new Set(rows.map(row=>row.id.toLowerCase())).size!==rows.length ||
        new Set(rows.map(row=>Number(row.slot))).size!==rows.length) return null;
    const result=[];
    for (const row of rows) {
      const lock=resources.itemLocks.value.locked?.find(l=>l.name.toLowerCase()===row.id.toLowerCase());
      if (!row.available || !stockSlot(row.slot) || (lock && lock.qty!==row.qty && (!topUp || row.current_qty<row.qty)) ||
          ![row.current_qty,row.qty].every(n=>Number.isInteger(n) && n>=0 && n<=99999)) return null;
      result.push([row.id,{slot:row.slot,before:row.current_qty,qty:row.qty,lock:!!row.lock}]);
    }
    if(topUp && !rows.some(row=>row.current_qty<row.qty)) return null;
    return {...ctx,settings:Object.fromEntries(result),all,...(topUp?{top_up:true}:{})};
  }

  function showItemLocks() {
    const version=epoch, ctx=stockSource('quick');
    if (!quickActive() || !ctx) return;
    const locked=resources.itemLocks.value?.locked || [];
    const titles=resources.quick.value?.choices || {};
    dialog('本局物品锁定',`<div id="item-unlock"><p>包含当前库存为零或已从清单移除的物品。解除锁定不会改变当前数量。</p>`+
      locked.map(({name,qty},i)=>`<div class="detail-key"><span>${escape(titles[name]||name)} · ${escape(name)} × ${integer(qty)}</span>
        <button class="btn soft" data-unlock-index="${i}">解除锁定</button></div>`).join('')+'</div>');
    const panel=document.getElementById('item-unlock');
    panel.onclick=async event=>{
      const button=event.target.closest('[data-unlock-index]');
      if (!button || !stockCurrent(version,'quick',ctx) || stockBusy() || !quickActive()) return;
      const {name,qty}=locked[Number(button.dataset.unlockIndex)];
      itemLockBusy=true;
      panel.inert=true;
      try {
        const result=await invoke('toggle_item_lock',{...ctx,name_en:name,qty,enabled:false});
        if (!stockCurrent(version,'quick',ctx)) return;
        if (!stockReply(result,ctx) || result.enabled!==false || result.name_en!==name || result.qty!==qty)
          throw new Error(result?.error||'解除锁定结果不符');
        await load('itemLocks',true);
        if (!panel.isConnected || !stockCurrent(version,'quick',ctx)) return;
        if (resources.itemLocks.value?.locked?.length) showItemLocks();
        else panel.closest('.dialog-overlay').remove();
        toast('已解除锁定 · '+name);
      } catch(e) { if (stockCurrent(version,'quick',ctx)) toast(String(e?.message||e)); }
      finally {itemLockBusy=false;panel.inert=false;paintQuick();}
    };
  }

  function quickCopyScope() {
    const data=resources.quick.value;
    if(!quickActive() || !data?.ok || !Array.isArray(data.items) || !data.items.length || data.items.length>200) return null;
    const all=!quickChecked.size;
    const entries=data.items.filter(row=>all || quickChecked.has(row.id))
      .map(r=>({id:r.id,qty:r.qty,lock:r.lock}));
    if(!entries.length || !all&&entries.length!==quickChecked.size ||
       !entries.every(r=>typeof r.id==='string'&&r.id.trim()&&Number.isInteger(r.qty)&&r.qty>=0&&r.qty<=99999&&typeof r.lock==='boolean') ||
       new Set(entries.map(r=>r.id.toLowerCase())).size!==entries.length) return null;
    return {all,entries};
  }
  function paintQuick() {
    if (!quickActive()) return;
    const body=document.getElementById('common-rows');
    if (!body) return;
    const entry=resources.quick, data=entry.value, rows=data?.items || [];
    const known=new Set(rows.map(row=>row.id));
    for (const id of quickChecked) if (!known.has(id)) quickChecked.delete(id);
    const blocked=quickBusy || itemBatchBusy || itemLockBusy;
    const mode=document.getElementById('common-mode'),topUp=document.getElementById('common-top-up');
    mode.hidden=!connection.connected || !!connection.read_only_build;
    if (mode.hidden) topUp.checked=false;
    topUp.disabled=blocked;
    topUp.onchange=paintQuick;
    const refill=topUp.checked;
    const locksButton=document.getElementById('common-locked');
    const count=resources.itemLocks.value?.locked?.length || 0;
    locksButton.hidden=!connection.connected || !!connection.read_only_build || !count;
    locksButton.disabled=blocked || !stockSource('quick');
    locksButton.textContent='本局锁定 '+count+' 项';
    locksButton.onclick=showItemLocks;
    const all=document.getElementById('common-all');
    all.disabled=!rows.length || blocked;
    all.checked=!!rows.length && quickChecked.size===rows.length;
    all.indeterminate=!!quickChecked.size && !all.checked;
    text('#common-total',`已选 ${quickChecked.size} / ${rows.length} 项`);
    const add=document.querySelector('[data-v2="add-common"]');
    add.disabled=blocked || !data || rows.length>=(data.limit || 200);
    const copy=document.querySelector('[data-inv-open="quick"]');
    const scope=quickCopyScope();
    copy.disabled=blocked || !scope || !window.CTWInventoryCopy;
    copy.textContent=quickChecked.size?'所选转副本（'+quickChecked.size+'）':'整份清单转副本';
    copy.title=scope?'在独立存档中套用清单目标数量，不启用锁定':'请先检查常用物品和有效的目标数量';
    const selected=quickSettings(false), whole=quickSettings(true);
    document.querySelector('[data-v2="apply-common"]').disabled=blocked || !selected;
    document.querySelector('[data-quick-apply-all]').disabled=blocked || !whole;
    text('[data-quick-apply-all]',refill?'补足整份清单':'应用整份清单');
    const gap=row=>!row.available || !Number.isInteger(row.current_qty) || !stockQty(row.qty)?'未确认':
      row.current_qty===row.qty?'达标':(row.current_qty<row.qty?'缺 ':'多 ')+integer(Math.abs(row.qty-row.current_qty));
    text('#common-help',connection.read_only_build?'本局只读，可查看库存、编辑本地清单。':
      !data?.pid?'可编辑本地清单，读取本局库存后可应用。':
      refill?'只补到目标数量，保留超额物资和现有锁定。未确认或锁定冲突的条目请先取消勾选。':
      quickChecked.size && !selected ? '请检查所选物品的库存、数量及锁定冲突。':'应用时设为目标数量，并启用勾选的锁定规则。');
    const html=rows.map(row=>`<tr>
      <td><input type="checkbox" data-common-item="${escape(row.id)}" aria-label="选择${escape(row.title)}" ${quickChecked.has(row.id)?'checked':''}></td>
      <td><div class="item-cell">${itemPicture(row.id,row.title,row.index)}<div><b>${escape(row.title)}</b><small>${escape(row.id)}</small></div></div></td>
      <td class="mono">${row.current_qty==null?'—':integer(row.current_qty)}</td>
      <td>${row.qty==null?'—':integer(row.qty)}<small class="qty-gap ${row.available&&row.current_qty<row.qty?'short':''}">${gap(row)}</small></td>
      <td>${row.lock?(refill?'本次跳过':'启用'):'—'}</td>
      <td><button class="textbtn" data-item-links="${escape(row.id)}">配方</button>
      <button class="textbtn" data-common-edit="${escape(row.id)}">编辑</button>
      <button class="textbtn danger" data-common-remove="${escape(row.id)}">移除</button></td></tr>`).join('') ||
      `<tr><td colspan="6"><div class="empty-state">${escape(entry.error || (!data?'正在读取常用物资…':'还没有常用物资，可点击上方添加。'))}</div></td></tr>`;
    if (body.rendered!==html) {body.innerHTML=html;body.rendered=html;}
    body.inert=blocked;
  }

  async function changeQuick(button,command,args) {
    if (quickBusy || !button.isConnected) return;
    quickBusy=true; button.disabled=true; paintQuick();
    try {
      const result=await invoke(command,args);
      if (!result?.ok) throw new Error(result?.error || '保存失败');
      button.closest('.dialog-overlay')?.remove();
      await load('quick',true);
      toast(command==='remove_item_quick_setting'?'已移出常用清单':'已保存到本地清单');
    } catch(e) { toast(String(e?.message||e)); }
    finally {quickBusy=false;button.disabled=false;paintQuick();}
  }

  function editQuick(row, adding=false) {
    const data=resources.quick.value;
    const known=new Set((data?.items||[]).map(r=>r.id.toLowerCase()));
    const choices=Object.entries(data?.choices||{}).filter(([id])=>!known.has(id.toLowerCase()));
    dialog(adding?'添加常用物品':'编辑常用物品',`<section id="common-editor">
      ${adding?`<label class="field"><span>查找物品</span><input id="common-search" placeholder="中文名或物品 ID"></label>
        <select id="common-choice" aria-label="物品"></select>`:`<b>${escape(row.title)} · ${escape(row.id)}</b>`}
      <label class="field"><span>目标数量</span><input type="number" min="0" max="99999" step="1" id="quick-target" value="${row?.qty??100}"></label>
      <label><input id="common-lock" type="checkbox" ${row?.lock?'checked':''}> 应用时锁定到目标数量</label>
      <p>保存只更新本地清单。取消勾选或移出清单不会解除本局已有锁定。</p>
      <button class="btn primary" data-common-save>保存到清单</button></section>`);
    const host=document.getElementById('common-editor'), save=host.querySelector('[data-common-save]');
    const select=host.querySelector('#common-choice'), search=host.querySelector('#common-search');
    if (adding) {
      search.oninput=()=>{
        const q=search.value.toLowerCase().trim();
        const filtered=choices.filter(([id,title])=>(id+' '+title).toLowerCase().includes(q));
        select.innerHTML=filtered.map(([id,title])=>`<option value="${escape(id)}">${escape(title)} · ${escape(id)}</option>`).join('') ||
          '<option value="">没有可添加的匹配项</option>';
        save.disabled=!select.value;
      };
      search.oninput();
    }
    save.onclick=()=>{
      const qty=quantityInput(host.querySelector('#quick-target'));
      const id=adding?select.value:row.id;
      if (qty===null || !id) return toast('请选择物品并填写 0 到 99999 的整数');
      const title=adding?data.choices[id]:(row.saved_title??row.title);
      changeQuick(save,'save_item_quick_setting',{name_en:id,qty,lock:host.querySelector('#common-lock').checked,title});
    };
  }

  function reviewQuick(all) {
    const request=quickSettings(all), version=epoch;
    if (!request || quickBusy) return;
    const expected=quickTargets(request), selected=Object.entries(expected);
    const changes=selected.filter(([,v])=>v.before!==v.qty).length;
    const message=request.top_up?'只补不足。保留 '+(selected.length-changes)+' 项，不会新增或解除锁定。':
      '库存将设为以下目标数量。目标小于现有数量时，库存会减少。';
    dialog(all?'确认应用整份常用清单':'确认应用所选物资',
      '<p>'+message+'</p><div id="common-review">'+
      selected.map(([id,row])=>`<div class="detail-key"><span>${escape(id)}</span><b>${row.before===row.qty?'保留 '+row.qty:row.before+' → '+row.qty}${row.lock?' · 锁定':''}</b></div>`).join('')+
      `</div><button class="btn primary" data-confirm-common>${request.top_up?'确认补足 '+changes:'确认应用 '+selected.length} 项</button>`);
    const button=document.querySelector('[data-confirm-common]');
    button.onclick=async ()=>{
      if (stockBusy() || !button.isConnected) return;
      button.closest('.dialog-overlay').remove();
      if (version!==epoch || !quickActive() || JSON.stringify(quickSettings(all))!==JSON.stringify(request))
        return toast('会话、库存或目标已变化，请重新确认');
      quickBusy=true; paintQuick();
      try {
        const result=await invoke('apply_item_quick_settings',request);
        if (!stockCurrent(version,'quick',request)) return;
        if (!stockVerified(result,request,expected) || result.top_up!==!!request.top_up)
          throw new Error(result?.error || '返回数量与确认不一致，请核对库存');
        quickChecked.clear();
        toast(request.top_up?'已补足 '+result.changed_values+' 项，保留 '+(result.applied-result.changed_values)+' 项':
          '已核对 '+result.applied+' 项，变更 '+result.changed_values+' 项，锁定 '+result.locked+' 项');
      } catch(e) {if (stockCurrent(version,'quick',request)) toast(String(e?.message||e));}
      finally {
        try {if (stockCurrent(version,'quick',request)) await refreshStock();}
        finally {quickBusy=false; paintQuick();paintLists();}
      }
    };
  }

  window.addEventListener('change',event=>{
    const box=event.target.closest('#common-all,[data-common-item]');
    if (!box || !quickActive()) return;
    event.stopImmediatePropagation();
    const ids=box.id==='common-all'?resources.quick.value.items.map(r=>r.id):[box.dataset.commonItem];
    for (const id of ids) box.checked?quickChecked.add(id):quickChecked.delete(id);
    paintQuick();
  },true);

  window.addEventListener('click',event=>{
    const button=event.target.closest('[data-common-edit],[data-common-remove],[data-v2="add-common"],[data-v2="apply-common"],[data-quick-apply-all]');
    if (!button || !quickActive()) return;
    event.preventDefault(); event.stopImmediatePropagation();
    if (quickBusy) return;
    const d=button.dataset;
    if (d.v2==='add-common') return editQuick(null,true);
    if (d.v2==='apply-common' || 'quickApplyAll' in d) return reviewQuick('quickApplyAll' in d);
    const row=resources.quick.value?.items.find(r=>r.id===(d.commonEdit||d.commonRemove));
    if (!row) return;
    if (d.commonEdit) return editQuick(row);
    dialog('移出常用清单',`<p>${escape(row.title)} · ${escape(row.id)}，只移除本地清单条目。</p>
      <button class="btn primary" data-remove-common>确认移除</button>`);
    const confirm=document.querySelector('[data-remove-common]');
    confirm.onclick=()=>changeQuick(confirm,'remove_item_quick_setting',{name_en:row.id});
  },true);

  // 本局数据和本地文件分别读取，按当前配方显示可用来源。
  const recipeDrafts = new Map();
  const recipeGridCache = { name:'', key:'', data:null, request:0 };
  // 按需加载关联配方，防止库存列表刷新时重复解析 XML。
  window.addEventListener('click',async event=>{
    const button=event.target.closest('[data-item-links]');
    if (!button || (!isItemPage() && !quickActive())) return;
    event.preventDefault(); event.stopImmediatePropagation();
    const id=button.dataset.itemLinks, version=epoch;
    dialog('配方来源与用途','<div id="item-links">正在读取本地配方…</div>');
    const host=document.getElementById('item-links');
    const stale=()=>version!==epoch || !host.isConnected;
    try {
      const detail=await invoke('get_item_detail',{item_id:id});
      if (stale()) return;
      if (!detail?.ok || detail.id!==id.toLowerCase()) throw new Error(detail?.error||'物品不匹配');
      const groups=[['制作来源',detail.produced_by],['用作材料',detail.used_in]];
      const rows=[];
      host.innerHTML=`<div class="detail-key"><b>${escape(detail.name)} · ${escape(id)}</b><span>本局库存 ${detail.available?integer(detail.qty):'—'}</span></div>
        <p class="help" role="status">点击配方查看对应文件中的九宫格。</p>`+
        groups.map(([label,list])=>`<details ${list.length?'open':''}><summary>${label} · ${list.length}</summary>`+
          list.map(row=>{
            const i=rows.push(row)-1;
            const materials=(row.ingredients||[]).map(part=>part.name||part.id).join('、');
            return `<button class="recipe-option" data-linked-recipe="${i}"><span>${escape(row.name||row.recipe_id)} × ${integer(row.output_count)}
              <small>${escape(row.recipe_id)} · ${escape(recipeSource(row))}</small>
              <small>${escape(materials || '未列材料')}</small></span></button>`;
          }).join('')+'</details>').join('');
      let opening=false;
      host.onclick=async e=>{
        const picked=e.target.closest('[data-linked-recipe]');
        if (!picked || opening || recipeSavePending) return;
        opening=true;
        const row=rows[Number(picked.dataset.linkedRecipe)];
        const message=host.querySelector('[role="status"]');
        message.textContent='正在核对配方来源…';
        await load('recipes',true);
        if (stale()) return;
        opening=false;
        const data=resources.recipes.value;
        const ix=data?.recipes?.findIndex(r=>r.key===row.key && r.id===row.recipe_id &&
          r.file_revision && r.file_revision===row.file_revision)??-1;
        if (ix<0) {
          message.textContent=resources.recipes.error || '配方已变化，请重新打开物品详情';
          message.scrollIntoView({block:'nearest'});
          return;
        }
        resetRecipeGrid();
        Object.assign(recipePanel,{key:row.key,query:'',file:'',material:'',recipePage:Math.floor(ix/recipeLimit),materialPage:0});
        host.closest('.dialog-overlay').remove();
        navigate('items','recipes');
        requestAnimationFrame(()=>document.querySelector('#recipe-rows .active')?.scrollIntoView({block:'nearest'}));
      };
    } catch(e) { if (!stale()) host.textContent=String(e?.message||e); }
  },true);

  const recipeLimit=40;
  const recipePanel = {query:'', material:'', file:'', recipePage:0, materialPage:0, key:'', data:null};
  let recipeSavePending = false;
  const recipeKey = row => row?.key || row?.id || '';
  const recipeActive = () => state.page === 'items' && state.v2View === 'recipes';
  const recipeSource = row => (row.file || '') + (row.duplicates > 1 ? ' · 第 '+(row.index+1)+' 条' : '');
  const validGrid = grid => Array.isArray(grid) && grid.length === 9 && grid.every(x=>typeof x === 'string');
  const sameRecipeGrid=(a,b)=>validGrid(a) && validGrid(b) &&
    a.every((v,i)=>v.toLowerCase()===b[i].toLowerCase());
  const writableRecipe=source=>source?.runtime && !source.read_only && !!liveWorld(source) && !!source.revision;
  function recipeGrowth(source,grid) {
    if (!source?.runtime) return {};
    const capacity=source.capacity;
    if (!Number.isInteger(capacity) || capacity<0 || capacity>9)
      return {error:'本局材料格数未核对，请刷新配方。'};
    const used=grid.filter(id=>id.trim()).length;
    if (used<=capacity) return {};
    if (source.can_grow===true) return {needed:true};
    const detail=typeof source.growth_error==='string'?source.growth_error.trim():'';
    return {error:'本局可用 '+capacity+' 格，当前需要 '+used+' 格。'+detail};
  }
  const validOutput=n=>Number.isSafeInteger(n)&&n>=1&&n<=1000000;
  const recipeAmount=()=>recipeGridCache.amount;
  function showRecipeOutput(row,cache){
    const input=document.getElementById('recipe-output-count');
    const ok=!!cache?.ok;
    const n=ok?recipeAmount():row?.output_count;
    const id=row?.output||row?.id||'';
    text('#recipe-output',row ? (row.name||id)+' × '+(validOutput(n)?n:'—') : '—');
    document.getElementById('recipe-output').title=id;
    const art=document.getElementById('recipe-product-art');
    if(art.dataset.product!==id){
      art.dataset.product=id;
      art.innerHTML=id?itemPicture(id,row?.name):'';
    }
    input.disabled=!ok||recipeSavePending||resources.recipes.loading;
    const value=n==null?'':String(n);
    if(input!==document.activeElement&&input.value!==value)input.value=value;
    input.setAttribute('aria-invalid',String(ok&&!validOutput(n)));
  }
  function alternativeAmount(source,key) {
    return key==='live'?source.liveCount??source.fileCount:key==='previous'?source.previous_output_count??source.fileCount:
      key==='draft'?source.scratchAmount:source.fileCount;
  }
  const sameDraft=(source,key,grid,n)=>validGrid(grid)&&sameRecipeGrid(recipeAlternatives(source)[key],grid)&&alternativeAmount(source,key)===n;
  const liveQuantityReady=source=>validOutput(source?.liveCount);
  const canSendAmount=(s,n)=>validOutput(n)&&(liveQuantityReady(s)||n===s.fileCount);
  const recipeCopies=window.CTWRecipeCopies({dialog,escape,invoke,xmlBundle,paint:paintRecipe,
    active:()=>recipeActive()&&!recipeSavePending&&!resources.recipes.loading,
    read:()=>({source:recipeGridCache.data,values:state.recipeGrid,amount:recipeAmount()}),
    edit:change=>{
      const rows=resources.recipes.value?.recipes;
      const i=rows?.findIndex(r=>r.file===change.file&&r.index===change.index&&r.id===change.id&&
        r.file_revision===change.file_revision)??-1;
      if(i<0)return false;
      const key=recipeKey(rows[i]);
      resetRecipeGrid();
      recipeDrafts.set(key,{revision:change.file_revision,grid:change.after.slice(),amount:change.output_count??rows[i].output_count});
      Object.assign(recipePanel,{query:'',file:'',recipePage:Math.floor(i/recipeLimit),key});
      paintRecipe();
      requestAnimationFrame(()=>document.querySelector('#recipe-rows .active')?.scrollIntoView({block:'nearest'}));
      return true;
    }});
  function resetRecipeGrid(keepDraft=true) {
    const {key,revision,data:source,amount}=recipeGridCache;
    if (keepDraft && source?.ok && validGrid(state.recipeGrid)) {
      const edited=!sameDraft(source,source.runtime?'live':'file',state.recipeGrid,amount);
      if (edited || validGrid(source.scratch)) {
        recipeDrafts.set(key,{revision,grid:edited?state.recipeGrid.slice():null,amount,cell:state.recipeCell,
          world:source.world_session,liveRevision:source.runtime?source.revision:null,
          scratch:source.scratch,scratchAmount:source.scratchAmount});
      }
    }
    Object.assign(recipeGridCache,{name:'',key:'',data:null,amount:null,request:recipeGridCache.request+1});
    state.recipeGrid = null;
    state.recipeCell = 0;
    document.getElementById('recipe-confirm')?.closest('.dialog-overlay')?.remove();
  }
  function ensureRecipeGrid(row) {
    const name = row.id, key = recipeKey(row);
    const different = resources.recipes.value?.different_installation;
    const liveAllowed = !different && connection.connected && !(row.duplicates > 1);
    if (recipeGridCache.key === key && recipeGridCache.revision === row.file_revision &&
        recipeGridCache.duplicates === row.duplicates && recipeGridCache.liveAllowed===liveAllowed) return;
    resetRecipeGrid();
    const request = recipeGridCache.request;
    Object.assign(recipeGridCache,{name,key,revision:row.file_revision,duplicates:row.duplicates,liveAllowed});
    Promise.allSettled([
      liveAllowed ? invoke('get_live_recipe_grid',{recipe_name:name}) : null,
      invoke('get_recipe_editor_recipe',{recipe_name:name,recipe_key:key})
    ]).then(([runtime,local])=>{
      if (recipeGridCache.request !== request || recipePanel.key !== key) return;
      const file=local.value, live=runtime.value;
      const localOk = file?.ok && validGrid(file.grid) && file.id === name && file.key === key &&
        file.file_revision && row.file_revision === file.file_revision;
      const wrongProduct=live?.ok&&live.output&&file?.output&&String(live.output).toLowerCase()!==String(file.output).toLowerCase();
      const liveOk = live?.ok && validGrid(live.grid) && live.revision && !wrongProduct &&
        typeof live.id === 'string' && live.id.toLowerCase() === name.toLowerCase();
      if (!localOk || file.editable === false) {
        recipeGridCache.data = {ok:false,error:file?.error || (file?.editable === false ?
          '该配方的材料无法还原为九宫格' : '配方来源或文件版本已变化，请刷新目录')};
      } else {
        // A live ID may be lowercased. Keep the source XML spelling for copies and file sync.
        const fileCount=file.output_count??row.output_count??1;
        const product=file.output||row.output||row.id;
        const liveCount=liveOk&&validOutput(live.output_count)&&typeof live.output==='string'&&
          live.output.toLowerCase()===product.toLowerCase()?live.output_count:null;
        recipeGridCache.data = {...file,...(liveOk ? live : {}),id:file.id,runtime:!!liveOk,
          fileCount,liveCount,product,
          fileGrid:file.grid.slice(),runtimeError:wrongProduct?'同名配方的产物不同，仅编辑所选 XML。':different ? '目录与当前游戏不同，仅编辑所选 XML。' : row.duplicates>1 ? '同名配方无法确认本局来源，仅编辑所选 XML。' :
          !connection.connected ? '游戏未连接，正在使用本地文件。' : live?.error || '当前无法读取本局配方'};
        const draft=recipeDrafts.get(key);
        const source=recipeGridCache.data;
        const fileStart=validGrid(file.previous_grid)&&recipeGrowth(source,file.grid).error;
        state.recipeGrid=(fileStart?source.fileGrid:source.grid).slice();
        recipeGridCache.amount=fileStart?fileCount:(liveCount??fileCount);
        if (draft?.revision===row.file_revision && (!draft.world || !liveOk || draft.world===source.world_session)) {
          source.scratch=draft.scratch;
          source.scratchAmount=draft.scratchAmount;
          if (draft.grid && liveOk && draft.liveRevision && draft.liveRevision!==source.revision) {
            // 本局已变化，先显示新读数，保留原编辑供手动切回。
            source.scratch=draft.grid;
            source.scratchAmount=draft.amount;
          } else if (draft.grid) {
            state.recipeGrid=draft.grid.slice();
            recipeGridCache.amount=draft.amount;
            state.recipeCell=draft.cell??0;
          }
        }
        recipeDrafts.delete(key);
      }
      paintRecipe();
    });
  }
  function indexRecipes(data) {
    if (recipePanel.data === data && recipePanel.stock === resources.items.value) return;
    const materials = new Map();
    // Only display lookups ignore case. The grid and its save request use the literal XML IDs.
    const labels = new Map();
    const remember = (id,name) => {
      if (id && name && name !== id) labels.set(id.toLowerCase(),name);
    };
    for (const row of data.recipes) {
      for (const part of row.ingredients || []) remember(part.id,part.name);
    }
    for (const item of data.materials || []) remember(item.id,item.name);
    if (!data.different_installation) {
      for (const row of inventory()) remember(row.name_en,row.name_cn);
    }
    const display = (id,name) => labels.get(id?.toLowerCase()) || name || id;
    // Use the same installation's resource IDs as the XML copy validator.
    // This includes materials absent from the current inventory and all recipes.
    if (Array.isArray(data.materials)) {
      for (const item of data.materials) if (item?.id) materials.set(item.id,display(item.id,item.name));
    } else {
      if (!data.different_installation) for (const row of inventory()) materials.set(row.name_en,display(row.name_en));
      for (const row of data.recipes) for (const part of row.ingredients || []) {
        if (part.id && !materials.has(part.id)) materials.set(part.id,display(part.id,part.name));
      }
    }
    const entries = data.recipes.map(row=>{
      const words=[row.name,row.id,row.output,row.file,row.craft_need,row.craft_need_name,...(row.ingredients||[]).flatMap(v=>[v.id,v.name,display(v.id)])];
      return {row,search:words.join(' ').toLowerCase()};
    });
    const files=[...new Set(data.recipes.map(row=>row.file))].sort();
    if (!files.includes(recipePanel.file)) recipePanel.file='';
    Object.assign(recipePanel,{data,stock:resources.items.value,materials,entries,files,display});
  }
  function recipePage(kind,rows,html) {
    const prop=kind+'Page', limit=recipeLimit, pages=Math.max(1,Math.ceil(rows.length/limit));
    const page=recipePanel[prop]=Math.min(pages-1,Math.max(0,recipePanel[prop]));
    const pager=document.getElementById(kind+'-pager');
    setHtml(pager,`<span>${rows.length} 项 · ${page+1}/${pages}</span>
      <button class="textbtn" data-page-kind="${kind}" data-delta="-1" ${!page?'disabled':''}>上页</button>
      <button class="textbtn" data-page-kind="${kind}" data-delta="1" ${page+1>=pages?'disabled':''}>下页</button>`);
    const list=document.getElementById(kind+'-rows');
    const stamp=[page,recipePanel[kind==='recipe'?'query':'material'],recipePanel.file].join('|');
    const next=rows.slice(page*limit,(page+1)*limit).map(html).join('') || '<p class="help">没有匹配项</p>';
    if (list.rendered !== next) {list.innerHTML=next; list.rendered=next;}
    if (list.pageStamp!==stamp) { list.scrollTop=0; list.pageStamp=stamp; }
  }
  function recipeAlternatives(source) {
    return {live:source.runtime?source.grid:null,file:source.fileGrid,
      previous:source.previous_grid,draft:source.scratch};
  }
  function paintRecipeSources(source){
    const picker=document.getElementById('recipe-grid-choice');
    const hint=document.getElementById('recipe-grid-hint');
    if(!picker)return;
    const visible=!!source?.ok && (validGrid(source.previous_grid) ||
      !sameDraft(source,source.runtime?'live':'file',state.recipeGrid,recipeAmount()) ||
      source.runtime&&!sameDraft(source,'live',source.fileGrid,source.fileCount) || validGrid(source.scratch));
    picker.hidden=!visible;
    if(hint)hint.hidden=visible;
    if(!visible)return;
    const options=recipeAlternatives(source);
    const keys=Object.keys(options);
    for(const b of picker.querySelectorAll('[data-recipe-source]')){
      const key=b.dataset.recipeSource, values=options[key];
      b.hidden=!validGrid(values)||keys.slice(0,keys.indexOf(key)).some(k=>sameDraft(source,k,values,alternativeAmount(source,key)));
      b.disabled=recipeSavePending||resources.recipes.loading;
      b.setAttribute('aria-pressed',String(sameDraft(source,key,state.recipeGrid,recipeAmount())));
    }
  }
  function paintRecipe() {
    if (!recipeActive() || !document.getElementById('recipe-rows')) return;
    const entry=resources.recipes, data=entry.value;
    const grid=document.getElementById('craft-grid');
    const runtime=document.querySelector('[data-v2="save-runtime-recipe"]');
    const sync=document.querySelector('[data-v2="sync-recipe-file"]');
    const clear=document.querySelector('[data-v2="clear-recipe-cell"]');
    const refresh=document.querySelector('[data-v2="recipe-catalog"]');
    runtime.disabled=sync.disabled=clear.disabled=true;
    runtime.title='';
    if(!data?.recipes)paintRecipeSources(null);
    const openCopy=document.querySelector('[data-rc-open]'),addCopy=document.querySelector('[data-rc-add]');
    runtime.hidden=false;
    if(openCopy)openCopy.disabled=entry.loading||recipeSavePending;
    recipeCopies.refresh();
    if(addCopy)addCopy.disabled=true;
    refresh.disabled=entry.loading || recipeSavePending;
    const ready=Array.isArray(data?.recipes);
    if (!ready) {
      if (recipeGridCache.key) resetRecipeGrid();
      text('#recipe-tech','');
      document.getElementById('recipe-tech').rendered=null;
      const message=entry.error || '正在读取配方目录…';
      for (const id of ['recipe-rows','recipe-pager','material-rows','material-pager']) {
        const el=document.getElementById(id); el.replaceChildren(); el.rendered=null;
      }
      text('.recipe-main-head h2','配方九宫格'); text('.recipe-main-head p',message);
      text('.recipe-main-head .tag',entry.error?'不可用':'读取中');
      text('#recipe-cell-label','—'); showRecipeOutput(null,null); text('#recipe-notice','');
      grid.replaceChildren();
      return;
    }
    indexRecipes(data);
    const file=document.getElementById('recipe-file-filter');
    const options='<option value="">全部来源</option>'+recipePanel.files.map(f=>`<option value="${escape(f)}">${escape(f)}</option>`).join('');
    if (file.rendered!==options) {file.innerHTML=options; file.rendered=options;}
    file.value=recipePanel.file;
    const omitted=Array.isArray(data.skipped_files)?data.skipped_files:[];
    file.title=omitted.length?'已跳过无法读取的文件\n'+omitted.slice(0,8).join('\n'):'';
    file.options[0].textContent=omitted.length?'可用来源 · 跳过 '+omitted.length+' 份':'全部来源';
    for (const [id,k] of [['recipe-filter','query'],['material-filter','material']]) {
      const input=document.getElementById(id);
      if (input!==document.activeElement) input.value=recipePanel[k];
    }
    const terms=recipePanel.query.toLowerCase().trim().split(/\s+/);
    const recipes=recipePanel.entries.filter(({row,search})=>
      (!recipePanel.file || row.file===recipePanel.file) && terms.every(t=>search.includes(t)));
    // A direct query for the output must not open a recipe that merely consumes it.
    if (terms[0]) {
      const rank=({row})=>[row.id,row.output,row.name].some(value=>value && terms.includes(value.toLowerCase())) ? 0 : 1;
      recipes.sort((a,b)=>rank(a)-rank(b));
    }
    const current=recipes.findIndex(x=>recipeKey(x.row)===recipePanel.key);
    const row=recipes[current>=0?current:0]?.row;
    recipePanel.key=recipeKey(row);
    state.recipeName=row?.id || '';
    if (row) ensureRecipeGrid(row);
    else if (recipeGridCache.key) resetRecipeGrid();
    const cache=recipeGridCache.data;
    paintRecipeSources(cache);
    recipePage('recipe',recipes,({row:r})=>
      `<div class="ingredient-art">${itemPicture(r.output||r.id,r.name)}<button class="recipe-option ${recipeKey(r)===recipePanel.key?'active':''}" data-recipe-name="${escape(r.id)}" data-recipe-key="${escape(recipeKey(r))}">
       <span>${escape(r.name||r.id)}<small>${escape(r.id)} · ${escape(recipeSource(r))}</small></span></button></div>`);
    const q=recipePanel.material.trim().toLowerCase();
    const materials=[...recipePanel.materials].filter(([id,name])=>(id+' '+name).toLowerCase().includes(q));
    recipePage('material',materials,([id,name])=>
      `<div class="ingredient-art">${itemPicture(id,name)}<button class="material-option" data-material-id="${escape(id)}" ${cache?.ok?'':'disabled'}><span>${escape(name)}<small class="mono">${escape(id)}</small></span></button></div>`);
    text('.recipe-main-head h2',row?.name || row?.id || '未选择配方');
    text('.recipe-main-head p',row ? recipeSource(row)+(row.craft_need?' · 需要 '+(row.craft_need_name || row.craft_need):'') : '未找到匹配的配方');
    text('.recipe-main-head .tag',cache?.ok ? (cache.runtime?'本局配方':'本地 XML') : cache?'读取失败':row?'读取中':'—');
    showRecipeOutput(row,cache);
    const tech=document.getElementById('recipe-tech');
    const nodes=data.tech_index?.[row?.id.toLowerCase()];
    const html=Array.isArray(nodes) && nodes.length ? nodes.map(node=>
      `<details><summary>科技关联 · ${escape(node.name || node.id)} · ${node.files.length} 份定义</summary>
      <div>${escape(node.id)} · 按配方 ID 查找，未判断本局是否解锁<br>${node.files.map(escape).join('<br>')}</div></details>`).join('') : '';
    if (tech.rendered!==html || (!row && tech.childElementCount)) {tech.innerHTML=html;tech.rendered=html;}
    if (!cache?.ok) {
      grid.replaceChildren(); text('#recipe-cell-label','—');
      text('#recipe-notice',cache?.error || (row?'正在读取配方…':''));
      return;
    }
    clear.disabled=recipeSavePending;
    const values=state.recipeGrid;
    const matchesStart=sameDraft(cache,cache.runtime?'live':'file',values,recipeAmount());
    const fileView=cache.runtime && !matchesStart && sameDraft(cache,'file',values,recipeAmount());
    if(fileView)text('.recipe-main-head .tag','本地 XML');
    else if(!matchesStart)text('.recipe-main-head .tag','编辑中');
    text('#recipe-cell-label',state.recipeCell+1);
    setHtml(grid,values.map((id,index)=>{
      const label=recipePanel.display(id,cache.cells?.find(v=>v.id===id)?.name);
      return `<button class="craft-cell ${id?'filled':''} ${state.recipeCell===index?'active':''}" data-craft-cell="${index}" title="${escape(id)}" aria-label="第 ${index+1} 格">
        ${id?'<b>'+escape(label)+'</b>':'<small>'+(index+1)+'</small>'}</button>`;
    }).join(''));
    const n=recipeAmount();
    const amountChanged=n!==cache.fileCount;
    const changed=values.filter((v,i)=>v!==cache.fileGrid[i]).length;
    recipeCopies.refresh();
    if(addCopy&&(entry.loading||recipeSavePending||!validOutput(n)))addCopy.disabled=true;
    const growth=recipeGrowth(cache,values);
    const reason=!validOutput(n)?'请输入 1 至 1,000,000 的整数。':
      !cache.runtime?cache.runtimeError:
      cache.read_only||connection.read_only_build?'当前版本无法写入本局配方。':
      !writableRecipe(cache)?'本局配方信息未核对，请刷新配方。':
      growth.error?growth.error+(fileView?' 文件已保存，重新加载后核对本局。':' 可保存到本地或加入副本。'):
      !canSendAmount(cache,n)?'本局产物未核对，当前数量只能保存到本地文件。':'';
    runtime.disabled=recipeSavePending||entry.loading||!!reason;
    sync.disabled=recipeSavePending||entry.loading||!validOutput(n)||(!changed&&!amountChanged);
    runtime.title=reason||'当前预留材料位：'+cache.capacity;
    sync.title='仅更新选中的 XML 条目，自动备份原文件。不会写入本局。';
    const differences=[changed?changed+' 格':'',amountChanged?'产量 '+cache.fileCount+' → '+n:''].filter(Boolean);
    const compared=fileView?'当前显示本地文件，和本局配方不同。':differences.length?
      '与本地文件相差 '+differences.join('、')+'。':cache.runtime?'与本地文件一致，已核对本局。':'与本地文件一致。';
    text('#recipe-notice',!cache.runtime&&validOutput(n)?(cache.runtimeError+' · '+compared):
      reason||(growth.needed?'首次应用时会自动为这条配方准备 9 格材料位。':compared));
  }
  async function recipeHistory() {
    dialog('本地配方修改记录','<div id="recipe-history">正在读取…</div>');
    const host=document.getElementById('recipe-history');
    try {
      const result=await invoke('get_recipe_edit_log');
      if (!host.isConnected) return;
      if (!result?.ok || !Array.isArray(result.log)) throw new Error(result?.error || '无法读取记录');
      host.innerHTML=result.log.slice(0,100).map(row=>{
        const when=Number(row?.at_ms)>0 ? new Date(row.at_ms).toLocaleString('zh-CN',{hour12:false}) : '时间未知';
        const paths=(key,single)=> (Array.isArray(row?.[key]) ? row[key] : [row?.[single]]).filter(Boolean).map(escape).join('<br>') || '未记录';
        return `<details><summary>${escape(row?.recipe || '未知配方')} · ${escape(when)}</summary>
          <p>原材料　${escape(row?.before ?? '未记录')}<br>新材料　${escape(row?.ingredients || '空')}
          ${validOutput(row?.before_output_count)&&validOutput(row?.output_count)?'<br>每次产出　'+row.before_output_count+' → '+row.output_count:''}</p>
          <p>文件　${paths('files','file')}</p><p>备份　${paths('backups','backup')}</p></details>`;
      }).join('') || '暂无本地同步记录';
    } catch(e) {host.textContent=String(e?.message||e);}
  }
  function confirmRecipeFile() {
    const original=recipeGridCache.data;
    if (!original?.ok || recipeSavePending || resources.recipes.loading || !validGrid(state.recipeGrid)) return;
    const amount=recipeAmount(), changeAmount=amount!==original.fileCount;
    if(!validOutput(amount))return;
    const grid=state.recipeGrid.slice();
    const describe=id=>{
      const name=recipePanel.display(id);
      return !id?'空':name===id?id:name+'（'+id+'）';
    };
    const changes=grid.map((item,i)=>item===original.fileGrid[i]?'':`<div class="detail-key"><span>第 ${i+1} 格</span><b>${escape(describe(original.fileGrid[i]))} → ${escape(describe(item))}</b></div>`).join('');
    if (!changes&&!changeAmount) return;
    const yieldLine=changeAmount?'<div class="detail-key"><span>每次产出</span><b>'+original.fileCount+' → '+amount+'</b></div>':'';
    dialog('保存完整配方到本地',`<section id="recipe-confirm">
      ${resources.recipes.value?.game_root ? '<p>'+escape(resources.recipes.value.game_root)+'</p>' : ''}
      <p>${escape(original.file)} · 第 ${Number(original.index)+1} 条 · ${escape(original.name || original.id)} · ${escape(original.id)}</p>${yieldLine}${changes}
      <p>只更新这一条并保留原文件备份。本次仅保存本地文件，不改变当前游戏。重新载入游戏后生效。</p>
      <button class="btn primary" data-sync-confirm>确认保存到本地</button></section>`);
    const button=document.querySelector('[data-sync-confirm]');
    button.onclick=async ()=>{
      if (recipeSavePending || recipeGridCache.data!==original || recipeAmount()!==amount || !grid.every((v,i)=>state.recipeGrid?.[i]===v)) {
        button.disabled=true; return toast('当前配方已变化，请重新核对');
      }
      recipeSavePending=true;
      button.disabled=true; paintRecipe();
      try {
        const result=await invoke('sync_recipe_grid_to_local',{
          recipe_name:original.id, recipe_key:original.key, grid, expected_file_revision:original.file_revision,
          ...(changeAmount?{output_count:amount}:{})
        });
        if (!result?.ok) throw new Error(result?.error || '保存本地配方失败');
        if(!result.readback_ok || result.key!==original.key || result.recipe!==original.id ||
            ((changeAmount||result.output_count!=null)&&result.output_count!==amount)||
            !result.file_revision || !validGrid(result.grid) || !result.grid.every((v,i)=>v===grid[i]))
          throw new Error('配方文件读回未确认，请刷新核对，勿重复保存');
        toast(result.warning || (result.unchanged?'文件内容未变化':'已保存并备份本地配方，重新载入后可对照本局'));
        if(recipeGridCache.data===original){
          recipeDrafts.set(original.key,{revision:result.file_revision,grid:grid.slice(),amount,
            scratch:original.scratch,scratchAmount:original.scratchAmount});
          resetRecipeGrid(false);
        }
        resources.recipes.value=null;
        await load('recipes',true);
      } catch(e) {toast(String(e?.message||e));}
      finally {button.closest('.dialog-overlay')?.remove(); recipeSavePending=false; paintRecipe();}
    };
  }
  window.addEventListener('input',event=>{
    if(event.target.id==='recipe-output-count'&&recipeActive()){
      event.stopImmediatePropagation();
      if(!recipeSavePending&&recipeGridCache.data?.ok){
        recipeGridCache.amount=event.target.value===''?null:event.target.valueAsNumber;
        paintRecipe();
      }
      return;
    }
    const kind={'recipe-filter':'query','material-filter':'material'}[event.target.id];
    if (!kind || !recipeActive()) return;
    event.stopImmediatePropagation();
    recipePanel[kind]=event.target.value;
    if (kind==='query') recipePanel.key='';
    recipePanel[kind==='query'?'recipePage':'materialPage']=0;
    paintRecipe();
  },true);
  window.addEventListener('change',event=>{
    if (event.target.id!=='recipe-file-filter') return;
    event.stopImmediatePropagation();
    recipePanel.file=event.target.value; recipePanel.recipePage=0;
    paintRecipe();
  },true);
  window.addEventListener('click',event=>{
    if (!recipeActive()) return;
    const target=event.target.closest('[data-page-kind],[data-v2="recipe-log"],[data-v2="recipe-catalog"]');
    if (!target) return;
    event.preventDefault(); event.stopImmediatePropagation();
    if (target.dataset.v2==='recipe-log') return recipeHistory();
    if (target.dataset.v2==='recipe-catalog') {
      if (recipeSavePending) return;
      resetRecipeGrid();
      resources.recipes.value=null;
      load('recipes',true); paintRecipe();
      return;
    }
    const kind=target.dataset.pageKind;
    recipePanel[kind+'Page']+=Number(target.dataset.delta);
    paintRecipe();
    if (kind==='recipe') {
      const first=document.querySelector('#recipe-rows [data-recipe-key]');
      if (first && !document.querySelector('#recipe-rows .active')) {
        recipePanel.key=first.dataset.recipeKey;
        paintRecipe();
      }
    }
  },true);

  // 在能精确还原为相同单精度值的前提下，去掉浮点表示的冗余尾数。
  function spellReading(field) {
    const value = field.value;
    if (field.type === 'float' && Number.isFinite(value) && Math.fround(value) === value) {
      for (let precision = 1; precision <= 9; precision++) {
        const rounded = Number(value.toPrecision(precision));
        if (Math.fround(rounded) === value) return String(rounded);
      }
    }
    return String(value ?? '—');
  }
  const magicCopies=window.CTWMagicCopies({dialog,escape,invoke,xmlBundle,
    active:()=>state.page==='magic'&&!state.v2View});
  let magicCollectBusy = false;
  // 法术目录和本局参数分别标记，未读到的字段只显示带标识的默认值。
  let applyingSpell=null;
  function paintMagic() {
    if (state.page !== 'magic' || state.v2View) return;
    const grid = document.getElementById('spell-grid');
    if (!grid) return;
    const data = resources.magic.value;
    document.querySelectorAll('.magic-layout .magic-quick,.magic-layout .footnote,#main [data-action="save-profile"]').forEach(n => n.remove());
    magicCopies.refresh();
    if (connection.read_only_build) text('#main .page-heading p','选择法术查看本局参数。未读到的字段会标注默认值。');
    const toolbar = document.querySelector('.spell-toolbar');
    if (toolbar && !toolbar.querySelector('[data-live-magic-collect]')) {
      toolbar.insertAdjacentHTML('beforeend',
        '<div class="inline-buttons" data-live-magic-collect="1" style="margin-left:auto">' +
        '<button class="btn small soft" id="saved-collect-open">收集副本…</button>' +
        '<button class="btn small soft" data-live-magic-collect-open="1">按坐标收集</button>' +
        '<button class="btn small" data-live-magic-collect-full="1">全图收集</button>' +
        '</div>');
    }
    for (const button of document.querySelectorAll('[data-live-magic-collect-open],[data-live-magic-collect-full]')) {
      button.disabled = magicCollectBusy || !!connection.read_only_build || !data?.items?.length;
    }
    // 「12 个可用法术」是设计稿写死的计数，按真实数据改写。
    for (const node of document.querySelectorAll('#main .tag, #main .help, #main small')) {
      const text = node.textContent.trim();
      if (!/^\d+ 个可用法术$/.test(text)) continue;
      const next = data && Array.isArray(data.items)
        ? `${data.items.length} 个可用法术` : '法术目录未读取';
      if (node.textContent !== next) node.textContent = next;
    }
    if (!data?.items?.length) {
      const message = resources.magic.error || (data ? '当前法术目录为空' : '正在读取法术目录…');
      if (grid.getAttribute('data-stamp') !== message) {
        grid.setAttribute('data-stamp', message);
        grid.innerHTML = '<div class="empty-state">' + escape(message) + '</div>';
      }
      text('.spell-toolbar .help', '法术目录未读取');
      // 右侧参数面板原来是设计稿写死的「火球术 / 原值 -1.8 / 2 / 5 / 5」。
      // 没读到法术时保留它，用户会以为真选中了某个法术并照着改数值。
      const inspector = document.getElementById('magic-inspector');
      if (inspector && inspector.getAttribute('data-magic-empty') !== '1') {
        inspector.removeAttribute('data-stamp');
        inspector.setAttribute('data-magic-empty', '1');
        inspector.innerHTML =
          '<div class="empty-state">还没有读到法术目录，这里不显示任何法术参数。</div>';
      }
      return;
    }
    // 数据到了，允许右侧面板重新绘制。
    document.getElementById('magic-inspector')?.removeAttribute('data-magic-empty');
    const category = state.spellCategory || '全部';
    const cards = data.items.map((spell,index) => ({spell,index,art:spellIdOrder.indexOf(spell.id)}))
      .filter(({art}) => category === '全部' || spells[art]?.[2] === category);
    const stamp = JSON.stringify([category, cards.map(({spell:s,index}) => [index,s.id,s.title,s.located,s.fields?.slice(0,2)])]);
    if (grid.getAttribute('data-stamp') !== stamp) {
      grid.setAttribute('data-stamp', stamp);
      grid.innerHTML = cards.map(({spell,index,art}) => {
        const fields = spell.fields || [];
        const first = fields[0];
        const second = fields[1];
        // 已定位就显示运行时读数，否则显示默认值并标「默认」
        const line = (field) => {
          if (!field) return '<p>— <span></span></p>';
          const shown = field.located && field.value !== null
            ? spellReading(field)
            : String(field.default) + '（默认）';
          return `<p>${escape(field.label)} <span>${escape(shown)}</span></p>`;
        };
        const badge = spell.located ? '已定位' : '未定位';
        return `<button class="spell-card" data-spell-index="${index}" aria-pressed="false">` +
          `<div class="spell-card-top">${art < 0 ? icon('spark') : spellIcon(art)}<div>` +
          `<b>${escape(spell.title)}</b><span class="spell-kind">${badge}</span></div></div>` +
          line(first) + line(second) + '</button>';
      }).join('');
    }
    const help = document.querySelector('.spell-toolbar .help');
    if (help) {
      const locatedCount = data.located_count ?? 0;
      help.textContent = locatedCount > 0
        ? `${data.count} 个法术 · 已定位 ${locatedCount} 个`
        : `${data.count} 个法术 · 参数地址未定位`;
    }
    const inspector = document.getElementById('magic-inspector');
    if (!cards.length) {
      grid.innerHTML = '<div class="empty-state">此分类没有法术</div>';
      if (inspector) {
        inspector.removeAttribute('data-stamp');
        inspector.replaceChildren();
      }
      return;
    }
    if (inspector) {
      const index = cards.find(card => card.index === state.spellIndex)?.index ?? cards[0].index;
      state.spellIndex = index;
      const spell = data.items[index];
      if (spell) {
        const rows = (spell.fields || []).map((field) => {
          if (!field.located) {
            return `<div class="detail-key"><span>${escape(field.label)}</span>` +
              `<b>${escape(String(field.default))} <small>默认</small></b></div>`;
          }
          if (connection.read_only_build) {
            return `<div class="detail-key" data-magic-reading="${escape(field.name)}"><span>${escape(field.label)}</span>` +
              `<b>${escape(spellReading(field))}</b></div>`;
          }
          const current = field.value === null ? '' : field.value;
          const step = field.type === 'float' ? '0.1' : '1';
          return `<label class="field"><span>${escape(field.label)}</span>` +
            `<input type="number" step="${step}" value="${escape(String(current))}" ` +
            `data-magic-field="${escape(field.name)}" data-magic-id="${escape(spell.id)}" ` +
            `aria-label="${escape(field.label)}"></label>`;
        }).join('');
        const note = !spell.located ? '未读到本局参数，显示定义表中的默认值'
          : connection.read_only_build ? '当前游戏版本只支持查看本局参数。'
          : '已读取本局法术参数，应用后会重新读取并核对。';
        const html = `<div class="inspector-header"><span class="inspector-label">法术参数</span></div>` +
          `<h2>${escape(spell.title)}</h2>` +
          `<p class="help">${escape(spell.id)}</p><div class="rule"></div>${rows}` +
          (spell.located && !connection.read_only_build
            ? `<button class="btn primary full" style="margin-top:12px" data-magic-apply="1">应用修改</button>`
            : '') +
          `<div class="inline-note" style="margin-top:12px">${escape(note)}</div>`;
        const stamp = JSON.stringify([data.pid,data.world_session,index,spell.id,spell.record,
          spell.located,connection.read_only_build,spell.fields]);
        if (inspector.getAttribute('data-stamp') !== stamp) {
          inspector.setAttribute('data-stamp', stamp);
          inspector.innerHTML = html;
        }
        const apply=inspector.querySelector('[data-magic-apply]');
        if(apply){
          apply.disabled=!liveWorld(data) || !!applyingSpell;
          for (const field of inspector.querySelectorAll('[data-magic-field]'))field.disabled=apply.disabled;
        }
        for (const card of grid.querySelectorAll('.spell-card')) {
          const active = card.dataset.spellIndex === String(index);
          card.classList.toggle('active', active);
          card.setAttribute('aria-pressed', String(active));
        }
      }
    }
  }

  let portalDurationState=null;
  function durationOwner(){
    const data=resources.portals.value, world=liveWorld(data);
    if(!world || !data?.ok)return null;
    return {...world,key:[epoch,world.pid,world.world_session].join('/')};
  }
  function validDuration(result,owner){
    return owner && worldReply(result,owner) && !result.read_only &&
      (result.build==null || connection.build==null || result.build===connection.build) &&
      typeof result.enabled==='boolean' && number(result.value) &&
      result.value>=Math.fround(.01) && result.value<=1000 &&
      (result.verified===true || (!result.enabled && result.available===true));
  }
  function paintPortalDuration() {
    const input=document.getElementById('portal-multiplier');
    if (!input) return;
    const inspector=input.closest('.inspector');
    const independent=!connection.connected||!!connection.read_only_build;
    const live=inspector.querySelector('[data-v2="apply-portal-multiplier"],[data-action="apply-portal-multiplier"]');
    const transfer=document.getElementById('portal-copy-duration');
    live.hidden=independent;
    transfer.hidden=!independent;
    text('#portal-duration-mode',independent?'文件副本':'倍率');
    if (!inspector.querySelector('[data-live-portal-duration]'))
      input.insertAdjacentHTML('afterend','<p class="help" data-live-portal-duration style="margin-top:8px"></p>');
    const note=inspector.querySelector('[data-live-portal-duration]');
    const block=off=>{
      input.disabled=off;
      live.disabled=independent||off;
      for (const b of inspector.querySelectorAll('[data-portal-multiplier]')) b.disabled=off;
    };
    if(independent){
      if(!input.hasAttribute('data-offline')){
        input.dataset.offline='1';
        delete input.dataset.owner;
        delete input.dataset.draft;
        input.value=input.defaultValue;
        note.textContent='读取普通门原文件，按倍率计算整秒。带入后需核对并导出。';
      }
      block(false);
      return;
    }
    delete input.dataset.offline;
    const owner=durationOwner();
    if(!owner || portalDurationState?.key!==owner.key)portalDurationState=null;
    if(input.dataset.owner!==(owner?.key||'')){
      input.dataset.owner=owner?.key||'';
      delete input.dataset.draft;
      input.value='';
    }
    if(!owner){
      block(true);
      note.textContent=resources.portals.error||'正在读取本局魔法门…';
      return;
    }
    if(!portalDurationState){
      const job=portalDurationState={key:owner.key,loading:true};
      invoke('get_magic_portal_duration_multiplier').then(result=>{
        if(portalDurationState!==job || durationOwner()?.key!==owner.key)return;
        job.data=validDuration(result,owner)?result:null;
        if(!job.data)job.error=result?.error||'倍率与本局不符，请刷新魔法门';
      }).catch(e=>{job.error=String(e?.message||e);}).finally(()=>{
        if(portalDurationState!==job)return;
        job.loading=false;
        paintPortalDuration();
      });
    }
    const {loading,writing,data,error}=portalDurationState;
    const ready=validDuration(data,owner);
    block(!ready||!!writing||!!loading);
    if(ready&&!input.dataset.draft)input.value=String(data.enabled?Number(data.value.toPrecision(7)):1);
    note.textContent=writing?'正在核对倍率…':loading?'正在读取倍率状态…':error||
      (ready?(data.enabled?'当前倍率 ×'+Number(data.value.toPrecision(7))+' · 应用 ×1 恢复默认':'当前未启用，默认倍率 ×1'):'请刷新魔法门');
  }

  document.addEventListener('input',event=>{
    if (event.target.matches('[data-portal-seconds]')) event.target.dataset.draft='1';
    if(event.target.matches('#portal-multiplier:not([data-offline])'))event.target.dataset.draft='1';
    if(event.target.matches('#portal-multiplier[data-offline]')){
      text('[data-live-portal-duration]','按原文件计算整秒，已有门和特殊门不变。');
    }
  });
  function paintPortals() {
    if (state.page !== 'magic' || state.v2View !== 'portals') return;
    const rows = document.getElementById('portal-rows');
    const count = document.getElementById('portal-count');
    const status = document.getElementById('portal-list-status');
    if (!rows) return;
    const entry = resources.portals;
    const data = entry.value;
    const closeAll=document.querySelector('[data-live-portal-close-all]');
    if(closeAll) closeAll.disabled=!!connection.read_only_build || portalBusy.size>0 || !data?.ok || !data.portals?.length;
    if (count) {
      count.textContent = entry.loading ? '正在读取…'
        : data?.ok ? `${(data.portals || []).length} 个活动对象`
        : '读取失败';
    }
    if (!data?.ok || !data.portals?.length) delete rows.portalIdentity;
    if (!data?.ok || !Array.isArray(data.portals)) {
      const message = entry.loading ? '正在读取活动传送门…'
        : entry.error || data?.error || '尚未连接游戏';
      setHtml(rows, `<tr><td colspan="4"><div class="empty-state">${escape(message)}</div></td></tr>`);
      if (status) status.textContent = entry.loading ? '正在扫描游戏中的活动对象' : '读取失败；可刷新重试';
      return;
    }
    const portals = data.portals;
    if (!portals.length) {
      setHtml(rows, '<tr><td colspan="4"><div class="empty-state">当前地图没有活动的魔法传送门</div></td></tr>');
      if (status) status.textContent = '未发现可操作对象';
      return;
    }
    if (status) status.textContent = connection.read_only_build ? '只读 · 显示当前剩余时间' : '对象会在每次写入前重新校验';
    // Object slots move as other game objects are removed. Keep drafts on
    // the same portal, and discard them for a newly allocated instance.
    const identity=JSON.stringify([epoch,data.world_session,portals.map(p=>[p.object,p.timer_address,p.serial??p.slots,p.col,p.row])]);
    if (rows.portalIdentity===identity) {
      portals.forEach((portal,i)=>{
        const row=rows.children[i];
      const busy=!!connection.read_only_build || portalBusy.size > 0 || portalBusy.has(String(portal.object));
        const box=row.querySelector('[data-portal-seconds]');
        if (!box.dataset.draft && document.activeElement!==box) box.value=String(Math.floor(portal.timer));
        const lock=row.querySelector('[data-live-portal-lock]');
        lock.classList.toggle('on',portal.locked===true);
        lock.setAttribute('aria-checked',String(portal.locked===true));
        for (const el of row.querySelectorAll('input,button')) el.disabled=busy;
      });
      return;
    }
    rows.portalIdentity=identity;
    const html = portals.map((portal, index) => {
      const place=Number.isInteger(portal.col)&&Number.isInteger(portal.row)
        ? `地图格 (${portal.col}, ${portal.row})` : '位置未确认';
      const seconds = Number(portal.timer);
      const locked = portal.locked === true;
      const busy = !!connection.read_only_build || portalBusy.size > 0 || portalBusy.has(String(portal.object));
      return `<tr data-portal-row="${escape(String(portal.object))}">` +
        `<td><div class="item-cell">${icon('portal')}<span><b>魔法门 ${index + 1}</b>` +
        `<small class="mono">${escape(place)}</small></span></div></td>` +
        `<td><div class="input-line"><input type="number" min="1" step="1" ${busy ? 'disabled' : ''} value="${Number.isFinite(seconds) ? escape(String(Math.floor(seconds))) : ''}" ` +
        `data-portal-seconds="${escape(String(portal.object))}" aria-label="魔法门 ${index + 1} 剩余秒数">` +
        `<button class="btn small soft" ${busy ? 'disabled' : ''} data-live-portal-set="${escape(String(portal.object))}">设置</button></div></td>` +
        `<td><button class="switch ${locked ? 'on' : ''}" data-live-portal-lock="${escape(String(portal.object))}" ` +
        `role="switch" aria-label="锁定魔法门 ${index + 1}" aria-checked="${locked}" ${busy ? 'disabled' : ''}></button></td>` +
        `<td><div class="inline-buttons"><button class="btn small" ${busy ? 'disabled' : ''} data-live-portal-add="${escape(String(portal.object))}">+60 秒</button>` +
        `<button class="btn small danger-outline" ${busy ? 'disabled' : ''} data-live-portal-close="${escape(String(portal.object))}">关闭…</button></div></td></tr>`;
    }).join('');
    setHtml(rows, html);
  }

  function runPortalCommand(command, objectAddr, args, successMessage) {
    if (portalBusy.size > 0 || !connection.connected || connection.read_only_build ||
        !resources.portals.value?.portals?.some(p=>String(p.object)===objectAddr)) return;
    const version=epoch;
    portalBusy.add(objectAddr);
    paintPortals();
    const source = resources.portals.value;
    const request = {object_addr: Number(objectAddr), ...args};
    if (Number.isInteger(source?.pid)) request.expected_pid = source.pid;
    if (typeof source?.world_session === 'string' && source.world_session) {
      request.expected_world_session = source.world_session;
    }
    invoke(command, request).then(result => {
      if (version!==epoch) return;
      if (!result?.ok) {
        reportIpc(command, result?.error || '操作失败');
        return;
      }
      const box=document.querySelector(`[data-portal-seconds="${CSS.escape(objectAddr)}"]`);
      if (box) delete box.dataset.draft;
      if (typeof toast === 'function') toast(result.message || successMessage(result));
      return load('portals', true);
    }).catch(error => { if (version===epoch) reportIpc(command, error); }).finally(() => {
      if (version!==epoch) return;
      portalBusy.delete(objectAddr);
      paintPortals();
    });
  }

  function portalStillPresent(snapshot,target) {
    const current=resources.portals.value;
    return !!target && !!current?.ok && current.pid===snapshot?.pid &&
      current.world_session===snapshot.world_session &&
      current.portals?.some(p=>p.object===target.object && p.serial===target.serial);
  }
  async function runPortalCloseAll(source) {
    if (!source || portalBusy.size > 0 || !connection.connected || connection.read_only_build) return;
    const targets = Array.isArray(source?.portals)
      ? source.portals.filter(portal => Number.isSafeInteger(Number(portal?.object)) && Number(portal.object) > 0)
      : [];
    if (!targets.length) {
      toast('当前没有可关闭的魔法门');
      return;
    }
    const version = epoch;
    const addresses = targets.map(portal => String(portal.object));
    addresses.forEach(address => portalBusy.add(address));
    paintPortals();
    let closed = 0;
    let failed = 0;
    try {
      for (const portal of targets) {
        if (version !== epoch) return;
        if(!portalStillPresent(source,portal)){failed++;continue;}
        const objectAddr = String(portal.object);
        const request = {object_addr: Number(objectAddr)};
        if (Number.isInteger(source?.pid)) request.expected_pid = source.pid;
        if (typeof source?.world_session === 'string' && source.world_session) {
          request.expected_world_session = source.world_session;
        }
        try {
          const result = await invoke('close_portal', request);
          if (result?.ok) closed += 1;
          else failed += 1;
        } catch (_) {
          failed += 1;
        }
      }
    } finally {
      addresses.forEach(address => portalBusy.delete(address));
      if (version === epoch) {
        await load('portals', true);
        paintPortals();
        toast(failed ? `已关闭 ${closed} 个魔法门，${failed} 个未成功` : `已关闭 ${closed} 个魔法门`);
      }
    }
  }

  const entityPage=()=>state.page==='map' && state.v2View==='entities';
  const currentObjectBuild=()=>Number(connection.build)===27594712;
  // Only the earlier two-type response lacked all per-kind capability fields.
  const oldObjectNames=new Map([['dragon_egg','龙蛋'],['scroll_chest','卷轴宝箱']]);
  const legacyObjectRow=row=>!!row&&oldObjectNames.has(row.id)&&
    !['live_type','live_copy','single_only','group','warning','can_fall','breaks_on_fall','disabled_reason']
      .some(key=>Object.hasOwn(row,key));
  const liveObjectType=row=>row?.live_type===true||legacyObjectRow(row);
  const objectWarning=row=>typeof row?.warning==='string'?row.warning.trim():'';
  const canFall=row=>row?.can_fall===true||legacyObjectRow(row);
  const fragile=row=>row?.breaks_on_fall===true;
  const sameObjectRules=(before,after)=>!!before&&!!after&&objectWarning(before)===objectWarning(after)&&
    canFall(before)===canFall(after)&&fragile(before)===fragile(after);
  const singleObject=row=>row?.single_only===true||['home','portal','pyramid_spawner'].includes(row?.id);
  const entityCanBatch=row=>!!row&&(currentObjectBuild()?
    !singleObject(row)&&(row.batch_allowed===true||legacyObjectRow(row)&&row.batch_allowed!==false):
    row.batch_allowed!==false);
  const entityCanCopy=(data,row)=>entityCanSpawn(data,row)&&!singleObject(row)&&
    (row.live_copy===true||legacyObjectRow(row));
  const objectSerial=n=>Number.isSafeInteger(n)&&n>0&&n<0xffffffff;
  const objectWritable=()=>connection.connected&&!connection.actual_read_only_build&&!connection.read_only_build&&
    connection.writable!==false&&(connection.build==null||[27501645,27594712].includes(Number(connection.build)));
  const sameObjectWorld=(a,b)=>!!a&&!!b&&a.pid===b.pid&&a.signature===b.signature&&a.world_session===b.world_session;
  function entitySession(data=resources.entities.value){
    if(data?.ok!==true||data.live_scan_ok!==true||!objectSerial(data.pid)||data.pid!==connection.pid||!connection.connected||
       Number(data.build)!==27594712||!currentObjectBuild()||!currentMapSession(data))return null;
    return data;
  }
  function placementProblem(data){
    if(!data?.ok)return resources.entities.error||data?.error||'正在读取本局对象目录…';
    if((data.pid!=null&&data.pid!==connection.pid)||(data.build!=null&&Number(data.build)!==Number(connection.build)))
      return '游戏进程或版本已变化，请刷新对象目录。';
    const reason=data.placement?.ready===false&&data.placement.message;
    if(!entitySession(data))return reason||data.live_scan_error||'尚未确认当前世界，请加载世界后刷新。';
    if(!objectWritable())return '当前连接只读，无法编辑地图。';
    if(data.placement?.ready!==true)return reason||'未确认对象生成入口，请刷新后再试。';
    return '';
  }
  function entityCanSpawn(data,row){
    if(!row)return false;
    if(currentObjectBuild())return liveObjectType(row)&&row.supported!==false&&row.live_spawn===true&&
      row.available===true&&!placementProblem(data);
    return objectWritable()&&data?.ok&&data.live_scan_ok!==false&&row.supported===true&&
      (data.pid==null||data.pid===connection.pid)&&(data.build==null||Number(data.build)===Number(connection.build));
  }
  const entityEditing=data=>mapWriteEnabled&&!mapToggleBusy&&!!entitySession(data)&&sameObjectWorld(data,mapView);
  function paintEntityTools(data){
    const panel=document.getElementById('entity-tools');
    if(!panel)return;
    panel.hidden=!currentObjectBuild();
    const session=entitySession(data);
    if(!panel.hidden)text('.page-heading:has([data-v2="selected-entities"]) p',
      '点击数量定位。开启地图编辑后，可在图上选点、复制和删除。');
    if(entityUI.receipt&&!sameObjectWorld(entityUI.receipt,session))entityUI.receipt=null;
    text('#entity-result',entityUI.receipt?.text||'');
    if(panel.hidden)return;
    const toggle=panel.querySelector('[data-map-write-toggle]');
    const on=mapWriteEnabled&&sameObjectWorld(session,mapView);
    const problem=placementProblem(data);
    const ready=!problem&&data.rows.some(row=>entityCanSpawn(data,row));
    text('#entity-tools-state',!data&&resources.entities.loading?'读取中':!ready?'暂不可生成':on?'可选点生成':'地图编辑已关闭');
    text('#entity-tools-message',problem||(!ready?'本局没有可生成的对象，请查看下方物品状态。':
      on?'点击生成按钮在地图上选点。要复制或删除已有对象，请点击数量，按编号选择。':
        data.placement.message||'开启地图编辑后即可选点生成、复制或删除。关闭时仍可点击数量查看位置。'));
    toggle.classList.toggle('on',on);
    toggle.setAttribute('aria-checked',String(on));
    toggle.disabled=mapToggleBusy||entityUI.pending||!objectWritable()||!session;
    panel.querySelector('[data-object-manage]').disabled=entityUI.pending||!session;
  }
  function paintSpecialEntities() {
    if (state.page !== 'map' || state.v2View !== 'entities') return;
    const grid = document.getElementById('entity-grid');
    const categories = document.getElementById('entity-categories');
    const status = document.getElementById('entity-catalog-status');
    if (!grid) return;
    const entry = resources.entities;
    const data = entry.value;
    paintEntityTools(data);
    const rows = Array.isArray(data?.rows) ? data.rows : [];
    const stale=(data?.pid!=null&&data.pid!==connection.pid)||(data?.build!=null&&Number(data.build)!==Number(connection.build));
    const counted=(currentObjectBuild()?!!entitySession(data):data?.live_scan_ok!==false&&!stale) &&
      rows.every(row=>Number.isInteger(row.live_count) && row.live_count>=0);
    if (!data?.ok) {
      delete grid.dataset.liveSignature;
      if (status) text('#entity-catalog-status',entry.loading?'正在读取…':entry.error||data?.error||'目录读取失败');
      setHtml(grid, `<div class="empty-state">${escape(entry.loading ? '正在读取特殊实体目录…' : entry.error || data?.error || '实体目录不可用')}</div>`);
      return;
    }
    const modern=currentObjectBuild(),readonly=!objectWritable();
    const groups=modern?[...new Set(rows.map(row=>row.group).filter(Boolean))]:[];
    if(!groups.includes(entityGroup))entityGroup='';
    const availableCategories=[...new Set(rows.filter(row=>!entityGroup||row.group===entityGroup).map(row=>row.category).filter(Boolean))];
    if(groups.length&&!entityGroup)entityCategory='';
    if (entityCategory && !availableCategories.includes(entityCategory)) entityCategory = '';
    if (categories) {
      const html = [['', '全部'], ...availableCategories.map(category => [category, category])]
        .map(([value, label]) => `<button class="chip ${entityCategory === value ? 'active' : ''}" data-entity-category="${escape(value)}">${escape(label)}</button>`)
        .join('');
      const groupMenu=groups.length?'<select data-entity-group aria-label="按分组筛选"><option value="">全部分组</option>'+
        groups.map(group=>'<option value="'+escape(group)+'">'+escape(group)+'</option>').join('')+'</select>':'';
      const scope=modern?'<div class="entity-scopes" role="group" aria-label="本局状态">'+groupMenu+
        [['all','所有状态'],['available','可生成'],['existing','本局已有']].map(([key,label])=>
          '<button type="button" class="chip" data-entity-scope="'+key+'" aria-pressed="'+(entityScope===key)+'">'+label+'</button>'
        ).join('')+'</div>':'';
      const detail=groups.length&&!entityGroup?'':'<div class="entity-classes">'+html+'</div>';
      setHtml(categories,modern?scope+detail:html);
      const select=categories.querySelector('[data-entity-group]');
      if(select){
        select.value=entityGroup;
        select.onchange=()=>{entityGroup=select.value;entityCategory='';paintSpecialEntities();};
      }
    }
    const query=(document.getElementById('entity-filter')?.value||'').trim().toLowerCase();
    const visible=rows.filter(row=>(!entityCategory || row.category===entityCategory) &&
      (!entityGroup||row.group===entityGroup)&&
      (!modern||entityScope==='all'||(entityScope==='available'?entityCanSpawn(data,row):counted&&row.live_count>0)) &&
      (!query || [row.name,row.category,row.id,modern&&row.group].some(s=>String(s||'').toLowerCase().includes(query))));
    const size=visible.length===rows.length?rows.length:visible.length+' / '+rows.length;
    const note=stale?'进程已变化，数量未确认':data.live_scan_error || (currentObjectBuild()&&placementProblem(data)) || '地图对象数量不可读';
    if (status) text('#entity-catalog-status',entry.loading?'正在读取…':size+' 种 · '+(counted?
      '匹配对象 '+visible.reduce((sum,row)=>sum+row.live_count,0)+' 个':note));
    const locked=entityUI.pending||modern&&!entityEditing(data);
    if(modern){
      const rank=row=>entityCanSpawn(data,row)?(counted&&row.live_count>0?0:1):
        counted&&row.live_count>0?2:liveObjectType(row)?3:4;
      visible.sort((a,b)=>rank(a)-rank(b));
    }
    const signature = JSON.stringify([entityCategory,entityGroup,entityScope,query,counted,readonly,modern,locked,visible.map(row => [
      row.id,row.name,row.category,row.supported,row.batch_allowed,row.note,row.live_count,
      entityCanSpawn(data,row),row.live_remove,row.available,row.provenance,row.live_type,row.live_copy,
      row.single_only,row.group,row.warning,row.disabled_reason,row.can_fall,row.breaks_on_fall
    ])]);
    if (grid.dataset.liveSignature === signature) return;
    grid.dataset.liveSignature = signature;
    grid.innerHTML = visible.length ? visible.map(row => {
      const supported=entityCanSpawn(data,row);
      const count = counted ? row.live_count : '—';
      const primary=modern&&liveObjectType(row);
      const manage=primary&&(row.live_remove===true||entityCanCopy(data,row));
      const positions = counted && count>0 ? '<button class="chip" data-object-type="'+escape(row.id)+'" title="查看本局坐标">'+count+(manage?' 个 · 管理':' 个 · 定位')+'</button>' :
        '<span class="tag">'+count+' 个</span>';
      const warning=modern?objectWarning(row):'';
      const reason=typeof row.disabled_reason==='string'?row.disabled_reason.trim():'';
      const stateText=!modern?'':!counted?'本局数量未确认':!supported&&reason?reason:!primary?'未开放操作':
        row.available===false&&(!count||legacyObjectRow(row))?'本局未载入对应物品定义':!supported&&count?'本局已有，暂不可生成':
        row.available==null?'本局物品定义尚未确认':!supported?'暂不可生成':'';
      const hint=modern?[...new Set([stateText,row.note||row.provenance].filter(t=>t&&t!==warning))].join(' · '):row.note;
      const caution=(hint&&hint!==warning?`<p class="hint-line">${escape(hint)}</p>`:'')+
        (warning?`<p class="object-risk">${escape(warning)}</p>`:'');
      const gate=locked?' disabled title="请先开启地图编辑并等待上次操作完成"':'';
      const controls = supported
        ? `<div class="row-between"><button class="btn small soft" data-entity-create="${escape(row.id)}"${gate}>选择落点生成</button>` +
          (!entityCanBatch(row) ? '<span class="tag">仅单个</span>'
            : `<button class="textbtn" data-entity-batch="${escape(row.id)}"${gate}>批量…</button>`) + '</div>'
        : readonly?'<span class="tag">当前构建只读</span>':primary&&count>0?
          '<span class="tag">'+(row.live_remove===true?'按编号核对删除':'仅定位')+'</span>':'<span class="tag">未开放生成</span>';
      const group=modern&&row.group&&row.group!==row.category?row.group+' · ':'';
      const name='<h3>'+escape(row.name||row.id)+'</h3>';
      const title=row.id==='home'?'主门（主仓库）':row.id==='portal'?'关卡传送门':row.name||row.id;
      const art=sceneGallery&&/^[-a-z0-9_ ]{1,96}$/i.test(row.id)?
        '<div class="scene-art-heading"><button type="button" class="scene-art-thumb" data-scene-art="@object_'+escape(row.id.toLowerCase())+
        '" data-art-label="'+escape(title)+'" aria-label="放大查看'+escape(title)+'" title="放大查看原版外观">···</button>'+name+'</div>':name;
      const heading=modern?art+positions+'</div>':'<span class="quick-icon">'+icon('cube')+'</span>'+positions+'</div>'+name;
      return `<section class="panel entity-card${primary?' object-primary':''}" data-entity-card="${escape(row.id)}"><div class="row-between">${heading}` +
        `<p>${escape(group+(row.category || '未分类'))}${supported ? ' · 可生成' : counted ? ' · 本局统计' : ' · 仅目录'}</p>` +
        `<span class="help mono">${escape(row.id)}</span>${caution}${controls}</section>`;
    }).join('') : '<div class="empty-state">没有符合条件的实体，请调整分类、状态或搜索词。</div>';
    sceneGallery?.mount(grid);
  }

  function showCollectReceipt(result,full) {
    const info=result.receipt;
    const title=full?'全图收集':'坐标 ('+result.col+', '+result.row+')';
    if(!info) {
      toast(title+'已提交，暂时无法核对库存变化');
      return;
    }
    const mana=number(info.mana_before)&&number(info.mana_after)
      ? ' · 法力 '+Number(info.mana_before.toFixed(1))+' → '+Number(info.mana_after.toFixed(1)) : '';
    const message=info.effect_confirmed?'入库 '+info.matched+' 件':
      info.removed>0?'地面减少 '+info.removed+' 件，确认入库 '+info.matched+' 件':
      '未检测到掉落物入库';
    const skipped=full && info.unexplored>0?' · 未探索区域另有 '+info.unexplored+' 件':'';
    toast(title+' · '+message+skipped+mana);
    if(info.matched>0 && resources.items) resources.items.time=0;
    if(resources.basics) resources.basics.time=0;
  }

  function magicCollectSessionArgs() {
    const source = resources.magic.value;
    const args = {};
    if (Number.isInteger(source?.pid)) args.expected_pid = source.pid;
    if (typeof source?.world_session === 'string' && source.world_session) {
      args.expected_world_session = source.world_session;
    }
    return args;
  }

  window.addEventListener('input',event=>{
    if (event.target.id==='entity-filter') paintSpecialEntities();
  });

  window.addEventListener('click', event => {
    const scope=event.target.closest('[data-entity-scope]');
    if(scope&&entityPage()&&currentObjectBuild()){
      event.preventDefault();
      event.stopImmediatePropagation();
      entityScope=scope.dataset.entityScope;
      paintSpecialEntities();
      return;
    }
    const category = event.target.closest('[data-entity-category]');
    if (category && state.page === 'map' && state.v2View === 'entities') {
      event.preventDefault();
      event.stopImmediatePropagation();
      entityCategory = category.dataset.entityCategory || '';
      paintSpecialEntities();
      return;
    }
    const run = event.target.closest('[data-live-entity-run]');
    if (run) {
      event.preventDefault();
      event.stopImmediatePropagation();
      submitEntitySpawn(run);
      return;
    }
    const create = event.target.closest('[data-entity-create]');
    const batch = event.target.closest('[data-entity-batch]');
    if (create || batch) {
      event.preventDefault();
      event.stopImmediatePropagation();
      const entityId = create?.dataset.entityCreate || batch?.dataset.entityBatch;
      if (!entityId || state.page !== 'map' || state.v2View !== 'entities') return;
      openEntitySpawn(entityId, Boolean(batch));
      return;
    }
  }, true);

  window.addEventListener('click', event => {
    const open = event.target.closest('[data-live-magic-collect-open]');
    if (open) {
      event.preventDefault();
      event.stopImmediatePropagation();
      const cell = state.mapCell || {};
      dialog('收集魔法',
        '<p class="help">坐标收集只提交一个目标格，全图收集由后端计算安全半径。</p>' +
        '<div class="v2-form-grid"><label class="field"><span>列</span>' +
        `<input id="magic-collect-col" type="number" min="0" required placeholder="列" value="${escape(cell.col ?? '')}"></label>` +
        '<label class="field"><span>行</span>' +
        `<input id="magic-collect-row" type="number" min="0" required placeholder="行" value="${escape(cell.row ?? '')}"></label></div>` +
        '<div class="inline-buttons" style="margin-top:14px">' +
        '<button class="btn primary" data-live-magic-collect-run="1">收集目标格</button>' +
        '<button class="btn soft" data-live-magic-collect-dialog-full="1">收集全图</button></div>');
      return;
    }
    const full = event.target.closest('[data-live-magic-collect-full],[data-live-magic-collect-dialog-full]');
    if (full) {
      event.preventDefault();
      event.stopImmediatePropagation();
      if (magicCollectBusy || connection.read_only_build) return;
      const close = full.dataset.liveMagicCollectDialogFull ? true : false;
      if (close) document.getElementById('overlay-root').innerHTML = '';
      magicCollectBusy = true;
      paintMagic();
      invoke('cast_magic_collect_full_map', magicCollectSessionArgs()).then(result => {
        if (result?.ok) showCollectReceipt(result,true);
        else reportIpc('cast_magic_collect_full_map', result?.error || '全图收集失败');
      }).catch(error => reportIpc('cast_magic_collect_full_map', error))
        .finally(() => { magicCollectBusy = false; paintMagic(); });
      return;
    }
    const run = event.target.closest('[data-live-magic-collect-run]');
    if (run) {
      event.preventDefault();
      event.stopImmediatePropagation();
      if (magicCollectBusy || connection.read_only_build) return;
      const x=document.getElementById('magic-collect-col')?.value.trim();
      const y=document.getElementById('magic-collect-row')?.value.trim();
      if(!x || !y) return toast('请填写完整的地图坐标');
      const col=Number(x), row=Number(y);
      if (!Number.isInteger(col) || !Number.isInteger(row) || col < 0 || row < 0) {
        toast('请输入有效的地图坐标');
        return;
      }
      magicCollectBusy = true;
      paintMagic();
      invoke('cast_magic_collect', {col, row, ...magicCollectSessionArgs()}).then(result => {
        if (result?.ok) {
          document.getElementById('overlay-root').innerHTML = '';
          showCollectReceipt(result,false);
        } else reportIpc('cast_magic_collect', result?.error || '坐标收集失败');
      }).catch(error => reportIpc('cast_magic_collect', error))
        .finally(() => { magicCollectBusy = false; paintMagic(); });
      return;
    }
    const portalCopy=event.target.closest('#portal-copy-duration');
    if(portalCopy){
      event.preventDefault();event.stopImmediatePropagation();
      if(portalCopy.disabled||portalCopy.hidden)return;
      const input=document.getElementById('portal-multiplier'),multiplier=input.valueAsNumber;
      const note=document.querySelector('[data-live-portal-duration]');
      if(!Number.isFinite(multiplier)||!input.checkValidity()){
        note.textContent='倍率应在 0.01 至 1000 之间。';return;
      }
      const current=()=>portalCopy.isConnected&&!portalCopy.hidden&&input.valueAsNumber===multiplier;
      portalCopy.disabled=true;
      note.textContent='正在核对普通门时长和来源文件…';
      magicCopies.transfer({multiplier,current}).catch(e=>{
        if(current())note.textContent=String(e?.message||e);
      }).finally(()=>{portalCopy.disabled=false;});
      return;
    }
    const multiplier = event.target.closest('[data-portal-multiplier]');
    if (multiplier) {
      event.preventDefault();
      event.stopImmediatePropagation();
      const input = document.getElementById('portal-multiplier');
      if (input) {
        input.value = multiplier.dataset.portalMultiplier;
        input.dispatchEvent(new Event('input',{bubbles:true}));
      }
      return;
    }
    const applyMultiplier = event.target.closest('[data-action="apply-portal-multiplier"],[data-v2="apply-portal-multiplier"]');
    if (applyMultiplier) {
      event.preventDefault();
      event.stopImmediatePropagation();
      const input=document.getElementById('portal-multiplier');
      const owner=durationOwner(), job=portalDurationState;
      if(!owner || !job || !input || input.disabled || applyMultiplier.disabled || job.writing ||
          owner.key!==job.key || !validDuration(job.data,owner))return;
      const value=input.valueAsNumber;
      if(!Number.isFinite(value)||value<0.01||value>1000)return toast('时长倍率需在 0.01 至 1000 之间');
      const enabled=value!==1;
      if(!enabled&&!job.data.enabled)return toast('当前已使用默认时长');
      const request={value,enabled,expected_pid:owner.pid,expected_world_session:owner.world_session};
      const current=()=>portalDurationState===job&&durationOwner()?.key===job.key;
      job.writing=true;
      paintPortalDuration();
      invoke('set_magic_portal_duration_multiplier',request).then(result=>{
        if(!current())return;
        if(!validDuration(result,owner) || result.verified!==true || result.enabled!==enabled ||
           Math.fround(result.value)!==Math.fround(value))
          throw new Error(result?.error||'倍率读回不符，请刷新魔法门');
        delete input.dataset.draft;
        job.data=result;
        job.error='';
        clearIpcNotice('set_magic_portal_duration_multiplier');
        toast(enabled?'已启用魔法门时长倍率 ×'+value:'已恢复默认魔法门时长');
      }).catch(error=>{
        if(!current())return;
        job.data=null;
        job.error=String(error?.message||error);
        reportIpc('set_magic_portal_duration_multiplier',error);
      }).finally(()=>{
        job.writing=false;
        if(current())paintPortalDuration();
      });
      return;
    }
    const chooseFolder = event.target.closest('[data-v2="choose-game-folder"],[data-v2="auto-game-folder"]');
    if (chooseFolder) {
      event.preventDefault();
      event.stopImmediatePropagation();
      if (localDataState.pending) return;
      localDataState.loading = true;
      localDataState.message = '';
      localDataState.error = '';
      paintLocalData();
      const automatic = chooseFolder.dataset.v2 === 'auto-game-folder';
      const requestEpoch = epoch;
      localDataState.pending = Promise.resolve().then(() => invoke('choose_local_game_dir', {automatic})).then(result => {
        if (requestEpoch !== epoch) return null;
        if (result?.ok) {
          acceptLocalSource(result, true);
          localDataState.message = '';
          toast(`${automatic ? '已恢复自动识别' : '已选择游戏目录'}，资源 ${localDataFiles(result).resources} 个，配方 ${localDataFiles(result).recipes} 个`);
        } else if (result?.cancelled) {
          localDataState.message = '已取消目录选择';
        } else {
          throw new Error(result?.error || '目录选择失败');
        }
        return result;
      }).catch(error => {
        if (requestEpoch !== epoch) return null;
        localDataState.error = String(error?.message || error);
        toast(localDataState.error);
        return null;
      }).finally(() => {
        localDataState.loading = false;
        localDataState.pending = null;
        paintLocalData();
      });
      return;
    }
    if (event.target.closest('[data-xml-bundle]')) {
      event.preventDefault();
      event.stopImmediatePropagation();
      xmlBundle.open();
      return;
    }
    const syncFolder = event.target.closest('[data-v2="sync-local"]');
    if (syncFolder) {
      event.preventDefault();
      event.stopImmediatePropagation();
      loadLocalData(true).then(result => {
        if (result?.ok) toast(`已同步本地数据，资源 ${localDataFiles(result).resources} 个，配方 ${localDataFiles(result).recipes} 个`);
      });
      return;
    }
    const readEmbedded = event.target.closest('[data-v2="read-embedded"]');
    if (readEmbedded) {
      event.preventDefault();
      event.stopImmediatePropagation();
      loadEmbeddedData(true).then(result => {
        if (result?.ok) toast('内嵌目录已重新读取');
      });
    }
  }, true);

  const RATE_KEY_BY_LABEL = {
    '搬运容量': 'carry_capacity_multiplier',
    '移动速度': 'run_speed_multiplier',
    '攀爬速度': 'climb_speed_multiplier',
    '饥饿速度': 'hunger_rate_multiplier',
    '建造时间': 'build_time_multiplier',
    '挖掘时间': 'dig_time_multiplier',
    '制作速度': 'craft_speed_multiplier',
    '矮人生成速度': 'worker_spawn_multiplier',
    '伤害': 'damage_multiplier',
    '爆炸范围': 'explosion_radius_multiplier',
    '物品技能经验': 'item_skill_gain_multiplier',
  };
  const SPELL_LIMIT_KEYS = new Set(['pyramid_spell_limit', 'spawn_marker_spell_limit']);
  let spellLimits = null;
  const rateFileHints = {
    capacity:'按类型设置基础容量或倍率',walk:'按男女矮人的原值分别计算',
    climb:'普通攀爬与梯子可单独选择',idle_hunger:'空闲与工作时的饥饿间隔',
    build:'选择方块，按原建造耗时计算',dig:'选择方块，按原挖掘耗时计算',
    craft:'仅调整明确的制作耗时系数',respawn:'仅调整阵亡后的补员等待',
    unarmed:'徒手、装备与爆炸法术分开调整',explosion_radius:'调整爆炸法术的半径',
  };
  let enhancementState = null;
  let pendingEffect = null;

  // The shell may hide read_only_build in edit mode. Use the capability
  // returned by connection_status and the two builds supported by Rust.
  function worldControlsWritable() {
    return connection.connected && Number.isSafeInteger(connection.pid) && connection.pid > 0 &&
      connection.writable === true && !connection.actual_read_only_build && !connection.read_only_build &&
      [27501645, 27594712].includes(connection.build);
  }

  function worldControlsSession(data) {
    if (!worldControlsWritable() || data?.ok !== true || data.build !== connection.build ||
        data.read_only === true || data.writable !== true || typeof data.world_session !== 'string') return null;
    return liveWorld(data);
  }

  function worldReceiptMatches(result, source) {
    return (result.pid == null || result.pid === source.pid) &&
      (result.build == null || result.build === source.build) &&
      (result.world_session == null || result.world_session === source.world_session);
  }

  // Two clicks in the same event loop turn can initially see the same queue.
  // Recheck the queue and the session together, immediately before dispatch.
  async function submitWorldControl(current, send) {
    while (current()) {
      const waiting = invokeQueue;
      await waiting;
      if (waiting === invokeQueue) return current() ? send() : undefined;
    }
  }

  function worldBuildLabel() {
    return connection.build ? 'Steam ' + connection.build : '未识别的游戏版本';
  }

  function worldStatus(node, value, loading = false) {
    if (!node) return;
    const label = loading ? '加载中...' : value;
    if (node.textContent !== label) node.textContent = label;
    // The shell's loading observer adds these attributes but never clears them.
    node.classList.toggle('ctw-loading-text', loading);
    if (loading) node.setAttribute('aria-busy', 'true');
    else node.removeAttribute('aria-busy');
  }

  // The trial catalog groups these pairs together. Only show a cross-page
  // reminder when both snapshots describe the same world.
  const effectRatePairs = {
    fast_climb: ['climb_speed_multiplier', '快速攀爬', '攀爬速度'],
    no_hunger: ['hunger_rate_multiplier', '不会饥饿', '饥饿速度']
  };

  function pairedWorldHint(key) {
    if (!worldControlsSession(enhancementState) || !worldReply(resources.patches.value, enhancementState)) return '';
    for (const [effect, [rate, name, label]] of Object.entries(effectRatePairs)) {
      if (key === effect) {
        const row = enhancementState.features.find(item => item.key === rate);
        if (rateAvailable(row) && row.enabled) return label + '倍率已开启，注意避免叠加';
      }
      if (key === rate && uniqueWorldRow(effectRows(), effect)?.status === 'on')
        return name + '已开启，避免叠加';
    }
    return '';
  }

  function uniqueWorldRow(rows, key) {
    const matches = rows.filter(row => row?.key === key);
    return matches.length === 1 ? matches[0] : null;
  }

  // Render the shortest decimal that still round-trips to the game's float.
  function rateText(value) {
    const stored = Math.fround(value);
    for (let digits = 1; digits <= 9; digits++) {
      const short = Number(stored.toPrecision(digits));
      if (Math.fround(short) === stored) return String(short);
    }
    return String(value);
  }

  function validRateValue(value) {
    return number(value) && (value === Math.fround(0.01) || (value >= 0.01 && value <= 1000));
  }

  function rateAvailable(row) {
    return row?.available === true && typeof row.enabled === 'boolean' && validRateValue(row.value) &&
      (row.state === 'installed' || (row.state === 'available' && !row.enabled));
  }

  function confirmedRate(result, source, key, enabled, value) {
    return result?.ok === true && result.verified === true && result.key === key &&
      result.enabled === enabled && validRateValue(result.value) &&
      Math.fround(result.value) === Math.fround(value) && worldReceiptMatches(result, source);
  }

  async function restoreSavedRates(source, rows) {
    // Keep the existing same-world opt-in. Check freshness between rows
    // instead of queueing the entire set ahead of every other command.
    for (const row of rows) {
      if (source !== enhancementState) return;
      try {
        const result = await submitWorldControl(
          () => source === enhancementState && !source.away && worldControlsSession(source),
          () => invoke('set_ctw_enhancement', {
            key:row.key, value:row.value, enabled:true,
            expected_pid:source.pid, expected_world_session:source.world_session
          }));
        if (source !== enhancementState) return;
        if (source.away && !result) continue;
        if (!confirmedRate(result, source, row.key, true, row.value))
          throw new Error(result?.error || '保存的倍率恢复结果未确认');
        Object.assign(row, {state:'installed', enabled:true, value:result.value});
      } catch (error) {
        if (source !== enhancementState) return;
        row.restore_error = String(error?.message || error);
      } finally {
        row.pending = false;
        if (source === enhancementState) paintEnhancements(row.key);
      }
    }
  }

  function loadEnhancements(refresh = false) {
    const previous = enhancementState;
    if (!worldControlsWritable() || previous?.loading || previous?.features?.some(row => row.pending))
      return previous?.job;
    const request = enhancementState = {loading:true};
    paintEnhancements();
    request.job = invoke('get_ctw_enhancement_state', {refresh}).then(result => {
      if (enhancementState !== request) return;
      if (result?.ok !== true || !Array.isArray(result.features)) throw new Error(result?.error || '倍率状态读取失败');
      if (result.pid !== connection.pid || result.build !== connection.build)
        throw new Error('游戏进程或版本已变化，请重新定位倍率');
      if (result.writable !== true || result.read_only !== false)
        throw new Error('本局倍率未验证，当前只读');
      if (!worldControlsSession(result)) throw new Error('无法确认本局世界，请进入存档后重新定位倍率');
      if (state.page !== 'world' || state.v2View !== 'rates') {
        enhancementState = null;
        return;
      }
      const sameWorld = previous?.world_session === result.world_session && previous.pid === result.pid;
      if (refresh || (previous?.world_session && !sameWorld)) clearIpcNotice('set_ctw_enhancement');
      if (resources.patches.value && !worldReply(resources.patches.value, result)) {
        resources.patches.value = null;
        pendingEffect = null;
      }
      const keys = Object.values(RATE_KEY_BY_LABEL);
      const features = keys.map(key => uniqueWorldRow(result.features, key)).filter(Boolean);
      const restore = [];
      for (const row of features) {
        const prior = sameWorld && previous.features.find(item => item.key === row.key);
        row.draft = !refresh && prior ? prior.draft : undefined;
        row.pending = false;
        if (row.saved_enabled === true && row.state === 'available' && rateAvailable(row)) {
          if (!refresh && sameWorld) row.restore_error = prior?.restore_error;
          else {
            row.pending = true;
            row.pendingEnabled = true;
            restore.push(row);
          }
        }
      }
      const source = enhancementState = {...result, features};
      paintEnhancements();
      return restoreSavedRates(source, restore);
    }).catch(error => {
      if (enhancementState !== request) return;
      enhancementState = {ok:false, error:String(error?.message || error)};
      paintEnhancements();
    });
    return request.job;
  }

  document.addEventListener('input', event => {
    const label = event.target.dataset?.rateValue;
    if (!label || event.target.disabled || !worldControlsSession(enhancementState)) return;
    const row = enhancementState.features.find(item => item.key === RATE_KEY_BY_LABEL[label]);
    if (rateAvailable(row) && !row.pending) row.draft = event.target.value;
  });

  function paintRateCopyLink(target, input, key, connected, writable) {
    const field = window.CTWRateCopy.fieldsForTrial[key];
    const name = ({respawn:'补员速度',unarmed:'攻击力'})[field] || input.dataset.rateValue;
    const help = target.querySelector('p.help');
    const entry = target.querySelector('.rate-entry');
    target.style.paddingBlock = connected ? 'clamp(2px, 4vh - 25px, 8px)' : '';
    if (!connected && !entry) {
      const open = document.createElement(field ? 'button' : 'div');
      open.className = 'rate-entry';
      if (field) {
        open.dataset.fileRate = field;
        open.setAttribute('aria-label', name + ' · 编辑倍率副本');
      }
      open.innerHTML = '<b>'+escape(name)+'</b><small>'+escape(rateFileHints[field]||'暂无对应的本地倍率字段')+'</small>';
      target.append(open);
    } else if (connected) entry?.remove();
    // Keep the full layout and the matching XML shortcut on read-only builds.
    if (!help) return;
    help.dataset.hint ??= help.textContent;
    if (connected && !writable && field) {
      if (help.querySelector('[data-file-rate]')) return;
      const open = document.createElement('button');
      open.type = 'button';
      open.className = 'textbtn help';
      open.style.padding = '0';
      open.dataset.fileRate = field;
      open.setAttribute('aria-label', name + ' · 编辑倍率副本');
      open.title = rateFileHints[field];
      open.textContent = '编辑倍率副本 ›';
      help.replaceChildren(open);
    } else {
      const hint = connected && !writable ? '本局倍率不可用' : pairedWorldHint(key) || help.dataset.hint;
      if (help.textContent !== hint) help.textContent = hint;
    }
  }

  function paintEnhancements(onlyKey = null) {
    const connected = connection.connected;
    const writable = worldControlsWritable();
    if (!writable) enhancementState = null;
    if (state.page !== 'world' || state.v2View !== 'rates') {
      if (enhancementState && !enhancementState.loading) enhancementState.away = true;
      return;
    }
    if (onlyKey && enhancementState?.away && !enhancementState.features.some(row => row.pending)) {
      loadEnhancements();
      return;
    }
    const loading = writable && (!enhancementState || enhancementState.loading || enhancementState.away);
    const rows = !loading && worldControlsSession(enhancementState) ? enhancementState.features : [];
    const grid = document.querySelector('.rates-grid');
    if (grid && !onlyKey) {
      grid.classList.toggle('file-rates', !connected);
      for (const hint of grid.querySelectorAll('.rate-group .panel-head small')) hint.hidden = !connected;
    }
    let count = 0, total = 0;
    for (const target of document.querySelectorAll('.rate-row')) {
      const input = target.querySelector('[data-rate-value]');
      if (!input) continue;
      const key = RATE_KEY_BY_LABEL[input.dataset.rateValue];
      const row = key && rows.find(item => item.key === key);
      const ready = rateAvailable(row);
      total++;
      if (ready) count++;
      if (onlyKey && onlyKey !== key) continue;
      const button = target.querySelector('.switch');
      const apply = target.querySelector('[data-rate-apply]');
      const busy = !!row?.pending;
      const error = row?.restore_error || (!ready && row?.error) || '';
      target.title = error;
      target.setAttribute('aria-busy', String(busy));
      if (!onlyKey) paintRateCopyLink(target, input, key, connected, writable);
      const wasDisabled = input.disabled;
      input.disabled = !ready || busy;
      const value = ready ? (row.draft ?? rateText(row.value)) : '';
      if (input.value !== value && (wasDisabled || !ready || document.activeElement !== input)) input.value = value;
      input.placeholder = !writable ? '只读' : loading ? '未读取' : !ready ? '不可用' : '';
      if (button) {
        const checked = ready && (busy ? row.pendingEnabled : row.enabled);
        button.disabled = !ready || busy;
        button.classList.toggle('on', checked);
        button.setAttribute('aria-checked', String(checked));
      }
      if (apply) {
        apply.disabled = !ready || busy;
        const label = busy ? '应用中…' : '应用';
        if (apply.textContent !== label) apply.textContent = label;
      }
    }
    const refresh = document.querySelector('[data-v2="scan-rates"]');
    if (refresh) {
      refresh.disabled = !writable || !!loading || rows.some(row => row.pending);
      refresh.hidden = !writable;
    }
    const local = document.querySelector('[data-rate-copy]');
    if (local) local.hidden = !connected;
    const failure = rows.find(row => row.restore_error);
    const message = !connected ? '未连接游戏，可从本地 XML 编辑独立倍率副本。' :
      !writable ? worldBuildLabel() + ' · 当前版本未验证，可编辑独立倍率副本。' :
      enhancementState?.error || ('已读取 ' + count + ' / ' + total + ' 项。' +
        (failure ? (failure.name || failure.key) + '恢复失败 · ' + failure.restore_error :
          count < total ? '未确认的项目不可操作，可查看各项提示。' : ''));
    worldStatus(document.querySelector('[data-live-enhancement-status]'), message, !!loading);
  }

  let sceneVersion=0, sceneSnapshot=null, loadedPlan=null, directorBusy=false;
  window.addEventListener('click',e=>{
    const b=e.target.closest('[data-scene-review="quests"],[data-scene-review="waves"]');
    if(!b||b.disabled)return;
    e.preventDefault();e.stopImmediatePropagation();
    const version=epoch,kind=b.dataset.sceneReview,pid=connection.pid;
    const layout=kind==='waves'&&sceneSnapshot?.canvas?.isConnected&&sceneSnapshot.key===sceneKey()?sceneSnapshot:null;
    const current=()=>version===epoch&&pid===connection.pid;
    if(kind==='waves'){
      if(!layout?.plan?.points?.length)return toast('请先在地图上选择落点');
      window.CTWDirectorGuide.inspect({invoke,dialog,escape,layout,
        alive:()=>current()&&layout===sceneSnapshot&&layout.canvas.isConnected&&layout.key===sceneKey(),
        focus:point=>layout.view.focus(point)});
      return;
    }
    window.CTWSceneReview({invoke,dialog,escape,kind,pid,current});
  },true);
  const sceneControl=id=>document.getElementById('director-'+id);
  const manualDirector=()=>sceneControl('strategy')?.value==='手动选点';
  function showDirectorMode() {
    const field=sceneControl('manual-field');
    if(!field) return;
    const manual=manualDirector();
    field.hidden=!manual;
    field.closest('.director-controls')?.toggleAttribute('data-manual',manual);
  }
  const listPoints=points=>points.map(p=>p.join(', ')).join('\n');
  function manualDirectorPoints() {
    const rows=sceneControl('manual').value.trim().split(/\r?\n/).map(s=>s.trim()).filter(Boolean);
    if(rows.length>20) throw Error('一次最多选择 20 个红门落点');
    return rows.map((line,index)=>{
      const parts=/^(\d{1,4})(?:\s*[,，]\s*|\s+)(\d{1,4})$/.exec(line);
      if(!parts) throw Error('第 '+(index+1)+' 行需填写 X, Y，如 30, 42');
      return [Number(parts[1]), Number(parts[2])];
    });
  }
  function directorHint(message,kind='') {
    const node=sceneControl('hint');
    if(node){node.dataset.result=kind;node.textContent=message;}
  }
  const directorReadOnly=()=>!!(connection.actual_read_only_build || connection.read_only_build || connection.writable===false);
  const directorLocked=event=>!!(event?.timer_lock?.enabled || event?.timer_lock?.pending);
  function directorPreviewReady() {
    const snapshot=sceneSnapshot;
    const event=directorRuntimeState.event;
    const detail=event?.detail;
    return !directorBusy && !directorRuntimeState.loading && !directorLocked(event) &&
      snapshot?.canvas?.isConnected && snapshot.key===sceneKey() && snapshot.colored && snapshot.moving<0
      && snapshot.plan.points.length>0 && state.portalNight && connection.connected && !directorReadOnly()
      && event?.ok && connection.pid===snapshot.pid && event.pid===snapshot.pid && detail?.signature===snapshot.signature
      && snapshot.world===event.world_session && detail.enabled===1 && detail.state===0
      && detail.portal_count===0 && detail.wave_count===0 && detail.spawn_tasks===0;
  }
  function updateManualScene(points) {
    if (!sceneSnapshot?.canvas?.isConnected || directorBusy || sceneSnapshot.key!==sceneKey()) return;
    if(points.length>20) return toast('最多选择 20 个落点');
    const {map}=sceneSnapshot;
    state.portalStrategy=sceneControl('strategy').value='手动选点';
    sceneControl('manual').value=listPoints(points);
    loadedPlan=null;
    // Rebuild manual options as well as coordinates: an automatic surface
    // strategy must not snap the new hand-picked row on save or reload.
    try {
      const plan=sceneOptions(map);
      plan.points=directorPoints(plan,map);
      sceneSnapshot={...sceneSnapshot,plan,key:sceneKey(),moving:-1};
      state.portalPreview=plan.points;
      drawScene();
    } catch(error) { resetScene(error.message); }
    paintDirectorRuntime();
  }
  function pickDirectorCell(cell) {
    if (!sceneSnapshot || directorBusy || sceneSnapshot.key!==sceneKey()) return;
    // Starting a new selection must not silently include extra automatic gates.
    if (!manualDirector()) return updateManualScene([cell]);
    const {plan,moving}=sceneSnapshot;
    const points=plan.points.slice(), at=points.findIndex(([x,y])=>x===cell[0] && y===cell[1]);
    if (moving>=0) {
      if (at>=0 && at!==moving) return toast('此处已有落点，请选择其他格子');
      points[moving]=cell;
    } else if (at>=0) points.splice(at,1);
    else points.push(cell);
    updateManualScene(points);
  }
  function updateSceneText(map,points) {
    const phase=['夜晚','白天','黄昏','黎明'].includes(map.phase)?map.phase:'昼夜未确认';
    const surface=sceneControl('surface');
    surface.dataset.summary=map.width+' × '+map.height+' · '+phase+' · '+points.length+' 个落点';
    surface.textContent=surface.dataset.summary;
    const instructions=sceneSnapshot.moving>=0?'点击新位置移动第 '+(sceneSnapshot.moving+1)+' 个落点，再点编号取消。':
      manualDirector()?'点图增删落点，点下方编号移动，最多 20 处。':'点图从一处开始手选，点「转手动」保留全部落点。';
    directorHint(instructions+(directorReadOnly()?'本局只读，可保存方案。':state.portalNight?'':'夜间请重新预览再生成。'));
  }
  function directorCell(e,canvas,map) {
    const rect=canvas.getBoundingClientRect();
    if (!rect.width || !rect.height) return null;
    const x=Math.floor((e.clientX-rect.left)*map.width/rect.width);
    const y=Math.floor((e.clientY-rect.top)*map.height/rect.height);
    return x>=0 && x<map.width && y>=0 && y<map.height ? [x,y] : null;
  }
  window.addEventListener('click',e=>{
    const button=e.target.closest('#director-adopt,[data-director-remove],[data-director-point]');
    if (!button || !sceneSnapshot?.canvas?.isConnected || directorBusy || sceneSnapshot.key!==sceneKey()) return;
    e.preventDefault();e.stopImmediatePropagation();
    const {plan,view}=sceneSnapshot;
    if (button.id==='director-adopt') return updateManualScene(plan.points);
    const i=Number(button.dataset.directorRemove??button.dataset.directorPoint);
    if (!plan.points[i]) return;
    if (button.hasAttribute('data-director-remove')) {
      updateManualScene(plan.points.filter((_,index)=>index!==i));
    } else if (!manualDirector()) view.focus(plan.points[i]);
    else {
      sceneSnapshot.moving=sceneSnapshot.moving===i?-1:i;
      drawScene();
      paintDirectorRuntime();
    }
  },true);

  function sceneKey() {
    return JSON.stringify(Array.from(document.querySelectorAll('.director-controls input,.director-controls select,.director-controls textarea'),v=>v.value));
  }

  function resetScene(message='点击「预览落点」查看本局地图') {
    sceneVersion++;
    sceneSnapshot?.view.destroy();
    sceneSnapshot=null;
    state.portalPreview=null;
    state.portalNight=false;
    const canvas=sceneControl('canvas');
    if (!canvas) return;
    canvas.hidden=true;
    canvas.width=1;
    canvas.height=1;
    sceneControl('empty').hidden=false;
    text('#director-empty',message);
    text('#director-surface','未读取地形');
    showDirectorMode();
    directorHint(manualDirector()?'点「预览落点」后直接在地图上选点，也可输入坐标。':'坐标从 0 开始。中心留空时使用地图中心。');
    sceneControl('points').replaceChildren();
    document.querySelector('[data-v2="generate-director"]').disabled=true;
    const preview=document.querySelector('[data-v2="preview-director"]');
    preview.removeAttribute('aria-busy');
    preview.disabled=!connection.connected;
  }

  function changedScene(e) {
    if (!e.target.closest('.director-controls input,.director-controls select,.director-controls textarea')) return;
    loadedPlan=null;
    state.portalStrategy=sceneControl('strategy').value;
    resetScene();
  }
  window.addEventListener('input',changedScene,true);
  window.addEventListener('change',changedScene,true);

  function sceneOptions(map) {
    const parse=(id,label,min,max,defaultValue)=>{
      const raw=sceneControl(id).value;
      const v=raw==='' ? defaultValue : Number(raw);
      if (!Number.isSafeInteger(v) || v<min || v>max || sceneControl(id).validity.badInput)
        throw new Error(label+'需为 '+min+' 到 '+max+' 的整数');
      return v;
    };
    if (manualDirector()) {
      const points=manualDirectorPoints();
      return {strategy:'手动选点',duration:parse('duration','持续时间',1,3600),options:{
        center_col:points[0]?.[0]??0,center_row:points[0]?.[1]??0,radius:1,count:points.length,
        height_strategy:'按指定高度'}};
    }
    const x=parse('x','中心 X',0,(map?.width||1000)-1,map ? Math.floor(map.width/2) : undefined);
    const y=parse('y','中心 Y',0,(map?.height||1000)-1,map ? Math.floor(map.height/2) : undefined);
    const radius=parse('radius','间距或半径',1,1000);
    const count=parse('count','阵列数量',1,20);
    const duration=parse('duration','持续时间',1,3600);
    const height_strategy=sceneControl('height-strategy').value;
    return {strategy:sceneControl('strategy').value,duration,options:{center_col:x,center_row:y,radius,count,height_strategy}};
  }

  function directorPoints(plan,map) {
    const {center_col:x,center_row:y,radius:r,count:n,height_strategy:height}=plan.options;
    let points;
    if (loadedPlan?.key===sceneKey()) points=loadedPlan.points.map(p=>p.slice());
    else switch(plan.strategy) {
      case '手动选点':points=manualDirectorPoints();break;
      case '单门测试':points=[[x,y]];break;
      case '双门夹击':points=[[x-r,y],[x+r,y]];break;
      case '三门围攻':points=[[x,y-r],[x-r,y+r],[x+r,y+r]];break;
      case '直线排列':points=Array.from({length:n},(_,i)=>[x+i*r,y]);break;
      case '环形排列':points=Array.from({length:n},(_,i)=>{
        const a=Math.PI*2*i/n;
        return [x+Math.round(Math.cos(a)*r),y+Math.round(Math.sin(a)*r)];
      });break;
      case '边界随机':
      case '区域随机':{
        if (!map) throw new Error('请先预览随机坐标，再保存方案');
        const candidates=[];
        const surface=height==='贴合地表';
        for(let c=0;c<map.width;c++){
          const edge=plan.strategy==='边界随机';
          if (edge ? Math.min(c,map.width-1-c)>=r : Math.abs(c-x)>r) continue;
          if(surface) {
            if (map.surface_rows[c]>=0) candidates.push([c,map.surface_rows[c]]);
          } else for (let row=Math.max(0,y-r);row<=Math.min(map.height-1,y+r);row++)
            candidates.push([c,row]);
        }
        if (candidates.length<n) throw new Error('范围内可用坐标不足，请减少数量或增大半径');
        points=[];
        for(let i=0;i<n;i++){
          const k=Math.floor(Math.random()*candidates.length);
          points.push(candidates[k]);candidates[k]=candidates.at(-1);candidates.pop();
        }
        break;
      }
      default:throw new Error('方案策略无法重算，请重新选择策略');
    }
    if (!points.length && !(map && manualDirector())) throw new Error('方案没有候选坐标');
    if (points.length>20) throw new Error('最多选择 20 个落点');
    const seen=new Set();
    return points.map(([c,sourceRow],index)=>{
      const label='第 '+(index+1)+' 个落点';
      if (!Number.isInteger(c) || c<0 || c>=(map?.width||1000)) throw new Error(label+'横向越界，请调整中心或间距');
      const row=map && height==='贴合地表' ? map.surface_rows[c] : sourceRow;
      if (row===-1 && map && height==='贴合地表') throw new Error(label+'所在列没有可用地表');
      if (!Number.isInteger(row) || row<0 || row>=(map?.height||1000)) throw new Error(label+'纵向越界，请调整高度');
      const k=c+','+row;
      if (seen.has(k)) throw new Error(label+'与其他坐标重合，请调整策略或间距');
      seen.add(k);
      return [c,row];
    });
  }

  function directorPlanFromForm() {
    if (sceneSnapshot?.canvas.isConnected && sceneSnapshot.key===sceneKey()) {
      if (!sceneSnapshot.plan.points.length) throw Error('请先选一个红门落点');
      return sceneSnapshot.plan;
    }
    if (!manualDirector() && (sceneControl('x').value==='' || sceneControl('y').value==='')) throw new Error('请先预览读取地图中心，或填写中心坐标');
    const plan=sceneOptions(null);
    return {...plan,points:directorPoints(plan,null)};
  }

  function drawScene() {
    const {map,plan,view,moving}=sceneSnapshot, manual=manualDirector();
    const badges=sceneControl('points');
    sceneControl('adopt').hidden=manual || !plan.points.length;
    const check=document.querySelector('[data-scene-review="waves"]');
    if(check)check.disabled=!plan.points.length||!connection.connected;
    badges.replaceChildren();
    plan.points.forEach(([x,y],i)=>{
      const chip=document.createElement('button');
      chip.type='button';chip.dataset.directorPoint=String(i);
      chip.className='point-chip';
      chip.textContent=(i+1)+' · ('+x+', '+y+')';
      chip.title=!manual?'放大查看此落点':i===moving?'取消移动':'移动此落点';
      if (!manual) return badges.append(chip);
      chip.setAttribute('aria-pressed',String(i===moving));
      const group=document.createElement('span'), remove=document.createElement('button');
      group.className='director-point';
      remove.type='button';remove.dataset.directorRemove=String(i);
      remove.title='移除第 '+(i+1)+' 个落点';remove.setAttribute('aria-label',remove.title);
      remove.textContent='×';
      group.append(chip,remove);badges.append(group);
    });
    updateSceneText(map,plan.points);
    view.update(plan.points,moving);
  }

  function directorTerrainMatches(grid,data) {
    if (!data?.ok || !sameObjectWorld(grid,data) || grid.width!==data.width ||
        grid.height!==data.height || data.cells!==grid.width*grid.height) return false;
    return ['front','w2','water'].every(key=>{
      const max=key==='water'?255:65535;
      return Array.isArray(data[key]) && data[key].length===data.cells &&
        data[key].every(n=>Number.isInteger(n) && n>=0 && n<=max);
    });
  }

  async function previewScene() {
    if (!connection.connected || directorBusy) return;
    resetScene('正在读取本局地形…');
    const version=sceneVersion, canvas=sceneControl('canvas'), key=sceneKey(), pid=connection.pid;
    const button=document.querySelector('[data-v2="preview-director"]');
    const current=()=>version===sceneVersion && canvas.isConnected && key===sceneKey() &&
      connection.connected && connection.pid===pid;
    button.disabled=true;
    button.setAttribute('aria-busy','true');
    try {
      const map=await invoke('get_portal_director_grid_map',{max_width:1000,max_height:1000});
      if (!current()) return;
      if (!map?.ok) throw new Error(map?.error||'地形读取失败');
      if (map.pid!==connection.pid || !map.signature || !map.world_session) throw new Error('游戏会话已变化，请重新预览');
      const {width:w,height:h}=map;
      if (![w,h].every(n=>Number.isInteger(n)&&n>0&&n<=1000) || w*h>200000 ||
          map.grid_width!==w || map.grid_height!==h ||
          !Array.isArray(map.rows) || map.rows.length!==h ||
          !map.rows.every(row=>typeof row==='string' && row.length===w && /^[01]+$/.test(row)) ||
          !Array.isArray(map.surface_rows) || map.surface_rows.length!==w ||
          !map.surface_rows.every(row=>Number.isInteger(row)&&row>=-1&&row<h-1))
        throw new Error('地形或地表数据不完整');
      const plan=sceneOptions(map);
      // On small maps the untouched default pair may not fit. Show the map
      // for direct picking, but never silently truncate or submit that pair.
      const defaultPair=!loadedPlan && plan.strategy==='双门夹击' && !sceneControl('x').value &&
        !sceneControl('y').value && sceneControl('radius').value===sceneControl('radius').defaultValue;
      let problem='';
      try { plan.points=directorPoints(plan,map); }
      catch(error) {
        if (!defaultPair) throw error;
        problem=error.message;plan.points=[];
      }
      const layers=await invoke('map_scan',{}).catch(()=>null);
      if (!current()) return;
      const event=directorRuntimeState.event;
      if ((event?.world_session && event.world_session!==map.world_session) ||
          (event?.detail?.signature && event.detail.signature!==map.signature))
        throw new Error('地图已变化，请刷新事件状态并重新预览');
      const colored=directorTerrainMatches(map,layers);
      const view=window.CTWDirectorMap({canvas,grid:map,terrain:colored?layers:null,
        mapPalette,mapViewport,onPick:pickDirectorCell});
      if (!manualDirector() && !problem) {
        sceneControl('x').value=plan.options.center_col;
        sceneControl('y').value=plan.options.center_row;
      }
      state.portalPreview=plan.points;
      state.portalNight=map.phase==='夜晚';
      sceneSnapshot={key:sceneKey(),plan,signature:map.signature,world:map.world_session,pid,canvas,map,view,colored,moving:-1};
      drawScene();
      if (problem) directorHint(problem+'，也可直接点图手选。','error');
      paintDirectorRuntime();
    } catch(error) {
      if (version===sceneVersion && canvas.isConnected) resetScene(String(error?.message||error));
    } finally {
      if (canvas.isConnected && version===sceneVersion) {
        button.removeAttribute('aria-busy');
        button.disabled=!connection.connected;
      }
    }
  }

  function portalPresetEntries() {
    return Object.entries(portalPresetState.value?.presets || {});
  }

  function portalPresetContent() {
    const entries=portalPresetEntries();
    if(!entries.some(([name])=>name===portalPresetSelected))portalPresetSelected=entries[0]?.[0]||'';
    const selected=portalPresetState.value?.presets?.[portalPresetSelected];
    const points=plan=>plan?.points?.map(([x,y])=>'('+x+', '+y+')').join('、')||'';
    const info=plan=>`<div class="portal-summary"><b>${escape(plan.strategy||'指定坐标')} · ${plan.points.length} 个落点 · ${Number(plan.duration)} 秒</b>
        <div class="mono">${escape(points(plan))}</div></div>`;
    const options=entries.map(([name])=>`<option value="${escape(name)}" ${name===portalPresetSelected?'selected':''}>${escape(name)}</option>`).join('');
    const busy=portalPresetState.loading;
    const noPlan=!selected||busy?'disabled':'';
    let current='',valid=false;
    try{const plan=directorPlanFromForm();if(plan.points.length){current=info(plan);valid=true;}}
    catch(e){current=`<p class="help">${escape(e?.message||e)}</p>`;}
    return `<div data-live-director-presets>
      <p class="help">保存落点和持续时间，以后可以在地图上重新预览。载入方案不会直接生成红门。</p>
      <div id="director-preset-status" role="status">${busy?'正在读取已保存的方案…':portalPresetState.error?escape(portalPresetState.error):''}</div>
      <div class="panel-head"><h3>已保存的落点 · ${entries.length}</h3><button type="button" class="textbtn" data-live-director-preset-action="refresh">刷新</button></div>
      <div class="portal-row"><select aria-label="已保存的落点方案" id="director-preset-selected" ${noPlan}>${options||'<option value="">暂无已保存方案</option>'}</select>
        <button type="button" class="btn soft" data-live-director-preset-action="load" ${noPlan}>载入并预览</button></div>
      ${selected?info(selected):''}
      <div class="rule"></div>
      <h3>保存当前设置</h3>
      ${current||'<p class="help">请先在预览地图上选择落点。</p>'}
      <div class="portal-row"><input aria-label="新方案名称" id="director-preset-name" maxlength="40" placeholder="填写方案名，如 营地两侧">
        <button type="button" class="btn primary" data-live-director-preset-action="save" ${valid&&!busy?'':'disabled'}>保存落点</button></div>
      <details class="portal-more"><summary>管理与分享方案</summary>
        <p class="help">选中上方的方案，填写新名称后可以复制或重命名。</p>
        <div class="portal-row">
          <button class="btn small" data-live-director-preset-action="copy" ${noPlan}>另存为</button>
          <button class="btn small" data-live-director-preset-action="rename" ${noPlan}>重命名</button>
          <button class="btn small danger-outline" data-live-director-preset-action="delete" ${noPlan}>删除所选</button>
        </div>
        <p class="help">导出会保存到本机的方案交换文件。导入会合并该文件，并覆盖同名方案。</p>
        <div class="portal-row">
          <button class="btn small" data-live-director-preset-action="export">导出全部</button>
          <button class="btn small" data-live-director-preset-action="import">从文件导入</button>
        </div>
      </details>
    </div>`;
  }

  function paintPortalPresetDialog() {
    const content = document.querySelector('[data-live-director-presets]');
    if (content) content.outerHTML = portalPresetContent();
  }

  function loadPortalPresets(force = false) {
    if (!invoke || portalPresetState.pending) return portalPresetState.pending || Promise.resolve();
    if (!force && portalPresetState.value) return Promise.resolve(portalPresetState.value);
    portalPresetState.loading = true;
    portalPresetState.error = '';
    paintPortalPresetDialog();
    const job = Promise.resolve().then(() => invoke('get_portal_director_presets', {})).then(result => {
      if (!result?.ok) throw new Error(result?.error || '红门落点方案读取失败');
      portalPresetState.value = result;
      return result;
    }).catch(error => {
      portalPresetState.error = String(error?.message || error);
      return null;
    }).finally(() => {
      portalPresetState.loading = false;
      portalPresetState.pending = null;
      paintPortalPresetDialog();
    });
    portalPresetState.pending = job;
    return job;
  }

  function openPortalPresetDialog() {
    dialog('红门落点方案', '<div data-live-director-presets><p class="help">正在读取本地方案目录…</p></div>');
    paintPortalPresetDialog();
    loadPortalPresets();
  }

  function portalPresetName() {
    return String(document.getElementById('director-preset-name')?.value || '').trim();
  }

  function updatePortalPreset(name, plan) {
    const presets = { ...(portalPresetState.value?.presets || {}) };
    presets[name] = plan;
    portalPresetState.value = { ...(portalPresetState.value || { ok: true }), ok: true, count: Object.keys(presets).length, presets };
    portalPresetSelected = name;
  }

  function loadDirectorPlan(plan, name) {
    const points = Array.isArray(plan?.points) ? plan.points : [];
    const options = plan?.options || {};
    const center = points[0] || [0, 0];
    const x = Number.isInteger(options.center_col) ? options.center_col : Number(center[0]);
    const y = Number.isInteger(options.center_row) ? options.center_row : Number(center[1]);
    const setValue = (id, value) => {
      const node = document.getElementById(id);
      if (node && value !== undefined && value !== null) node.value = String(value);
    };
    const strategy = String(plan?.strategy || '指定坐标');
    const select = document.getElementById('director-strategy');
    if (select && ![...select.options].some(option => option.value === strategy)) {
      select.add(new Option(strategy, strategy));
    }
    setValue('director-strategy', strategy);
    setValue('director-x', x);
    setValue('director-y', y);
    setValue('director-radius', options.radius || 1);
    setValue('director-duration', plan?.duration || 60);
    setValue('director-count', options.count || points.length || 1);
    setValue('director-height-strategy', options.height_strategy || '贴合地表');
    state.portalStrategy = strategy;
    if (strategy==='手动选点') sceneControl('manual').value=listPoints(points);
    resetScene();
    loadedPlan={key:sceneKey(),points};
    portalPresetSelected = name || portalPresetSelected;
    document.querySelector('[data-live-director-presets]')?.closest('.dialog-overlay')?.remove();
    if(connection.connected)previewScene();
    toast(`已载入“${name || '未命名'}”，生成前请核对落点`);
  }

  function confirmDirectorScene() {
    if (!directorPreviewReady()) return toast('请先在夜间空闲波次中核对落点');
    const snapshot=sceneSnapshot, {plan}=snapshot;
    const list=plan.points.map(([x,y],i)=>(i+1)+' · ('+x+', '+y+')').join('　');
    dialog('确认生成红门',`<p>将启动本局红门事件，生成 <b>${plan.points.length}</b> 扇红门，持续 <b>${plan.duration}</b> 秒。</p>
      <p class="help director-confirm-list">${escape(plan.strategy)}<br>${escape(list)}</p>
      <div class="inline-buttons"><button type="button" class="btn" data-live-director-cancel>取消</button>
      <button type="button" class="btn primary" data-live-director-confirm>确认启动红门事件</button></div>`);
    const confirm=document.querySelector('[data-live-director-confirm]');
    const overlay=confirm.closest('.dialog-overlay');
    overlay.querySelector('[data-live-director-cancel]').onclick=()=>overlay.remove();
    confirm.onclick=async()=>{
      if (confirm.disabled || !confirm.isConnected) return;
      confirm.disabled=true;
      if (snapshot===sceneSnapshot && directorPreviewReady()) await loadDirectorRuntime(true);
      if (!confirm.isConnected) return;
      overlay.remove();
      if (snapshot!==sceneSnapshot || !directorPreviewReady())
        return toast('落点或本局事件状态已变化，请重新核对');
      return submitDirectorScene();
    };
  }

  async function submitDirectorScene() {
    if(directorBusy) return;
    if(!directorPreviewReady()) return toast('请先在夜间空闲波次中核对落点');
    const snapshot=sceneSnapshot,version=epoch;
    const points=snapshot.plan.points.map(pair=>pair.slice());
    const duration=snapshot.plan.duration;
    directorBusy=true;
    directorHint('正在核对本场红门的位置与生成任务…','pending');
    paintDirectorRuntime();
    try {
      const result=await invoke('spawn_monster_portal',{
        points,duration,expected_signature:snapshot.signature,
        expected_pid:snapshot.pid,expected_world_session:snapshot.world
      });
      if(version!==epoch) return;
      if (!result?.ok) throw Error(result?.error||'红门生成未确认，请先刷新');
      const matched=result.confirmed===true && result.count===points.length &&
        Array.isArray(result.points) && result.points.length===points.length &&
        points.every(([x,y],i)=>result.points[i]?.[0]===x && result.points[i]?.[1]===y);
      const verified=matched && (Number(connection.build)!==27594712 ||
        (result.points_confirmed && result.world_session===snapshot.world &&
         result.signature===snapshot.signature && result.duration_readback===duration));
      if (!verified) throw Error('本场红门的实际位置或时长与预览不一致，请查看当前事件，勿重复生成');
      const message='已生成 '+points.length+' 扇红门，落点已核对，持续 '+duration+' 秒';
      if(snapshot.canvas.isConnected) directorHint(message,'confirmed');
      toast(message);
    } catch(error) {
      if(version===epoch) {
        const message=String(error?.message||error);
        if(snapshot.canvas.isConnected) directorHint(message,'error');
        reportIpc('spawn_monster_portal',message);
      }
    } finally {
      if(version===epoch) await loadDirectorRuntime(true);
      directorBusy=false;
      paintDirectorRuntime();
    }
  }
  function paintDirectorRuntime() {
    if (state.page !== 'world' || (state.v2View && state.v2View !== 'director')) return;
    const {event,loading,error}=directorRuntimeState;
    if (!directorBusy && !loading) document.querySelector('[data-live-wave-time]')?.refreshTime?.();
    text('#director-mode',!connection.connected?'未连接':directorReadOnly()?'本局只读':'夜间生成');
    const preview=document.querySelector('[data-v2="preview-director"]');
    showDirectorMode();
    if (preview && !preview.hasAttribute('aria-busy')) preview.disabled=!connection.connected || directorBusy;
    for (const el of document.querySelectorAll('.director-controls input,.director-controls textarea,.director-controls select,[data-v2="clear-director"],#director-adopt,#director-points button')) {
      el.disabled=directorBusy;
    }
    const detail=event?.ok || partialWaveRead(event) ? event.detail || {} : {};
    const stateNode = document.getElementById('director-event-state');
    const timeNode = document.getElementById('director-countdown');
    const detailNode = document.getElementById('director-event-detail');
    if (!stateNode || !timeNode || !detailNode) return;
    const controls=document.getElementById('director-time-controls');
    const generate=document.querySelector('[data-v2="generate-director"]');
    if (controls) controls.hidden=directorReadOnly();
    if (generate) {
      generate.hidden=directorReadOnly();
      generate.disabled=!directorPreviewReady();
      generate.setAttribute('aria-busy',String(directorBusy));
    }
    const locked=directorLocked(event);
    const end=document.querySelector('[data-v2="end-wave"]');
    if(end) end.disabled=directorReadOnly() || directorBusy || locked || !event?.ok || detail.enabled!==1 ||
      !(detail.portal_count>0 || detail.wave_count>0);
    const actual=document.getElementById('director-actual');
    if(actual) {
      const places=Array.isArray(detail.sites)?detail.sites.map(p=>'('+p.col+', '+p.row+')'):[];
      actual.textContent=places.length?'实际落点 '+places.join(' · '):
        detail.portal_count>0?'正在确认红门位置…':'结束会关闭整场波次和全部活动红门。';
      actual.title=actual.textContent;
    }
    const stats=document.getElementById('director-stats');
    if(stats){
      const known=[27408575,27594712].includes(connection.build);
      stats.hidden=!known;
      const info=document.getElementById('director-end');
      if(info)info.hidden=directorReadOnly();
      const current=known&&event?.read_only===true&&event.pid===connection.pid&&detail.build===connection.build;
      const counts=current?detail.counters:null;
      for(const field of stats.querySelectorAll('[data-wave-stat]')){
        const value=counts?.[field.dataset.waveStat];
        field.textContent=Number.isSafeInteger(value)&&value>=0?String(value):'—';
      }
      text('#director-enabled',!current?'未读取':detail.enabled===1?'已启用':detail.enabled===0?'未启用':'开关未知');
      const sites=document.getElementById('director-sites'),points=detail.sites;
      if(sites){
        const valid=current&&Array.isArray(points)&&points.length===detail.portal_count&&points.length>0&&
          points.every(p=>[p?.col,p?.row].every(v=>Number.isInteger(v)&&v>=0&&v<1000))&&
          new Set(points.map(p=>p.col+','+p.row)).size===points.length;
        const queued=valid&&points.every(p=>Number.isInteger(p.pending)&&p.pending>=0)&&
          points.reduce((n,p)=>n+p.pending,0)===detail.spawn_tasks;
        const lines=valid?points.map(p=>'('+p.col+', '+p.row+')'+(queued?' 待生成 '+p.pending:'')):[];
        const hint='死亡计数随新波次重置。';
        sites.textContent=lines.length?lines.slice(0,2).join(' · ')+(lines.length>2?' 等 '+lines.length+' 处':''):
          current&&detail.portal_count>0?'红门坐标暂未确认。':hint;
        sites.title=[...lines,hint].join('\n');
      }
    }
    const valid=number(detail.countdown) && detail.countdown>=0;
    stateNode.className = 'tag' + (event?.ok && event.state==='进行中' ? ' gold' : '');
    stateNode.textContent = loading && !event ? '正在读取' : event?.ok ? event.state : '未读取';
    timeNode.textContent = valid ? mmss(detail.countdown) : '—';
    const parts=[];
    const namedPhase=[27408575,27501645,27594712].includes(detail.build)&&detail.enabled===1&&['等待下一波','进行中','传送中','撤退中'].includes(event?.state);
    const label=locked?'倒计时已锁定':namedPhase?'阶段剩余':'倒计时';
    text('#director-timer-label',label);
    timeNode.title=valid?label+' '+detail.countdown.toFixed(1)+' 秒':'';
    if (valid && !stats) parts.push(timeNode.title);
    if (Number.isInteger(detail.wave_count) && detail.wave_count>=0) parts.push(`波次实体 ${detail.wave_count}`);
    if (Number.isInteger(detail.portal_count) && detail.portal_count>=0) parts.push(`红门 ${detail.portal_count} 个`);
    if (Number.isInteger(detail.spawn_tasks)&&detail.spawn_tasks>0) parts.push(`生成任务 ${detail.spawn_tasks}`);
    if (locked) parts.push('解除锁定后可调整事件');
    detailNode.textContent = error || parts.join(' · ') || timeNode.title || (loading ? '正在读取红门状态…' : '当前没有可显示的红门状态');
    for (const button of document.querySelectorAll('[data-v2="wave-plus"],[data-v2="wave-lock"],[data-v2="wave-time"]')) {
      const toggle=button.dataset.v2==='wave-lock';
      if (toggle) {
        button.textContent=locked?'解除锁定':'锁定倒计时';
        button.setAttribute('aria-pressed',String(locked));
      }
      button.disabled=directorReadOnly() || directorBusy || !event?.ok ||
        (locked?!toggle:!valid) || !!event?.timer_lock?.pending;
    }
  }

  // An unknown wave state does not invalidate an independent timer reading.
  function partialWaveRead(event) {
    return directorReadOnly() && event?.partial_read===true && event.read_only===true &&
      event.pid===connection.pid && number(event.detail?.countdown) && event.detail.countdown>=0;
  }
  function waveSessionArgs(stateValue = null) {
    const source = stateValue || directorRuntimeState.event || {};
    const detail = source.detail || {};
    const args = {};
    if (Number.isInteger(source?.pid ?? detail?.pid)) args.expected_pid = source.pid ?? detail.pid;
    const worldSession = source?.world_session || detail?.world_session;
    if (typeof worldSession === 'string' && worldSession) {
      args.expected_world_session = worldSession;
    }
    return args;
  }
  function loadDirectorRuntime(force = false) {
    if (!invoke || !connection.connected) return Promise.resolve();
    if (directorRuntimeState.pending && !force) return directorRuntimeState.pending;
    const version=epoch, priorScene=sceneVersion;
    const current=()=>version===epoch && directorRuntimeState.pending===job;
    directorRuntimeState.loading=true;
    directorRuntimeState.error='';
    paintDirectorRuntime();
    const job=Promise.resolve().then(()=>invoke('get_monster_portal_event_state',{})).then(result=>{
      if (!current()) return;
      if (result?.pid!=null && result.pid!==connection.pid) throw new Error('游戏进程已变化，请重新读取红门');
      if ((!result?.ok && !partialWaveRead(result)) || !result.detail) throw new Error(result?.error || '红门状态读取失败');
      if (sceneSnapshot && priorScene===sceneVersion &&
          (result.detail.signature!==sceneSnapshot.signature || result.world_session!==sceneSnapshot.world))
        resetScene('地图已变化或无法确认，请重新预览');
      directorRuntimeState.event=result;
    }).catch(error=>{
      if (!current()) return;
      if (sceneSnapshot && priorScene===sceneVersion) resetScene('本局红门状态不可读，请重新预览');
      directorRuntimeState.event=null;
      directorRuntimeState.error=String(error?.message||error);
    }).finally(()=>{
      if (!current()) return;
      directorRuntimeState.loading=false;
      directorRuntimeState.pending=null;
      paintDirectorRuntime();
    });
    directorRuntimeState.pending=job;
    return job;
  }

  function validWaveCatalog(value) {
    if (!value?.ok || value.read_only !== true || typeof value.game_root!=='string'||!value.game_root||typeof value.source_sha256 !== 'string' ||
        !/^[0-9a-f]{64}$/i.test(value.source_sha256) ||
        !Array.isArray(value.components) || !Array.isArray(value.ratios) ||
        (value.ratios.length ? !/^[0-9a-f]{64}$/.test(value.ratios_sha256) : value.ratios_sha256!==null) ||
        !Array.isArray(value.editable)) return false;
    if (value.components.some(component =>
      !component?.name || !component.file || !/^[0-9a-f]{64}$/i.test(component.sha256 || '') ||
      !Array.isArray(component.fields) || !Array.isArray(component.populations) ||
      component.fields.some(field => !field?.name || typeof field.value !== 'string' ||
        !['integer','number','text'].includes(field.kind)) ||
      component.populations.some(group => !['population','population_transport'].includes(group?.group) ||
        !Array.isArray(group.entries) || group.entries.some(entry =>
          !entry?.monster || typeof entry.weight !== 'number' || !Number.isFinite(entry.weight) || entry.weight <= 0)))) return false;
    return value.ratios.every(ratio =>
      ratio?.name && typeof ratio.weight === 'number' && Number.isFinite(ratio.weight) && ratio.weight > 0 &&
      (ratio.count == null || Number.isInteger(ratio.count) && ratio.count > 0) &&
      (ratio.level == null || Number.isInteger(ratio.level) && ratio.level > 0) &&
      (ratio.exclude_planets == null || typeof ratio.exclude_planets === 'string') &&
      typeof ratio.necessarily === 'boolean');
  }

  function waveCatalogStatus() {
    const {value, loading, error} = waveCatalogState;
    if (loading) return '正在读取本地波次资料…';
    if (error) return `读取失败：${error}`;
    if (!value) return '尚未读取本地波次资料';
    return `已读取 ${value.components.length} 种地图规则 · ${value.ratios.length} 种通用怪物`;
  }

  function waveCatalogContent() {
    const {value, loading} = waveCatalogState;
    if (loading) return '<div id="wave-catalog"><p class="help">正在读取本地 XML 资料并校验来源摘要…</p></div>';
    if (!value) return '<div id="wave-catalog"><p class="help">' + escape(waveCatalogStatus()) + '</p></div>';
    return window.CTWDirectorGuide.catalog({data:value,selected:waveCatalogState.component,escape,status:waveCatalogStatus()});
  }

  function paintWaveCatalogDialog() {
    const content = document.querySelector('[data-live-wave-catalog]');
    if (content) content.innerHTML = waveCatalogContent();
  }

  function loadWaveCatalog() {
    const host=document.querySelector('[data-live-wave-catalog]'),version=localDataState.version;
    const active=()=>host?.isConnected&&waveCatalogState.pending===job;
    waveCatalogState.loading = true;
    waveCatalogState.error = '';
    paintWaveCatalogDialog();
    const job = Promise.resolve().then(() => invoke('get_wave_catalog', {})).then(result => {
      if(!active())return null;
      if(version!==localDataState.version)throw Error('本地来源已切换，请重新打开波次资料。');
      if (!validWaveCatalog(result)) throw new Error(result?.error || '红门资料目录返回格式不完整');
      waveCatalogState.value = result;
      waveCatalogState.component = result.components[0]?.name || '';
      return result;
    }).catch(error => {
      if(!active())return null;
      waveCatalogState.value = null;
      waveCatalogState.error = String(error?.message || error);
      return null;
    }).finally(() => {
      if(!active())return;
      waveCatalogState.loading = false;
      waveCatalogState.pending = null;
      paintWaveCatalogDialog();
    });
    waveCatalogState.pending = job;
    return job;
  }

  function openWaveCatalogDialog() {
    waveCatalogState.value = null;
    waveCatalogState.error = '';
    waveCatalogState.component = '';
    dialog('入侵规则与怪物', '<div data-live-wave-catalog><p class="help">正在读取本地 XML 资料…</p></div>');
    loadWaveCatalog();
  }

  window.addEventListener('change', event => {
    const select = event.target.closest('#wave-catalog-component');
    if (!select) return;
    waveCatalogState.component = select.value;
    paintWaveCatalogDialog();
  }, true);

  window.addEventListener('click', event => {
    const open = event.target.closest('[data-v2="director-presets"]');
    const action = event.target.closest('[data-live-director-preset-action]');
    const refresh = event.target.closest('[data-v2="director-refresh"]');
    const catalog = event.target.closest('[data-v2="wave-catalog"]');
    const waveCopy=event.target.closest('#wave-catalog-copy');
    if(waveCopy&&!waveCopy.disabled&&waveCatalogState.value){
      event.preventDefault();event.stopImmediatePropagation();
      waveCopies.open({component:waveCatalogState.component,back:openWaveCatalogDialog});
      return;
    }
    if (catalog) {
      event.preventDefault();
      event.stopImmediatePropagation();
      openWaveCatalogDialog();
      return;
    }
    if (!open && !action && !refresh) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    if (open) {
      if(directorBusy) return;
      openPortalPresetDialog();
      return;
    }
    if (refresh) {
      loadDirectorRuntime(true);
      return;
    }
    const kind = action.dataset.liveDirectorPresetAction;
    if(action.disabled)return;
    const selected = document.getElementById('director-preset-selected')?.value || portalPresetSelected;
    if (selected) portalPresetSelected = selected;
    const confirm=(key,title)=>{
      if(action.dataset.confirm===key)return true;
      action.dataset.confirm=key;action.textContent=title;return false;
    };
    if(kind==='delete'){
      const expected=portalPresetState.value?.presets?.[selected];
      if(!selected||!expected||!confirm(selected,'确认删除'))return;
      action.disabled=true;
      invoke('remove_portal_director_preset',{name:selected,expected}).then(result=>{
        if(!result?.ok||result.removed!==selected)throw Error(result?.error||'删除结果未确认，请刷新');
        const presets={...portalPresetState.value.presets};delete presets[selected];
        portalPresetState.value={ok:true,presets,count:Object.keys(presets).length};
        portalPresetSelected='';paintPortalPresetDialog();toast('已删除落点方案，当前地图不变');
      }).catch(error=>reportIpc('remove_portal_director_preset',error)).finally(()=>{action.disabled=false;});
      return;
    }
    if(kind==='import'&&!confirm('merge','确认合并并覆盖同名项'))return;

    if (kind === 'refresh') {
      loadPortalPresets(true);
      return;
    }
    if (kind === 'load') {
      const plan = portalPresetState.value?.presets?.[portalPresetSelected];
      if (plan) loadDirectorPlan(plan, portalPresetSelected);
      return;
    }
    if (kind === 'save') {
      const name = portalPresetName();
      if (!name) { toast('请输入方案名称'); return; }
      if(Object.hasOwn(portalPresetState.value?.presets||{},name)&&!confirm(name,'确认覆盖'))return;
      let plan;
      try { plan = directorPlanFromForm(); } catch (error) { toast(error.message); return; }
      action.disabled = true;
      invoke('save_portal_director_preset', {name, plan}).then(result => {
        if (!result?.ok) throw new Error(result?.error || '方案保存失败');
        updatePortalPreset(result.name || name, result.plan || plan);
        paintPortalPresetDialog();
        toast(`已保存红门方案“${result.name || name}”`);
      }).catch(error => reportIpc('save_portal_director_preset', error))
        .finally(() => { action.disabled = false; });
      return;
    }
    if (kind === 'copy' || kind === 'rename') {
      const name = portalPresetName();
      if (!portalPresetSelected || !name) { toast('请选择原方案并填写新名称'); return; }
      const command = kind === 'copy' ? 'copy_portal_director_preset' : 'rename_portal_director_preset';
      const args = kind === 'copy'
        ? {source_name: portalPresetSelected, new_name: name}
        : {old_name: portalPresetSelected, new_name: name};
      action.disabled = true;
      invoke(command, args).then(result => {
        if (!result?.ok) throw new Error(result?.error || '方案操作失败');
        if (kind === 'copy') {
          const plan = result.plan || portalPresetState.value?.presets?.[portalPresetSelected];
          if (plan) updatePortalPreset(result.name || name, plan);
        } else {
          const presets = {...(portalPresetState.value?.presets || {})};
          presets[result.name || name] = presets[portalPresetSelected];
          if (result.name !== portalPresetSelected) delete presets[portalPresetSelected];
          portalPresetState.value = {...(portalPresetState.value || {ok: true}), count: Object.keys(presets).length, presets};
          portalPresetSelected = result.name || name;
        }
        paintPortalPresetDialog();
        toast(kind === 'copy' ? `已复制为“${result.name || name}”` : `已重命名为“${result.name || name}”`);
      }).catch(error => reportIpc(command, error))
        .finally(() => { action.disabled = false; });
      return;
    }
    if (kind === 'export' || kind === 'import') {
      const command = kind === 'export' ? 'export_portal_director_presets' : 'import_portal_director_presets';
      action.disabled = true;
      invoke(command, {}).then(result => {
        if (!result?.ok) throw new Error(result?.error || (kind === 'export' ? '方案导出失败' : '方案导入失败'));
        if (kind === 'import') return loadPortalPresets(true).then(() => result);
        return result;
      }).then(result => {
        toast(kind === 'export' ? `方案已导出：${result.file || '配置目录交换文件'}` : `已导入 ${result.imported || 0} 个红门方案`);
      }).catch(error => reportIpc(command, error))
        .finally(() => { action.disabled = false; });
    }
  }, true);

  window.addEventListener('change', event => {
    if (event.target.id !== 'director-preset-selected') return;
    portalPresetSelected = event.target.value;
    const name = document.getElementById('director-preset-name');
    if (name) name.value = '';
    paintPortalPresetDialog();
  }, true);

  window.addEventListener('click', event => {
    const localRate=event.target.closest('[data-file-rate],[data-rate-copy]');
    if(localRate&&!localRate.disabled){
      event.preventDefault();event.stopImmediatePropagation();
      rateCopies.open({field:localRate.dataset.fileRate});
      return;
    }
    if (event.target.closest('[data-v2="scan-rates"]')) {
      event.preventDefault();
      event.stopImmediatePropagation();
      if (state.page !== 'world' || state.v2View !== 'rates' || !worldControlsWritable()) return;
      loadEnhancements(true);
      return;
    }
    const rateApply = event.target.closest('[data-rate-apply]');
    const rateSwitch = event.target.closest('.rate-row .switch');
    const control = rateApply || rateSwitch;
    if (control) {
      event.preventDefault();
      event.stopImmediatePropagation();
      const source = enhancementState;
      const ctx = worldControlsSession(source);
      if (state.page !== 'world' || state.v2View !== 'rates' || !ctx || source.away || control.disabled) return;
      const row = control.closest('.rate-row');
      const label = row?.querySelector('b')?.textContent?.trim() || rateApply?.dataset.rateApply || '';
      const input = row?.querySelector('[data-rate-value]');
      if (!input) return;
      const key = RATE_KEY_BY_LABEL[input.dataset.rateValue];
      const current = source.features.find(item => item.key === key);
      if (!rateAvailable(current) || current.pending) return;
      const enabled = rateApply ? true : !current.enabled;
      const value = enabled ? input.valueAsNumber : Number(rateText(current.value));
      if (!number(value) || value < 0.01 || value > 1000) {
        toast('倍率需在 0.01～1000 之间');
        return;
      }
      current.pending = true;
      current.pendingEnabled = enabled;
      paintEnhancements(key);
      submitWorldControl(() => source === enhancementState && worldControlsSession(source),
        () => invoke('set_ctw_enhancement', {
          key, value, enabled, expected_pid:ctx.pid, expected_world_session:ctx.world_session
        })).then(result => {
        if (source !== enhancementState) return;
        if (!confirmedRate(result, source, key, enabled, value))
          throw new Error(result?.error || '倍率写入结果未确认，请重新定位倍率');
        Object.assign(current, {state:'installed', enabled:result.enabled, value:result.value});
        delete current.restore_error;
        clearIpcNotice('set_ctw_enhancement');
        if (enabled) delete current.draft;
        toast(enabled ? '已启用 '+label+' ×'+rateText(result.value) : '已关闭 '+label);
      }).catch(error => {
        if (source === enhancementState) reportIpc('set_ctw_enhancement', error);
      }).finally(() => {
        if (source !== enhancementState) return;
        current.pending = false;
        paintEnhancements(key);
      });
      return;
    }
    const directorAction = event.target.closest('[data-v2="preview-director"],[data-v2="clear-director"],[data-v2="generate-director"],[data-v2="end-wave"],[data-v2="wave-plus"],[data-v2="wave-lock"],[data-v2="wave-time"]');
    if (!directorAction) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    const action = directorAction.dataset.v2;
    if (action === 'clear-director') {
      if (directorBusy) return;
      if (manualDirector()) {
        if (sceneSnapshot?.canvas.isConnected && sceneSnapshot.key===sceneKey()) return updateManualScene([]);
        loadedPlan=null;
        sceneControl('manual').value='';
      }
      resetScene();
      return;
    }
    if (action === 'preview-director') {
      previewScene();
      return;
    }
    if (!connection.connected || directorReadOnly() || directorBusy || directorAction.disabled) return;
    if (action === 'generate-director') return confirmDirectorScene();
    if (action === 'end-wave') {
      const eventAtPrompt=directorRuntimeState.event;
      const current = eventAtPrompt?.state || '未读取';
      dialog('结束当前整场红门事件', `<p>将关闭本场全部红门并停止后续出怪。已结束的波次无法恢复。</p><p class="help">当前状态：${escape(current)}</p><button class="btn danger-outline full" data-live-end-wave-confirm>确认结束整场事件</button>`);
      const confirm=document.querySelector('[data-live-end-wave-confirm]');
      if(confirm) confirm.wave=eventAtPrompt;
      return;
    }
    if (action === 'wave-lock') {
      if (directorBusy) return;
      directorBusy=true;
      paintDirectorRuntime();
      Promise.all([
        invoke('get_timer_locks', {}),
        invoke('get_wave_countdown_state', {}),
      ]).then(([locks, countdown]) => {
        const current = locks?.locks?.countdown || {};
        const enabled = !current.enabled;
        const target = Number(countdown?.countdown_seconds);
        if (enabled && (!countdown?.ok || !Number.isFinite(target))) {
          throw new Error(countdown?.error || '当前红门倒计时不可读，无法锁定');
        }
        if (typeof current.enabled!=='boolean') throw new Error('红门锁定状态未确认');
        return setTimerLock(timerContext(locks,enabled?countdown:locks),'countdown',enabled,target);
      }).then(result => {
        if (!result?.ok) throw new Error(result?.error || '红门倒计时锁定失败');
        toast(result.enabled ? `红门倒计时已锁定在 ${Number(result.target).toFixed(1)} 秒` : '红门倒计时已解锁');
      }).catch(error => reportIpc('set_timer_lock', error))
        .finally(async()=>{await loadDirectorRuntime(true);directorBusy=false;paintDirectorRuntime();});
      return;
    }
    if (action === 'wave-plus') {
      const prompted=directorRuntimeState.event;
      directorBusy=true;
      paintDirectorRuntime();
      invoke('get_wave_countdown_state').then(stateValue => {
        const seconds = stateValue?.countdown_seconds;
        if (!stateValue?.ok || !Number.isFinite(seconds)) throw new Error(stateValue?.error || '红门倒计时不可读');
        if (!prompted?.ok || !prompted.world_session || prompted.pid!==stateValue.pid ||
            prompted.world_session!==stateValue.world_session || directorReadOnly())
          throw new Error('世界已变化，请刷新后再增加倒计时');
        return invoke('write_timer', {seconds: seconds + 30, ...waveSessionArgs(prompted)});
      }).then(result => {
        if (result?.ok) toast('红门倒计时已增加 30 秒');
        else reportIpc('write_timer', result?.error || '红门倒计时写入失败');
      }).catch(error => reportIpc('write_timer', error))
        .finally(async()=>{await loadDirectorRuntime(true);directorBusy=false;paintDirectorRuntime();});
      return;
    }
    if (action === 'wave-time') openDirectorTime();
  }, true);

  async function openDirectorTime() {
    const form=sceneControl('time-form'), prompted=directorRuntimeState.event, version=epoch;
    if (!form || directorBusy || !prompted?.ok || directorLocked(prompted)) return;
    const current=()=>{
      const now=directorRuntimeState.event;
      return version===epoch && form.isConnected && connection.connected && !directorReadOnly() &&
        !directorRuntimeState.loading && now?.ok && !directorLocked(now) && prompted.world_session &&
        prompted.pid===connection.pid && prompted.pid===now.pid && prompted.world_session===now.world_session &&
        number(now.detail?.countdown) && now.detail.countdown>=0;
    };
    const stale='本局倒计时不可用、已锁定或世界已变化，请刷新后重新设置';
    directorBusy=true;
    try { await loadDirectorRuntime(true); }
    finally { directorBusy=false; paintDirectorRuntime(); }
    if (!form.isConnected || document.querySelector('.dialog-overlay')) return;
    if (!current()) return toast(stale);
    // Match mmss, including rounding 59.5 seconds up to the next minute.
    const total=Math.round(directorRuntimeState.event.detail.countdown);
    dialog('设置红门倒计时',form.innerHTML);
    const minutes=document.getElementById('wave-time-minutes'), secondsField=document.getElementById('wave-time-seconds');
    const apply=document.querySelector('[data-live-wave-time]'), note=sceneControl('time-feedback');
    minutes.value=String(Math.floor(total/60));
    secondsField.value=String(total%60);
    function validate() {
      const integer=field=>/^[0-9]+$/.test(field.value)?Number(field.value):NaN;
      const m=integer(minutes), s=integer(secondsField);
      const badMinutes=!Number.isSafeInteger(m) || m>1440;
      const badSeconds=!Number.isSafeInteger(s) || s>59 || (m===1440 && s!==0);
      const error=!current()?stale:badMinutes?'分钟需为 0 到 1440 的整数':
        badSeconds?(m===1440?'最多 1440 分 0 秒':'秒数需为 0 到 59 的整数'):'';
      minutes.setAttribute('aria-invalid',String(badMinutes));
      secondsField.setAttribute('aria-invalid',String(badSeconds));
      note.toggleAttribute('data-invalid',!!error);
      const message=error || (m+s===0?'设为 0 分 0 秒可能立即推进波次。':
        '目标 '+mmss(m*60+s)+' · 最多 1440 分 0 秒');
      if (note.textContent!==message) note.textContent=message;
      apply.disabled=!!error || directorBusy;
      return error?null:m*60+s;
    }
    apply.refreshTime=minutes.oninput=secondsField.oninput=validate;
    validate();
    apply.onclick=async()=>{
      if (directorBusy || apply.disabled) return;
      const seconds=validate();
      if (seconds===null) return;
      directorBusy=true;
      apply.disabled=minutes.disabled=secondsField.disabled=true;
      try {
        // Re-read the lock and owner after editing, before using the original session.
        await loadDirectorRuntime(true);
        if (!apply.isConnected || !current()) return;
        const result=await invoke('write_timer', {seconds, ...waveSessionArgs(prompted)});
        if (version!==epoch) return;
        if (!result?.ok) return reportIpc('write_timer', result?.error || '红门倒计时写入失败');
        apply.closest('.dialog-overlay')?.remove();
        toast('红门倒计时已设为 '+Math.floor(seconds/60)+' 分 '+seconds%60+' 秒');
        await loadDirectorRuntime(true);
      } catch(error) {
        if (version===epoch) reportIpc('write_timer',error);
      } finally {
        directorBusy=false;
        if (apply.isConnected) minutes.disabled=secondsField.disabled=false;
        paintDirectorRuntime();
      }
    };
  }

  window.addEventListener('click', event => {
    const button = event.target.closest('[data-live-end-wave-confirm]');
    if (!button) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    if(directorBusy || directorReadOnly()) return;
    directorBusy=true;
    button.disabled = true;
    paintDirectorRuntime();
    const prompted=button.wave;
    invoke('get_monster_portal_event_state',{}).then(now=>{
      const keys=wave=>(wave?.detail?.sites||[]).map(p=>p.col+','+p.row).sort().join('|');
      if(!prompted?.ok || !now?.ok || prompted.pid!==now.pid || prompted.world_session!==now.world_session ||
         prompted.detail?.manager!==now.detail?.manager || prompted.detail?.portal_count!==now.detail?.portal_count ||
         keys(prompted)!==keys(now) || !(now.detail.portal_count>0 || now.detail.wave_count>0))
        throw Error('当前波次已变化，请关闭对话框并刷新后重试');
      return invoke('end_current_monster_portal_event', waveSessionArgs(prompted));
    }).then(result => {
      if (!result?.ok) throw new Error(result?.error || '结束红门事件失败');
      document.getElementById('overlay-root').innerHTML = '';
      toast('本场红门已结束');
      directorHint('本场红门已结束。','ended');
      return loadDirectorRuntime(true);
    }).catch(error => {
      button.disabled = false;
      reportIpc('end_current_monster_portal_event', error);
    }).finally(()=>{directorBusy=false;paintDirectorRuntime();});
  }, true);

  const LIVE_PET_TYPES = [
    ['basilisk_pet', '青蛙人'], ['catowl_pet', '猫头鹰宠物'],
    ['crip_catowl_pet', '骷髅猫头鹰宠物'], ['imp_pet', '小鬼宠物']
  ];
  let structurePlacementPending = false;
  let structurePlacementUnconfirmed = false;
  let structureCatalog = null;
  let structureCatalogPending = false;
  let structureCatalogError = '';
  let structureSelectedFile = null;
  let structureFilter = '', structureCategory = '';
  let liveStructureScan = null;
  let liveStructureEpoch = -1, scanSerial=0, scanPending=false, scanError='';
  let placementSerial=0;

  function currentMapSession(mapRead=resources.map.value) {
    if (!mapRead || !Number.isInteger(mapRead.pid) ||
        typeof mapRead.signature !== 'string' || !mapRead.signature ||
        !/^[a-f0-9]{64}$/.test(mapRead.world_session || '')) return null;
    return {
      expected_pid: mapRead.pid,
      expected_signature: mapRead.signature,
      expected_world_session: mapRead.world_session
    };
  }

  function structureAnchor() {
    const col = document.getElementById('structure-x')?.valueAsNumber;
    const row = document.getElementById('structure-y')?.valueAsNumber;
    return [col,row].every(n => Number.isSafeInteger(n) && n >= 0 && n <= 999999)
      ? {col,row} : null;
  }

  const portalMarkerName=id=>({portal:'主传送门',primal_portal:'原始传送门',prison_door:'监狱门'}[id]||id);
  function showTemplateVariants(host,data,anchor) {
    if (!data.segment_previews?.length) return showTemplatePreview(host,data,anchor);
    host.innerHTML='<div class="segment-controls"><label for="template-variant">查看布局</label><select id="template-variant"></select><span class="help">此处仅供预览，生成时可在地图上选择组合。</span></div><section id="template-variant-body"></section>';
    const menu=host.querySelector('select'), panel=host.querySelector('section');
    menu.add(new Option('原始模板 · 全部分段',''));
    data.segment_previews.forEach((v,i)=>{
      menu.add(new Option(`组合 ${i+1} · ${v.width} × ${v.height} · ${v.cells.length} 格 · ${v.markers.length} 个对象`,String(i)));
    });
    menu.onchange=()=>{
      const selection=menu.value==='' ? data : {...data,...data.segment_previews[Number(menu.value)]};
      const content=document.createElement('div');
      panel.replaceChildren(content);
      try {showTemplatePreview(content,selection,anchor);}
      catch(e) {content.textContent='无法预览 · '+String(e?.message||e);}
    };
    menu.onchange();
  }

  function showTemplatePreview(host, data, anchor) {
    const raw=Array.isArray(data.markers)?data.markers:[];
    const markers=raw.filter(m=>m && typeof m.id==='string' && m.id &&
      Number.isInteger(m.col) && m.col>=0 && m.col<data.width &&
      Number.isInteger(m.row) && m.row>=0 && m.row<data.height);
    const skipped=(Number(data.marker_skipped)||0)+raw.length-markers.length;
    const markerName=m=>m.name||portalMarkerName(m.id);
    const warning=data.marker_error?'对象表不可用 · '+data.marker_error:
      skipped?'已跳过 '+skipped+' 个无效坐标':'';
    const {width, height, cells, resources: dictionary} = data;
    const validId = id => id == null || (Number.isInteger(id) && dictionary?.[id]?.id);
    const seen = new Map();
    if (![width,height].every(n => Number.isInteger(n) && n > 0 && n <= 400)
        || !Array.isArray(cells) || !cells.length) throw new Error('无法读取模板网格');
    let frontCount = 0, innerCount = 0;
    for (const [i,front,inner] of cells) {
      if (!Number.isInteger(i) || i < 0 || i >= width*height || seen.has(i)
          || !validId(front) || !validId(inner) || (front == null && inner == null))
        throw new Error('模板格子或资源字典无效');
      if (front != null) frontCount++;
      if (inner != null) innerCount++;
      seen.set(i,[front,inner]);
    }
    const layers = [['all','组合',cells.length,''],['front','前景',frontCount,'#f2ba69'],['inner','内层',innerCount,'#57b9b4']];
    if (markers.length) layers.push(['objects','对象',markers.length,'#e2d6ff']);
    host.innerHTML = `<div class="row-between">
      <span id="template-summary">${width} × ${height} 格 · ${width*height-cells.length} 格留白</span>
      <div class="chips">${layers.map(([key,label,count,color]) =>
        `<button class="chip" data-template-layer="${key}" aria-pressed="${key==='all'}">${color ? '<i class="template-swatch" style="background:'+color+'"></i>' : ''}${label} ${count}</button>`).join('')}</div></div>
      <div class="template-view"><canvas id="structure-canvas" aria-label="结构格子预览" tabindex="0"></canvas></div>
      <div id="template-tile">指向格子查看资源，方向键可逐格移动。</div>
      <div class="row-between"><span class="help">组合图中前景覆盖内层，留白不计入模板方块。</span>
      <button class="btn soft" data-template-compare>核对地图位置</button></div>
      <div id="template-position" role="status"></div>
      ${markers.length?'<div class="row-between marker-line"><select id="template-marker" aria-label="定位模板对象"></select><span class="help">圆点表示对象锚点，实际归属待核实。</span></div>':''}
      ${warning?'<div class="help" data-marker-warning>'+escape(warning)+'</div>':''}`;
    const canvas = host.querySelector('canvas'), ctx = canvas.getContext('2d');
    const compare = host.querySelector('[data-template-compare]');
    const status = host.querySelector('#template-position');
    const sessionAtOpen = epoch, signature = mapView.signature;
    let layer = 'all', hover = null, overlay = null;
    const draw = () => {
      const frame = canvas.parentElement;
      const scale = Math.min((frame.clientWidth-14)/width,(frame.clientHeight-14)/height,36);
      if (scale <= 0) return;
      const size = Math.max(2,Math.ceil(scale * devicePixelRatio));
      canvas.width = size * width; canvas.height = size * height;
      canvas.style.width = width*scale+'px'; canvas.style.height = height*scale+'px';
      const gap = scale >= 7 ? 1 : 0;
      ctx.fillStyle = '#20313b';
      ctx.fillRect(0,0,canvas.width,canvas.height);
      const square = (i,color) => {
        ctx.fillStyle = color;
        ctx.fillRect((i%width)*size, Math.floor(i/width)*size,size-gap,size-gap);
      };
      if (overlay && layer!=='objects') for (const i of overlay.terrain) square(i,'#40515b');
      if (layer!=='objects') for (const [i,front,inner] of cells) {
        if (layer !== 'inner' && front != null) square(i, '#f2ba69');
        else if (layer !== 'front' && inner != null) square(i, '#57b9b4');
        else continue;
        if (overlay?.outside.has(i)) square(i,'#da665c');
        else if (overlay?.overlap[layer].has(i)) square(i,'#b68cd9');
      }
      if (overlay && layer==='objects') {
        const outside=markers.filter(m=>m.col>=overlay.cols || m.row>=overlay.rows);
        status.textContent=initial+' · 越界对象 '+outside.length+' 个 · 仅核对坐标';
      } else if (overlay) {
        const outside = Array.from(overlay.outside).filter(i => layer === 'all' || seen.get(i)[layer === 'front' ? 0 : 1] != null);
        status.textContent = initial+' · 紫色同层重叠 '+overlay.overlap[layer].size+' 格 · 红色越界 '+outside.length+' 格';
      }
      if (layer==='all' || layer==='objects') for (const marker of markers) {
        const outside=overlay && (marker.col>=overlay.cols || marker.row>=overlay.rows);
        ctx.fillStyle=outside?'#da665c':marker.id==='prison_door'?'#ef9ab9':'#e2d6ff';
        ctx.strokeStyle='#142433';ctx.lineWidth=2;
        ctx.beginPath();ctx.arc((marker.col+.5)*size,(marker.row+.5)*size,size*.37,0,Math.PI*2);
        ctx.fill();ctx.stroke();
      }
      if (hover !== null) {
        ctx.strokeStyle='#fff'; ctx.lineWidth=2;
        ctx.strokeRect(hover%width*size+1,Math.floor(hover/width)*size+1,size-2,size-2);
      }
    };
    const resourceName = id => {
      if (id == null) return '空';
      const row = dictionary[id];
      return row.title && row.title !== row.id ? row.title+' ('+row.id+')' : row.id;
    };
    const inspect = (x,y) => {
      if (x<0 || y<0 || x>=width || y>=height || hover === y*width+x) return;
      hover = y*width+x;
      const [front,inner] = seen.get(hover) || [];
      const target = anchor ? ` → 地图 ${anchor.col+x}, ${anchor.row+y}` : '';
      host.querySelector('#template-tile').textContent = `模板 ${x}, ${y}${target} · 前景 ${resourceName(front)} · 内层 ${resourceName(inner)}`+
        markers.filter(m=>m.col===x && m.row===y).map(m=>' · '+markerName(m)).join('');
      if (menu && (markers[menu.value]?.col!==x || markers[menu.value]?.row!==y)) {
        const i=markers.findIndex(m=>m.col===x && m.row===y);
        menu.value=i<0?'':String(i);
      }
      draw();
    };
    const menu=host.querySelector('#template-marker');
    if (menu) {
      menu.add(new Option('定位对象 · 共 '+markers.length+' 个',''));
      markers.forEach((m,i)=>menu.add(new Option(markerName(m)+' ('+m.col+', '+m.row+')',String(i))));
      menu.onchange=()=>{
        const m=markers[menu.value];
        if (!m) {hover=null;draw();host.querySelector('#template-tile').textContent='指向格子查看资源，方向键可逐格移动。';return;}
        if (layer!=='objects' && layer!=='all') host.querySelector('[data-template-layer="objects"]').click();
        inspect(m.col,m.row);
      };
    }
    canvas.onpointermove = canvas.onclick = event => {
      const box = canvas.getBoundingClientRect();
      inspect(Math.floor((event.clientX-box.left)*width/box.width),Math.floor((event.clientY-box.top)*height/box.height));
    };
    canvas.onkeydown = event => {
      const move = {ArrowUp:[0,-1],ArrowDown:[0,1],ArrowLeft:[-1,0],ArrowRight:[1,0]}[event.key];
      if (!move) return;
      event.preventDefault();
      if (hover===null && layer==='objects') return inspect(markers[0].col,markers[0].row);
      if (hover === null) return inspect(cells[0][0]%width, Math.floor(cells[0][0]/width));
      inspect(hover%width+move[0],Math.floor(hover/width)+move[1]);
    };
    for (const chip of host.querySelectorAll('[data-template-layer]')) chip.onclick = () => {
      layer = chip.dataset.templateLayer;
      for (const other of host.querySelectorAll('[data-template-layer]')) other.setAttribute('aria-pressed', String(other === chip));
      draw();
    };
    const region = anchor && {c0:anchor.col,r0:anchor.row,c1:anchor.col+width-1,r1:anchor.row+height-1};
    const initial = (!region ? '填写列和行后可核对地图位置' :
      `网格范围 ${region.c0}, ${region.r0} → ${region.c1}, ${region.r1}`) + (data.matches_catalog === false ? ' · 本机模板与目录不同' : '');
    status.textContent = data.different_installation ? '模板目录与当前游戏不同，仅显示文件内容。' : initial;
    compare.disabled = !!data.different_installation || !region || !connection.connected;
    compare.onclick = async () => {
      if (data.different_installation || !region || sessionAtOpen !== epoch || !connection.connected) return;
      compare.disabled = true;
      status.textContent = '正在核对地图…';
      overlay = null;
      draw();
      try {
        const result = await invoke('map_read_regions',{regions:[region]});
        if (!host.isConnected || sessionAtOpen !== epoch) return;
        if (!result?.ok) throw new Error(result?.error || '地图不可用');
        if ((result.pid!=null && result.pid!==connection.pid) || !result.signature || (signature && signature !== result.signature)
            || (mapView.signature && mapView.signature !== result.signature))
          throw new Error('地图已变化，请重新选择位置');
        const map = result.regions?.[0];
        if (anchor.col >= result.width || anchor.row >= result.height) throw new Error('锚点超出地图');
        if (!map || map.c0 !== anchor.col || map.r0 !== anchor.row
            || map.cols !== Math.min(width,result.width-anchor.col) || map.rows !== Math.min(height,result.height-anchor.row)
            || ![map.front,map.w2].every(arr => Array.isArray(arr) && arr.length === map.cols*map.rows && arr.every(id => Number.isInteger(id) && id >= 0 && id <= 65535)))
          throw new Error('位置数据不完整，请重新检查');
        const terrain = new Set(), overlap = {all:new Set(),front:new Set(),inner:new Set()}, outside = new Set();
        for (let i=0;i<width*height;i++) {
          const x=i%width,y=Math.floor(i/width), tile=seen.get(i);
          if (x>=map.cols || y>=map.rows) {
            if (tile) outside.add(i);
            continue;
          }
          const j=y*map.cols+x;
          if (map.front[j]!==65535 || map.w2[j]!==65535) terrain.add(i);
          if (tile?.[0]!=null && map.front[j]!==65535) { overlap.front.add(i); overlap.all.add(i); }
          if (tile?.[1]!=null && map.w2[j]!==65535) { overlap.inner.add(i); overlap.all.add(i); }
        }
        overlay = {terrain,overlap,outside,cols:map.cols,rows:map.rows};
        draw();
      } catch (error) {
        if (sessionAtOpen === epoch) status.textContent = initial+' · 位置核对失败 · '+String(error?.message || error);
      } finally { if (sessionAtOpen === epoch) compare.disabled = false; }
    };
    draw();
  }

  window.addEventListener('click', async event => {
    if (event.target.closest('[data-template-anchor]') && validCell(resources.map.value,state.mapCell)) {
      document.getElementById('structure-x').value = state.mapCell.col;
      document.getElementById('structure-y').value = state.mapCell.row;
      return;
    }
    if (!event.target.closest('[data-template-preview]')) return;
    event.preventDefault(); event.stopImmediatePropagation();
    const file = structureSelectedFile;
    const row = structureCatalog?.find(entry => entry.file === file);
    if (!row) return;
    const anchor = structureAnchor();
    dialog(escape(row.name || file),'<section id="template-preview">正在读取本机模板…</section>');
    const host = document.getElementById('template-preview');
    try {
      const result = await invoke('get_structure_preview',{filename:file});
      if (!host.isConnected) return;
      if (!result?.ok || result.file !== file) throw new Error(result?.error || '模板与选择不一致');
      showTemplateVariants(host,result,anchor);
    } catch (error) {
      if (host.isConnected) host.textContent = '无法预览 · '+String(error?.message || error);
    }
  }, true);


  // 两个入口共用文件族、顺序和搜索索引，原始名称、类别和文件名仍供检索和生成使用。
  const structureFamilies = [
    ['远古房间', /^ancient_room_/],
    ['异星房间', /^aliens_room_/],
    ['原始世界', /^primal_/],
    ['矿井房间', /^(?:room|romm)_mine_/],
    ['沙漠与特殊房间', /^(?:room_desert_|room_ancient_four_|stone_eater_room_)/],
    ['传送门与神殿', /^(?:greate_portal|portal[._]|(?:sand_)?temple|ww_(?:portal|(?:bottom_)?temple)_)/],
    ['矿洞与矿脉', /^(?:grotto|mnt_(?:grotto|mine|crystal))/],
    ['工坊与仓储', /^mnt_(?:armory|carpenter|cellar|forge|lab|manuf|melting|shop|store|treas|warehouse)/],
    ['通道与运输', /^(?:mnt_(?:corrid|elev|entrance|pipes|rail|stairs)|tf_(?:left|right)_bridge)/],
    ['墙体与地形', /^(?:mountain\.map|mnt_(?:block|ceiling|corner|dirt|empty|mount|rock|top|wall))/],
    ['山地房间', /^mnt_(?:barr|dining|guard|kitch|live|luxury|room|thron|vip)/],
    ['树冠与树枝', /^ww_[bms]_\d*(?:border_)?(?:crown|branch)/],
    ['树干与树根', /^ww_[bms]_\d*(?:border_)?(?:trunk|root)/],
    ['世界遗迹', /^ww_/],
    ['剧情与场景', /^(?:l1_coop_|evil_|frt_|pandora_|pirate_ship)/],
    ['图纸与测试', /^(?:schema_|exemple_|long_test_room|t\.map$)/]
  ];
  const structureDirectories = new WeakMap();
  function structureDirectory(catalog) {
    if (structureDirectories.has(catalog)) return structureDirectories.get(catalog);
    const groups = new Map(structureFamilies.map(([name]) => [name, []]));
    const byFile = new Map();
    for (const row of catalog) {
      if (typeof row?.file !== 'string' || !row.file.trim()) continue;
      const file = row.file.toLowerCase();
      if (byFile.has(file)) continue;
      const group = structureFamilies.find(([,pattern]) => pattern.test(file))?.[0] || row.category || '未分类';
      if (!groups.has(group)) groups.set(group, []);
      const entry = {row, group, text: [row.name, row.file, row.category, row.fixture_terms].join(' ').toLowerCase(),
        // 目录内同时存在 romm_mine_39 和 room_mine_39，只将二者排在一起。
        sortKey: file.replace(/^romm_mine_/, 'room_mine_')};
      groups.get(group).push(entry);
      byFile.set(file, entry);
    }
    const natural = new Intl.Collator('zh-CN', {numeric:true, sensitivity:'base'});
    const entries = [];
    for (const items of groups.values()) {
      items.sort((a,b) => natural.compare(a.sortKey,b.sortKey) || natural.compare(a.row.file,b.row.file));
      entries.push(...items);
    }
    const directory = {
      entries,
      populate(select) {
        select.replaceChildren(new Option('全部分类 · '+entries.length, ''));
        for (const [group,items] of groups) {
          if (items.length) select.add(new Option(group+' · '+items.length, group));
        }
        select.disabled = !entries.length;
      },
      filter(input, category) {
        const query = input.trim().toLowerCase();
        const exact = query && (byFile.get(query) || byFile.get(query+'.map'));
        if (exact) return !category || exact.group === category ? [exact] : [];
        const pool = category ? groups.get(category) || [] : entries;
        if (!query) return pool;
        const terms = query.split(/\s+/);
        return pool.filter(item => item.group === query || terms.every(term => item.text.includes(term)));
      }
    };
    structureDirectories.set(catalog, directory);
    return directory;
  }
  window.CTWStructureCatalog = structureDirectory;

  function structureRowsHtml(rows) {
    const totals = new Map();
    if (!structureCategory) {
      for (const {group} of rows) totals.set(group, (totals.get(group) || 0) + 1);
    }
    let previous = '';
    return rows.map(({row,group}) => {
      const heading = !structureCategory && previous !== group
        ? `<h4 data-structure-group="${escape(group)}">${escape(group)}<span>${totals.get(group)}</span></h4>` : '';
      previous = group;
      const name = escape(row.name || row.file);
      const file = escape(row.file);
      const size = row.header_ok ? `${escape(row.width)} × ${escape(row.height)}` : '';
      return heading + `<button type="button" class="structure-option" data-live-structure="${file}" aria-pressed="false" ` +
        `title="${name} · ${file}${size ? ' · '+size : ''}"><span>${name}</span><small>${file}</small><em>${size}</em></button>`;
    }).join('');
  }

  function paintStructureCatalog() {
    const list = document.getElementById('structure-catalog');
    if (!list) return;
    const search = document.getElementById('structure-filter');
    if (search && document.activeElement !== search) search.value = structureFilter;
    if (!structureCatalog && !structureCatalogPending && !structureCatalogError) {
      structureCatalogPending = true;
      invoke('get_structure_catalog').then(result => {
        if (!result?.ok || !Array.isArray(result.rows)) throw new Error(result?.error || '结构目录读取失败');
        structureCatalog = result.rows;
      }).catch(error => { structureCatalogError = String(error?.message || error); })
        .finally(() => { structureCatalogPending = false; paintStructureCatalog(); });
    }
    const category = document.getElementById('structure-category');
    const directory = structureCatalog && structureDirectory(structureCatalog);
    if (category && directory && category.disabled) {
      directory.populate(category);
      category.value = structureCategory;
      structureCategory = category.value;
    }
    const rows = directory?.filter(structureFilter, structureCategory) || [];
    const active = structureSelectedFile && rows.find(item => item.row.file === structureSelectedFile);
    const selected = active?.row;
    if (!selected) structureSelectedFile = null;
    const title = document.getElementById('structure-title');
    const summary = document.getElementById('structure-selected');
    const filename = document.getElementById('structure-file');
    const details = document.getElementById('structure-details');
    if (title) title.textContent = selected?.name || '未选择结构';
    if (summary) summary.textContent = selected?.name || '未选择结构';
    if (filename) filename.textContent = selected?.file || '—';
    if (details) setHtml(details, selected
      ? `<div class="detail-key"><span>结构文件</span><b>${escape(selected.file)}</b></div>` +
        `<div class="detail-key"><span>分类</span><b title="${escape(selected.category || active.group)}">${escape(active.group)}</b></div>` +
        `<div class="detail-key"><span>模板网格</span><b>${selected.header_ok ? `${escape(selected.width)} × ${escape(selected.height)}` : '未知'}</b></div>`
      : '请选择结构');
    if (details && selected && Array.isArray(selected.bounds)) {
      const [left,top,right,bottom] = selected.bounds;
      details.insertAdjacentHTML('beforeend',
        `<div class="detail-key"><span>文件边界</span><b>${left}, ${top} → ${right}, ${bottom}</b></div>
         <p class="help">模板含留白。实际占位按地图观测结果判定。</p>`);
    }
    const previewButton = document.querySelector('[data-template-preview]');
    if (previewButton) previewButton.disabled = !selected;
    const anchorButton = document.querySelector('[data-template-anchor]');
    if (anchorButton) anchorButton.hidden = !validCell(resources.map.value,state.mapCell);
    for (const action of ['verify-structure', 'place-structure']) {
      const button = document.querySelector(`[data-v2="${action}"]`);
      if (button) button.disabled = !selected || (action === 'place-structure' &&
        (!(currentObjectBuild()?selected.header_ok:selected.placeable) || !connection.connected || connection.read_only_build || localDataState.value?.different_installation || structurePlacementPending));
    }
    const count = document.getElementById('structure-count');
    const key = JSON.stringify([structureCatalogPending, structureCatalogError, structureFilter, structureCategory, directory?.entries.length]);
    if (list.dataset.renderKey !== key) {
      list.dataset.renderKey = key;
      if (count) count.textContent = directory ? `${rows.length} / ${directory.entries.length}` : '';
      setHtml(list, structureCatalogError
        ? `<div class="help">${escape(structureCatalogError)}</div><button class="btn small" data-structure-retry>重新读取</button>`
        : !directory ? '<div class="help">正在读取结构目录…</div>'
        : rows.length ? structureRowsHtml(rows)
        : '<div class="help">没有匹配的结构</div>');
      list.scrollTop = 0;
      list.dataset.selectedFile = '';
    }
    // 仅切换选中态时保留滚动位置和键盘焦点。
    if (list.dataset.selectedFile !== (structureSelectedFile || '')) {
      const last = list.querySelector('[data-live-structure][aria-pressed="true"]');
      last?.classList.remove('active');
      last?.setAttribute('aria-pressed', 'false');
      const next = selected && list.querySelector(`[data-live-structure="${CSS.escape(selected.file)}"]`);
      next?.classList.add('active');
      next?.setAttribute('aria-pressed', 'true');
      list.dataset.selectedFile = structureSelectedFile || '';
    }
  }

  window.addEventListener('change', event => {
    if (event.target.id !== 'structure-category') return;
    structureCategory = event.target.value;
    paintStructureCatalog();
  }, true);

  window.addEventListener('input', event => {
    if (event.target.id !== 'structure-filter') return;
    event.stopImmediatePropagation();
    structureFilter = event.target.value;
    paintStructureCatalog();
  }, true);

  window.addEventListener('click', event => {
    const selected = event.target.closest('[data-live-structure], [data-structure-retry]');
    if (!selected) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    if (selected.hasAttribute('data-structure-retry')) structureCatalogError = '';
    else structureSelectedFile = selected.dataset.liveStructure;
    paintStructureCatalog();
  }, true);

  let pandoraCatalog = null, pandoraCatalogError = '', pandoraCatalogPending = false;
  let pandoraSelection = null, pandoraFilter = '', pandoraCategory = '';
  let pandoraStatus = null, pandoraStatusEpoch = -1, pandoraStatusVersion = 0;
  let pandoraReading = false, pandoraWriting = false, pandoraTimerUnconfirmed = false;
  let pandoraOverride = null, pandoraOverrideReading = false, pandoraOverrideBusy = false;
  let pandoraOverridePending = null, pandoraReservation = null;
  // This is a local plan. Only an explicit confirmation can apply its first event.
  let pandoraPlan = null, planBusy = false, planError = '', planLimit = 100;
  let pandoraPage = null, pandoraPoll=null, pandoraIdentity='';
  const currentPandora=()=>Number(connection.build)===27594712;
  const noRestartPandora=()=>pandoraStatus?.restart_required===false ||
    [27501645,27594712].includes(Number(connection.build));
  const pandoraWritable=()=>connection.connected && !connection.actual_read_only_build &&
    !connection.read_only_build && connection.writable!==false && pandoraStatus?.read_only!==true;
  function pandoraSessionReady(){
    return !!(pandoraWritable() && pandoraStatusEpoch===epoch && pandoraStatus?.ok &&
      pandoraStatus.pid===connection.pid && /^[a-f0-9]{64}$/.test(pandoraStatus.world_session||''));
  }
  function pandoraIsLocked(){
    const status=resources.locks.value,lock=status?.locks?.pandora;
    return !!timerContext(status,pandoraStatus)&&!!(lock?.enabled||lock?.pending);
  }
  function pandoraTimerReady(){
    return pandoraSessionReady() && !pandoraIsLocked() && !pandoraWriting && !pandoraReading && !pandoraOverrideBusy &&
      !pandoraTimerUnconfirmed && pandoraStatus.chest_exists===false &&
      pandoraStatus.can_set_timer!==false && (!currentPandora() || pandoraStatus.phase==='countdown');
  }
  function schedulePandoraStatus(){
    if(!pandoraPage?.isConnected||!currentPandora()||!connection.connected)return;
    if(pandoraPoll)return;
    pandoraPoll=setTimeout(()=>{
      pandoraPoll=null;
      if(!pandoraPage?.isConnected||!currentPandora()||!connection.connected)return;
      if((!document.hidden || pandoraReservation) && !pandoraOverrideBusy && !pandoraWriting && !pandoraReading &&
        !document.querySelector('[data-live-pandora-confirm],[data-book-confirm]')) readPandoraStatus(false,true);
      else schedulePandoraStatus();
    },pandoraStatus?.chest_exists?2600:1200);
  }
  function eventInCatalog(key) { return pandoraCatalog?.find(row => row.key === key); }
  function canSetPandora() {
    return pandoraSessionReady() && pandoraOverride?.state==='ready' && !pandoraOverrideReading &&
      !pandoraOverrideBusy && !pandoraReading && !pandoraWriting && pandoraStatus.chest_exists===false &&
      pandoraStatus.can_set_next!==false && (!currentPandora() || pandoraStatus.phase==='countdown');
  }
  function pandoraSessionArgs() {
    const args = {};
    if (Number.isInteger(pandoraStatus?.pid)) args.expected_pid = pandoraStatus.pid;
    if (typeof pandoraStatus?.world_session === 'string' && pandoraStatus.world_session) {
      args.expected_world_session = pandoraStatus.world_session;
    }
    return args;
  }
  function pandoraPresetArgs(){
    const args=pandoraSessionArgs();
    if(currentPandora())args.expected_round={generator:pandoraStatus.generator_serial,
      seconds:pandoraStatus.countdown_seconds};
    return args;
  }
  function canBookPandora(){
    return currentPandora() && pandoraSessionReady() && pandoraStatus.phase==='chest' &&
      pandoraStatus.chests?.length===1 && pandoraOverride?.state==='ready' &&
      !pandoraOverrideBusy && !pandoraOverrideReading && !pandoraWriting && !pandoraReading;
  }
  function samePandoraReservation(request){
    return request?.page===pandoraPage && request.page?.isConnected && request.epoch===epoch &&
      pandoraSessionReady() && request.pid===pandoraStatus.pid && request.world===pandoraStatus.world_session &&
      request.generator===pandoraStatus.generator_serial;
  }
  function startPandoraReservation() {
    if (pandoraReservation) {
      pandoraReservation=null;
      paintPandora();
      return;
    }
    const chosen=eventInCatalog(pandoraSelection);
    if(!canBookPandora() || !chosen)return;
    const request={page:pandoraPage,epoch,key:chosen.key,pid:pandoraStatus.pid,
      world:pandoraStatus.world_session,generator:pandoraStatus.generator_serial,
      chest:pandoraStatus.chests[0].serial};
    dialog('开盒后设置预设','<p>下一轮使用 <b>'+escape(chosen.title)+'</b>（'+escape(chosen.key)+'）。</p>'+
      '<p class="help">当前盒子不变。请保持本页打开。在游戏里开盒后，本页检测到新倒计时才会备份并设置事件文件。预设设置后持续有效，直到恢复随机。</p>'+
      '<p class="help">提交前可随时取消预约。切页、关闭工具或换档都会取消尚未提交的预约。</p>'+
      '<button type="button" class="btn primary" data-book-confirm style="margin-top:12px">确认预约</button>');
    const confirm=document.querySelector('[data-book-confirm]');
    if(confirm)confirm.onclick=()=>{
      confirm.closest('.dialog-overlay')?.remove();
      if(!samePandoraReservation(request) || !canBookPandora() ||
          request.chest!==pandoraStatus.chests[0].serial)return toast('当前盒子已变化，请重新确认');
      pandoraReservation=request;
      paintPandora();
    };
  }
  function checkPandoraReservation(){
    const request=pandoraReservation;
    if(!request || pandoraReading || pandoraOverrideBusy || pandoraOverrideReading)return;
    const same=samePandoraReservation(request);
    if(same && pandoraOverride?.state==='ready' && pandoraStatus.phase==='chest' &&
        pandoraStatus.chests.length===1 && pandoraStatus.chests[0].serial===request.chest)return;
    // Consume before the only attempt. Never retry a file operation automatically.
    pandoraReservation=null;
    if(!same || !canSetPandora() || !eventInCatalog(request.key)){
      if(request.page.isConnected)toast('本局或盒子状态变化，已取消预约，未更改事件文件');
      return;
    }
    submitPandoraOperation({action:'force',key:request.key,session:pandoraPresetArgs(),epoch,generator:request.generator});
  }
  window.addEventListener('click',event=>{
    const button=event.target.closest('[data-pandora-defer]');
    if(!button)return;
    event.preventDefault();event.stopImmediatePropagation();
    if(!button.disabled)startPandoraReservation();
  },true);

  async function syncPandoraPlan(keys = null) {
    if (planBusy || pandoraOverrideBusy) return;
    planBusy = true;
    planError = '';
    paintPandoraPlan();
    try {
      const result = keys === null ? await invoke('get_pandora_queue')
        : await invoke('save_pandora_queue', { expected: pandoraPlan, keys });
      if (!result?.ok || !Array.isArray(result.keys)) throw new Error(result?.error || '本地队列读取失败');
      pandoraPlan = result.keys;
      planLimit = result.limit || 100;
    } catch (error) {
      planError = String(error?.message || error) + '。请刷新队列后重试。';
    } finally {
      planBusy = false;
      paintPandoraPlan();
    }
  }
  function paintPandoraPlan() {
    const box = document.getElementById('pandora-plan');
    if (!box) return;
    if (!pandoraPlan && !planBusy && !planError && !pandoraOverrideBusy) {
      syncPandoraPlan();
      return;
    }
    const keys = pandoraPlan || [];
    const busy = planBusy || pandoraOverrideBusy;
    const locked = busy || !pandoraPlan || !!planError;
    text('#pandora-plan-error', planError);
    text('#pandora-plan-size', planBusy ? '同步中…' : pandoraPlan ? keys.length + ' 项' : '未同步');
    document.querySelector('[data-pq="reload"]').disabled = busy;
    document.querySelector('[data-pq="add"]').disabled = locked || !eventInCatalog(pandoraSelection) || keys.length >= planLimit;
    document.querySelector('[data-pq="clear"]').disabled = locked || !keys.length;
    document.querySelector('[data-pq="review"]').disabled = busy || (!eventInCatalog(pandoraSelection)
      && (locked || !keys.length || !keys.every(eventInCatalog)));
    document.querySelector('[data-pq="dispatch"]').disabled = locked || !eventInCatalog(keys[0]) || !canSetPandora();
    const rows = document.getElementById('pandora-plan-rows');
    if (!box.open) return;
    // 浏览器会把 disabled 序列化成 disabled=""。相同数据重刷时保留队列节点、焦点与滚动位置。
    const signature = JSON.stringify([locked, keys.map(key=>[key, eventInCatalog(key)?.title])]);
    if (rows.planSignature === signature) return;
    rows.planSignature = signature;
    setHtml(rows, keys.map((key, i) => {
      const row = eventInCatalog(key);
      const action = (op, title, label, off) =>
        `<button class="btn small" data-pq="${op}" data-index="${i}" aria-label="${title}第 ${i+1} 项" ${locked || off ? 'disabled' : ''}>${label}</button>`;
      return `<div class="pandora-plan-row"><span>${i+1}. ${escape(row?.title || key)}<small>${escape(key)}</small></span>` +
        action('up', '上移', '↑', i === 0) + action('down', '下移', '↓', i === keys.length-1)
        + action('remove', '移除', '移除', false) + '</div>';
    }).join('') || '<p class="help">暂无待设置的事件</p>');
  }
  document.addEventListener('toggle', event => {
    if (event.target.id === 'pandora-plan') paintPandoraPlan();
  }, true);

  function pandoraRehearsal() {
    const selected = eventInCatalog(pandoraSelection);
    const keys = !planError && pandoraPlan?.every(eventInCatalog) ? pandoraPlan.slice() : [];
    if (!selected && !keys.length) return;
    const page = pandoraPage;
    dialog('潘多拉副本预览',`<section id="event-rehearsal">
      <div class="er-bar"><b>${selected ? escape(selected.title || selected.key)+' · '+escape(selected.key) : '未选择单项'}</b>
        <button class="btn soft" id="er-single">预览所选</button>
        <button class="btn primary" id="er-queue">预览队列（${keys.length}）</button></div>
      <div id="er-status" role="status">在临时文件中逐项应用预设，每次还原后再进行下一项。</div>
      <div id="er-table" hidden><table class="v2-table"><thead><tr><th>事件</th><th>权重</th><th>生成条件</th><th>还原</th></tr></thead><tbody></tbody></table></div>
      <div class="er-bar" id="er-export" hidden>
        <span>XML 副本只保留一项</span>
        <select id="er-choice" aria-label="选择要保留的事件" hidden></select>
        <button class="btn soft" id="er-bundle" disabled>暂存到整合</button>
      </div>
      <div id="er-checks" class="help" hidden></div>
      <p class="help">预览后清理临时文件。导出不会移出队列中的任何一项，游戏文件不变，游戏内效果待实测。</p>
    </section>`);
    const host = document.getElementById('event-rehearsal');
    const get = id => host.querySelector('#er-'+id);
    const current = () => host.isConnected && page === pandoraPage && page.isConnected;
    let busy = false;
    let reviewed = [], origin = null;
    const choice = get('choice');
    const selectedDocument = () => {
      if (!current() || busy || origin!==localDataState.version || !choice.value) return null;
      return reviewed[Number(choice.value)]?.document;
    };
    const refreshExport = xmlBundle.link(get('bundle'), selectedDocument, message => get('status').textContent=message);
    choice.onchange = () => refreshExport(busy);
    function controls() {
      get('single').disabled = busy || !selected || selected.key !== pandoraSelection;
      get('queue').disabled = busy || !keys.length || planBusy || !!planError || JSON.stringify(pandoraPlan) !== JSON.stringify(keys);
      refreshExport(busy);
    }
    async function check(queued) {
      if (busy || !current() || get(queued?'queue':'single').disabled) return;
      const requested = queued ? keys : [selected.key];
      reviewed = []; origin = localDataState.version;
      get('export').hidden = choice.hidden = true;
      choice.replaceChildren();
      busy = true; controls();
      get('status').textContent = '正在预览 '+requested.length+' 项，并核对中断恢复和文件冲突…';
      get('status').classList.remove('gold');
      get('checks').hidden = get('table').hidden = true;
      get('table').querySelector('tbody').replaceChildren();
      try {
        const r = await invoke('rehearse_pandora_events',queued ? {expected:keys,event_key:null} : {event_key:selected.key,expected:null});
        if (!current()) return;
        if (!r?.ok) throw Error(r?.error || '副本预览失败');
        if (origin!==localDataState.version) throw Error('本地目录已变化，请重新预览。');
        if (queued && (planError || planBusy || JSON.stringify(pandoraPlan)!==JSON.stringify(keys))
            || !queued && pandoraSelection !== selected.key) throw Error('选择或队列已变化，请重新预览。');
        const hash = x => typeof x==='string' && /^[a-f0-9]{64}$/.test(x);
        if (r.read_only!==true || r.queued!==queued || r.verified_rollback!==true ||
            r.interruption_checked!==true || r.conflict_preserved!==true || !hash(r.source_sha256) ||
            !['embedded','installed'].includes(r.source) || !Number.isSafeInteger(r.bytes) || r.bytes<=0 ||
            !Array.isArray(r.steps) || r.steps.length!==requested.length || r.steps.some((step,i) =>
              step?.key!==requested[i] || !hash(step.copy_sha256) || step.copy_sha256===r.source_sha256 ||
              !Number.isInteger(step.changed) || step.changed<=0 || step.total!==pandoraCatalog.length ||
              !Number.isFinite(step.weight) || step.weight!==Number(eventInCatalog(step.key).original_weight) ||
              !Number.isInteger(step.suppressed) || step.suppressed<0 || step.suppressed>=step.total)) {
          throw Error('预览结果和事件、队列顺序或恢复记录不一致。');
        }
        const hasDocument = r.steps.some(step => step.document!=null);
        if (hasDocument && (r.source!=='installed' || !r.steps.every(step=>{
          const d=step.document,p=d?.project,f=p?.files?.[0],c=p?.changes?.[0];
          return hash(d?.revision) && p?.format==='ctw-pandora-copy/1' && p.fields===step.changed &&
            p.files?.length===1 && f?.file==='data/pandora_events.xml' &&
            f.original===r.source_sha256 && f.copy===step.copy_sha256 && Number.isSafeInteger(f.bytes) && f.bytes>0 &&
            p.changes?.length===1 && c?.file===f.file && c.file_revision===f.original &&
            c.id===step.key && c.index===step.index && pandoraCatalog[c.index]?.key===step.key &&
            c.field==='事件预设' && typeof c.before==='string' && typeof c.after==='string' && c.before!==c.after;
        }))) throw Error('副本清单与预览记录不一致，请重新预览。');
        const location = {air:'空中',ground:'地面',all:'不限'};
        get('table').querySelector('tbody').innerHTML = r.steps.map((s,i) => {
          const conditions = [s.include && '限定 '+s.include,s.exclude && '排除 '+s.exclude].filter(Boolean);
          const place = location[s.place] || s.place || '默认';
          const conditionText = conditions.length ? '解除'+conditions.join('、') : '无额外筛选';
          return `<tr><td>${i+1}. ${escape(eventInCatalog(s.key).title||s.key)}<small>${escape(s.key)}</small></td>
            <td>${s.weight} → 1<small>另有 ${s.suppressed} 项归零</small></td>
            <td>${escape(place)}${s.place==='all'?'':' → 不限'}<small>${escape(conditionText)}</small></td>
            <td class="er-ok">逐字节一致</td></tr>`;
        }).join('');
        get('checks').hidden = get('table').hidden = false;
        get('table').scrollTop = 0;
        get('status').textContent = (r.source==='installed'?'本机事件文件':'内嵌目录')+' · '+r.bytes+' 字节 · '+r.steps.length+' 项已还原';
        get('checks').textContent = '首项中断后可恢复，发现外部改动时保留了冲突文件和恢复记录。原文件 SHA-256 '+r.source_sha256;
        if (hasDocument) {
          reviewed=r.steps;
          choice.hidden=reviewed.length===1;
          if (!choice.hidden) choice.add(new Option('选择队列中的一项…',''));
          reviewed.forEach((s,i)=>choice.add(new Option((i+1)+'. '+eventInCatalog(s.key).title+' · '+s.key,String(i))));
          choice.selectedIndex=0;
          get('export').hidden=false;
        }
      } catch (e) {
        if (current()) {
          get('status').textContent = String(e?.message || e);
          get('status').classList.add('gold');
        }
      } finally { busy = false; if (current()) controls(); }
    }
    get('single').onclick = () => check(false);
    get('queue').onclick = () => check(true);
    controls();
  }

  function submitPandoraOperation(pending,button=null){
    const queued = pending.action === 'dispatch';
    if (pending.action !== 'restore' && (pending.epoch !== epoch || !canSetPandora()
        || pending.session.expected_pid!==pandoraStatus.pid || pending.session.expected_world_session!==pandoraStatus.world_session
        || pending.generator!==pandoraStatus.generator_serial
        || (currentPandora() && pandoraStatus.countdown_seconds>pending.session.expected_round.seconds)
        || (queued && (planBusy || planError || JSON.stringify(pending.expected) !== JSON.stringify(pandoraPlan))))) {
      button?.closest('.dialog-overlay')?.remove();
      toast('游戏状态或队列已变化，请刷新后重新确认');
      return;
    }
    pandoraOverrideBusy = true;
    if(button)button.disabled = true;
    paintPandora();
    const command = queued ? 'apply_pandora_queue_head'
      : pending.action === 'force' ? 'force_pandora_event' : 'restore_pandora_events';
    const args = queued ? { event_key: pending.key, expected: pending.expected, ...pending.session }
      : pending.action === 'force' ? { event_key: pending.key, ...pending.session } : {};
    invoke(command,args).then(result => {
      if (!result?.ok) throw new Error(result?.error || '操作失败');
      if (args.expected_round && (result.pid!==args.expected_pid ||
          result.world_session!==args.expected_world_session || result.target_key!==pending.key ||
          result.generator_serial!==pending.generator || result.restart_required!==false))
        throw new Error('事件文件结果未确认，请刷新预设状态，勿重复设置');
      button?.closest('.dialog-overlay')?.remove();
      if (queued) {
        if (result.queue_error || !Array.isArray(result.queue)) {
          planError = '预设已写入，队列未确认。请刷新核对，勿重复设置。';
        } else pandoraPlan = result.queue;
      }
      toast(escape(result.message || '操作完成'));
    }).catch(error => {
      if (queued) planError = '队首操作未确认，请刷新队列和预设状态后核对。';
      button?.closest('.dialog-overlay')?.remove();
      toast('潘多拉操作失败：' + escape(error?.message || error));
    }).finally(() => {
      pandoraOverrideBusy = false;
      pandoraOverride = null;
      readPandoraOverride();
      paintPandora();
    });
  }

  function confirmPandoraPreset(key, queued) {
    const selected = eventInCatalog(key);
    if (!selected || !canSetPandora()) return;
    pandoraOverridePending = { action: queued ? 'dispatch' : 'force', key, epoch,
      session:pandoraPresetArgs(),generator:pandoraStatus.generator_serial,expected: queued ? pandoraPlan.slice() : null };
    const note = queued ? '预设写入成功后只移出队首这一项。后续事件需要手动设置。' : '';
    dialog(queued ? '设置队首事件' : '设置潘多拉事件预设',
      `<p class="help">将备份游戏目录中的事件文件，调整权重和地图条件。${noRestartPandora()?'倒计时结束时生成的下一个盒子使用此预设，无需重启。':'请在设置后重启游戏。'}恢复随机前，之后的盒子也会使用此预设。${note}</p><p style="margin:14px 0">事件：${escape(selected.title)}（${escape(key)}）</p><button class="btn primary" data-live-pandora-confirm>确认设置</button>`);
  }
  window.addEventListener('click', event => {
    const button = event.target.closest('[data-pq]');
    if (!button || button.disabled) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    const op = button.dataset.pq;
    if (planBusy || pandoraOverrideBusy) return;
    if (op === 'reload') return void syncPandoraPlan();
    if (op === 'review') return pandoraRehearsal();
    if (planError || !pandoraPlan) return;
    const keys = pandoraPlan.slice();
    const i = Number(button.dataset.index);
    if (op === 'dispatch') return confirmPandoraPreset(keys[0], true);
    if (op === 'clear') {
      dialog('清空本地队列', `<p class="help">移除全部 ${keys.length} 个待设置事件，已写入的预设保持不变。</p><button class="btn primary" style="margin-top:14px" data-pq="confirm-clear">确认清空</button>`);
      return;
    }
    if (op === 'confirm-clear') {
      document.getElementById('overlay-root').innerHTML = '';
      keys.length = 0;
    } else if (op === 'add') {
      if (!eventInCatalog(pandoraSelection) || keys.length >= planLimit) return;
      keys.push(pandoraSelection);
      document.getElementById('pandora-plan').open = true;
    } else {
      if (!Number.isInteger(i) || i < 0 || i >= keys.length) return;
      if (op === 'remove') keys.splice(i, 1);
      else if (op === 'up' || op === 'down') {
        const to = i + (op === 'up' ? -1 : 1);
        if (to < 0 || to >= keys.length) return;
        [keys[i], keys[to]] = [keys[to], keys[i]];
      } else return;
    }
    syncPandoraPlan(keys).then(() => {
      const list = document.getElementById('pandora-plan-rows');
      if (!list || planError) return;
      if (op === 'add') list.scrollTop = list.scrollHeight;
      if (op === 'up' || op === 'down') {
        const moved = list.children[i + (op === 'up' ? -1 : 1)];
        moved?.scrollIntoView({ block: 'nearest' });
      }
    });
  }, true);


  function readPandoraOverride() {
    if (pandoraOverrideReading || pandoraOverrideBusy) return;
    pandoraOverrideReading = true;
    paintPandora();
    Promise.resolve().then(() => invoke('get_pandora_override_status')).then(result => {
      pandoraOverride = result?.ok ? result : { ok: false, error: result?.error || '状态读取失败' };
    }).catch(error => { pandoraOverride = { ok: false, error: String(error?.message || error) }; })
      .finally(() => { pandoraOverrideReading = false; checkPandoraReservation(); paintPandora(); });
  }

  // No periodic handler. Each review is bounded and owned by this dialog.
  function openPandoraReview(){
    const at=epoch, pid=connection.pid, build=connection.build;
    if(!connection.connected||!pid||!build||pandoraWriting)return;
    dialog('潘多拉计时复查',`<section id="pt-review">
      <div class="sr-tools"><button class="btn soft" id="pt-start">开始复查</button></div>
      <p class="help" id="pt-message" role="status">连续读取本局倒计时，最多三次。</p>
      <div id="pt-records" hidden></div>
    </section>`);
    const host=document.getElementById('pt-review');
    const el=k=>host.querySelector('#pt-'+k);
    const button=el('start'),message=el('message'),records=el('records');
    const valid=()=>host.isConnected&&at===epoch&&connection.pid===pid&&connection.build===build&&connection.connected;
    const between=(n,lo,hi)=>number(n)&&n>=lo&&n<=hi;
    const seconds=n=>n===null?'—':n<0?'未知':n>0&&n<0.01?'<0.01':Number(n.toFixed(2))+' 秒';
    const labels={first:'首次',unchanged:'未变化',decreased:'减少',restart:'读数回升',chest:'已有盒子',unknown:'读数未确认',expired:'已到零'};
    button.onclick=async()=>{
      if(!valid()||button.disabled)return;
      const target=null;
      records.hidden=true;records.replaceChildren();button.disabled=true;
      message.textContent='正在读取本局生成器和盒子…';
      try{
        const v=await invoke('review_pandora_timer',{pid,build,target});
        if(!valid())return;
        const ensure=ok=>{if(!ok)throw Error('读数或世界会话不一致，请重新复查。');};
        if(!v?.ok)throw Error(v?.error||'无法复查本局倒计时。');
        ensure(v.pid===pid&&v.build===build&&v.read_only===true&&v.executed===false&&v.lock_active===false&&v.target===target&&
          Array.isArray(v.rows)&&v.rows.length>0&&v.rows.length<=3);
        let prior=null,stop='';
        const lines=[];
        for(const row of v.rows){
          ensure(!stop&&row&&between(row.seconds,-1,604800)&&Number.isSafeInteger(row.chests)&&row.chests>=0&&row.chests<=4294967295&&
            Number.isSafeInteger(row.elapsed_ms)&&(prior?row.elapsed_ms>prior.elapsed_ms:row.elapsed_ms===0));
          const event=row.chests?'chest':row.seconds<0?'unknown':row.seconds===0?'expired':!prior?'first':
            row.seconds===prior.seconds?'unchanged':row.seconds>prior.seconds?'restart':'decreased';
          if(['restart','chest','unknown','expired'].includes(event))stop=labels[event];
          ensure(row.event===event&&row.preview===null&&row.projected===null);
          const change=prior&&row.seconds>=0&&row.chests===0&&row.seconds!==prior.seconds?
            ' '+seconds(Math.abs(row.seconds-prior.seconds)):'';
          lines.push([Number((row.elapsed_ms/1000).toFixed(2))+' 秒',seconds(row.seconds),
            labels[event]+(row.chests?' × '+row.chests:change)]);
          prior=row;
        }
        ensure(stop||lines.length===3);
        const heading=['本机用时','本局读数','观察结果'];
        records.innerHTML='<table><thead><tr>'+heading.map(s=>'<th>'+s+'</th>').join('')+'</tr></thead><tbody>'+
          lines.map(r=>'<tr>'+r.map(s=>'<td>'+escape(s)+'</td>').join('')+'</tr>').join('')+'</tbody></table>';
        records.hidden=false;
        message.textContent=stop?stop+'，已停止复查。':'复查完成。本机间隔不代表游戏经过的时间。';
      }catch(e){if(valid())message.textContent=String(e?.message||e);}
      finally{if(valid()){button.disabled=false;button.textContent='重新复查';}}
    };
  }
  window.addEventListener('click',event=>{
    if(event.target.closest('[data-pt-disk]')){
      event.preventDefault();event.stopImmediatePropagation();
      window.CTWPandoraSaves({invoke,dialog,escape,slotLabel});
      return;
    }
    if(!event.target.closest('[data-pt-review]'))return;
    event.preventDefault();
    event.stopImmediatePropagation();
    openPandoraReview();
  },true);

  function readPandoraStatus(userRefresh = false,quiet=false) {
    if (!connection.connected || pandoraReading || pandoraWriting) return;
    const requestEpoch = epoch, version = ++pandoraStatusVersion;
    pandoraReading = true;
    if(!quiet) paintPandora();
    Promise.resolve().then(() => invoke('get_pandora_status')).then(result => {
      if (requestEpoch !== epoch || version !== pandoraStatusVersion) return;
      if (result?.pid!=null && result.pid!==connection.pid) throw new Error('游戏会话变化，请刷新事件状态');
      if (result?.ok && (!number(result.countdown_seconds) || !Number.isSafeInteger(result.chest_count) ||
          result.chest_count<0 || result.chest_exists!==(result.chest_count>0)))
        throw new Error('倒计时或盒子数量不完整，请刷新事件状态');
      if (result?.ok && currentPandora() && (result.build!==connection.build || result.executed!==false ||
          !Number.isSafeInteger(result.generator_serial) || result.generator_serial<=0 ||
          result.pid!==connection.pid || !/^[a-f0-9]{64}$/.test(result.world_session||'') ||
          !Array.isArray(result.chests) || result.chests.length!==result.chest_count ||
          result.chests.some(c=>!Number.isSafeInteger(c?.serial)||c.serial<=0||
            !Number.isSafeInteger(c.col)||c.col<0||!Number.isSafeInteger(c.row)||c.row<0) ||
          result.chest_exists!==(result.phase==='chest') || !['chest','countdown','inactive','spawning'].includes(result.phase) ||
          (result.phase==='countdown' && result.countdown_seconds<=0)))
        throw new Error('潘多拉本局身份或盒子记录不完整，请刷新');
      if(result?.ok && result.world_session){
        const identity=[result.pid,result.world_session,result.generator_serial].join('/');
        if(pandoraIdentity && identity!==pandoraIdentity){
          const seconds=document.getElementById('pandora-seconds');
          if(seconds)seconds.value='';
          pandoraTimerUnconfirmed=false;
        }
        pandoraIdentity=identity;
      }
      pandoraStatus = result;
      if (userRefresh && result?.ok) pandoraTimerUnconfirmed = false;
    }).catch(error => {
      if (requestEpoch === epoch && version === pandoraStatusVersion)
        pandoraStatus = { ok: false, error: String(error?.message || error) };
    }).finally(() => {
      if (version === pandoraStatusVersion) {
        pandoraReading = false;
        checkPandoraReservation();
      }
      paintPandora();
    });
  }

  async function locatePandoraChest(){
    const old=pandoraStatus,version=epoch;
    const current=old?.chests?.find(c=>Number.isSafeInteger(c.col)&&Number.isSafeInteger(c.row));
    if(!current || !old?.world_session)return;
    try {
      const map=await load('map',true);
      if(epoch!==version||!pandoraPage?.isConnected)return;
      const latest=await invoke('get_pandora_status');
      if(epoch!==version||!pandoraPage?.isConnected)return;
      const chest=latest.chests?.find(c=>c.serial===current.serial);
      if(!latest.ok || latest.pid!==old.pid || latest.world_session!==old.world_session ||
          map?.pid!==old.pid || map.world_session!==old.world_session || !validCell(map,chest)){
        readPandoraStatus(true);
        return toast('盒子或地图已变化，请刷新后重新定位');
      }
      navigate('map');
      state.mapZoom=200;
      selectMapCells(chest,chest,true);
    }catch(error){reportIpc('get_pandora_status',error);}
  }

  const playRecord=window.CTWPlayRecord?.({invoke,dialog,escape,
    petName:id=>petName(id),events:()=>pandoraCatalog});
  function paintPandora() {
    const list = document.getElementById('pandora-list');
    if (!list) {
      pandoraReservation=null;
      if (pandoraPoll) clearTimeout(pandoraPoll);
      pandoraPoll=null;
      return;
    }
    if (pandoraPage !== list) {
      pandoraReservation=null;
      pandoraPage = list;
      if(!pandoraReading&&!pandoraWriting) pandoraStatusEpoch=-1;
      if (!planBusy && !pandoraOverrideBusy && !planError) pandoraPlan = null;
      if (!pandoraOverrideBusy && !pandoraOverrideReading) pandoraOverride = null;
    }
    if (!pandoraCatalog && !pandoraCatalogError && !pandoraCatalogPending) {
      pandoraCatalogPending = true;
      Promise.resolve().then(() => invoke('get_pandora_events')).then(result => {
        if (!result?.ok || !Array.isArray(result.events)) throw new Error(result?.error || '目录读取失败');
        pandoraCatalog = result.events;
      }).catch(error => { pandoraCatalogError = String(error?.message || error); })
        .finally(() => { pandoraCatalogPending = false; paintPandora(); });
    }
    if (!pandoraOverride && !pandoraOverrideReading && !pandoraOverrideBusy) readPandoraOverride();
    if (pandoraStatusEpoch !== epoch) {
      pandoraStatusEpoch = epoch;
      pandoraStatus = null;
      pandoraReading = false;
      pandoraStatusVersion++;
      if (connection.connected) readPandoraStatus();
    }
    schedulePandoraStatus();
    const search = document.getElementById('pandora-filter');
    if (document.activeElement !== search) search.value = pandoraFilter;
    const category = document.getElementById('pandora-category');
    const categories = [...new Set((pandoraCatalog || []).map(row => row.category).filter(Boolean))].sort();
    const options = '<option value="">全部分类</option>' + categories.map(value =>
      `<option value="${escape(value)}">${escape(value)}</option>`).join('');
    setHtml(category, options);
    category.value = pandoraCategory;
    const query = pandoraFilter.trim().toLowerCase();
    const rows = (pandoraCatalog || []).filter(row =>
      (!pandoraCategory || row.category === pandoraCategory) &&
      `${row.title || ''} ${row.id || ''} ${row.key || ''}`.toLowerCase().includes(query));
    document.getElementById('pandora-count').textContent = pandoraCatalog ? `${rows.length} / ${pandoraCatalog.length}` : '';
    setHtml(list, pandoraCatalogError
      ? `<div class="empty-state">${escape(pandoraCatalogError)} <button class="btn small" data-live-pandora-retry>重试</button></div>`
      : !pandoraCatalog ? '<div class="empty-state">正在读取目录…</div>'
      : rows.length ? rows.map(row =>
        `<button class="event-row ${row.key === pandoraSelection ? 'selected' : ''}" style="width:100%;text-align:left" data-live-pandora-event="${escape(row.key)}">` +
        `<span class="event-copy"><b>${escape(row.title || row.id)}</b><p>${escape(row.key)} · ${escape(row.source)}</p></span><span class="tag">${escape(row.category)}</span></button>`
      ).join('') : '<div class="empty-state">没有匹配的事件</div>');
    const selected = pandoraCatalog?.find(row => row.key === pandoraSelection);
    document.getElementById('pandora-selected').textContent = selected?.title || '未选择事件';
    document.getElementById('pandora-details').textContent = selected
      ? `${selected.key} · ${selected.category} · 原版权重 ${selected.original_weight} · ${selected.placement}${selected.conditions?.length ? ' · ' + selected.conditions.join('，') : ''}`
      : '选择事件查看详情';
    const overrideState = pandoraOverride?.state;
    const overrideText = {
      ready: !pandoraWritable()?'可编辑本地队列，当前会话无法提交事件。':
        pandoraStatus?.chest_exists?'现有盒子的事件已经确定。可先加入队列，开盒后再设置下一次。':'随机事件 · 未设置预设',
      active: noRestartPandora()?'下一个盒子将使用预设，恢复随机后停止':'预设已写入，恢复随机后需重启游戏',
      prepared: '存在未完成的恢复记录，请先恢复',
      legacy: '存在旧版预设备份，请先恢复',
      conflict: '恢复记录或游戏文件存在冲突，未自动覆盖',
    };
    document.getElementById('pandora-override-status').textContent = pandoraOverrideReading
      ? '正在检查恢复记录…' : pandoraOverride?.error || overrideText[overrideState] || '预设状态未知';
    if (!pandoraOverrideReading && overrideState === 'active' && pandoraOverride.target_key) {
      const key = pandoraOverride.target_key;
      document.getElementById('pandora-override-status').textContent =
        `文件预设：${eventInCatalog(key)?.title || key}（${key}）。${noRestartPandora()?'后续盒子使用此预设，恢复随机后停止。':'设置和恢复后均需重启游戏。'}`;
    }
    const defer=document.querySelector('[data-pandora-defer]');
    const preset=document.querySelector('[data-live-pandora-force]');
    const pending=pandoraReservation;
    const waiting=!!pending || (currentPandora() && pandoraSessionReady() && pandoraStatus.phase==='chest' &&
      pandoraStatus.chests?.length===1 && pandoraOverride?.state==='ready');
    preset.disabled=!selected || !canSetPandora();
    preset.hidden=waiting;
    defer.hidden=!waiting;
    defer.disabled=!pending && (!selected || !canBookPandora());
    defer.textContent=pending?'取消预约':'开盒后设置…';
    if(pending)text('#pandora-override-status','已预约「'+(eventInCatalog(pending.key)?.title||pending.key)+
      '」。请保持本页打开，开盒进入倒计时后设置。');
    else if(waiting)text('#pandora-override-status','现有盒子保持不变。可选定事件，在开盒后设置下一轮。');
    paintPandoraPlan();
    document.querySelector('[data-live-pandora-restore]').disabled =
      !['active', 'prepared', 'legacy'].includes(overrideState) || pandoraOverrideReading || pandoraOverrideBusy;
    document.querySelector('[data-live-pandora-override-refresh]').disabled = pandoraOverrideReading || pandoraOverrideBusy;
    const review=document.querySelector('[data-pt-review]');
    if(review)review.hidden=!connection.connected;
    const status = document.getElementById('pandora-status');
    const hint = document.getElementById('pandora-timer-hint');
    const chests=pandoraStatus?.chests||[];
    const current=chests.find(c=>Number.isSafeInteger(c.col)&&Number.isSafeInteger(c.row));
    const go=document.querySelector('[data-pandora-locate]');
    if(go){go.hidden=!current; go.disabled=!current||pandoraReading||pandoraWriting;}
    const phase=pandoraStatus?.phase;
    status.textContent = !connection.connected ? '游戏未连接'
      : pandoraReading && !pandoraStatus ? '加载中...'
      : !pandoraStatus?.ok ? pandoraStatus?.reason || pandoraStatus?.error || pandoraStatus?.state || '等待读取'
      : pandoraStatus.chest_exists ? (current?.opening?'正在开盒':'等待开盒')+' · '+pandoraStatus.chest_count+' 个盒子'+
          (current?' · 地图格 ('+current.col+', '+current.row+')':'')
      : phase==='spawning'?'正在寻找出生点或生成盒子'
      : phase==='inactive'||pandoraStatus.countdown_seconds<0?'当前没有活动倒计时'
      : '距下一个盒子约 '+pandoraStatus.countdown_seconds.toFixed(1)+' 秒';
    if (pandoraTimerUnconfirmed) status.textContent += ' · 上次写入未确认，请手动刷新';
    if(hint)hint.textContent=pandoraStatus?.chest_exists?'已有盒子时计时暂停，开盒后自动刷新。':
      noRestartPandora()?'输入 0.1 到 604800 秒。倒计时期间可以指定下次事件，无需重启。':'输入 0.1 到 604800 秒。';
    if(connection.play_records)playRecord?.show('pandora',currentPandora() && pandoraStatusEpoch===epoch ? pandoraStatus : null);
    paintLocks();
    document.querySelector('[data-live-pandora-apply]').disabled = !pandoraTimerReady();
    document.getElementById('pandora-seconds').disabled = !pandoraSessionReady() || pandoraIsLocked() ||
      pandoraStatus?.chest_exists || pandoraStatus?.can_set_timer===false || pandoraWriting;
    document.querySelector('[data-live-pandora-refresh]').disabled = !connection.connected || pandoraReading || pandoraWriting;
  }

  window.addEventListener('input', event => {
    if (event.target.id !== 'pandora-filter') return;
    event.stopImmediatePropagation();
    pandoraFilter = event.target.value;
    paintPandora();
  }, true);
  window.addEventListener('change', event => {
    if (event.target.id !== 'pandora-category') return;
    event.stopImmediatePropagation();
    pandoraCategory = event.target.value;
    paintPandora();
  }, true);
  window.addEventListener('click', event => {
    const locate=event.target.closest('[data-pandora-locate]');
    if(locate){
      event.preventDefault();event.stopImmediatePropagation();
      if(!locate.disabled) locatePandoraChest();
      return;
    }
    const button = event.target.closest('[data-live-pandora-event], [data-live-pandora-retry], [data-live-pandora-refresh], [data-live-pandora-apply], [data-live-pandora-override-refresh], [data-live-pandora-force], [data-live-pandora-restore], [data-live-pandora-confirm]');
    if (!button) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    if (button.hasAttribute('data-live-pandora-event')) pandoraSelection = button.dataset.livePandoraEvent;
    else if (button.hasAttribute('data-live-pandora-retry')) pandoraCatalogError = '';
    else if (button.hasAttribute('data-live-pandora-refresh')) readPandoraStatus(true);
    else if (button.hasAttribute('data-live-pandora-override-refresh')) readPandoraOverride();
    else if (button.hasAttribute('data-live-pandora-force')) {
      confirmPandoraPreset(pandoraSelection, false);
    } else if (button.hasAttribute('data-live-pandora-restore')) {
      if (!['active', 'prepared', 'legacy'].includes(pandoraOverride?.state) || pandoraOverrideBusy) return;
      pandoraOverridePending = { action: 'restore' };
      dialog('恢复潘多拉随机事件', '<p class="help">将核对当前文件并恢复预设前的原始内容。若文件已被其他程序修改，将拒绝覆盖。'+(noRestartPandora()?'恢复只影响后续生成的盒子，不改变当前盒子，无需重启。':'恢复后需完全重启游戏。')+'</p><button class="btn primary" style="margin-top:14px" data-live-pandora-confirm>确认恢复</button>');
    } else if (button.hasAttribute('data-live-pandora-confirm')) {
      const pending = pandoraOverridePending;
      if (!pending || pandoraOverrideBusy) return;
      pandoraOverridePending = null;
      submitPandoraOperation(pending,button);
    }
    else {
      const input = document.getElementById('pandora-seconds');
      const seconds = Number(input.value);
      if (!input.value || !Number.isFinite(seconds) || seconds < 0.1 || seconds > 604800) {
        toast('倒计时需在 0.1 至 604800 秒之间');
        return;
      }
      if (!pandoraTimerReady()) return;
      const requestEpoch = epoch, args={seconds,...pandoraSessionArgs()};
      pandoraWriting = true;
      paintPandora();
      Promise.resolve().then(() => invoke('set_pandora_spawn_timer', args)).then(result => {
        if (requestEpoch!==epoch) return;
        if (!result?.ok) {
          pandoraTimerUnconfirmed = result?.retry_safe !== true && result?.unconfirmed !== false;
          toast('倒计时设置失败：' + escape(result?.error || '结果未确认'));
          return;
        }
        if (!number(result.after) || Math.abs(result.after-seconds)>Math.max(0.01,seconds*1e-7) ||
            (currentPandora() && (result.pid!==connection.pid || result.world_session!==pandoraStatus?.world_session || !result.readback_ok)))
          throw Error('计时结果与提交的世界或秒数不一致');
        toast('已将潘多拉倒计时设为 '+Number(result.after.toFixed(2))+' 秒');
      }).catch(error => {
        if(requestEpoch!==epoch) return;
        pandoraTimerUnconfirmed = true;
        toast('倒计时设置失败：' + escape(error?.message || error));
      })
        .finally(() => {
          pandoraWriting = false;
          if (requestEpoch === epoch) { pandoraStatus = null; readPandoraStatus(); }
          paintPandora();
        });
    }
    paintPandora();
  }, true);

  const petPage=()=>state.page==='creatures'&&state.v2View==='pets';

  // 宠物页的内容加载可能失败或仍在等待游戏响应。无论数据状态如何，
  // 顶部页签和侧栏都必须能立即离开，不能让空面板截住导航事件。
  window.addEventListener('click', event => {
    if (!petPage()) return;
    const route = event.target.closest('[data-go],[data-page]');
    if (!route) return;
    const page = route.dataset.go || route.dataset.page;
    if (!page) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    navigate(page, route.dataset.view || '');
  }, true);

  const currentPetGenerationBuild = () => Number(connection.build ?? connection.read_only_build) === 27594712;
  const companionTitles=new Map([['mana_basilisk_pet','法力青蛙人'],['mana_catowl_pet','法力猫头鹰'],['mana_elf_mods','法力精灵']]);
  const petName = id => LIVE_PET_TYPES.find(([key])=>key===id)?.[1] || companionTitles.get(id) || (id && id!=='unknown'?id:'类型未知');
  const petCell = row => Number.isInteger(row.map_col) && Number.isInteger(row.map_row)
    ? {col:row.map_col,row:row.map_row} : null;
  const petCoordinates = row => {
    const cell=petCell(row);
    if (cell) return `地图 ${cell.col}, ${cell.row}`;
    return Number.isFinite(row.x) && Number.isFinite(row.y)
      ? '坐标 '+Number(row.x.toFixed(2))+' / '+Number(row.y.toFixed(2)) : '位置未确认';
  };
  const petView = { world:null, target:null, expanded:false, busy:false, recent:new Map(), message:'', confirmed:false, poll:null };
  const directPets = data => currentPetGenerationBuild() && data?.direct_only===true;
  const petTypeKnown = type => LIVE_PET_TYPES.some(([key])=>key===type);
  const petSerial = pet => Number.isSafeInteger(pet?.serial) && pet.serial>0;
  const knownPetHealth = pet => pet?.hp_state==='verified' && number(pet.hp) && number(pet.hp_max) &&
    pet.hp>=0 && pet.hp_max>0 && pet.hp<=pet.hp_max+0.05;
  const verifiedPet = pet => petSerial(pet) && pet.identity_state==='verified' && petTypeKnown(pet.pet_type) &&
    knownPetHealth(pet) && pet.hp>0;
  const petSession = data => ({pid:data.pid, world_session:data.world_session});
  const petIdentity = pet => ({address:pet.address,serial:pet.serial,pet_type:pet.pet_type});
  const currentPetList = data => directPets(data) && !!liveWorld(data) && Number.isInteger(data.pid) &&
    data.pid>0 && data.ok===true && !data.error && (data.identity_state==null || data.identity_state==='verified') &&
    Array.isArray(data.pets) && data.pet_count===data.pets.length;
  const petReady = data => currentPetList(data) && connection.writable!==false && !data.pending_error;
  // 老版没有 direct_only 和 serial。新版列表不完整时不能退回仅凭地址的旧命令。
  const legacyPetReady = data => data?.ok && !data.direct_only && !currentPetGenerationBuild() &&
    connection.connected && !connection.read_only_build && !connection.actual_read_only_build &&
    connection.writable!==false && (connection.build==null || Number(connection.build)===27501645);
  const validPetTarget = point => Number.isInteger(point?.col) && point.col>=0 &&
    Number.isInteger(point?.row) && point.row>=0;
  const samePetTarget = (a,b) => a===b || (validPetTarget(a) && a.col===b?.col && a.row===b?.row);
  const birthReady = (data,point) => point ? validPetTarget(point) :
    data?.spawn_gate?.explored===true && validPetTarget(data.spawn_gate);
  const birthLabel = point => point ? `地图 (${point.col}, ${point.row})` : '主传送门';
  const petTotal = (data,type) => data.pets.filter(pet=>pet.pet_type===type).length;
  const refillPhases = {watching:'监测中',filling:'补足中',stopping:'正在停止',stopped:'已停止',failed:'补足失败',off:'未启用'};
  const samePetWorld = (a,b) => !!(a?.ok && b?.ok && a.pid===b.pid && a.world_session &&
    a.world_session===b.world_session);
  const matchingPet = (data,expected) => expected && data?.pets?.find(row=>
    row.address===expected.address && row.pet_type===expected.pet_type &&
    (!data.direct_only || (petSerial(expected) && row.serial===expected.serial)));
  const recentPet = (data,pet) => {
    const row=petView.recent.get(pet.address);
    return row && row.pet_type===pet.pet_type && (!data.direct_only ||
      (row.world_session===data.world_session && petSerial(pet) && row.serial===pet.serial));
  };
  const petHidden = (pet, data) => pet.explored===false || (data?.direct_only && pet.explored!==true);

  async function locatePet(index) {
    if (!petPage()) return;
    const source=resources.pets.value;
    const expected=source?.pets?.[Number(index)];
    if (!expected) return toast('宠物列表已变化，请刷新');
    const version=epoch;
    try {
      const data=await load('map',true);
      if (version!==epoch || !petPage()) return;
      const latest=await load('pets',true);
      if (version!==epoch || !petPage()) return;
      const pet=matchingPet(latest,expected);
      const cell=pet && petCell(pet);
      if (!samePetWorld(source,latest) || !samePetWorld(data,latest) || !cell || !validCell(data,cell))
        return toast('宠物或地图已变化，请刷新后重新定位');
      navigate('map');
      state.mapZoom=200;
      selectMapCells(cell,cell,true);
    } catch (error) { reportIpc('map',error); }
  }

  function selectPetTarget(point) {
    petView.target=point;
    petView.message='';
    petView.confirmed=false;
    paintPetControls();
  }

  async function choosePetTarget() {
    const source=resources.pets.value, version=epoch;
    if (!petPage() || petView.busy || !petReady(source)) return;
    dialog('选择宠物出生点','<div id="pet-map-picker"><div class="help">加载中...</div></div>');
    const host=document.getElementById('pet-map-picker');
    const current=()=>version===epoch && petPage() && !petView.busy &&
      petReady(resources.pets.value) && samePetWorld(source,resources.pets.value);
    try {
      const terrain=await invoke('get_pet_spawn_map',{pid:source.pid,world_session:source.world_session});
      if (!host?.isConnected) return;
      if (!current() || !samePetWorld(source,terrain))
        throw Error(terrain?.error || '当前世界已切换，请刷新宠物列表');
      window.CTWPetPlacement.mount(host,terrain,source.spawn_gate,petView.target,point=>{
        if (!host.isConnected) return;
        host.closest('.dialog-overlay')?.remove();
        if (!current()) return toast('当前世界已切换，请刷新后重新选点');
        selectPetTarget(point);
      });
    } catch(error) {
      if (host?.isConnected) host.textContent=String(error?.message || error);
    }
  }

  function petNotice(message, ok=false) {
    petView.message=String(message);
    petView.confirmed=ok;
    toast(escape(petView.message));
  }

  // 对话框持有打开时的快照。确认时重新读取，不能用刷新后相同下标的另一只宠物。
  function assertPetSession(source,version,latest=resources.pets.value) {
    if (version!==epoch || !petPage() || !petReady(latest) || !samePetWorld(source,latest))
      throw Error(resources.pets.error || latest?.error || latest?.pending_error || '宠物列表或本局已变化，请刷新后重新操作');
  }
  async function readCurrentPets(source,version) {
    assertPetSession(source,version);
    const latest=await load('pets',true,true);
    assertPetSession(source,version,latest || null);
    return latest;
  }
  function requirePet(data,expected) {
    const pet=matchingPet(data,expected);
    if (!verifiedPet(pet) || data.pets.some(other=>other!==pet && other.serial===pet.serial))
      throw Error('宠物编号或生命读数已变化，请重新选择宠物');
    return pet;
  }
  function petDialog(title,html,attribute,label,submit) {
    dialog(title,html+
      '<p class="pet-confirm-error" role="alert"></p><div class="pet-confirm-actions">'+
      '<button type="button" class="btn" data-action="close-dialog">取消</button>'+
      `<button type="button" class="btn ${attribute==='data-pet-remove-confirm'?'danger-outline':'primary'}" data-pet-confirm ${attribute}>${label}</button></div>`);
    const button=document.querySelector('[data-pet-confirm]');
    button.submitPet=()=>submit(button);
  }
  async function runPetAction(source,action,button=null) {
    if (petView.busy || !petPage() || (button && (!button.isConnected || button.disabled))) return;
    const version=epoch;
    const overlay=button?.closest('.dialog-overlay');
    const errorBox=overlay?.querySelector('.pet-confirm-error');
    if (button) button.disabled=true;
    petView.busy='action';
    petView.message='';
    petView.confirmed=false;
    paintPetControls();
    try {
      const latest=await readCurrentPets(source,version);
      if (button && !button.isConnected) return;
      const message=await action(latest,version);
      if (message && version===epoch && petPage()) {
        overlay?.remove();
        petNotice(message,true);
      }
    } catch(error) {
      if (version!==epoch || !petPage()) return;
      const message=String(error?.message || error);
      if (errorBox?.isConnected) errorBox.textContent=message;
      petNotice(message);
    } finally {
      if (version===epoch) {
        petView.busy=false;
        paintPetControls();
      }
    }
  }
  function verifyPetReply(result,source,pet) {
    if (result?.ok!==true || result.readback_ok===false)
      throw Error(result?.error || '宠物操作未通过回读，请刷新核对');
    const expected={...petSession(source),...(pet ? petIdentity(pet) : {})};
    if (Object.entries(expected).some(([key,value])=>result[key]!==value))
      throw Error('操作回执与本局或宠物编号不符，请刷新核对');
  }
  function updatePetHealth(source,expected,button=null) {
    const value=button ? document.getElementById('pet-health-target')?.valueAsNumber : expected.hp_max;
    if (!number(value) || value<=0 || value>expected.hp_max) {
      if (button) button.closest('.dialog').querySelector('.pet-confirm-error').textContent=
        `生命值必须大于 0，且不能超过 ${expected.hp_max}。`;
      return;
    }
    return runPetAction(source,async(latest,version)=>{
      const pet=requirePet(latest,expected);
      if (button && value>pet.hp_max) throw Error('生命上限已变化，请重新编辑');
      const target=button ? value : pet.hp_max;
      const result=await invoke('set_pet_health',{...petSession(source),...petIdentity(pet),value:target});
      if (!result?.ok) throw Error(result?.error || '宠物生命未更新');
      const after=await readCurrentPets(source,version);
      verifyPetReply(result,source,pet);
      const refreshed=requirePet(after,pet);
      // 回执有原生回读时优先核对它，刷新时宠物可能已再次受伤。
      const readback=result.after ?? refreshed.hp;
      if (!number(readback) || Math.abs(readback-target)>0.05)
        throw Error('宠物生命回读与目标不符，请核对列表');
      return `${petName(pet.pet_type)} #${pet.serial} 生命已更新`;
    },button);
  }
  function openPetEdit(source,expected) {
    return runPetAction(source,async latest=>{
      const pet=requirePet(latest,expected);
      petDialog('编辑宠物生命 · '+escape(petName(pet.pet_type))+' #'+pet.serial,
        `<p class="pet-confirm-note">${escape(petCoordinates(pet))}</p>
        <label class="field"><span>生命值（大于 0，最高 ${pet.hp_max}）</span>
        <input id="pet-health-target" type="number" step="any" min="0" max="${pet.hp_max}" value="${pet.hp}"></label>`,
        'data-live-pet-health','应用',button=>updatePetHealth(source,pet,button));
    });
  }
  function openPetRemoval(source,expected) {
    const name=petName(expected.pet_type);
    petDialog('确认移除宠物',
      `<p class="pet-confirm-note"><b>${escape(name)} #${expected.serial}</b> · ${escape(petCoordinates(expected))}</p>
       <p class="pet-confirm-note"><strong>危险操作，移除后不可撤销。</strong>若同类自动补足仍开启，数量低于目标时会补回一只新宠物。</p>`,
      'data-pet-remove-confirm','确认移除',button=>runPetAction(source,async(latest,version)=>{
        const pet=requirePet(latest,expected);
        const result=await invoke('remove_pet',{...petIdentity(pet),...petSession(source)});
        if (!result?.ok) throw Error(result?.error || '移除失败，请检查宠物列表');
        const after=await readCurrentPets(source,version);
        if (!samePetWorld(source,result) || result.removed!==true || result.address!==pet.address ||
            result.pet_type!==pet.pet_type || result.serial!==pet.serial ||
            after.pets.some(row=>!petSerial(row) || row.serial===pet.serial))
          throw Error(result.error || '刷新后未能确认原宠物编号已消失，请核对列表，勿重复移除');
        resources.creatures.time=0;
        return `已移除${name} #${pet.serial}`;
      },button));
  }
  function restoreCurrentPets(source) {
    return runPetAction(source,async(latest,version)=>{
      if (!latest.pets.some(verifiedPet)) throw Error('当前没有可恢复的宠物');
      const result=await invoke('heal_all_pets',petSession(source));
      if (!result?.ok) throw Error(result?.error || '全体恢复失败');
      await readCurrentPets(source,version);
      verifyPetReply(result,source);
      return Number.isInteger(result.count) ? `已恢复 ${result.count} 只宠物，跳过 ${result.skipped || 0} 只` :
        '已刷新本局宠物生命';
    });
  }

  function validRefill(rule) {
    return typeof rule?.enabled==='boolean' && Object.hasOwn(refillPhases,rule.phase) &&
      rule.enabled===['watching','filling','stopping'].includes(rule.phase) &&
      Number.isSafeInteger(rule.generated) && rule.generated>=0 &&
      (!rule.enabled || (petTypeKnown(rule.pet_type) && Number.isInteger(rule.target_count) &&
        rule.target_count>=1 && rule.target_count<=20 && (rule.target===null || validPetTarget(rule.target))));
  }
  function paintPetRefill(data) {
    const section=document.querySelector('[data-pet-refill]');
    if (!section) return;
    section.hidden=!directPets(data);
    if (section.hidden) return;
    const rule=data.auto_replenish;
    const ready=petReady(data) && validRefill(rule);
    const enabled=!!rule?.enabled;
    const toggle=section.querySelector('[data-pet-refill-toggle]');
    const input=section.querySelector('#pet-refill-count');
    const type=enabled ? rule.pet_type : document.getElementById('pet-kind')?.value;
    const total=Array.isArray(data.pets) ? petTotal(data,type) : null;
    text('[data-pet-refill-total]',total==null || !type ? '' : `${petName(type)} · 现有 ${total} 只`);
    if (enabled && ready && input.valueAsNumber!==rule.target_count) input.value=String(rule.target_count);
    input.disabled=enabled || !!petView.busy || !ready;
    toggle.disabled=!!petView.busy || !ready || rule?.phase==='stopping' ||
      (!enabled && (!petTypeKnown(type) || !birthReady(data,petView.target)));
    text('[data-pet-refill-toggle]',rule?.phase==='stopping' ? '正在停止…' : enabled ? '停止补足' : '启用补足');
    toggle.setAttribute('aria-pressed',String(enabled));
    const status=section.querySelector('[data-pet-refill-status]');
    const details=[];
    if (validRefill(rule) && rule.phase!=='off') {
      details.push(refillPhases[rule.phase]);
      if (petTypeKnown(rule.pet_type)) {
        details.push(petName(rule.pet_type),`目标 ${rule.target_count} 只`,`已补 ${rule.generated ?? 0} 只`,birthLabel(rule.target));
      }
    }
    if (!ready) details.push(data.error || data.pending_error || '补足状态未确认，请刷新');
    if (rule?.error) details.push(rule.error);
    status.toggleAttribute('data-failed',!ready || !!rule?.error || rule?.phase==='failed');
    text('[data-pet-refill-status]',details.join(' · '));
  }
  document.addEventListener('change',event=>{
    if (event.target.id==='pet-kind' && petPage()) paintPetRefill(resources.pets.value);
  });

  function schedulePetRefresh(immediate=false) {
    const data=resources.pets.value;
    if (!petPage() || !currentPetList(data)) {
      clearTimeout(petView.poll);
      petView.poll=null;
      return;
    }
    if (immediate) clearTimeout(petView.poll);
    else if (petView.poll) return;
    petView.poll=setTimeout(async()=>{
      petView.poll=null;
      if (!petPage() || !currentPetList(resources.pets.value)) return;
      if (!petView.busy && !resources.pets.loading && !document.hidden &&
          !document.querySelector('[data-pet-confirm],#pet-map-picker')) await load('pets',true,true);
      schedulePetRefresh();
    },immediate ? 0 : data.pets.length || data.auto_replenish?.enabled ? 2000 : 6500);
  }
  document.addEventListener('visibilitychange',()=>{
    if (!document.hidden && petPage()) schedulePetRefresh(true);
  });

  function togglePetRefill(source) {
    if (petView.busy || !petReady(source) || !validRefill(source.auto_replenish)) return;
    const rule=source.auto_replenish;
    const enable=!rule.enabled;
    const type=document.getElementById('pet-kind').value;
    const count=document.getElementById('pet-refill-count').valueAsNumber;
    const target=petView.target;
    if (rule.phase==='stopping') return;
    if (enable && (!Number.isInteger(count) || count<1 || count>20))
      return toast('目标总数应为 1 到 20 的整数');
    if (enable && (!petTypeKnown(type) || !birthReady(source,target)))
      return toast('请核对宠物类型和出生点');
    const total=petTotal(source,type);
    const missing=Math.max(0,count-total);
    const submit=button=>runPetAction(source,async(latest,version)=>{
      const current=latest.auto_replenish;
      if (!validRefill(current) || current.enabled!==rule.enabled || current.phase==='stopping' ||
          (!enable && (current.pet_type!==rule.pet_type || current.target_count!==rule.target_count ||
            !samePetTarget(current.target,rule.target))))
        throw Error('自动补足设置已变化，请重新核对');
      if (enable && (!birthReady(latest,target) || !samePetTarget(target,petView.target) ||
          Math.max(0,count-petTotal(latest,type))!==missing))
        throw Error('宠物数量或出生点已变化，请重新确认要补足的数量');
      const args={enabled:enable,...petSession(source)};
      if (enable) Object.assign(args,{pet_type:type,target_count:count,target});
      const result=await invoke('set_pet_replenish',args);
      assertPetSession(source,version);
      const next=result?.auto_replenish;
      if (result?.error || !samePetWorld(source,result) || !validRefill(next) || next.phase==='failed' ||
          (enable ? (!next.enabled || next.pet_type!==type || next.target_count!==count ||
            !samePetTarget(next.target,target)) : (next.enabled && next.phase!=='stopping')))
        throw Error(result?.error || next?.error || '自动补足回执未通过核对，请刷新列表');
      // 启停回执优先于此前发出的列表读取。load 会忽略旧版本的成功、失败和清理回调。
      const entry=resources.pets;
      entry.version++;
      entry.pending=null;
      entry.loading=false;
      entry.value={...entry.value,auto_replenish:next};
      return enable ? `已启用${petName(type)}自动补足` : next.phase==='stopping'?'正在停止自动补足':'已停止自动补足';
    },button);
    if (!enable || !missing) return submit(null);
    petDialog('确认启用自动补足',
      `<p class="pet-confirm-note">${escape(petName(type))}现有 ${total} 只（含未探索），目标 ${count} 只。<b>首次将补足 ${missing} 只</b>。</p>
       <p class="help">出生点 · ${birthLabel(target)}。仅本局有效，换档或退出工具后停止。</p>`,
      'data-pet-refill-confirm','确认启用',submit);
  }

  async function generatePets() {
    if (petView.busy || !petPage()) return;
    const source=resources.pets.value, version=epoch;
    const petType=document.getElementById('pet-kind')?.value;
    const count=Number(document.getElementById('pet-count')?.value);
    if (!Number.isInteger(count) || count<1 || count>20) return toast('生成数量应为 1 到 20 的整数');
    if (!petTypeKnown(petType) || !(petReady(source) || legacyPetReady(source)) || !source.world_session ||
        source.pid!==connection.pid || source.pending_error) return toast('请先刷新当前宠物列表');
    const target=petView.target;
    if (petView.world!==source.world_session || (target && !source.direct_only) ||
        (source.direct_only && !birthReady(source,target)))
      return toast('当前世界或出生点已变化，请重新选择');
    const previous=new Set(source.pets.map(row=>row.address));
    const previousSerials=new Set(source.pets.filter(petSerial).map(row=>row.serial));
    petView.busy='generate';
    petView.confirmed=false;
    petView.message=target ? '正在核对指定位置的新增宠物…' : '正在核对主门附近的新增宠物…';
    petView.recent.clear();
    paintPetControls();
    try {
      const result=await invoke('spawn_direct_pets',{pet_type:petType,count,pid:source.pid,world_session:source.world_session,target});
      if (version!==epoch) return;
      const latest=await load('pets',true,true);
      if (version!==epoch) return;
      const partial=source.direct_only && result?.state==='partial';
      if (!result?.ok && !partial) throw Error(result?.error || '生成结果未确认，请刷新宠物列表');
      if (!samePetWorld(source,latest) || !!source.direct_only!==!!latest.direct_only ||
          (source.direct_only && (!currentPetList(latest) || (result.pid!=null && result.pid!==source.pid) ||
            (result.world_session!=null && result.world_session!==source.world_session))))
        throw Error(result?.error || latest?.pending_error || '本局或宠物列表已变化，无法确认新增宠物，请勿重复生成');
      const rows=Array.isArray(result.results) ? result.results : [];
      const confirmed=new Map();
      const serials=new Set();
      for (const row of rows) {
        const pet=matchingPet(latest,row);
        if (!pet || pet.pet_type!==petType || !(pet.hp>0) || previous.has(row.address)) continue;
        if (source.direct_only) {
          if (row.world_session!==source.world_session || (row.pid!=null && row.pid!==source.pid) ||
              !verifiedPet(pet) ||
              previousSerials.has(row.serial) || serials.has(row.serial) || row.ok===false ||
              pet.explored!==true || !petCell(pet)) continue;
          if (target ? row.spawn_source!=='map_cell' || row.spawn_x!==target.col || row.spawn_y!==target.row
                     : row.spawn_source!=='world_main_gate') continue;
          serials.add(row.serial);
        }
        confirmed.set(row.address,row);
      }
      if (confirmed.size) resources.creatures.time=0;
      if (partial) {
        petView.recent=confirmed;
        const detail=result.error ? ` 收到回执：${result.error}` : '';
        return petNotice(`部分生成，刷新后已确认 ${confirmed.size} 只${petName(petType)}（请求 ${count} 只）。${detail} 请核对列表，勿重复生成`);
      }
      if (confirmed.size!==count || rows.length!==count || result.generated!==count)
        throw Error('游戏已返回结果，刷新后尚未确认全部新宠物。请检查列表，勿重复生成');
      petView.recent=confirmed;
      petNotice(`已生成 ${count} 只${petName(petType)}${source.direct_only?'，出生点 '+rows[0].spawn_x+', '+rows[0].spawn_y:''}`,true);
    } catch(error) {
      if (version===epoch) petNotice(error?.message || error);
    } finally {
      if (version===epoch) {
        petView.busy=false;
        paintPetControls();
      }
    }
  }

  function petCard(pet,index,editable,number) {
    const data=resources.pets.value, direct=directPets(data);
    const recent=recentPet(data,pet);
    const serial=direct ? (petSerial(pet)?'#'+pet.serial:'编号未确认') : '#'+number;
    const region=pet.explored===false?'未探索':pet.explored===true?'已探索':'探索状态未知';
    const known=knownPetHealth(pet);
    const actionable=editable && known && (!direct || verifiedPet(pet));
    const percent=known ? Math.min(100,100*pet.hp/pet.hp_max) : null;
    const position=pet.coords_state==='verified' || pet.map_coords_state==='verified' || pet.spawn_coords_state==='verified'
      ? petCoordinates(pet) : '位置未确认';
    const cell=petCell(pet);
    return `<section class="panel pet-card" data-live-pet="${escape(pet.address)}" data-species="${escape(pet.pet_type)}"${recent?' data-recent':''}>
      <div class="row-between"><h3>${icon('paw')}${escape(petName(pet.pet_type))}</h3><span class="tag">${recent?'刚生成'+(direct?' · '+serial:''):serial}</span></div>
      <div class="row-between pet-point"><p>${position}<small>${region}</small></p>${cell ? `<button class="textbtn" data-pet-locate="${index}" title="更新位置并在工具地图上定位">地图定位 ${icon('target')}</button>` : ''}</div>
      <div class="row-between"><small>生命</small><b>${known ? Number(pet.hp.toFixed(2))+' / '+Number(pet.hp_max.toFixed(2)) : '未确认'}</b></div>
      ${known ? `<div class="progress ${percent>=80?'green':''}"><i style="width:${percent}%"></i></div>` : ''}
      ${actionable ? `<div class="card-footer"><button class="textbtn" data-pet-edit="${index}">编辑生命</button>
        <button class="btn small soft" data-v2="pet-heal-${index}">恢复</button>
        ${direct ? `<button type="button" class="btn small danger-outline" data-pet-remove="${index}">移除</button>` : ''}</div>` : ''}
    </section>`;
  }
  function paintPetControls() {
    schedulePetRefresh();
    const panel=document.querySelector('[data-pet-panel]');
    if (!petPage() || !panel) return;
    const entry=resources.pets;
    const data=entry.value;
    const pets=data?.ok ? data.pets : null;
    const houses=data?.houses;
    const status=!connection.connected ? '请先连接游戏' : entry.error || data?.error || '正在读取…';
    const directOnly=!!data?.direct_only || currentPetGenerationBuild();
    if (data?.ok && petView.world!==data.world_session) {
      document.querySelector('[data-pet-confirm],#pet-map-picker')?.closest('.dialog-overlay')?.remove();
      petView.world=data.world_session;
      petView.target=null;
      petView.expanded=false;
      petView.recent.clear();
      petView.message='';
      petView.confirmed=false;
    }
    if (data?.ok && !petView.busy) {
      for (const [address,row] of petView.recent) {
        if (!matchingPet(data,row)) petView.recent.delete(address);
      }
    }
    const editable=!!(petReady(data) || legacyPetReady(data));
    const canGenerate=editable;
    const gate=data?.spawn_gate;
    const point=directOnly && data?.ok ? petView.target : null;
    const unavailable=petView.busy || !canGenerate || !data?.world_session || !!data?.pending_error;
    const blocked=unavailable || (directOnly && !birthReady(data,point));
    const pick=panel.querySelector('#pet-pick'), reset=panel.querySelector('#pet-gate');
    pick.hidden=!directOnly;
    pick.disabled=unavailable;
    reset.hidden=!point;
    reset.disabled=unavailable;
    panel.toggleAttribute('data-can-edit',editable);
    panel.toggleAttribute('data-direct-only',directOnly);
    panel.querySelector('.pet-houses').hidden=directOnly;
    const heal=document.querySelector('[data-v2="heal-pets"]');
    if (heal) {
      heal.hidden=!editable;
      heal.disabled=!editable || !pets?.length || !!petView.busy || (directOnly && !pets.some(verifiedPet));
      heal.title='恢复本局全部活动宠物，包括未探索区域';
    }
    const optionBlocks=[...panel.querySelectorAll('[data-pet-options]')];
    if (optionBlocks[0]) optionBlocks[0].hidden=!editable || directOnly;
    if (optionBlocks[1]) optionBlocks[1].hidden=!canGenerate && !directOnly;
    const fold=panel.querySelector('[data-pet-fold]');
    const list=(pets||[]).map((pet,index)=>({pet,index,hidden:petHidden(pet,data)}));
    const hidden=list.filter(row=>row.hidden);
    const shown=list.filter(row=>!row.hidden || petView.expanded);
    shown.sort((a,b)=>Number(a.hidden)-Number(b.hidden) ||
      Number(!!recentPet(data,b.pet))-Number(!!recentPet(data,a.pet)));
    if (fold) {
      fold.hidden=!hidden.length;
      fold.setAttribute('aria-expanded',String(petView.expanded));
      const unknown=hidden.filter(row=>row.pet.explored==null).length;
      const detail=[hidden.length>unknown?'未探索 '+(hidden.length-unknown)+' 只':'', unknown?'待确认 '+unknown+' 只':''].filter(Boolean).join(' · ');
      fold.textContent=(petView.expanded?'收起':'展开')+' · '+detail;
    }
    if(connection.play_records)playRecord?.show('pets',currentPetList(data) && pets.every(verifiedPet) ? data : null);
    text('#live-pet-total',pets ? shown.length+' 只' : '—');
    text('#live-house-total',houses ? houses.length+' 座' : '—');
    const empty=label=>'<div class="empty-state" role="status">'+escape(label)+'</div>';
    setTrainingHtml(panel.querySelector('.pet-card-grid'),shown.length ?
      shown.map(({pet,index},i)=>petCard(pet,index,editable && !petView.busy,i+1)).join('') :
      empty(pets?(hidden.length?'已探索区域暂无宠物，可展开查看其他区域':'本局未读到活动宠物'):status));
    text('#pet-birth',point ? `出生点 · 地图 (${point.col}, ${point.row})`
      : gate?.explored===true ? `出生点 · 主传送门 (${gate.col}, ${gate.row})`
      : directOnly ? (data?.ok?'主门位置未确认，请刷新':status) : '');
    const note=panel.querySelector('#pet-generation-note');
    if (note) {
      const issue=entry.error || data?.error || data?.pending_error ||
        (directOnly && data?.ok && !editable ? '当前版本或本局身份未确认，已停用操作' : '');
      const message=issue && petView.confirmed ? '' : petView.message;
      const notice=[...new Set([message,issue].filter(Boolean))].join(' ');
      if (note.textContent!==notice) note.textContent=notice;
      note.dataset.result=petView.busy?'pending':issue?'error':petView.confirmed?'confirmed':message?'error':'';
    }
    for (const el of panel.querySelectorAll('#pet-kind,#pet-count,[data-v2="spawn-pets"]')) el.disabled=!!blocked;
    const submit=panel.querySelector('[data-v2="spawn-pets"]');
    if (submit) {
      submit.setAttribute('aria-busy',String(petView.busy==='generate'));
      setTrainingHtml(submit,petView.busy==='generate'?'正在生成…':icon('plus')+'生成宠物');
    }
    const generated=houses?.filter(h=>h.state==='idle').length;
    const vacant=houses?.filter(h=>h.state==='empty').length;
    text('#pet-house-status',houses?.length ? `已生成 ${generated} 座 · 空闲 ${vacant} 座` : '');
    setTrainingHtml(panel.querySelector('#pet-houses'),houses?.length ? houses.map((row,i)=>
      `<div class="house-reading"><div class="row-between"><b>#${i+1} · ${escape(petName(row.pet_type))}</b>
        <span class="tag">${row.state==='idle'?'已生成':row.state==='empty'?'空闲':'状态未知'}</span></div>
        <small>${petCoordinates(row)}</small></div>`).join('') : empty(houses?'本局未识别到宠物屋':status));
    const limit=resources.petLimit;
    const current=editable && houses?.length && limit.value?.ok && Number.isInteger(limit.value.current_limit)
       ? limit.value.current_limit : null;
    text('#pet-limit-readout',current ?? '—');
    text('#pet-limit-reason',!connection.connected ? '未连接游戏' :
      connection.read_only_build ? (currentPetGenerationBuild() ? '当前版本仅开放原生宠物生成。' : '当前版本只读，尚未核实宠物上限。') :
      !data?.ok ? status : !houses.length ? '需要宠物屋才能读取上限' :
      current==null ? limit.error || '正在读取…' : limit.value.override_enabled?'使用本局设置':'游戏自动设置');
    if (!canGenerate) {
      paintPetRefill(data);
      return;
    }
    const select = document.getElementById('pet-kind');
    if (select && select.dataset.liveOptions !== '1') {
      select.dataset.liveOptions = '1';
      select.innerHTML = LIVE_PET_TYPES.map(([value, label]) => `<option value="${value}">${label}</option>`).join('');
    }
    if(select&&petTypeKnown(petView.pendingKind)){
      select.value=petView.pendingKind;
      petView.pendingKind=null;
    }
    paintPetRefill(data);
    for (const row of panel.querySelectorAll('.toggle-row')) {
      const button=row.querySelector('.switch');
      if (button) button.dataset.livePetRule=row.querySelector('b')?.textContent==='按屋生成'?'house':'infinite';
    }
    const input=document.getElementById('v2-pet-limit');
    if (input && document.activeElement !== input && !input.dataset.draft) input.value=current ?? '';
  }

  // Only the local registration number and an opaque, freshly checked plan
  // token go back to Rust. The map overlay is never an editable selection.
  function locateStructureSite(site,map) {
    const point={col:site.focus_col,row:site.focus_row},b=site.bounds;
    if(!sameObjectWorld(resources.map.value,map)||!validCell(map,point))return toast('地图已变化，请重新定位');
    const lines=Array.from({length:b.height},()=>Array(b.width).fill('0'));
    const expected=[];
    for(const [col,row,bits] of site.cells){
      const x=col-b.col,y=row-b.row,k=row*map.width+col;
      if(x<0||x>=b.width||y<0||y>=b.height)return toast('定位格超出结构范围');
      lines[y][x]=String(bits);
      expected.push([y*b.width+x,bits&1?map.front[k]:null,bits&2?map.w2[k]:null]);
    }
    const overlay={occupied_cells:site.cells.length,siteName:site.name,record_index:site.record_index,
      template_match:{kind:'fixed',bounds:b,layers:lines.map(r=>r.join('')),expected,objects:site.objects}};
    state.mapTool='hand';
    if(!mapActive())navigate('map');
    // Fit the footprint around the real anchor. Keep an empty margin on all sides.
    const dx=Math.max(point.col-b.col,b.col+b.width-1-point.col)+2;
    const dy=Math.max(point.row-b.row,b.row+b.height-1-point.row)+2;
    state.mapZoom=Math.max(100,Math.min(800,Math.floor(Math.min(map.width/dx,map.height/dy)*.43)*100));
    selectMapCells(point,point,true,overlay);
    text('#zoom-label',state.mapZoom+'%');
  }
  function locatePlacedStructure(site,map) {
    const {col,row,width,height,name}=site;
    const cells=site.cells.map(([x,y,f,i])=>[col+x,row+y,(f!=null?1:0)|(i!=null?2:0)]);
    const objects=site.objects.map(o=>({...o,col:o.col+col,row:o.row+row}));
    const distance=([x,y])=>Math.abs(x-col-width/2)+Math.abs(y-row-height/2);
    const center=cells.reduce((a,b)=>a&&distance(a)<=distance(b)?a:b,null);
    if(!center&&!objects.length)return;
    locateStructureSite({bounds:{col,row,width,height},name,objects,cells,
      focus_col:center?.[0]??objects[0].col,focus_row:center?.[1]??objects[0].row},map);
  }
  let openingStructureSites=false;
  window.addEventListener('click',async e=>{
    const trigger=e.target.closest('[data-structure-cleanup],[data-structure-generate],[data-structure-gates]')||
      (currentObjectBuild()&&e.target.closest('[data-v2="place-structure"],[data-v2="activate-structure-portal"]'));
    if(!trigger)return;
    e.preventDefault();e.stopImmediatePropagation();
    if(openingStructureSites||mapToggleBusy||mapBatchBusy||frontEditor.busy()||structurePlacementPending)return;
    if(!connection.connected)return toast('请先进入一个存档世界');
    const gates=trigger.hasAttribute('data-structure-gates')||trigger.dataset.v2==='activate-structure-portal';
    const generate=!gates&&!trigger.hasAttribute('data-structure-cleanup');
    const version=epoch,source=trigger.dataset.structureCleanup||trigger.dataset.structureGenerate||trigger.dataset.structureGates||'list',basePage=state.page,baseTab=state.v2View;
    const prev=trigger.closest('.structure-report')?liveStructureScan:null;
    const cell=source==='map'&&state.mapCell?{col:state.mapCell.col,row:state.mapCell.row}:null;
    const index=source==='report'?Number(trigger.dataset.siteRecord):null;
    const lastLabel=trigger.innerHTML;
    trigger.disabled=true;trigger.textContent='正在读取地图…';openingStructureSites=true;
    try{
      const world=await load('map',true);
      if(version!==epoch||!trigger.isConnected)return;
      if(!world?.ok||!currentMapSession(world)||world.pid!==connection.pid||!sameObjectWorld(world,mapView))
        throw Error(resources.map.error||'地图信息不完整，请刷新后重试');
      if(prev&&!sameObjectWorld(prev,world))throw Error('登记已过期，请重新扫描本局结构');
      const current=()=>version===epoch&&connection.connected&&connection.pid===world.pid&&
        sameObjectWorld(world,mapView)&&sameObjectWorld(world,resources.map.value);
      const canEdit=()=>!!(current()&&objectWritable()&&mapWriteEnabled&&!mapToggleBusy&&!mapBatchBusy&&!frontEditor.busy());
      const enableEdit=async()=>{
        if(canEdit())return true;
        if(!current()||!objectWritable()||mapToggleBusy||mapBatchBusy||frontEditor.busy())return false;
        mapToggleBusy=true;
        try{
          const reply=await invoke('set_map_write_enabled',{enabled:true,...currentMapSession(world)});
          if(!reply?.ok||!reply.write_enabled||!sameObjectWorld(world,reply)||!current()){
            if(reply?.write_enabled&&!current())await invoke('set_map_write_enabled',{enabled:false});
            throw Error(reply?.error||'无法在本局开启地图编辑，请刷新');
          }
          mapWriteEnabled=true;
          mapView.pane='tile';
        }finally{mapToggleBusy=false;paintMapEdit();paintMap();paintSpecialEntities();}
        return canEdit();
      };
      const refresh=async()=>{
        if(version!==epoch||!connection.connected||connection.pid!==world.pid||
           (resources.map.value&&!sameObjectWorld(resources.map.value,world)))return null;
        mapView.room=null;
        resetStructureScan();
        paintStructureScan();
        resources.entities.time=0;
        const fresh=await load('map',true);
        if(!current()||!sameObjectWorld(world,fresh))return null;
        mapPalette.update(fresh);
        if(mapActive()){paintMap();mapViewport.queue();}
        return fresh;
      };
      if(basePage!==state.page||baseTab!==state.v2View||!current())return;
      mapPalette.update(world);
      const common={dialog,escape,invoke,toast,map:world,mapViewport,current,canEdit,
        enableEdit:objectWritable()?enableEdit:null,refresh};
      if(gates){
        if(!currentObjectBuild())return toast('当前版本尚未适配地图选门，请在结构工作台核对');
        const point=cell||state.mapCell;
        await window.CTWStructureGates({...common,mapPalette,
          initialCell:validCell(world,point)?{col:point.col,row:point.row}:null,
          locate:gate=>{
            if(!current()||!validCell(resources.map.value,gate))return toast('地图已变化，请重新选门');
            const spot={col:gate.col,row:gate.row};
            if(!mapActive())navigate('map');
            state.mapTool='hand';
            state.mapZoom=Math.max(400,state.mapZoom||100);
            selectMapCells(spot,spot,true);
            text('#zoom-label',state.mapZoom+'%');
          }});
      }else if(generate){
        if(!currentObjectBuild())return toast('当前版本尚未适配地图选点生成');
        if(!structureCatalog){
          const data=await invoke('get_structure_catalog');
          if(!current()||!trigger.isConnected||basePage!==state.page||baseTab!==state.v2View)return;
          if(!data?.ok||!Array.isArray(data.rows))throw Error(data?.error||'结构目录读取失败');
          structureCatalog=data.rows;
          structureCatalogError='';
        }
        if(source==='creature-ship'&&!structureCatalog.some(r=>r.file==='pirate_ship.map'))
          throw Error('当前游戏未加载海盗船结构。');
        const initialCell=source==='list'?structureAnchor()||state.mapCell:cell;
        await window.CTWStructurePlacer({...common,mapPalette,catalog:structureCatalog,
          filename:source==='creature-ship'?'pirate_ship.map':source==='list'?structureSelectedFile:null,
          initialCell:validCell(world,initialCell)?{col:initialCell.col,row:initialCell.row}:null,
          locate:site=>current()&&locatePlacedStructure(site,resources.map.value)});
      }else{
        await window.CTWStructureCleanup({...common,initialIndex:index,initialCell:cell,
          locate:site=>locateStructureSite(site,resources.map.value)});
      }
    }catch(error){if(version===epoch)toast(error?.message||String(error));}
    finally{openingStructureSites=false;if(trigger.isConnected){trigger.disabled=false;trigger.innerHTML=lastLabel;}}
  },true);

  function structureCellsFromMask(result) {
    if (!result?.mask || result.mask_confidence !== 'exact') return [];
    const cells = [];
    const originCol = Number(result.mask_origin_col);
    const originRow = Number(result.mask_origin_row);
    for (let row = 0; row < result.mask.length; row += 1) {
      const line = result.mask[row] || '';
      for (let col = 0; col < line.length; col += 1) {
        if (line[col] === '1') cells.push([originCol + col, originRow + row]);
      }
    }
    return cells.filter(([col, row]) => Number.isInteger(col) && Number.isInteger(row) && col >= 0 && row >= 0);
  }

  function resetStructureScan() {
    liveStructureEpoch=epoch;
    mapView.room=null;
    liveStructureScan=null;
    scanError='';
    scanPending=false;
    scanSerial++;
    document.querySelector('.structure-report,.room-history:not([data-disk])')?.closest('.dialog-overlay')?.remove();
  }

  const structureFocus=row=>({col:row.focus_col??row.col,row:row.focus_row??row.row});
  const roomMode=row=>row.template_match?.kind==='fixed'?'逐层匹配':'分段匹配';
  function scanMaterialNote(source) {
    if (!source) return '';
    const n=source.materials,d=source.different_cells;
    if (source.state==='grid') return '存档前景和内层与全图一致 · '+n+' 种方块';
    if (source.state==='regional') return '存档与本局相差 '+d+' 格 · 仅核对两层都一致的登记区域';
    if (source.state==='conflict') return '候选存档的方块表或差异位置冲突，已跳过图层匹配';
    if (source.state==='different') return '没有可对照的存档，最接近的地图相差 '+d+' 格';
    return '缺少可核对的存档地图，未使用库存编号推测方块';
  }
  function validScanSource(scan) {
    const ref=scan.material_source;
    if (!ref || !scan.structures.some(row=>row.template_match || row.layer_candidates?.length)) return true;
    return Number.isInteger(ref.materials) && ref.materials>0 &&
      Number.isInteger(ref.matching) && ref.matching>0 && Number.isInteger(ref.different_cells) &&
      (ref.state==='grid' ? ref.different_cells===0 : ref.state==='regional' && ref.different_cells>0);
  }
  function scanLabel(row) {
    const {col,row:y}=structureFocus(row);
    if (row.object_candidate) return escape((row.object_candidate.name||row.object_candidate.file)+' · '+col+', '+y+' · 对象吻合，图层未确认');
    const hints=row.layer_candidates;
    if (hints?.length && !row.template_match) {
      const label=hints.length>1?hints.length+' 个候选':hints[0].matched+'/'+hints[0].total+' 图层接近';
      return escape((row.name||'登记区域')+' · '+col+', '+y+' · '+label);
    }
    const mode={exact:'观测',estimated:'估计',template:roomMode(row)}[row.occupancy_state];
    const count=mode ? mode+' '+row.occupied_cells+' 格' :
      row.occupancy_state==='object-only'?'仅有对象':'范围待确认';
    return escape((row.name||'原生登记区域')+' · '+col+', '+y+' · '+count);
  }

  function paintStructureScan() {
    const list=document.getElementById('live-structure-list');
    if (!list) return;
    if (liveStructureEpoch!==epoch) resetStructureScan();
    const scan=document.querySelector('[data-v2="scan-structures"]');
    scan.disabled=!connection.connected || scanPending || structurePlacementPending;
    const portal=document.querySelector('[data-v2="activate-structure-portal"]');
    portal.disabled=!connection.connected || scanPending || structurePlacementPending ||
      (!currentObjectBuild() && (!!connection.read_only_build || !liveStructureScan?.structures?.some(
        r=>r.linked_objects?.some(o=>o.id==='portal'))));
    if (!liveStructureScan) {
      setHtml(list,'<div class="help">'+escape(scanError || (scanPending?'正在扫描…':connection.connected?'点击扫描读取':'连接游戏后可扫描'))+'</div>');
      return;
    }
    const rows=liveStructureScan.structures;
    setHtml(list,rows.map((item,index)=>
      `<button class="structure-option" data-open-room="${index}"><span>${scanLabel(item)}</span><span class="textbtn">详情</span></button>`
    ).join('')||'<div class="help">当前没有可识别的结构区域</div>');
  }

  const roomColors=['#1b2830','#f0b667','#4ebeb0','#b39ae0'];
  function roomGrid(row) {
    const match=row.template_match, b=match?.bounds;
    const w=b?.width??row.mask_width,h=b?.height??row.mask_height;
    const x=b?.col??row.mask_origin_col,y=b?.row??row.mask_origin_row;
    const lines=match?.layers||row.mask;
    if (![w,h].every(v=>Number.isInteger(v)&&v>0&&v<=400) ||
        ![x,y].every(v=>Number.isInteger(v)&&v>=0) || !Array.isArray(lines) || lines.length!==h ||
        !lines.every(line=>typeof line==='string' && line.length===w && /^[0-3]+$/.test(line))) return null;
    return {x,y,w,h,lines};
  }

  // Recheck anchor identity by type and cell, independently of tile changes.
  function roomEvidence(row) {
    const m=row.template_match||row.object_candidate;
    if (!m || !Array.isArray(m.objects) || !m.objects.length || !Array.isArray(row.linked_objects)) return null;
    const key=o=>JSON.stringify([o.id,o.col,o.row]);
    const keys=m.objects.map(key).sort(), counts=new Map();
    for (const o of row.linked_objects) counts.set(key(o),(counts.get(key(o))||0)+1);
    if (new Set(keys).size!==keys.length || keys.some(k=>counts.get(k)!==1)) return null;
    const identities=keys.map(k=>{
      const object=row.linked_objects.find(o=>key(o)===k);
      return row.session_anchors ? object.instance_key : object.address??null;
    });
    if (row.session_anchors && (identities.some(v=>typeof v!=='string' || !/^[0-9a-f]{16}$/.test(v)) ||
        new Set(identities).size!==identities.length)) return null;
    const b=m.bounds||{}, p=structureFocus(row);
    return JSON.stringify([!!row.session_anchors,!!row.template_match,m.record_index,m.kind,m.file,m.variant,
      b.col,b.row,b.width,b.height,p.col,p.row,keys,identities,m.layers,m.expected]);
  }

  // Compare the independent objects in the candidate registrations only.
  // Tokens stay in memory and are never part of a template or export.
  function candidateEvidence(row) {
    const candidates=row.layer_candidates;
    if (!Array.isArray(candidates) || !candidates.length || !Array.isArray(row.linked_objects) || row.template_match) return null;
    const regions=candidates.map(c=>c.bounds);
    const objects=row.linked_objects.filter(o=>regions.some(b=>!b ||
      (o.col>=b.col && o.col<b.col+b.width && o.row>=b.row && o.row<b.row+b.height)));
    if (row.session_anchors && (objects.some(o=>typeof o.instance_key!=='string' || !/^[0-9a-f]{16}$/.test(o.instance_key)) ||
        new Set(objects.map(o=>o.instance_key)).size!==objects.length)) return null;
    const identities=objects.map(o=>JSON.stringify([o.id,o.col,o.row,row.session_anchors?o.instance_key:null])).sort();
    const anchor=row.object_candidate ? roomEvidence(row) : '';
    if (anchor===null) return null;
    const point=structureFocus(row);
    return JSON.stringify([!!row.session_anchors,row.record_index,point.col,point.row,anchor,identities,candidates]);
  }

  function roomLayersCurrent(row,map) {
    const match=row.template_match;
    if (!match) return true;
    const grid=roomGrid(row);
    if (!grid || !Array.isArray(match.expected) || !match.expected.length ||
        match.expected.length!==row.occupied_cells) return false;
    const {x,y,w,h,lines}=grid;
    if (x+w>map.width || y+h>map.height ||
        lines.reduce((n,line)=>n+line.replace(/0/g,'').length,0)!==match.expected.length) return false;
    const seen=new Set();
    for (const layer of match.expected) {
      if (!Array.isArray(layer) || layer.length!==3 ||
          !layer.slice(1).every(n=>n===null || (Number.isInteger(n) && n>=0 && n<65535))) return false;
      const [i,front,inner]=layer;
      if (!Number.isInteger(i) || i<0 || i>=w*h || seen.has(i)) return false;
      seen.add(i);
      const c=i%w,r=Math.floor(i/w),index=(y+r)*map.width+x+c;
      const bits=Number(lines[r][c]);
      if (!bits || bits!==Number(front!=null)+2*Number(inner!=null) ||
          (front!=null && map.front[index]!==front) ||
          (inner!=null && map.w2[index]!==inner)) return false;
    }
    return true;
  }

  // A visual overlay never changes selection bounds or supplies cells to map edits.
  function drawRoomLayers(ctx,cw,ch) {
    const room=mapView.room, grid=room && roomGrid(room);
    if (room?.siteName && room.occupied_cells && !roomLayersCurrent(room,resources.map.value)) {
      mapView.room=null;
      return;
    }
    if (!grid) return;
    ctx.save();
    const {x,y,w,h,lines}=grid;
    if(room.siteName)ctx.globalAlpha=.67;
    for (let r=0;r<h;r++) for (let c=0;c<w;c++) {
      const bits=Number(lines[r][c]);
      if (!bits) continue;
      ctx.fillStyle=roomColors[bits];
      ctx.fillRect((x+c)*cw,(y+r)*ch,cw*.92,ch*.92);
    }
    ctx.globalAlpha=1;
    for (const o of room.template_match.objects) {
      ctx.beginPath();
      ctx.arc((o.col+.5)*cw,(o.row+.5)*ch,Math.max(1.5,Math.min(cw,ch)*.4),0,Math.PI*2);
      ctx.fillStyle='#fff';ctx.fill();ctx.strokeStyle='#14252a';ctx.lineWidth=.75;ctx.stroke();
    }
    ctx.restore();
  }

  const objectReviewLabels={missing:'未找到',duplicate:'同格重复',elsewhere:'同类异位',other:'其他对象',matched:'位置吻合'};
  function renderObjectReview(host,review,inspectAt) {
    host.replaceChildren();
    if (!review || !Array.isArray(review.details)) return;
    const parts=[review.expected ? `对象 ${review.matched}/${review.expected} 吻合` : '模板无对象锚点，仅核对图层'];
    if (review.unresolved) parts.push('另有 '+review.unresolved+' 条模板坐标无效');
    for (const [field,label] of [['missing','未找到'],['duplicates','重复位置'],['elsewhere','同类异位'],['other','其他对象']]) {
      if (review[field]) parts.push(label+' '+review[field]);
    }
    const toggle=document.createElement('button');
    toggle.type='button';
    toggle.className='scan-object-summary';
    toggle.textContent=parts.join(' · ');
    toggle.setAttribute('aria-expanded','false');
    toggle.disabled=!review.details.length;
    const list=document.createElement('div');
    list.className='scan-object-list';
    list.hidden=true;
    toggle.onclick=()=>{
      list.hidden=!list.hidden;
      toggle.setAttribute('aria-expanded',String(!list.hidden));
    };
    for (const o of review.details) {
      const item=document.createElement('button');
      item.type='button';
      item.dataset.reviewState=o.state;
      const label=objectReviewLabels[o.state]||'未确认';
      item.textContent=`${o.col}, ${o.row} · ${o.name||o.id} · ${label}${o.count>1?' × '+o.count:''}`;
      item.title=o.id;
      item.disabled=!inspectAt;
      item.onclick=()=>inspectAt(o);
      list.append(item);
    }
    const note=document.createElement('p');
    note.className='help';
    note.textContent=(review.locations>review.details.length?`仅列出 ${review.details.length}/${review.locations} 个位置。`:'')+
      '同类异位只表示附近有同类对象，不能确认来源。';
    list.append(note);
    host.append(toggle,list);
  }

  function layerReview(host,candidates,highlight,inspectAt) {
    if (!candidates.length || !host) return;
    const select=host.querySelector('select');
    const changes=host.querySelector('.scan-changes');
    const show=index=>{
      const item=candidates[index];
      const details=item.differences||[];
      const inspect=highlight(details,item.object_review?.details||[],index);
      renderObjectReview(host.querySelector('.scan-object-review'),item.object_review,inspect||inspectAt);
      changes.innerHTML=details.length?details.map(d=>
        `<div><b>${escape(d.col)}, ${escape(d.row)} · ${d.layer==='inner'?'内层':'前景'}</b>
         <span>模板 ${escape(d.expected??'未知')} · 当前 ${escape(d.actual??'空')}</span></div>`
      ).join(''):'<div>图层一致，仍无法唯一确认结构</div>';
    };
    for (const [i,item] of candidates.entries()) {
      const name=item.file+(item.variant?' · 组合 '+item.variant:'');
      select.add(new Option(name+' · '+item.matched+'/'+item.total+' 层',String(i)));
    }
    select.disabled=candidates.length===1;
    select.onchange=()=>show(select.selectedIndex);
    show(0);
  }

  // The last file can be compared after reopening the game. Never reuse a
  // map signature or an object identity from the captured world as authority.
  let lastRoomBaseline=null;
  const currentScan=scan=>!!scan && scan===liveStructureScan && connection.connected &&
    connection.pid===scan.pid && liveStructureEpoch===epoch;
  const backToScan=(scan,selected,host)=>{
    if(currentScan(scan))showScanReport(scan,selected);
    else {host.closest('.dialog-overlay')?.remove();if(scan)toast('请重新扫描当前地图');}
  };
  const generations=window.CTWRoomGeneration({invoke,dialog,showPair:roomReviewDialog,backToScan,isCurrent:currentScan,escape,objectLabel:portalMarkerName});
  function roomReviewDialog(report,scan,selected,backToDisk=null,diskDetails='') {
    const {info,changes:c,templates}=report, a=info.area;
    const w=a.right-a.left+1,h=a.bottom-a.top+1;
    const near=c.neighbours,far=c.distant_objects;
    const generation=report.generation===true;
    const counts=[c.unchanged,generation?c.added:c.cleared,c.replaced];
    const colors=generation?['#273342','#7491b8','#4ebeb0','#e1a852']:['#273342','#59b9b2','#daa653','#db7677'];
    const labels=generation?['不计入','原有相同','从空新增','材质变化']:['不计入','仍相同','已清空','已替换'];
    const absent=generation?c.added_objects:c.absent_objects;
    const newLabel=generation?'新增':'缺失';
    const stamp=ms=>escape(new Date(ms).toLocaleString())+(backToDisk?'.'+String(ms%1000).padStart(3,'0'):'');
    const origin=backToDisk?(report.backup?'同目录备份 ':'较早存档 '):'';
    const times=generation?origin+stamp(report.before.captured_ms)+' → '+stamp(info.captured_ms):'基准 '+stamp(info.captured_ms);
    const detail=new Map();
    if(generation)for(const [i,l,b,d] of c.layers){
      const target=c.after_materials[d],prev=b===null?'空':c.before_materials[b];
      detail.set(2*i+l,prev===target?target:prev+' → '+target);
    }
    const point=obj=>escape(obj.col)+', '+escape(obj.row)+' · '+escape(portalMarkerName(obj.id)||obj.id);
    const group=(title,entries,render,total=entries.length)=>{
      if (!total) return '';
      const visible=entries.slice(0,256);
      return `<details><summary>${title} · ${total}</summary><div>${visible.map(o=>'<div>'+render(o)+'</div>').join('')}${total>visible.length?'<p class="help">仅列前 '+visible.length+' 项</p>':''}</div></details>`;
    };
    const position=t=>{
      const b=t.area,here=['left','top','right','bottom'].every(k=>a[k]===b[k]);
      return `${escape(t.label)} · ${b.left}, ${b.top} · ${here?'原范围':'不同位置或尺寸'}`;
    };
    const countLine=(name,part)=>`${name} · 相同 ${part.matched} · 减少 ${part.missing.length} · 增加 ${part.unexpected.length}`;
    const caution=!report.comparable ?
      (c.distant_populated?'远处变化较多，请先核对是否为同一世界。':'远处没有足够的方块供核对。'):'';
    const removed=c.replay;
    const summary=generation?`<h4>${backToDisk?'图层与坐标模拟':'临时副本演练'}</h4>
        <div>${backToDisk?'仅按位置模拟，未修改对象记录。':'已逐项还原。'}回退新增的 ${removed.added_layers} 层和 ${removed.added_objects} 个锚点。</div>
        <div>回退后与基准仍差 ${removed.remaining_layers} 层、${removed.remaining_objects} 个对象。</div>`:'';
    const templateLines=generation?summary:`<h4>同名模板 · ${templates.length}</h4>
          ${templates.length?templates.slice(0,5).map(t=>'<div>'+position(t)+'</div>').join('')+group('其余同名模板',templates.slice(5),position):'<div>当前未匹配到同名模板</div>'}`;
    const title=backToDisk?'存档房间对照':generation?(report.archived?'生成对照回放':'结构生成对照'):'结构基准对照';
    dialog(title,`<section class="room-history" ${generation?'data-generation':''} ${backToDisk?'data-disk':''}>
      <div class="room-actions"><strong>${escape(info.label)} · ${a.left}, ${a.top}</strong>${generation&&!report.archived?'<button class="btn primary" data-room-pair-export>导出对照</button>':''}
      ${report.archived?'<span class="tag">离线重算</span><button data-rf-choose class="btn soft" title="选取更晚保存的全图基准，核对原位置及附近内容">复查后续全图…</button><input type="file" data-rf-file accept=".json,application/json" hidden>':'<button class="btn soft" data-room-return>返回扫描结果</button>'}</div>
      <p class="help">${times} · 地图 ${info.width} × ${info.height} · ${info.cells} 格 / ${info.layers} 层</p>
      ${caution?'<p class="room-caution">'+caution+'</p>':''}
      <div class="room-comparison">
        <div class="room-diagram">
          <div class="room-legend">${counts.map((n,i)=>`<span><i class="template-swatch" style="background:${colors[i+1]}"></i>${labels[i+1]} ${n}</span>`).join('')}</div>
          <canvas tabindex="0" aria-label="结构图层变化，格子左半为前景，右半为内层。用方向键逐格查看"></canvas>
          <div class="help" data-room-coordinate>左半为前景，右半为内层，圆点标识锚点 · 方向键逐格查看</div>
        </div>
        <div class="room-findings">
          <h4>${generation?'匹配锚点':'原位置锚点'} · ${info.objects}</h4>
          <div>相同 ${c.matched_objects.length} · ${newLabel} ${absent.length} · 重复 ${c.duplicate_objects.length}</div>
          ${backToDisk?diskDetails:group(newLabel,absent,point)+group('重复',c.duplicate_objects,point)+group('相同',c.matched_objects,point)}
          ${generation?group('同格还有其他对象的新增锚点',c.shared_objects,point):''}
          ${templateLines}
          <h4>其他图层与对象</h4>
          ${backToDisk&&(report.moving_before||report.moving_after)?`<div>移动对象未计入锚点 · 较早 ${report.moving_before} 个，当前 ${report.moving_after} 个</div>`:''}
          <div>范围内未计入的图层及外圈变化 ${c.other_count} 层</div>
          ${group('图层明细',c.other,([x,y,l,b,d])=>`${x}, ${y} · ${l?'内层':'前景'} · ${escape(b||'空')} → ${escape(d||'空')}`,c.other_count)}
          <div>${countLine('附近对象',near)}</div>${group('附近减少',near.missing,point)}${group('附近增加',near.unexpected,point)}
          <div>远处方块变化 ${c.distant_count} 格 · 参考上限 ${report.distant_limit} 格</div>
          <div>${countLine('远处对象',far)}</div>${group('远处减少',far.missing,point)}${group('远处增加',far.unexpected,point)}
        </div>
      </div><p class="help room-neutral">${generation?'新增只表示两次记录间出现的变化，不能证明结构归属或来自同一世界。没有改动地图。':'仅核对两次读数。相同位置和材质无法确认是否为同一世界、原对象或结构所属方块。'}</p>
      <div class="help" data-room-pair-note role="status"></div>
    </section>`);
    const host=document.querySelector('.room-history');
    const marks=new Map();
    const addMarks=(rows,color,tag)=>{
      for(const o of rows){
        const x=o.col-a.left,y=o.row-a.top;
        if(x<0||x>=w||y<0||y>=h)continue;
        const i=x+y*w;
        if(!marks.has(i))marks.set(i,[]);
        marks.get(i).push({color,text:tag+' '+(portalMarkerName(o.id)||o.id)});
      }
    };
    addMarks(absent,colors[2],newLabel);
    addMarks(c.matched_objects,colors[1],'相同');
    addMarks(c.duplicate_objects,colors[3],'重复');
    if(generation)generations.bindExport(host,report);
    const canvas=host.querySelector('canvas'),ctx=canvas.getContext('2d');
    const cap=generation?Math.min(310,innerHeight-450):Math.min(332,innerHeight-390);
    const size=Math.max(2,Math.min(80,2*Math.floor(Math.min(438/w,Math.max(160,cap)/h)/2)));
    canvas.width=w*size;canvas.height=h*size;
    const cell=(x,y)=>parseInt(c.grid[y][x],16);
    const draw=(x,y)=>{
      const value=cell(x,y),gap=Number(size>=8);
      ctx.clearRect(x*size,y*size,size,size);
      for(let l=0;l<2;l++) {
        ctx.fillStyle=colors[(value>>(2*l))&3];
        ctx.fillRect(x*size+l*size/2,y*size,size/2-(l?gap:0),size-gap);
      }
    };
    const mark=(x,y)=>{
      const entries=marks.get(x+y*w);
      if(!entries||size<6)return;
      const r=Math.min(5,Math.max(2,size*0.27));
      ctx.beginPath();ctx.arc((x+.5)*size,(y+.5)*size,r,0,Math.PI*2);
      ctx.fillStyle='#171a1d';ctx.fill();
      ctx.strokeStyle='#fff';ctx.lineWidth=1;ctx.stroke();
      ctx.beginPath();ctx.arc((x+.5)*size,(y+.5)*size,Math.max(1,r-2),0,Math.PI*2);
      ctx.fillStyle=entries[0].color;ctx.fill();
    };
    for(let y=0;y<h;y++)for(let x=0;x<w;x++){draw(x,y);mark(x,y);}
    let cursor;
    function inspect(x,y){
      if (x<0||y<0||x>=w||y>=h) return;
      if (cursor) {draw(...cursor);mark(...cursor);}
      cursor=[x,y];
      const v=cell(x,y);
      ctx.strokeStyle='#fff';ctx.lineWidth=1;
      ctx.strokeRect(x*size+.5,y*size+.5,size-1,size-1);
      const state=(l,code)=>labels[code]+(generation&&code?' '+detail.get(2*(x+y*w)+l):'');
      const names=marks.get(x+y*w)?.map(o=>o.text).join('、');
      host.querySelector('[data-room-coordinate]').textContent=`${x+a.left}, ${y+a.top} · 前景 ${state(0,v&3)} · 内层 ${state(1,v>>2)}`+(names?' · '+names:'');
    }
    canvas.onpointermove=e=>{
      const box=canvas.getBoundingClientRect();
      inspect(Math.floor((e.clientX-box.left)*w/box.width),Math.floor((e.clientY-box.top)*h/box.height));
    };
    canvas.onkeydown=e=>{
      const d={ArrowLeft:[-1,0],ArrowRight:[1,0],ArrowUp:[0,-1],ArrowDown:[0,1]}[e.key];
      if(!d) return;
      e.preventDefault();
      if(cursor) inspect(cursor[0]+d[0],cursor[1]+d[1]); else inspect(0,0);
    };
    const back=host.querySelector('[data-room-return]');
    if(backToDisk&&back){
      back.textContent='返回存档结构';
      back.onclick=backToDisk;
    }else if(back)back.onclick=()=>backToScan(scan,selected,host);
  }

  function bindRoomHistory(host,scan) {
    const last=host.querySelector('[data-room-last]'),open=host.querySelector('[data-room-import]');
    const field=host.querySelector('[data-room-file]'),note=host.querySelector('[data-room-message]');
    const ticket=scanSerial,version=epoch;
    let pending=false;
    const refresh=()=>{
      host.querySelector('.scan-columns').inert=pending;
      last.hidden=!lastRoomBaseline;
      last.title=lastRoomBaseline?.info.label||'';
      for(const b of host.querySelectorAll('[data-room-export],[data-room-last],[data-room-import],[data-focus-room],[data-world-baseline],[data-room-generation]')) b.disabled=pending;
    };
    const active=()=>host.isConnected && epoch===version && liveStructureScan===scan && ticket===scanSerial &&
      connection.connected && connection.pid===scan.pid;
    const run=async(button,file)=>{
      if(pending||!active()) return;
      const key=button.dataset.roomExport,previous=lastRoomBaseline,world=button.hasAttribute('data-world-baseline');
      const selected=Number(host.querySelector('.scan-detail').dataset.current??-1);
      pending=true; refresh();
      note.textContent=world?'正在核对全图双层方块及对象…':key?'正在核对图层和对象…':'正在读取并对照当前地图…';
      try {
        if(world){
          const msg=await generations.capture(scan,active);
          if(active())note.textContent=msg;
          return;
        }
        if(file && file.size>24*1024*1024) throw Error('基准文件超过 24 MB');
        const document=file?await file.text():null;
        if(!active()||!button.isConnected) return;
        const result=key?await invoke('export_room_baseline',{review_key:key}):
          await invoke('compare_room_baseline',{token:file?null:previous?.token,document});
        if(!active()||!button.isConnected) return;
        if(!result?.ok) throw Error(result?.error||'基准核对失败');
        if(!result.read_only || !result.info || !result.token || result.pid!==scan.pid || result.signature!==scan.signature ||
          (key && (key!==result.review_key || !result.path)) ||
          (!key && (result.can_delete!==false || result.same_world_confirmed!==false ||
            (!file && (result.token!==previous?.token || result.info.sha256!==previous?.info.sha256))))) {
          throw Error('基准或地图已变化，请重新扫描后选择文件');
        }
        lastRoomBaseline={token:result.token,info:result.info};
        if(key) {
          note.textContent='已保存 '+result.info.layers+' 层及 '+result.info.objects+' 个锚点 · '+result.path;
        } else roomReviewDialog(result,scan,selected);
      } catch(error) {
        if(active()) note.textContent=String(error?.message||error);
      } finally {
        pending=false;
        if(active()) refresh();
      }
    };
    host.addEventListener('click',e=>{
      if(e.target.closest('[data-room-generation]') && active() && !pending) {
        return generations.choose(scan,Number(host.querySelector('.scan-detail').dataset.current));
      }
      const b=e.target.closest('[data-room-export],[data-room-last],[data-world-baseline]');
      if(b) run(b,null);
    });
    open.onclick=()=>{if(!pending && active()) field.click();};
    field.onchange=()=>{
      const file=field.files?.[0];field.value='';
      if(file) run(open,file);
    };
    refresh();
    return refresh;
  }

  function showScanDetail(host,row,scan) {
    const matched=row.template_match, candidate=row.object_candidate;
    const hints=row.layer_candidates||[];
    const objects=row.linked_objects||[];
    const same=(a,b)=>a.id===b.id && a.col===b.col && a.row===b.row;
    const paired=matched?.objects||candidate?.objects||[];
    const other=objects.filter(o=>!paired.some(m=>same(o,m)));
    const objectRows=(title,rows)=>{
      if (!rows.length) return '';
      const groups=new Map();
      for (const o of rows) {
        const name=o.name||portalMarkerName(o.id);
        if (!groups.has(name)) groups.set(name,[]);
        groups.get(name).push(o);
      }
      return '<h4>'+title+'</h4>'+Array.from(groups,([name,members])=>{
        const lines=members.map(o=>`<div class="scan-object"><span>${escape(name)}</span><span>${escape(o.col)}, ${escape(o.row)}</span></div>`).join('');
        return members.length<=3 ? lines :
          `<button class="chip scan-group" aria-expanded="false">${escape(name)} × ${members.length}</button><div class="scan-points" hidden>${lines}</div>`;
      }).join('');
    };
    const drawings=hints.map(c=>window.CTWCandidateLayers.verify(c));
    const diagrams=!matched&&drawings.length>0&&drawings.every(Boolean);
    const grid=diagrams?null:roomGrid(row);
    const {w,h,x,y,lines}=grid||{};
    const legend=matched?['前景','内层','双层']:[candidate || hints.length?'估计占位':'占位'];
    const colors=roomColors;
    const layerCount=matched && matched.front_only+matched.inner_only+2*matched.both;
    const captureButton=matched && row.review_key?`<button class="btn soft" data-room-export="${escape(row.review_key)}" title="保存当前地图双层方块和对象锚点，供重进后对照">保存基准</button>`:'';
    const generateButton=matched && row.review_key?'<button class="btn soft" data-room-generation title="对照更早的全图，找出当前结构中新出现的层和对象">生成对照…</button>':'';
    const idx=matched?.record_index??row.record_index;
    const cleanupButton=currentObjectBuild()&&Number.isInteger(idx)&&scan.world_session?
      `<button type="button" class="btn soft" data-structure-cleanup="report" data-site-record="${idx}">定位与删除</button>`:'';
    const focusButton=scan.signature?'<button class="btn soft" data-focus-room>在地图定位</button>'+cleanupButton:'';
    host.innerHTML=`<div class="scan-heading">${grid?`<span>起点 ${x}, ${y} · ${w} × ${h} · 留白 ${w*h-row.occupied_cells} 格</span>`:diagrams?'<span>左半为前景，右半为内层。灰色层未计入。</span>':''}<div class="room-actions">${captureButton}${generateButton}${focusButton}</div></div>`+
      (diagrams?'<div class="candidate-preview"></div>':'')+
      (grid?`
      <canvas class="scan-grid" tabindex="0" aria-label="结构轮廓，方向键逐格查看" width="${w}" height="${h}"></canvas>
      <div class="scan-breakdown">${legend.map((label,i)=>`<span><i class="template-swatch" style="background:${colors[i+1]}"></i>${label} ${matched?[matched.front_only,matched.inner_only,matched.both][i]:row.occupied_cells}</span>`).join('')}</div><div class="help scan-cell">指向格子或使用方向键查看图层和坐标</div>`:'')+
      (matched?`<p class="help">登记 #${escape(matched.record_index+1)} · ${matched.kind==='fixed'?escape(matched.file):'组合 '+escape(matched.variant)} · ${escape(layerCount)} 个匹配图层${matched.other_layers?' · 另有 '+escape(matched.other_layers)+' 个图层位置未计入':''}</p>`:'')+
      (candidate?`<p class="help">登记 #${escape(candidate.record_index+1)} · ${escape(candidate.file)} · 仅对象和尺寸吻合，不能确认方块归属。</p>`:'')+
      (hints.length?`<div class="scan-review"><h4>${hints.length>1?'有 '+hints.length+' 个候选，尚不能区分':'图层候选 · 归属未确认'}</h4>
        <select aria-label="候选模板与图层数"></select><div class="scan-changes"></div><div class="scan-object-review"></div></div>`:'')+
      objectRows(candidate?'候选模板锚点' :'模板锚点匹配',paired)+objectRows('附近对象 · 归属未确认',other);
    for (const button of host.querySelectorAll('.scan-group')) button.onclick=()=>{
      const points=button.nextElementSibling;
      points.hidden=!points.hidden;
      button.setAttribute('aria-expanded',String(!points.hidden));
    };
    let highlight=()=>{}, inspectAt;
    if(diagrams){
      const hostChart=host.querySelector('.candidate-preview');
      highlight=(_details,_markers,i)=>window.CTWCandidateLayers.draw(hostChart,hints[i],drawings[i],{objects,live:true});
    }
    if (grid) {
      const canvas=host.querySelector('canvas'), ctx=canvas.getContext('2d');
      const scale=Math.max(1,Math.min(18,Math.floor(555/w),Math.floor(Math.max(150,Math.min(242,window.innerHeight-553))/h)));
      canvas.width=w*scale;canvas.height=h*scale;
      for (let r=0;r<h;r++) for (let c=0;c<w;c++) {
        ctx.fillStyle=colors[Number(lines[r][c])];
        ctx.fillRect(c*scale,r*scale,scale-(scale>6),scale-(scale>6));
      }
      for (const o of paired) {
        ctx.beginPath();ctx.arc((o.col-x+.5)*scale,(o.row-y+.5)*scale,.34*scale,0,Math.PI*2);
        ctx.fillStyle='#fff';ctx.fill();ctx.strokeStyle='#222';ctx.stroke();
      }
      const base=hints.length ? ctx.getImageData(0,0,canvas.width,canvas.height) : null;
      let differences=[], observations=[],cursor;
      highlight=(details,markers)=>{
        cursor=null;
        differences=details;
        observations=markers;
        if (!base) return;
        ctx.putImageData(base,0,0);
        ctx.strokeStyle='#f66c66';
        ctx.lineWidth=Math.max(1,Math.min(3,scale/6));
        for (const {col,row} of differences) {
          if (col<x || col>=x+w || row<y || row>=y+h) continue;
          ctx.strokeRect((col-x)*scale+1,(row-y)*scale+1,Math.max(1,scale-2),Math.max(1,scale-2));
        }
        host.querySelector('.scan-cell').textContent=details.length?'红框标记轮廓内有差异的格子，可用方向键查看':'指向格子或使用方向键查看图层和坐标';
      };
      function inspect(c,r) {
        if (c<0 || c>=w || r<0 || r>=h) return;
        cursor=[c,r];
        const names=objects.filter(o=>o.col===x+c && o.row===y+r).map(o=>o.name||portalMarkerName(o.id));
        for (const d of differences.filter(o=>o.col===x+c && o.row===y+r)) {
          names.push((d.layer==='inner'?'内层':'前景')+'差异');
        }
        for (const o of observations.filter(o=>o.col===x+c && o.row===y+r)) {
          names.push((o.name||o.id)+' '+(objectReviewLabels[o.state]||'未确认'));
        }
        host.querySelector('.scan-cell').textContent=[`${x+c}, ${y+r}`,legend[Number(lines[r][c])-1]||'未计入',...names].join(' · ');
      }
      if (hints.length) inspectAt=o=>{
        const c=o.col-x,r=o.row-y;
        const line=host.querySelector('.scan-cell');
        if (c<0 || c>=w || r<0 || r>=h) {
          line.textContent=`${o.col}, ${o.row} · ${o.name||o.id} · 在估计轮廓外`;
          line.scrollIntoView({block:'nearest'});
          return;
        }
        canvas.focus({preventScroll:true});
        canvas.scrollIntoView({block:'nearest'});
        inspect(c,r);
      };
      canvas.onpointermove=e=>{
        const box=canvas.getBoundingClientRect();
        inspect(Math.floor((e.clientX-box.left)*w/box.width),Math.floor((e.clientY-box.top)*h/box.height));
      };
      canvas.onkeydown=e=>{
        const move={ArrowRight:[1,0],ArrowLeft:[-1,0],ArrowDown:[0,1],ArrowUp:[0,-1]}[e.key];
        if (!move) return;
        e.preventDefault();
        if (!cursor) inspect(0,0); else inspect(cursor[0]+move[0],cursor[1]+move[1]);
      };
    }
    layerReview(host.querySelector('.scan-review'),hints,highlight,inspectAt);
    const focus=host.querySelector('[data-focus-room]');
    if (focus) focus.onclick=async()=>{
      focus.disabled=true;
      const version=epoch, point=structureFocus(row), ticket=scanSerial, placement=placementSerial;
      const current=()=>focus.isConnected && ticket===scanSerial && scan===liveStructureScan &&
        placement===placementSerial && version===epoch;
      if (matched || candidate || hints.length) {
        const proof=hints.length ? candidateEvidence : roomEvidence;
        const evidence=proof(row);
        let fresh;
        try {fresh=await invoke('scan_map_structures');}
        catch (_) {fresh=null;}
        if (!current()) return;
        if (!fresh?.ok || fresh.pid!==connection.pid || fresh.signature!==scan.signature ||
            !evidence || !Array.isArray(fresh.structures) || !validScanSource(fresh) ||
            fresh.structures.filter(r=>proof(r)===evidence).length!==1) {
          resetStructureScan();paintStructureScan();
          return toast('结构对象、图层或地图已变化，无法复核，请重新扫描');
        }
      }
      const data=await load('map',true);
      if (!current()) return;
      if (!validCell(data,point) || scan.signature!==data.signature || scan!==liveStructureScan || !roomLayersCurrent(row,data)) {
        resetStructureScan();paintStructureScan();
        return toast('地图已变化或不可读，请重新扫描');
      }
      host.closest('.dialog-overlay').remove();
      navigate('map');
      state.mapZoom=200;
      selectMapCells(point,point,true,row.template_match ? row : null);
    };
  }

  function showScanReport(scan,selected=-1) {
    const rows=scan.structures;
    dialog('当前地图结构',`<section class="structure-report"><div class="room-actions"><p class="help">${escape(scan.count)} 条登记 · ${rows.length} 个区域 · ${escape(scan.empty_records?.length||0)} 条空登记</p>
        <button class="btn soft" data-world-baseline title="在房间生成前保存，重进后从匹配的房间打开生成对照">保存全图基准</button>
        <button class="btn soft" data-room-last hidden>复核上次</button><button class="btn soft" data-room-import>对照房间基准…</button>
        <input type="file" data-room-file accept=".json,application/json" hidden>
      </div><div class="help" role="status" data-room-message></div>
      ${scan.material_source?'<p class="help scan-source">'+escape(scanMaterialNote(scan.material_source))+'</p>':''}
      ${scan.template_error?'<p class="help">模板核对提示 · '+escape(scan.template_error)+'</p>':''}
      <div class="scan-columns"><div class="scan-rooms">${rows.map((item,index)=>`<details name="room-choice"><summary data-room-index="${index}">${scanLabel(item)}<small>${item.linked_objects?.length||0} 个附近对象</small></summary></details>`).join('')||'<p>当前没有可识别的结构区域</p>'}</div>
      <div class="scan-detail" hidden></div></div>
      <p class="help">登记范围仅供参考。通过「定位与删除」查看本局实际占用的图层与附属对象。</p></section>`);
    const report=document.querySelector('.structure-report');
    const panel=report.querySelector('.scan-detail');
    const syncHistory=bindRoomHistory(report,scan);
    const choices=Array.from(report.querySelectorAll('.scan-rooms details'));
    const renderChoice=()=>{
      const i=choices.findIndex(node=>node.open);
      if (panel.dataset.current===String(i)) return;
      panel.dataset.current=String(i);
      panel.replaceChildren();
      panel.hidden=i<0;
      if (i<0) return;
      showScanDetail(panel,rows[i],scan);
      syncHistory();
      panel.scrollTop=0;
      choices[i].scrollIntoView({block:'nearest'});
    };
    for (const [i,details] of choices.entries()) {
      details.ontoggle=renderChoice;
      if (selected===i) details.open=true;
    }
  }

  async function scanStructures() {
    if (scanPending || structurePlacementPending || !connection.connected) return;
    const version=epoch, ticket=++scanSerial, placement=placementSerial;
    const list=document.getElementById('live-structure-list');
    const clearsUnconfirmed=structurePlacementUnconfirmed;
    scanPending=true;liveStructureScan=null;mapView.room=null;scanError='';
    paintStructureScan();
    try {
      const result=await invoke('scan_map_structures');
      if (version!==epoch || ticket!==scanSerial || !list?.isConnected) return;
      if (placement!==placementSerial) {
        scanError='放置状态已变化，请重新扫描';
        return;
      }
      if (!result?.ok || !Array.isArray(result.structures)) throw new Error(result?.error||'结构扫描失败');
      if (!result.signature || result.pid!==connection.pid) throw new Error('地图标识或游戏进程已变化，请重新扫描');
      if (!validScanSource(result)) throw new Error('方块字典无法核实，已丢弃本次图层匹配');
      liveStructureScan=result;
      if (clearsUnconfirmed) structurePlacementUnconfirmed=false;
      if (!document.querySelector('.dialog-overlay')) showScanReport(result);
    } catch(error) {
      if (version===epoch && ticket===scanSerial) scanError=String(error?.message||error);
    } finally {
      if (version===epoch && ticket===scanSerial) {scanPending=false;paintStructureScan();}
    }
  }

  window.addEventListener('click', event => {
    const room=event.target.closest('[data-open-room]');
    if (room && liveStructureScan && liveStructureEpoch===epoch) {
      event.preventDefault();event.stopImmediatePropagation();
      return showScanReport(liveStructureScan,Number(room.dataset.openRoom));
    }
    const structureAction = event.target.closest('[data-v2="scan-structures"],[data-v2="verify-structure"],[data-v2="place-structure"],[data-v2="activate-structure-portal"]');
    if (structureAction) {
      event.preventDefault();
      event.stopImmediatePropagation();
      const action = structureAction.dataset.v2;
      const filename = structureSelectedFile;
      if (action === 'scan-structures') {
        scanStructures();
      } else if (action === 'verify-structure') {
        if (!filename) { toast('请先选择结构'); return; }
        invoke('get_structure_resource_status', {filename}).then(result => {
          if (result?.ok) toast(`${filename}：${result.state}，资源${result.game_file_available ? '可用' : '缺失'}`);
          else reportIpc('get_structure_resource_status', result?.error || '结构资源核对失败');
        }).catch(error => reportIpc('get_structure_resource_status', error));
      } else if (action === 'place-structure') {
        if (!filename) { toast('请先选择结构'); return; }
        if (structurePlacementPending) {
          toast('结构放置请求正在处理，请勿重复提交');
          return;
        }
        if (structurePlacementUnconfirmed) {
          toast('上次放置结果未确认，请先扫描并核对地图和独立对象');
          return;
        }
        const anchor = structureAnchor();
        if (!anchor) { toast('请输入有效的结构锚点坐标'); return; }
        const {col,row} = anchor;
        const version=epoch;
        placementSerial++;
        resetStructureScan();
        structurePlacementPending = true;
        paintStructureScan();
        paintStructureCatalog();
        const placementSession = currentMapSession();
        if (!placementSession) {
          structurePlacementPending = false;
          paintStructureScan();
          paintStructureCatalog();
          toast('当前地图缺少本局会话，请先刷新地图');
          return;
        }
        invoke('place_structure', {filename, col, row, mirror_x: 1, mirror_y: 1, force: false,
          ...placementSession}).then(result => {
          if (version!==epoch) return;
          if (!result?.ok) {
            structurePlacementUnconfirmed = result?.retry_safe === false;
            reportIpc('place_structure', result?.error || '结构放置失败');
            return;
          }
          clearIpcNotice('place_structure');
          const cells = structureCellsFromMask(result);
          toast(result.delete_ready ? `已放置 ${filename}，观察到 ${cells.length} 格和 ${result.observed_objects} 个对象`
            : `已放置 ${filename}；${result.delete_error || '暂未取得可删除证据'}`);
        }).catch(error => {
          if (version!==epoch) return;
          structurePlacementUnconfirmed = true;
          reportIpc('place_structure', `放置结果未确认，请先扫描核对，勿重复提交：${error}`);
        }).finally(() => { structurePlacementPending = false; paintStructureScan(); paintStructureCatalog(); });
      } else if (action === 'activate-structure-portal') {
        const session = currentMapSession();
        if (!session) { toast('当前地图缺少本局会话，请先刷新地图'); return; }
        invoke('activate_structure_portal', {
          object_addr: null, mode: 'all',
          expected_pid: session.expected_pid,
          expected_world_session: session.expected_world_session
        }).then(result => {
          if (result?.ok && result.pid === session.expected_pid &&
              result.world_session === session.expected_world_session)
            toast(`结构传送门已激活，完成 ${result.completed_parts?.length || 0} 个部件`);
          else reportIpc('activate_structure_portal', result?.error || '结构传送门激活失败');
        }).catch(error => reportIpc('activate_structure_portal', error));
      }
      return;
    }

    const petConfirm=event.target.closest('[data-pet-confirm]');
    if (petConfirm) {
      event.preventDefault();
      event.stopImmediatePropagation();
      if (petPage() && petConfirm.isConnected && !petConfirm.disabled && !petView.busy)
        return petConfirm.submitPet?.();
      return;
    }
    const refill=event.target.closest('[data-pet-refill-toggle]');
    if (refill) {
      event.preventDefault();
      event.stopImmediatePropagation();
      if (petPage() && !refill.disabled && refill.isConnected) return togglePetRefill(resources.pets.value);
      return;
    }
    const pointAction=event.target.closest('#pet-pick,#pet-gate');
    if (pointAction && petPage()) {
      event.preventDefault();
      event.stopImmediatePropagation();
      if (!petView.busy && !pointAction.disabled) {
        if (pointAction.id==='pet-pick') choosePetTarget();
        else selectPetTarget(null);
      }
      return;
    }
    if (petPage() && event.target.closest('[data-pet-fold]')) {
      event.preventDefault();
      event.stopImmediatePropagation();
      petView.expanded=!petView.expanded;
      paintPetControls();
      return;
    }
    const petLocate = event.target.closest('[data-pet-locate]');
    if (petLocate) {
      event.preventDefault();
      event.stopImmediatePropagation();
      return locatePet(petLocate.dataset.petLocate);
    }
    const petAction = event.target.closest('[data-v2="heal-pets"],[data-v2^="pet-heal-"],[data-pet-edit],[data-pet-remove],[data-v2="spawn-pets"],[data-v2="pet-limit"],[data-v2="pet-auto"],[data-live-pet-rule]');
    if (petAction) {
      event.preventDefault();
      event.stopImmediatePropagation();
      const action = petAction.dataset.v2 || '';
      const data=resources.pets.value;
      if (!petPage() || petView.busy || petAction.disabled || !petAction.isConnected) return;
      if (action==='spawn-pets') return generatePets();
      if (currentPetGenerationBuild() || data?.direct_only) {
        if (!petReady(data)) return toast('请先刷新本局宠物列表');
        if (action==='heal-pets') return restoreCurrentPets(data);
        const index=Number(petAction.dataset.petRemove ?? petAction.dataset.petEdit ?? action.replace('pet-heal-',''));
        const pet=data.pets[index];
        if (!verifiedPet(pet)) return toast('宠物编号或生命值未确认，请刷新');
        if (petAction.dataset.petRemove!==undefined) return openPetRemoval(data,pet);
        if (petAction.dataset.petEdit!==undefined) return openPetEdit(data,pet);
        if (action.startsWith('pet-heal-')) return updatePetHealth(data,pet);
        return;
      }
      if (!legacyPetReady(data)) return;
      if (action === 'heal-pets') {
        invoke('heal_all_pets').then(result => {
          if (result?.ok) toast(`已恢复 ${result.count} 只宠物，跳过 ${result.skipped || 0} 只`);
          else reportIpc('heal_all_pets', result?.error || '宠物恢复失败');
        }).catch(error => reportIpc('heal_all_pets', error));
        return;
      }
      if (petAction.dataset.petRemove !== undefined) {
        toast('宠物移除原生入口当前暂停，已保留安全拒绝');
        return;
      }
      const index = Number(petAction.dataset.petEdit ?? action.replace('pet-heal-', ''));
      if (petAction.dataset.petEdit !== undefined || action.startsWith('pet-heal-')) {
        const list=resources.pets.value, expected=list.pets[index], source=epoch;
        invoke('get_pet_houses').then(stateValue => {
          if (source!==epoch || !petPage() || connection.read_only_build) return null;
          const pet = samePetWorld(list,stateValue) && matchingPet(stateValue,expected);
          if (!stateValue?.ok || !pet || !expected || (stateValue.pid!=null && stateValue.pid!==connection.pid) ||
              pet.address!==expected.address || pet.pet_type!==expected.pet_type || pet.hp_state!=='verified' ||
              !Number.isFinite(pet.hp_max)) throw new Error(stateValue?.error || '当前宠物列表已变化，请刷新');
          if (action.startsWith('pet-heal-')) {
            return invoke('set_pet_health', {address: pet.address, value: Number(pet.hp_max)});
          }
          dialog(`编辑宠物生命 · ${petName(pet.pet_type)}`, `<label class="field"><span>生命值</span><input id="pet-health-target" type="number" min="0" max="${escape(pet.hp_max)}" value="${escape(pet.hp ?? pet.hp_max)}"></label><button class="btn primary full" data-live-pet-health="1" data-pet-address="${escape(pet.address)}">应用</button>`);
          return null;
        }).then(result => {
          if (result?.ok) toast('宠物生命已写入并回读');
          else if (result && !result.ok) reportIpc('set_pet_health', result.error || '宠物生命写入失败');
        }).catch(error => reportIpc('get_pet_houses', error));
        return;
      }
      if (action === 'pet-limit') {
        const value = Number(document.getElementById('v2-pet-limit')?.value);
        invoke('set_pet_limit_override', {value}).then(result => {
          if (result?.ok) toast(`宠物上限已设为 ${result.current_limit}`);
          else reportIpc('set_pet_limit_override', result?.error || '宠物上限写入失败');
        }).catch(error => reportIpc('set_pet_limit_override', error));
        return;
      }
      if (action === 'pet-auto') {
        invoke('clear_pet_limit_override').then(result => {
          if (result?.ok) toast('已恢复游戏自动宠物上限');
          else reportIpc('clear_pet_limit_override', result?.error || '恢复宠物上限失败');
        }).catch(error => reportIpc('clear_pet_limit_override', error));
        return;
      }
      const rule = petAction.dataset.livePetRule;
      const command = rule === 'house' ? 'pet_house' : rule === 'infinite' ? 'pet_infinite' : '';
      if (command) {
        invoke(command).then(result => {
          if (result?.ok) {
            petAction.classList.toggle('on', !!result.enabled);
            petAction.setAttribute('aria-checked', String(!!result.enabled));
            toast(result.enabled ? '宠物规则已启用' : '宠物规则已恢复');
          } else reportIpc(command, result?.error || '宠物规则切换失败');
        }).catch(error => reportIpc(command, error));
      }
      return;
    }
    const petHealth = event.target.closest('[data-live-pet-health]');
    if (petHealth) {
      event.preventDefault();
      event.stopImmediatePropagation();
      if (!petPage() || !legacyPetReady(resources.pets.value)) return;
      const value = Number(document.getElementById('pet-health-target')?.value);
      invoke('set_pet_health', {address: petHealth.dataset.petAddress, value}).then(result => {
        if (result?.ok) {
          document.getElementById('overlay-root').innerHTML = '';
          toast('宠物生命已写入并回读');
        } else reportIpc('set_pet_health', result?.error || '宠物生命写入失败');
      }).catch(error => reportIpc('set_pet_health', error));
    }
  }, true);

  // 未验证的版本不读取旧版开关，状态不明时禁用。
  const PATCH_BY_LABEL = {
    '无限物品': 'infinite_items',
    '法力不减': 'infinite_mana',
    '科技瞬间完成': 'instant_tech',
    '超级经验': 'mega_xp',
    '矮人无敌': 'infinite_health',
    '不会饥饿': 'no_hunger',
    '快速攀爬': 'fast_climb',
    '传送门法力不减': 'portal_mana',
    '全图可见': 'reveal_map'
  };

  function effectRows() {
    const data = resources.patches.value;
    return worldControlsSession(data) && Array.isArray(data.features) ? data.features : [];
  }

  // A render override belongs to one live world. Keep the player's local
  // preview preference separate, including while leaving and re-entering the map.
  function sceneVisibility(data) {
    const source = resources.patches.value;
    const ctx = worldControlsSession(source);
    if (!ctx || !worldReply(data,ctx)) return null;
    const row = uniqueWorldRow(effectRows(), 'reveal_map');
    return row && ['off','on'].includes(row.status) ? row.status === 'on' : null;
  }
  function paintMapVisibility() {
    const sw = document.querySelector('[data-map-visibility]');
    if (!sw || !mapActive()) return;
    const value = sceneVisibility(resources.map.value);
    const on = value === true, pending = pendingEffect?.key === 'reveal_map';
    const source = resources.patches;
    sw.disabled = !!pendingEffect || source.loading || value == null;
    sw.setAttribute('aria-checked',String(on));
    sw.setAttribute('aria-busy',String(pending));
    sw.querySelector('.switch').classList.toggle('on',on);
    sw.title = pending ? '正在确认游戏显示状态' : value == null ?
      (source.loading ? '加载中...' : source.error || uniqueWorldRow(effectRows(),'reveal_map')?.error ||
        (!connection.connected ? '未连接游戏' : '当前地图与显示状态未确认，请刷新地图')) :
      on ? '关闭后恢复原有迷雾，保留正常探索的新区域' : '临时照亮游戏和地图，不修改探索记录。退出工具或换世界时自动关闭';
    const fog = document.getElementById('map-fog');
    if (fog) {
      fog.disabled = on;
      fog.checked = mapView.fog;
      fog.closest('label').title = on ? '已临时显示全图，关闭后恢复上次选择' : '仅控制工具画布上的迷雾';
    }
  }

  // Read only the two switches here. Visiting world effects must never restore
  // saved multipliers, replace rate drafts or force a full rescan.
  async function readSpellLimits(ctx) {
    const data = await invoke('get_ctw_enhancement_state', {refresh:false});
    if (!worldControlsSession(data) || !worldReply(data, ctx) || data.read_only !== false ||
        !Array.isArray(data.features))
      throw new Error(data?.error || '法术限制会话未确认，请刷新状态');
    return Array.from(SPELL_LIMIT_KEYS, key => {
      const row = uniqueWorldRow(data.features, key);
      return rateAvailable(row) && row.value === 1 ?
        {key, status:row.enabled ? 'on' : 'off'} :
        {key, error:row?.error || '法术限制状态未确认，请刷新状态'};
    });
  }

  async function loadSpellLimits(force) {
    const ctx = worldControlsSession(resources.patches.value);
    if (!ctx || state.page !== 'world' || state.v2View ||
        (spellLimits && (!force || spellLimits.loading || spellLimits.rows.some(row => row.pending)))) return;
    const source = spellLimits = {...ctx, build:connection.build, loading:true, rows:[]};
    paintWorld();
    try {
      source.rows = await readSpellLimits(ctx);
    } catch (error) {
      source.error = String(error?.message || error);
    } finally {
      source.loading = false;
      if (source === spellLimits) paintWorld();
    }
  }

  async function updateSpellLimit(key, label) {
    const source = spellLimits;
    const row = source?.rows.find(item => item.key === key);
    const current = () => source === spellLimits && worldControlsSession(resources.patches.value) &&
      worldReply(resources.patches.value, source);
    if (!row || row.pending || !['on', 'off'].includes(row.status) || !current()) return;
    const enabled = row.status === 'off';
    row.pending = true;
    row.pendingEnabled = enabled;
    paintWorld();
    try {
      const result = await submitWorldControl(current, () => invoke('set_ctw_enhancement', {
        key, value:1, enabled, expected_pid:source.pid, expected_world_session:source.world_session
      }));
      if (!current()) return;
      if (!confirmedRate(result, source, key, enabled, 1))
        throw new Error(result?.error || '法术限制切换结果未确认，请刷新状态');
      // Only commit this row. Another switch may already have a write in flight.
      let confirmed;
      try {
        confirmed = (await readSpellLimits(source)).find(item => item.key === key);
      } catch (error) {
        if (!current()) return;
        // A verified write without a matching snapshot leaves the state unknown.
        source.rows = [];
        source.error = String(error?.message || error);
        throw error;
      }
      if (!current()) return;
      row.status = confirmed.status;
      row.error = confirmed.error;
      if (row.status !== (enabled ? 'on' : 'off'))
        throw new Error(row.error || '法术限制读回不一致，请刷新状态');
      clearIpcNotice('set_ctw_enhancement');
      toast(label + (enabled ? ' 已开启' : ' 已关闭'));
    } catch (error) {
      if (current()) reportIpc('set_ctw_enhancement', error);
    } finally {
      row.pending = false;
      if (current()) paintWorld();
    }
  }

  function paintWorld() {
    const source = resources.patches;
    const writable = worldControlsWritable();
    if (!writable) {
      if (pendingEffect?.key) pendingEffect = null;
      if (source.value || source.loading) {
        source.version++;
        Object.assign(source, {value:null, loading:false, pending:null, time:0});
      }
    }
    if (pendingEffect?.key && source.value && !worldReply(source.value, pendingEffect)) pendingEffect = null;
    if (mapActive()) paintMapVisibility();
    if (spellLimits && (state.page !== 'world' || state.v2View || !worldControlsSession(source.value) ||
        !worldReply(source.value, spellLimits))) spellLimits = null;
    if (state.page !== 'world' || state.v2View) return;
    if (enhancementState?.world_session && worldControlsSession(source.value) &&
        !worldReply(source.value, enhancementState)) enhancementState = null;
    const rows = effectRows();
    const loading = writable && source.loading && !source.value;
    const busy = !!pendingEffect || source.loading;
    const limitsLoading = loading || (!!worldControlsSession(source.value) && (!spellLimits || spellLimits.loading));
    const reason = !connection.connected ? '未连接游戏' : !writable ? '当前版本未验证' :
      source.error || (source.value && !worldControlsSession(source.value) ? '本局会话未确认，请刷新状态' :
        source.value && !rows.length ? '未读到常驻效果，请刷新状态' : '状态未知');
    const refresh = document.querySelector('#main .heading-actions [data-action="refresh"]');
    if (refresh) {
      refresh.disabled = busy;
      refresh.setAttribute('aria-busy', String(busy));
    }
    let total = 0, read = 0, detail = '';
    for (const section of document.querySelectorAll('.world-layout .feature-group')) {
      const switches = section.querySelectorAll('.toggle-row .switch');
      if (!switches.length) continue;
      const limits = !!section.querySelector('[data-limit-key]');
      let enabled = 0, known = 0;
      for (const sw of switches) {
        const label = sw.getAttribute('aria-label');
        const target = sw.closest('.toggle-row');
        const key = limits ? target.dataset.limitKey : PATCH_BY_LABEL[label];
        const row = key && uniqueWorldRow(limits ? spellLimits?.rows || [] : rows, key);
        const valid = row?.status === 'on' || row?.status === 'off';
        const pending = valid && (limits ? !!row.pending : pendingEffect?.key === key);
        const checked = pending && key !== 'reveal_map' ?
          (limits ? row.pendingEnabled : pendingEffect.enabled) : row?.status === 'on';
        sw.disabled = !valid || (limits ? pending || source.loading : busy);
        sw.classList.toggle('on', checked);
        sw.setAttribute('aria-checked', String(checked));
        sw.setAttribute('aria-busy', String(pending || (limits && limitsLoading)));
        sw.title = pending ? '正在确认结果' : key === 'reveal_map' && valid ?
          '只影响本局显示。关闭后保留正常探索的新区域，换世界或退出工具自动恢复。' : row?.note || row?.error ||
          (valid ? (checked ? '已开启' : '已关闭') : (limits && spellLimits?.error) || reason);
        if (limits) {
          worldStatus(target.querySelector('small'), valid ? sw.title : '不可用', limitsLoading);
        } else if (effectRatePairs[key]) {
          const hint = target.querySelector('small');
          if (hint) {
            hint.dataset.original ??= hint.textContent;
            const value = valid && pairedWorldHint(key) || hint.dataset.original;
            if (hint.textContent !== value) hint.textContent = value;
          }
        }
        if (valid) {
          if (!limits) sw.dataset.patchKey = key;
          known++;
        } else {
          delete sw.dataset.patchKey;
          if (!detail && (row?.note || row?.error)) detail = label + ' · ' + sw.title;
        }
        if (checked) enabled++;
      }
      total += switches.length;
      read += known;
      worldStatus(section.querySelector('.panel-head small'), known === switches.length ? enabled + ' 项已启用' :
        known ? known + ' / ' + switches.length + ' 项可读' : limits ? '不可用' : reason,
        limits ? limitsLoading : loading);
    }
    const message = !connection.connected ? reason : !writable ?
      '当前版本未验证常驻效果与倍率，开关不可用。红门事件可独立读取。' :
      pendingEffect?.key ? '正在确认“' + pendingEffect.label + '”的状态…' :
      source.error || (rows.length ? '常驻效果已读取 ' + read + ' / ' + total + ' 项。' +
        (detail || spellLimits?.error || (read < total && !limitsLoading ? '状态未知的项目不可操作。' : '')) : reason);
    worldStatus(document.getElementById('world-read-status'), message, loading);
    worldStatus(document.getElementById('world-build'), !connection.connected ? '未连接游戏' :
      worldBuildLabel() + (writable ? ' · PID ' + connection.pid : ' · 本局只读'));
  }

  async function updateWorldEffect(key, label) {
    const source = resources.patches.value;
    const ctx = worldControlsSession(source);
    const row = uniqueWorldRow(effectRows(), key);
    if (!ctx || pendingEffect || resources.patches.loading || !['on', 'off'].includes(row?.status)) return;
    const enabled = row.status === 'off';
    const fromMap = key === 'reveal_map' && mapActive();
    const sameMap = () => !fromMap || worldReply(resources.map.value, ctx);
    if (!sameMap()) return;
    const operation = pendingEffect = {...ctx, key, label, enabled};
    paintWorld();
    try {
      const result = await submitWorldControl(() => pendingEffect === operation && sameMap() && worldControlsSession(source),
        () => invoke('toggle_other_feature', {
          key, enabled, expected_pid:ctx.pid, expected_world_session:ctx.world_session
        }));
      if (pendingEffect !== operation) return;
      if (!worldReply(result, ctx) || result.verified !== true || result.key !== key ||
          result.enabled !== enabled || (result.build != null && result.build !== source.build))
        throw new Error(result?.error || '常驻效果切换结果未确认，请刷新状态');
      await load('patches', true);
      if (pendingEffect !== operation) return;
      if (!sameMap() || !worldReply(resources.patches.value, ctx) ||
          uniqueWorldRow(effectRows(), key)?.status !== (enabled ? 'on' : 'off'))
        throw new Error(resources.patches.error || '常驻效果读回不一致，请刷新状态');
      clearIpcNotice('toggle_other_feature');
      toast(key === 'reveal_map' ? (enabled ? '临时全图可见已开启，探索记录不变' : '已关闭临时全图可见，游戏恢复正常光照') :
        label + (enabled ? ' 已开启' : ' 已关闭'));
    } catch (error) {
      if (pendingEffect === operation) reportIpc('toggle_other_feature', error);
    } finally {
      if (pendingEffect === operation) {
        pendingEffect = null;
        paintWorld();
      }
    }
  }

  function materialMatches(m,q) {
    return !q || (q.startsWith('#') ? q==='#'+m.id : String(m.id)===q ||
      m.name.toLowerCase().includes(q) || m.title.toLowerCase().includes(q));
  }
  function materialButton(m,active,attr='grid-mat',color=blockColor(m.id)) {
    const swatch=`<i style="background:${color}"></i>`;
    return `<button data-${attr}="${m.id}" class="${active?'active':''}" aria-pressed="${active}"
      title="${escape(m.title)} · ${escape(m.name)} #${m.id}">
      <div><b>${attr==='grid-mat'?`<span class="saved-art" data-item-art="${escape(m.name)}">${swatch}</span>`:swatch}${escape(m.title)}</b>
      <small>#${m.id}${m.title===m.name?'':' · '+escape(m.name)}</small></div>
      <span>${integer(m.front)}</span><span>${integer(m.inner)}</span></button>`;
  }

  // Read the explicitly chosen disk world only on request. There is no route
  // from this viewer to the inventory editor or the live map selection.
  const savedGrid = (() => {
    const EMPTY = 65535;
    const el = id => document.getElementById('saved-'+id);
    const active = () => state.page==='saves' && state.v2View==='maps' && !!el('canvas');
    const files = () => window.CTWSaveWorlds(activeSlot());
    const file = () => files().find(f=>f.name===filename);
    const request = () => {
      const f=file();
      return f ? {...slotArgs(activeSlot()),file:f.name,size:f.size,modified_ms:f.modified_ms} : null;
    };
    let profileKey='', filename='', identity='', revision=0, map=null, pending=false, message='';
    let layer='all', material=null, index=null, matches=[], current=-1;
    const names=new Map();
    const clamp=(n,a,b)=>Math.min(b,Math.max(a,n));
    const MAX_ZOOM=64;
    let palette=null, planes=null, mask=null, zoom=1, cx=0, cy=0, frame=0, drag=null, dragged=false;
    const resize=new ResizeObserver(queue);
    // Only use the terrain preview. The disk world owns its camera and block namespace.
    const terrain=window.CTWMapViewport({
      active:()=>false,view:{texture:true},
      blocks:{revision:()=>revision,color:id=>palette.color(id),request:id=>palette.request(id,true)}
    });
    function prepareTerrain() {
      const {width,height,tiles,materials}=map;
      const front=Uint16Array.from(tiles,t=>t[0]), w2=Uint16Array.from(tiles,t=>t[1]);
      const empty=new Uint16Array(tiles.length).fill(EMPTY);
      const all={width,height,cells:tiles.length,front,w2};
      planes={all,front:{...all,w2:empty},inner:{...all,front:w2,w2:empty}};
      // A fresh queue lets a new save load even if the previous IPC is still pending.
      palette=window.CTWMapPalette({invoke,currentMapSession:()=>null,changed:()=>{},draw:queue});
      palette.update(all);
      palette.backupNames(materials.map(({id,name})=>({id,name,title:name})));
      cx=width/2;cy=height/2;
    }
    const inLayer = (pair,id) => (layer!=='inner' && pair[0]===id) || (layer!=='front' && pair[1]===id);
    const label = id => id===EMPTY ? '空' : (names.get(id)?.title || '未知')+' #'+id;
    function clear(reason='') {
      document.getElementById('map-copy')?.closest('.dialog-overlay')?.remove();
      document.querySelector('#save-structures,.room-history[data-disk]')?.closest('.dialog-overlay')?.remove();
      revision++;
      identity='';
      stopDrag();
      if (frame) cancelAnimationFrame(frame);
      resize.disconnect();
      terrain.reset();
      palette?.reset();
      map=palette=planes=mask=null;
      frame=0;zoom=1;dragged=false;
      pending=false;
      names.clear();
      message=reason;
      material=index=null;
      layer='all';
      matches=[];
      current=-1;
      if (el('filter')) el('filter').value='';
    }
    function reset() {
      clear();
      profileKey=filename='';
    }
    function verify(result,args) {
      if (!result?.ok) throw new Error(result?.error || '存档地图读取失败');
      if (!result.read_only || Object.entries(args).some(([k,v])=>result[k]!==v))
        throw new Error('地图来源或文件版本不一致，请重新读取');
      const {width:w,height:h,tiles,materials,sha256}=result;
      if (![w,h].every(n=>Number.isInteger(n) && n>0 && n<=1000) || w*h>200000 ||
          !Array.isArray(tiles) || tiles.length!==w*h || !Array.isArray(materials) || !materials.length ||
          !/^[a-f0-9]{64}$/i.test(sha256)) throw new Error('存档地图尺寸或摘要异常');
      const counts=new Map();
      for (const m of materials) {
        if (!Number.isInteger(m.id) || m.id<0 || m.id>=EMPTY || counts.has(m.id) ||
            !m.name || typeof m.name!=='string' || typeof m.title!=='string')
          throw new Error('存档方块目录无效');
        counts.set(m.id,[0,0]);
      }
      for (const pair of tiles) {
        if (!Array.isArray(pair) || pair.length!==2) throw new Error('存档图层数据不完整');
        for (let i=0;i<2;i++) {
          if (pair[i]===EMPTY) continue;
          const entry=counts.get(pair[i]);
          if (!entry) throw new Error('存档图层包含未知方块');
          entry[i]++;
        }
      }
      for (const m of materials) {
        const [a,b]=counts.get(m.id);
        if (a!==m.front || b!==m.inner || a+b===0) throw new Error('存档方块数量与格子不一致');
      }
    }
    async function read() {
      const args=request();
      if (!args || pending) return;
      clear();
      const version=revision;
      identity=JSON.stringify(args);
      pending=true;
      paint();
      const valid=()=>active() && revision===version && identity===JSON.stringify(request());
      try {
        const result=await invoke('get_offline_save_map',args);
        if (!valid()) return;
        verify(result,args);
        map=result;
        for (const row of map.materials) names.set(row.id,row);
        prepareTerrain();
      } catch(error) {
        if (valid()) message=String(error?.message||error);
      } finally {
        if (valid()) { pending=false; paint(); }
      }
    }
    function list() {
      const q=el('filter').value.trim().toLowerCase();
      const rows=[...names.values()].filter(m=>(layer==='all' || m[layer]) && materialMatches(m,q));
      const total=m=>layer==='all' ? m.front+m.inner : m[layer];
      rows.sort((a,b)=>total(b)-total(a)||a.id-b.id);
      if (material!=null && !rows.some(m=>m.id===material)) {
        mask=material=index=null;
        matches=[];
        current=-1;
        draw();
      }
      text('#saved-count',map ? rows.length+' / '+names.size+' 种' : '未读取');
      el('list').innerHTML=rows.map(m=>materialButton(m,m.id===material,'grid-mat',palette.color(m.id))).join('') ||
        '<p class="help">'+(map?'没有符合条件的方块':'读取后显示方块和各层数量')+'</p>';
    }
    function select(id,locate=true) {
      const previous=index;
      mask=null;
      material=id;
      index=null;
      matches=[];
      current=-1;
      if (id!=null) {
        map.tiles.forEach((pair,i)=>{ if (inLayer(pair,id)) matches.push(i); });
        if (matches.length) {
          current=locate?0:Math.max(0,matches.indexOf(previous));
          index=matches[current];
          reveal(index,locate);
        }
      }
      for (const b of el('list').querySelectorAll('[data-grid-mat]')) {
        const selected=Number(b.dataset.gridMat)===material;
        b.classList.toggle('active',selected);
        b.setAttribute('aria-pressed',String(selected));
      }
      draw();
    }
    function info() {
      const point=map && index!=null ? map.tiles[index] : null;
      el('cell').innerHTML=point ? `<b>(${index%map.width}, ${Math.floor(index/map.width)})</b>　前景 ${escape(label(point[0]))}　内层 ${escape(label(point[1]))}` :
        (map?'滚轮缩放查看材质 · 拖动平移 · 单击选格 · 方向键移动':'坐标从左上角 (0, 0) 开始');
      text('#saved-match',matches.length ? (current<0?'—':integer(current+1))+' / '+integer(matches.length)+' 格' : '选择方块查看位置');
      el('prev').disabled=el('next').disabled=matches.length<2 && current>=0 || !matches.length;
      el('clear').disabled=!map || (index==null && material==null && !el('filter').value);
    }
    function layout(canvas) {
      const box=canvas.getBoundingClientRect(),{width:w,height:h}=box;
      const s=Math.min(w/map.width,h/map.height)*zoom;
      return {box,w,h,s,left:cx-w/(2*s),top:cy-h/(2*s)};
    }
    function queue() {
      if (!frame && map && active()) frame=requestAnimationFrame(()=>{
        frame=0;
        if (active() && map) renderTerrain();
      });
    }
    function renderTerrain() {
      const canvas=el('canvas');
      canvas.classList.toggle('zoomed',zoom>1);
      text('#saved-fit',Math.round(zoom*100)+'% · 复位');
      el('out').disabled=zoom<=1;
      el('in').disabled=zoom>=MAX_ZOOM;
      const view=layout(canvas), {w,h,s,left,top}=view;
      if (!s) return;
      const k=Math.min(window.devicePixelRatio||1,2,3072/w,2160/h);
      const width=Math.max(1,Math.round(w*k)),height=Math.max(1,Math.round(h*k));
      if (canvas.width!==width || canvas.height!==height) {
        canvas.width=width;canvas.height=height;
      }
      const ctx=canvas.getContext('2d');
      ctx.setTransform(width/w,0,0,height/h,0,0);
      ctx.clearRect(0,0,w,h);
      terrain.previewTerrain(ctx,planes[layer],view);
      if (material!=null && matches.length) {
        // Keep the search overlay at one pixel per cell, independent of zoom.
        if (!mask) {
          mask=document.createElement('canvas');
          mask.width=map.width;mask.height=map.height;
          const tint=mask.getContext('2d');
          tint.fillStyle='#06121dc0';tint.fillRect(0,0,map.width,map.height);
          tint.fillStyle='#ffd269';
          for (const i of matches) tint.fillRect(i%map.width,Math.floor(i/map.width),1,1);
        }
        ctx.imageSmoothingEnabled=false;
        ctx.globalAlpha=s>=7 ? .48 : .92;
        ctx.drawImage(mask,-left*s,-top*s,map.width*s,map.height*s);
        ctx.globalAlpha=1;
      }
      if (index!=null) {
        const side=Math.max(7,s), x=(index%map.width+.5-left)*s-side/2;
        const y=(Math.floor(index/map.width)+.5-top)*s-side/2;
        ctx.strokeStyle='#101821';ctx.lineWidth=4;ctx.strokeRect(x,y,side,side);
        ctx.strokeStyle='#fff';ctx.lineWidth=2;ctx.strokeRect(x,y,side,side);
      }
    }
    function draw() {
      const canvas=el('canvas');
      info();
      el('fit').disabled=!map;
      if (!map) {
        canvas.hidden=true;
        canvas.width=canvas.height=1;
        el('in').disabled=el('out').disabled=true;
        text('#saved-fit','100% · 复位');
        return;
      }
      canvas.hidden=false;
      canvas.style.setProperty('--ratio',String(map.width/map.height));
      renderTerrain();
    }
    function center(x,y) {
      cx=clamp(x,0,map.width);cy=clamp(y,0,map.height);
    }
    function scale(factor,event) {
      const next=clamp(zoom*factor,1,MAX_ZOOM);
      if (event && next!==zoom) {
        const {box,w,h,s}=layout(el('canvas'));
        if (!s) return;
        const shift=(1-zoom/next)/s;
        center(cx+(event.clientX-box.left-w/2)*shift,cy+(event.clientY-box.top-h/2)*shift);
      }
      zoom=next;
      if (zoom===1) center(map.width/2,map.height/2);
      queue();
    }
    function reveal(i,locate) {
      if (i==null) return;
      const {w,h,s}=layout(el('canvas'));
      if (!s) return;
      const x=i%map.width+.5,y=Math.floor(i/map.width)+.5;
      if (locate && zoom>1) center(x,y);
      else {
        const dx=Math.max(0,w/(2*s)-.5),dy=Math.max(0,h/(2*s)-.5);
        center(clamp(cx,x-dx,x+dx),clamp(cy,y-dy,y+dy));
      }
    }
    function setPoint(i,locate=false) {
      index=i;
      current=matches.indexOf(i);
      reveal(i,locate);
      draw();
    }
    window.addEventListener('wheel',e=>{
      if (!map || !active() || e.target!==el('canvas')) return;
      e.preventDefault();e.stopImmediatePropagation();
      if (!drag && e.deltaY) scale(e.deltaY<0?1.25:.8,e);
    },{capture:true,passive:false});
    window.addEventListener('pointerdown',e=>{
      if (!map || !active() || e.target!==el('canvas') || drag || e.button!==0) return;
      const canvas=e.target,{s}=layout(canvas);
      if (!s) return;
      dragged=false;
      drag={canvas,id:e.pointerId,x:e.clientX,y:e.clientY,cx,cy,s};
      canvas.focus({preventScroll:true});
      canvas.setPointerCapture(e.pointerId);
    },true);
    window.addEventListener('pointermove',e=>{
      if (!drag || drag.id!==e.pointerId) return;
      const dx=e.clientX-drag.x,dy=e.clientY-drag.y;
      if (!dragged && Math.hypot(dx,dy)<4) return;
      dragged=true;
      drag.canvas.classList.add('panning');
      center(drag.cx-dx/drag.s,drag.cy-dy/drag.s);
      queue();
    },true);
    function stopDrag(e) {
      if (!drag || (e && drag.id!==e.pointerId)) return;
      const {canvas,id}=drag;
      drag=null;
      canvas.classList.remove('panning');
      if (canvas.hasPointerCapture(id)) canvas.releasePointerCapture(id);
    }
    for (const type of ['pointerup','pointercancel','lostpointercapture']) window.addEventListener(type,stopDrag,true);
    function paint() {
      if (!active()) return;
      const key=slotKey(activeSlot());
      const choices=files();
      const selected=key===profileKey && file();
      if (key!==profileKey || (!selected && filename)) {
        const stale=!!identity;
        clear(stale?'槽位或地图文件已变化，请重新选择和读取':'');
        filename='';
        profileKey=key;
      }
      if (!filename) filename=choices[0]?.name || '';
      if (identity && identity!==JSON.stringify(request())) clear('存档已更新，请重新读取地图');
      const updateSelect=(node,options,value,none)=>{
        const html=options.join('') || `<option value="">${none}</option>`;
        if (node.optionsKey!==html) { node.optionsKey=html; node.innerHTML=html; }
        if (value!==node.value) node.value=value;
        node.disabled=!options.length;
      };
      updateSelect(el('slot'),saveRows().map((row,i)=>`<option value="${i}">${escape(slotLabel(row))}</option>`),
        key?String(state.slot):'','没有存档');
      el('slot').title=activeSlot()?.folder || '';
      updateSelect(el('file'),choices.map(f=>`<option value="${escape(f.name)}">${escape(f.name)}</option>`),filename,'没有地图文件');
      const load=el('load');
      load.disabled=pending || !file();
      text('#saved-load',pending?'正在读取…':map?'重新读取':'读取地图');
      el('refresh').disabled=resources.saves.loading;
      el('filter').disabled=!map;
      el('edit').disabled=!map || !window.CTWMapCopy;
      el('structures').disabled=!map || !window.CTWSaveStructures;
      text('#saved-size',map?map.width+' × '+map.height+' · '+integer(map.tiles.length)+' 格':'只读');
      text('#saved-stamp',map ?
        `${map.file} · ${map.magic} / ${map.version} · ${new Date(map.modified_ms).toLocaleString('zh-CN',{hour12:false})} · SHA-256 ${map.sha256.slice(0,12)}…` :
        '只读查看磁盘记录，本局未保存的变化不会显示。');
      el('stamp').title=map?.sha256 || '';
      const hint=el('hint');
      hint.hidden=!!map;
      text('#saved-hint',message || (pending?'正在读取双层地图…':!key?resources.saves.error || (resources.saves.loading?'读取存档列表…':'没有可用存档'):
        !file()?'此槽位没有 gameN.sav 地图文件':'选择文件后点击「读取地图」'));
      for (const b of document.querySelectorAll('[data-grid-layer]')) {
        b.disabled=!map;
        b.classList.toggle('active',layer===b.dataset.gridLayer);
        b.setAttribute('aria-pressed',String(layer===b.dataset.gridLayer));
      }
      const canvas=el('canvas');
      if (canvas.grid===map && canvas.layer===layer && canvas.revision===revision) return;
      if (canvas.grid!==map) {
        stopDrag();
        resize.disconnect();
        if (map) resize.observe(canvas);
      }
      canvas.grid=map;
      canvas.layer=layer;
      canvas.revision=revision;
      list();
      draw();
    }
    window.addEventListener('change',e=>{
      if (!active()) return;
      if (e.target===el('slot')) {
        const row=saveRows()[Number(e.target.value)];
        if (!row) return;
        chosenSlot=slotKey(row);
        reset();
        syncSaveSlots();
      } else if (e.target===el('file')) {
        filename=e.target.value;
        clear();
      } else return;
      paint();
    },true);
    window.addEventListener('input',e=>{
      if (active() && e.target===el('filter')) {list();info();}
    },true);
    window.addEventListener('keydown',e=>{
      if (!active() || !map || e.target!==el('canvas')) return;
      const delta={ArrowLeft:[-1,0],ArrowRight:[1,0],ArrowUp:[0,-1],ArrowDown:[0,1]}[e.key];
      if (!delta) return;
      e.preventDefault();
      e.stopImmediatePropagation();
      const {width:w,height:h}=map;
      const i=index??0, x=i%w+delta[0], y=Math.floor(i/w)+delta[1];
      setPoint(index==null?0:Math.max(0,Math.min(h-1,y))*w+Math.max(0,Math.min(w-1,x)));
    },true);
    async function inspectPair(survey,stillOpen){
      const {source}=survey;
      await load('saves',true);
      if (!active()||!stillOpen()) return;
      const row=saveRows().find(r=>slotKey(r)===slotKey(source));
      const f=row&&window.CTWSaveWorlds(row).find(f=>f.name===source.file);
      if(resources.saves.error||!f||f.size!==source.size||f.modified_ms!==source.modified_ms)
        throw Error('筛查后存档目录有变化，请重新筛查。');
      chosenSlot=slotKey(row);
      reset();syncSaveSlots();paint();
      filename=source.file;paint();
      await read();
      if(!active()||!stillOpen()) return;
      if(!map||!Object.entries(source).every(([k,v])=>map[k]===v))
        throw Error(message||'地图与筛查结果不符，请重新筛查。');
      return structures(survey);
    }
    function structures(survey=null){
      const selected=map, stamp=revision;
      const isCurrent=()=>active() && map===selected && stamp===revision && identity===JSON.stringify(request());
      const editLayers=outline=>{
        if(isCurrent())window.CTWMapCopy({map,index:null,material:null,layer:'front',invoke,
          dialog,blockColor:palette.color,integer,escape,isCurrent,outline});
      };
      return window.CTWSaveStructures({map,invoke,dialog,escape,isCurrent,generations,editLayers,survey,locate:(x,y)=>{
        if(!isCurrent())return;
        document.querySelector('#save-structures,.room-history[data-disk]')?.closest('.dialog-overlay')?.remove();
        el('filter').value='';
        material=null;matches=[];layer='all';mask=null;
        list();setPoint(y*map.width+x,true);paint();
        el('canvas').focus({preventScroll:true});
      }});
    }
    window.addEventListener('click',e=>{
      if (!active()) return;
      if (e.target.closest('#saved-survey')){
        e.preventDefault();
        e.stopImmediatePropagation();
        return window.CTWRoomSurvey({invoke,dialog,escape,active,slotLabel,inspectPair});
      }
      if (!e.target.closest('.saved-map')) return;
      const b=e.target.closest('button,canvas');
      if (!b || b.disabled) return;
      e.preventDefault();
      e.stopImmediatePropagation();
      if (b===el('load')) return read();
      if (b===el('refresh')) {
        clear();
        paint();
        return load('saves',true);
      }
      if (!map) return;
      if (b===el('structures')) return structures();
      if (b===el('edit')) {
        const selected=map, stamp=revision;
        return window.CTWMapCopy({map,index,material,layer,invoke,dialog,blockColor:palette.color,integer,escape,
          isCurrent:()=>active() && map===selected && stamp===revision && identity===JSON.stringify(request())});
      }
      if (b===el('in') || b===el('out')) return scale(b===el('in')?1.25:.8);
      if (b===el('fit')) return scale(1/zoom);
      if (b.dataset.gridLayer) {
        layer=b.dataset.gridLayer;
        if (material!=null) select(material,false);
        paint();
      } else if (b.dataset.gridMat!=null) {
        const id=Number(b.dataset.gridMat);
        select(material===id?null:id);
      } else if (b===el('clear')) {
        el('filter').value='';
        select(null);
        list();
      } else if (b===el('next') || b===el('prev')) {
        const n=matches.length;
        if (!n) return;
        current=((current<0 && b===el('prev')?0:current)+(b===el('prev')?-1:1)+n)%n;
        index=matches[current];
        reveal(index,true);
        draw();
      } else if (b===el('canvas')) {
        if (dragged) { dragged=false;return; }
        const {box,left,top,s}=layout(b);
        const x=Math.floor(left+(e.clientX-box.left)/s);
        const y=Math.floor(top+(e.clientY-box.top)/s);
        if (x>=0 && y>=0 && x<map.width && y<map.height) setPoint(y*map.width+x);
      }
    },true);
    return {paint,reset};
  })();

  // 页码跟随当前列表，重新读取期间保留，收到同一来源的新结果后再夹取。
  function resourcePage(name, matches, filterKey, repaint, busy, total = matches?.length) {
    const pager = document.getElementById(name+'-pages');
    pager.hidden = !matches;
    if (!matches) return [];
    const pages = Math.max(1, Math.ceil(matches.length / itemPageSize));
    const page = pager.filterKey === filterKey ? Math.min(pager.page, pages) : 1;
    const start = (page - 1) * itemPageSize, end = Math.min(start + itemPageSize, matches.length);
    const scroll = document.querySelector('.'+name+'-scroll');
    if (pager.filterKey !== filterKey || pager.page !== page) scroll.scrollTop = 0;
    pager.filterKey = filterKey;
    pager.page = page;
    text('#'+name+'-range', `${matches.length ? start+1 : 0}–${end} / ${matches.length} 项` +
      (total > matches.length ? `（共 ${total} 项）` : ''));
    text('#'+name+'-page-count', `第 ${page} / ${pages} 页`);
    const targets = {first:1, prev:page-1, next:page+1, last:pages};
    for (const button of pager.querySelectorAll('[data-list-page]')) {
      const target = targets[button.dataset.listPage];
      button.disabled = busy || target < 1 || target > pages || target === page;
      button.onclick = () => {
        pager.page = target;
        scroll.scrollTop = 0;
        repaint();
      };
    }
    return matches.slice(start, end);
  }

  const offlineCache = { key:'', version:0, data:null, tab:'inventory', picked:null, grant:null, pending:false, file:'' };
  let offlineWorld = {key:'',file:''};
  function resetOffline() {
    document.querySelector('[data-save-apply]')?.closest('.dialog-overlay')?.remove();
    Object.assign(offlineCache, {key:'', file:'', data:null, picked:null, grant:null, pending:false, version:offlineCache.version+1});
  }
  function offlineRows() {
    const data = offlineCache.data;
    return (offlineCache.tab === 'tech' ? data?.technology : data?.entries) || [];
  }
  const offlineProgress = p => Number.isFinite(p) ? Number((p * 100).toFixed(3)) + '%' : '未知';
  function offlineDelta(grant) {
    const progress = Number.isFinite(grant.original_progress) && Number.isFinite(grant.candidate_progress)
      ? ' · 进度 ' + offlineProgress(grant.original_progress) + ' → ' + offlineProgress(grant.candidate_progress) : '';
    return `${grant.target_id} · ${grant.original} → ${grant.candidate}${progress}`;
  }
  function offlineFile(slot, key) {
    const select = document.getElementById('offline-world');
    const files = window.CTWSaveWorlds(slot);
    if (offlineWorld.key !== key) offlineWorld = {key,file:files[0]?.name||''};
    const valid = files.some(f=>f.name===offlineWorld.file);
    const stamp = JSON.stringify([key, files.map(f=>f.name), valid]);
    if (select.dataset.key !== stamp) {
      select.dataset.key = stamp;
      select.replaceChildren();
      if (!valid) select.add(new Option(files.length?'请重新选择文件':'没有世界文件',''));
      for (const f of files) select.add(new Option(f.name,f.name));
    }
    select.hidden = valid && files.length===1;
    select.disabled = offlineCache.pending || resources.saves.loading || !files.length;
    select.value = valid ? offlineWorld.file : '';
    return select.value;
  }
  window.addEventListener('change',event=>{
    if(event.target.id!=='offline-world'||offlineCache.pending||resources.saves.loading)return;
    event.stopImmediatePropagation();
    offlineWorld={key:slotKey(activeSlot()),file:event.target.value};
    resetOffline();
    document.getElementById('offline-search').value='';
    paintOffline();
  },true);
  function paintOffline() {
    const table = document.getElementById('offline-table');
    if (!table || state.page !== 'saves' || state.v2View !== 'inventory') return;
    const slot = activeSlot(), key = slotKey(slot), cache = offlineCache;
    const file=offlineFile(slot,key);
    if (cache.key && (cache.key!==key || cache.file!==file)) resetOffline();
    if (key && file && cache.key !== key && !resources.saves.loading) {
      resetOffline();
      cache.key = key;cache.file = file;
      const version = cache.version;
      invoke('get_offline_save_data',{...slotArgs(slot),file,include_zero:true}).then(result => {
        if (version !== cache.version) return;
        cache.data = result?.ok && (result.file!==file || result.slot!==slot.slot)
          ? {ok:false,error:'读取结果与所选世界不符，请刷新。'}
          : result || {ok:false,error:'未返回数据'};
      }).catch(error => {
        if (version === cache.version) cache.data = {ok:false,error:String(error?.message || error)};
      }).finally(() => { if (version === cache.version) paintOffline(); });
    }
    const tech = cache.tab === 'tech', data = cache.data;
    const copyOnly=!!file && (!/^game1\.sav$/i.test(file) || data?.copy_only===true || data?.header?.version===2);
    if (saveRunning() || copyOnly) cache.grant=null;
    const copyButton=document.querySelector('[data-inv-open="disk"]');
    const basics=document.getElementById('offline-basics');
    if(basics)basics.disabled=!window.CTWSaveProject||!data?.ok||!data.sha256||!data.technology?.length||cache.pending||resources.saves.loading;
    const residents=document.getElementById('offline-residents');
    if(residents) residents.disabled=!window.CTWSavedResidents || !data?.ok || !data.sha256 || cache.pending || resources.saves.loading;
    const drops=document.getElementById('offline-drops');
    if(drops)drops.disabled=!window.CTWSavedDrops||!data?.ok||!data.sha256||cache.pending||resources.saves.loading;
    if(copyButton) {
      copyButton.hidden=false;
      copyButton.textContent=tech?'科技与整合副本':'编辑副本';
      copyButton.disabled=(tech?(!window.CTWSaveProject||!data?.technology?.length):!window.CTWInventoryCopy)||
        !data?.ok||!data.sha256||cache.pending||resources.saves.loading;
    }
    if (!cache.grant && !cache.pending) document.querySelector('[data-save-apply]')?.closest('.dialog-overlay')?.remove();
    const message = !key ? '未选择存档槽位' : !file ? '没有匹配的世界文件，请重新选择。' : !data ? '正在读取存档…' : !data.ok ? data.error || '读取失败'
      : copyOnly ? '仅编辑独立副本。库存、科技和地图清单必须来自同一份世界文件。'
      : saveRunning() ? (tech?'游戏运行中或尚未确认退出，可编辑科技副本，或合并同一原档的库存和地图清单。':'游戏正在运行或尚未确认退出，可编辑独立库存副本。') : '已读取存档。先生成候选并核对差异，确认后自动备份并写入。';
    text('.subpage-note span', message);
    text('#offline-source', slotLabel(slot) + (data?.file && document.getElementById('offline-world').hidden ? ' · ' + data.file : ''));
    text('#offline-column',tech ? '当前状态' : '当前数量');
    text('#offline-value-label',tech ? '当前状态' : '当前数量');
    text('#offline-edit-label',tech ? '科技状态（0 锁定、1 可研究、2 已完成）' : '数量');
    for (const b of document.querySelectorAll('[data-offline-tab]')) b.classList.toggle('active',b.dataset.offlineTab === cache.tab);
    const input = document.getElementById('offline-qty'), mode = document.getElementById('offline-mode');
    mode.closest('label').hidden = tech || copyOnly;
    mode.disabled = tech || copyOnly || cache.pending;
    input.closest('label').hidden = copyOnly;
    document.querySelector('[data-v2="prepare-offline"]').hidden=copyOnly;
    document.getElementById('confirm-offline-btn').hidden=copyOnly;
    text('#offline-inspector-label',copyOnly?'条目详情':'候选修改');
    text('.offline-layout .inspector .panel-head .tag',copyOnly?'仅副本':'不直接覆盖');
    document.querySelector('[data-v2="refresh-offline"]').disabled = !file || !data || cache.pending || resources.saves.loading;
    const rows = offlineRows(), body = table.querySelector('tbody');
    const query = document.getElementById('offline-search').value.toLowerCase().trim();
    const filterKey = JSON.stringify([key, file, cache.tab, query]);
    if (body.source !== data || body.filterKey !== filterKey) {
      body.source = data;
      body.filterKey = filterKey;
      // 保留原始下标，搜索和翻页均不能改变编辑目标。
      body.offlineMatches = data?.ok ? rows.map((row,i) => ({row,i})).filter(({row}) =>
        [row.title,row.id].some(v=>v?.toLowerCase().includes(query))) : null;
    }
    const visible = resourcePage('offline', body.offlineMatches, filterKey, paintOffline, cache.pending, rows.length);
    if (cache.picked && !visible.some(({row})=>row===cache.picked)) cache.picked = cache.grant = null;
    const picked = cache.picked;
    const stamp = JSON.stringify([cache.version, filterKey, !!data, visible[0]?.i, picked?.id, message]);
    if (body.dataset.stamp !== stamp) {
      body.dataset.stamp = stamp;
      body.innerHTML = visible.map(({row,i}) =>
        `<tr data-offline-item="${i}" class="${picked === row ? 'selected' : ''}"><td><b>${escape(row.title||row.id)}</b>${row.title&&row.title!==row.id?'<small>'+escape(row.id)+'</small>':''}</td>` +
        `<td class="mono">${escape(tech ? row.state_text ?? row.state : integer(row.quantity))}</td>` +
        `<td class="help">${tech ? '进度 ' + offlineProgress(row.progress) : '来自存档'}</td>` +
        `<td><button class="textbtn" data-offline-select="${i}">选择</button></td></tr>`).join('')
        || `<tr><td colspan="4" class="empty-state">${escape(data?.ok ? (tech && data.technology_error) || '没有匹配的条目' : message)}</td></tr>`;
    }
    text('#offline-item-name',picked ? (picked.title && picked.title!==picked.id ? picked.title+' · '+picked.id : picked.id) : '请先选择条目');
    text('#offline-current',picked ? (tech ? picked.state_text ?? picked.state : integer(picked.quantity)) : '—');
    const inputKey = JSON.stringify([cache.version,cache.tab,picked?.id]);
    if (input.dataset.key !== inputKey) {
      input.dataset.key = inputKey;
      input.value = picked ? String(tech ? picked.state : picked.quantity) : '';
      mode.selectedIndex = 0;
      cache.grant = null;
    }
    input.max = tech ? '2' : '2000000000';
    const locked = copyOnly || !picked || !data?.ok || !data?.sha256 || saveRunning() || cache.pending || resources.saves.loading;
    input.disabled = locked;
    document.querySelector('[data-v2="prepare-offline"]').disabled = locked;
    document.getElementById('confirm-offline-btn').disabled = locked || !cache.grant;
    const grant = cache.grant;
    text('#offline-staging',copyOnly ? '使用“'+(tech?'科技与整合副本':'编辑副本')+'”调整所选世界。原槽位保持不变。'
      : grant ? `${offlineDelta(grant)}。候选已生成，尚未写入。`
      : cache.pending ? '正在处理…' : '选择条目并输入目标值后，可生成候选。');
  }
  for (const type of ['input','change']) window.addEventListener(type,event => {
    if (!['offline-search','offline-mode','offline-qty'].includes(event.target.id)) return;
    event.stopImmediatePropagation();
    if (event.target.id !== 'offline-search') offlineCache.grant = null;
    paintOffline();
  },true);

  async function offlineAction(button) {
    const cache = offlineCache, slot = activeSlot();
    if (cache.pending || !slot || cache.key !== slotKey(slot)) return;
    if (button.dataset.v2 === 'refresh-offline') {
      if (!resources.saves.loading) { resetOffline(); paintOffline(); }
      return;
    }
    if (button.dataset.offlineTab) {
      cache.tab = button.dataset.offlineTab;
      cache.picked = cache.grant = null;
      document.getElementById('offline-search').value = '';
      paintOffline(); return;
    }
    const index = button.dataset.offlineSelect ?? button.dataset.offlineItem;
    if (index !== undefined) {
      cache.picked = offlineRows()[Number(index)] || null;
      cache.grant = null;
      paintOffline(); return;
    }
    if (!cache.picked || !cache.data?.sha256 || cache.data.copy_only || cache.data.header?.version===2 ||
        !/^game1\.sav$/i.test(cache.file) || saveRunning() || resources.saves.loading) return;
    const tech = cache.tab === 'tech', row = cache.picked;
    const input = document.getElementById('offline-qty'), qty = Number(input.value);
    const add = !tech && document.getElementById('offline-mode').selectedIndex === 1;
    if (input.value === '' || !Number.isInteger(qty) || qty < (add ? 1 : 0) || qty > (tech ? 2 : 2000000000)) {
      toast(tech ? '科技状态只能是 0、1 或 2' : '请输入有效整数，增量必须大于 0');
      return;
    }
    const grant = cache.grant;
    if (button.dataset.v2 === 'confirm-offline') {
      if (!grant) return;
      dialog('确认替换原存档',`<p class="help" style="overflow-wrap:anywhere">${escape(grant.source)}<br>${escape(offlineDelta(grant))}<br>确认后核对原文件和候选文件，并先创建快照。</p><button class="btn primary" data-save-apply>确认写入</button>`);
      document.querySelector('[data-save-apply]').offlineGrant=grant;
      return;
    }
    const applying = button.hasAttribute('data-save-apply');
    if (applying && (!grant || button.offlineGrant!==grant)) return;
    const command = applying ? 'confirm_offline_save_edit' : tech ? 'prepare_offline_technology_edit'
      : add ? 'prepare_offline_inventory_grant' : 'prepare_offline_inventory_edit';
    const payload = applying ? {slot:slot.slot,token:grant.token,phrase:'APPLY'}
      : {...slotArgs(slot),expected_sha256:cache.data.sha256,...(tech ? {tech_id:row.id,state:qty}
        : add ? {item_id:row.id,add_quantity:qty} : {item_id:row.id,quantity:qty})};
    const version = cache.version;
    cache.pending = true;
    cache.grant = null;
    button.disabled = true;
    paintOffline();
    try {
      const result = await invoke(command,payload);
      if (!result?.ok) throw new Error(result?.error || '操作失败');
      if (applying) {
        toast('已写入并回读，备份 ' + escape(result.pre_edit_snapshot));
        refreshSaves();
      } else if (version === cache.version && cache.picked===row && !saveRunning() && result.token && result.target_id === row.id && result.slot === slot.slot) {
        if (tech && (result.original !== row.state || result.candidate !== qty ||
            result.original_progress !== row.progress || result.candidate_progress !== (qty === 2 ? 1 : 0))) {
          throw new Error('候选的科技状态或进度与当前选择不一致，请重新读取。');
        }
        cache.grant = result;
      }
    } catch (error) {
      if (applying) refreshSaves();
      reportIpc(command,error);
    } finally {
      if (applying) button.closest('.dialog-overlay')?.remove();
      if (version === cache.version) cache.pending = false;
      paintOffline();
    }
  }

  /* 地图页：设计稿画的是程序生成的假风景（天空 + 三层山丘 + 噪点）。
     这里把 terrain() 换掉，用 map_scan 的真实格子数据上色。 */
  function blockColor(id) {
    if(id===65535)return null;
    return mapPalette.color(id);
  }
  function paintRealTerrain(ctx,w,h){
    const d=resources.map.value;
    ctx.clearRect(0,0,w,h);
    if(!d?.ok||!Array.isArray(d.front))return;
    ctx.imageSmoothingEnabled=false;
    ctx.drawImage(mapViewport.overview(d,'both',sceneVisibility(d)!==true),0,0,w,h);
  }
  if (typeof window !== 'undefined') window.terrain = paintRealTerrain;

  let pinGroup = null;
  function paintPins() {
    const rows = pinGroup?.rows;
    text('[data-map-pins]', rows ? '标记 ' + rows.length : '地图标记');
    const tool = document.querySelector('[data-map-pins]');
    if (tool) tool.title = pinGroup?.label || '按槽位管理本地标记';
    if (mapActive()) drawMap();
  }
  function clearPins() {
    pinGroup = null;
    document.getElementById('pin-panel')?.closest('.dialog-overlay')?.remove();
  }
  function openPinPanel() {
    const slots = saveRows().filter(row => row.pin_key);
    const data = resources.map.value;
    const cell = validCell(data,state.mapCell) ? {...state.mapCell} : null;
    dialog('地图标记', `<section id="pin-panel">
      <label class="field"><span>本地标记分组</span><select id="pin-group">
        <option value="">${slots.length ? '请选择存档来源和槽位' : '未找到存档槽位'}</option>
        ${slots.map(row => `<option value="${escape(row.pin_key)}" title="${escape(row.folder)}">${escape(slotLabel(row))}</option>`).join('')}
      </select></label>
      <p>请手动选择与地图对应的槽位。标记只保存在本地，换档后请核对。</p>
      <div id="pin-controls"></div><p role="status" id="pin-result"></p><div id="pin-list"></div>
    </section>`);
    const host = document.getElementById('pin-panel');
    const select = host.querySelector('select'), message = host.querySelector('#pin-result');
    const controls = host.querySelector('#pin-controls'), list = host.querySelector('#pin-list');
    if (slots.some(s=>s.pin_key === pinGroup?.key)) select.value = pinGroup.key;
    const render = (group,editing = -1) => {
      const pin = editing >= 0 ? group.rows[editing] : cell;
      message.textContent = '';
      controls.innerHTML = pin ? `<div class="input-line">
        <input id="pin-name" maxlength="36" aria-label="标记名称" placeholder="标记名称" value="${escape(pin.name || '')}">
        <button class="btn soft" data-pin-submit>${editing >= 0 ? '保存名称' : '添加'} · ${pin.col}, ${pin.row}</button>
        ${editing >= 0 ? '<button class="textbtn" data-pin-cancel>取消</button>' : ''}</div>`
        : '<div class="help">先在地图选格即可添加标记。</div>';
      list.innerHTML = group.rows.map((p,i) =>
        `<div class="pin-row"><button class="chip" data-pin-goto="${i}" ${validCell(data,p) ? '' : 'disabled'}
          title="${validCell(data,p) ? '居中定位' : '当前地图不可定位'}">${escape(p.name)} · ${p.col}, ${p.row}</button>
          <button class="textbtn" data-pin-edit="${i}">改名</button><button class="textbtn danger" data-pin-delete="${i}">移除</button></div>`
      ).join('') || '<div class="help">这个槽位还没有标记。</div>';
      const input = controls.querySelector('input');
      if (input) {
        input.onkeydown = e => {
          if (e.key === 'Enter' && !e.isComposing) controls.querySelector('button').click();
        };
        if (editing >= 0) input.select();
      }
      host.onclick = async event => {
        const btn = event.target.closest('button');
        if (!btn || group !== pinGroup || group.busy) return;
        const d = btn.dataset;
        if ('pinGoto' in d) {
          const target = group.rows[Number(d.pinGoto)];
          if (!validCell(resources.map.value,target)) return;
          host.closest('.dialog-overlay').remove();
          selectMapCells(target,target,true);
          return;
        }
        if ('pinEdit' in d) return render(group,Number(d.pinEdit));
        if ('pinCancel' in d) return render(group);
        const pins = group.rows.slice();
        if ('pinDelete' in d) {
          if (!btn.dataset.confirm) {
            btn.dataset.confirm = '1';
            btn.textContent = '确认移除';
            return;
          }
          pins.splice(Number(d.pinDelete),1);
        } else if ('pinSubmit' in d) {
          const name = input.value.trim();
          if (!name) { message.textContent = '请填写标记名称'; input.focus(); return; }
          if (editing >= 0) pins[editing] = {...pin,name};
          else pins.push({...pin,name});
        } else return;
        await requestGroup(group,pins);
      };
    };
    async function requestGroup(group,pins) {
      group.busy = true;
      select.disabled = !!pins;
      controls.inert = list.inert = true;
      message.textContent = pins ? '正在保存…' : '正在读取…';
      try {
        const result = await invoke(pins ? 'save_map_pins' : 'get_map_pins',
          {map_key:group.key, ...(pins ? {pins,expected:group.rows} : {})});
        if (pinGroup !== group) return;
        if (!result?.ok || result.map_key !== group.key || !Array.isArray(result.pins)
            || result.pins.some(p => typeof p?.name !== 'string' || !Number.isSafeInteger(p.col) || !Number.isSafeInteger(p.row)))
          throw new Error(result?.error || '标记数据异常');
        group.rows = result.pins;
        if (host.isConnected) render(group);
      } catch(error) {
        if (pinGroup !== group) return;
        pinGroup = null;
        if (host.isConnected) {
          select.value = '';
          controls.replaceChildren(); list.replaceChildren();
          message.textContent = String(error?.message || error);
        } else toast(String(error?.message || error));
      } finally {
        group.busy = false;
        if (pinGroup === group || !pinGroup) {
          select.disabled = controls.inert = list.inert = false;
          paintPins();
        }
      }
    }
    select.onchange = () => {
      list.replaceChildren(); controls.replaceChildren(); message.textContent = '';
      const slot = slots.find(row => row.pin_key === select.value);
      pinGroup = slot ? {key:slot.pin_key,label:slotLabel(slot),rows:null} : null;
      paintPins();
      if (pinGroup) requestGroup(pinGroup);
    };
    select.onchange();
  }
  window.addEventListener('click', event => {
    if (!event.target.closest('[data-map-pins]')) return;
    event.preventDefault(); event.stopImmediatePropagation();
    if (pinGroup?.busy) return toast('正在读取或保存标记');
    openPinPanel();
  },true);

  const mapSelection=window.CTWMapSelection;
  let pickMode='new';
  const picks=[];
  function paintSelection(){
    const bar=document.getElementById('mw-selection');
    if(!bar)return;
    bar.hidden=state.mapTool!=='select';
    if(bar.hidden)return;
    const drag=mapView.drag;
    const n=mapSelection.size(drag?.draft!==undefined?drag.draft:mapView.area);
    const operation=drag?.operation||pickMode;
    for(const b of bar.querySelectorAll('[data-pick-mode]')){
      b.setAttribute('aria-pressed',String(b.dataset.pickMode===operation));
      b.disabled=mapBatchBusy||!!drag;
    }
    bar.querySelector('[data-pick-back]').disabled=mapBatchBusy||!!drag||!picks.length;
    text('#mw-pick-count',n?'已选 '+n+' 格':'未选择');
  }
  function useSelection(area,cell,room){
    mapView.area=area;
    mapView.room=room||null;
    mapView.filter=false;
    state.mapCell=mapSelection.contains(area,cell)?{col:cell.col,row:cell.row}:mapSelection.first(area);
    paintMap();drawMap();
  }
  const pickOperation=e=>e.altKey?'subtract':e.shiftKey?'add':pickMode;
  function finishPick(drag,end){
    if(!end||drag.before!==mapView.area||drag.world!==mapView.world_session||!mapActive()||mapBatchBusy)return;
    const area=mapSelection.combine(drag.before,mapSelection.rect(drag.start,end),drag.operation);
    if(mapSelection.key(area)!==mapSelection.key(drag.before)){
      picks.push({area:drag.before,cell:state.mapCell,room:mapView.room});
      if(picks.length>32)picks.shift();
    }
    if(mapWriteEnabled&&!frontEditor.busy()&&(drag.moved||drag.operation!=='new'))mapToolPane('area');
    useSelection(area,end,null);
  }
  window.addEventListener('click',e=>{
    const b=e.target.closest('[data-pick-mode],[data-pick-back]');
    if(!b||!mapActive())return;
    e.preventDefault();e.stopImmediatePropagation();
    if(mapBatchBusy||mapView.drag||b.disabled)return;
    if(b.dataset.pickMode){
      pickMode=b.dataset.pickMode;
      paintSelection();
    }else if(picks.length){
      const prior=picks.pop();
      useSelection(prior.area,prior.cell,prior.room);
    }
  },true);
  const mapView = {
    layer: 'both', texture:true, objects:true, pane:'locate', workers: true, area: null, signature: '', drag: null,
    fogPreference:true,
    get fog(){return this.fogPreference && sceneVisibility(resources.map.value)!==true;},
    set fog(value){this.fogPreference=!!value;},
    results: null, query: '', search: 0, finding: false, saving: false, filter: false, markers: null
  };
  // 总览和地图共用同一份地图。等本局身份就绪再读取，避免跟随三秒轮询重复传输整张地图。
  let mapRequested=false,overviewRetryAt=0;
  function refreshOverviewPreview(basics,force){
    if(state.page!=='overview'||!connection.connected||!basics?.world_session||basics!==resources.basics.value)return;
    const map=resources.map;
    if(map.pending&&!force)return map.pending;
    const same=map.value?.pid===connection.pid&&map.value?.world_session===basics.world_session;
    if(!force&&(same?Date.now()-map.time<30000:map.failed&&Date.now()<overviewRetryAt))return;
    overviewRetryAt=Date.now()+9000;
    return load('map',force||!same);
  }
  window.addEventListener('click', event => {
    if (event.target.closest('[data-page="map"],[data-go="map"]')) mapRequested = true;
  }, true);
  const mapActive = () => state.page === 'map' && !state.v2View;
  function validCell(data, cell) {
    return !!data && Number.isInteger(cell?.row) && Number.isInteger(cell?.col)
      && cell.col >= 0 && cell.col < data.width && cell.row >= 0 && cell.row < data.height;
  }
  function clearMapState() {
    picks.length=0;pickMode='new';
    areaEditor.reset();frontEditor.reset();
    mapPalette.reset();mapViewport.reset();
    mapView.pane='locate';mapView.layer='both';state.mapTool='hand';
    mapNames.reset();
    clearPins();
    mapView.search++;
    Object.assign(mapView, {area: null, room:null, pid:null, signature: '', world_session: '', drag: null, results: null,
      query: '', finding: false, filter: false, markers: null});
    state.mapCell = null;
    state.panX = state.panY = 0;
    state.mapZoom = 100;
    if (mapWriteEnabled) {
      mapWriteEnabled = false;
      invoke('set_map_write_enabled', {enabled: false}).catch(error => reportIpc('set_map_write_enabled', error));
    }
  }
  function selectMapCells(start, end = start, center = false, room = null) {
    const data = resources.map.value;
    if (!validCell(data, start) || !validCell(data, end)) return;
    picks.length=0;
    mapView.room = room;
    state.mapCell = {col: end.col, row: end.row};
    mapView.area = {
      left: Math.min(start.col, end.col), top: Math.min(start.row, end.row),
      right: Math.max(start.col, end.col), bottom: Math.max(start.row, end.row)
    };
    mapView.filter = false;
    if (center) {
      const zoom = state.mapZoom / 100;
      state.panX = (0.5 - (end.col + .5) / data.width) * zoom;
      state.panY = (0.5 - (end.row + .5) / data.height) * zoom;
    }
    paintMap();
    drawMap();
  }
  function mapPoint(event,canvas,clip=false){return mapViewport.at(event,canvas,clip);}
  window.addEventListener('pointerdown', event => {
    const canvas = event.target;
    if (canvas.id !== 'map-canvas' || !resources.map.value || mapView.drag) return;
    const right = event.button === 2 && state.mapTool === 'select';
    if (event.button !== 0 && !right) return;
    const start = mapPoint(event,canvas);
    if (!start && state.mapTool !== 'hand' && !right) return;
    if(!right&&state.mapTool==='select'&&mapBatchBusy)return;
    if (right) event.preventDefault();
    canvas.skipClick=false;
    canvas.setPointerCapture(event.pointerId);
    mapView.drag = {canvas, right, id:event.pointerId, start, x:event.clientX, y:event.clientY,
      panX:state.panX || 0, panY:state.panY || 0, tool:right?'hand':state.mapTool};
    if(mapView.drag.tool==='select')Object.assign(mapView.drag,{
      before:mapView.area,world:mapView.world_session,operation:pickOperation(event)
    });
  }, true);
  window.addEventListener('pointermove', event => {
    const drag = mapView.drag;
    if (!drag || drag.id !== event.pointerId || !drag.canvas.isConnected) return;
    const dx = event.clientX-drag.x, dy = event.clientY-drag.y;
    if (!drag.moved && Math.hypot(dx,dy) < 4) return;
    drag.moved = true;
    if (drag.tool==='hand'||drag.tool==='brush') {
      if(drag.right)drag.canvas.style.cursor='grabbing';
      mapViewport.pan(drag,dx,dy);
    } else if(drag.tool==='select'){
      const end=mapPoint(event,drag.canvas,true);
      if(!end||drag.end?.col===end.col&&drag.end?.row===end.row)return;
      drag.end=end;
      drag.draft=mapSelection.combine(drag.before,mapSelection.rect(drag.start,end),drag.operation);
      paintSelection();if(mapView.pane==='area')areaEditor.paint();drawMap();
    }
  }, true);
  window.addEventListener('pointerup', event => {
    const drag = mapView.drag;
    if (!drag || drag.id !== event.pointerId) return;
    mapView.drag = null;
    if (!drag.canvas.isConnected) return;
    if(drag.right){
      drag.canvas.style.cursor=state.mapTool==='hand'?'grab':'crosshair';
      if(!drag.moved && state.mapTool==='select')mapViewport.sampleAt(event,drag.canvas);
      return;
    }
    if(drag.tool==='select'){
      drag.canvas.skipClick=true;
      finishPick(drag,mapPoint(event,drag.canvas,true)||drag.start);
      return;
    }
    drag.canvas.skipClick = !!drag.moved;
  }, true);
  function cancelMapDrag(e){
    const drag=mapView.drag;
    if(!drag || (e.pointerId!==undefined && drag.id!==e.pointerId))return;
    if(drag.right)drag.canvas.style.cursor=state.mapTool==='hand'?'grab':'crosshair';
    mapView.drag=null;
    if(drag.tool==='select'){
      drag.canvas.skipClick=true;paintMap();drawMap();
    }
  }
  for(const type of ['pointercancel','lostpointercapture'])window.addEventListener(type,cancelMapDrag,true);
  window.addEventListener('blur',cancelMapDrag);

  // Compare the already displayed terrain with the on-disk material dictionary.
  // Never use a numeric item ID as a block name, even for a favorite.
  const mapNames=(()=>{
    let snapshot=null, comparison=null, request=0;
    const list=()=>document.getElementById('map-names-list');
    const note=()=>document.getElementById('map-names-note');
    const input=()=>document.getElementById('map-names-query');
    function reset(reason='') {
      ++request;
      snapshot=comparison=null;
      if (mapView.results?.named) mapView.results=null;
      if (list()) {
        if (!reason) list().closest('.dialog-overlay')?.remove();
        else {
          list().replaceChildren();
          input().disabled=true;
          note().textContent=reason;
          document.getElementById('map-names-refresh').disabled=false;
        }
      }
    }
    function changed(data) {
      if (!snapshot) return;
      if (!data || snapshot.signature!==data.signature || snapshot.pid!==data.pid ||
          data.width!==snapshot.width || data.height!==snapshot.height ||
          !data.front.every((n,i)=>snapshot.front[i]===n && snapshot.w2[i]===data.w2[i])) {
        reset('地图已变化，请重新对照方块名称');
      }
    }
    function validate(data,result) {
      if (!result?.ok) throw new Error(result?.error || '方块名称核对失败');
      const {source,materials,excluded}=result;
      if (source?.state!=='grid' && source?.state!=='regional')
        throw new Error(scanMaterialNote(source) || '缺少可对照的地图');
      const omitted=new Set(excluded);
      if (!Number.isInteger(source.matching) || source.matching<1 || !Array.isArray(materials) ||
          !materials.length || materials.length>source.materials || !Array.isArray(excluded) ||
          excluded.length!==source.different_cells || omitted.size!==excluded.length ||
          (source.state==='grid')!==(excluded.length===0) || excluded.length>Math.floor(data.cells/1000) ||
          excluded.some(i=>!Number.isInteger(i) || i<0 || i>=data.cells))
        throw new Error('方块名称的对照范围不完整');
      const names=new Map(), counts=new Map();
      for (const m of materials) {
        if (!Number.isInteger(m.id) || m.id<0 || m.id>=65535 || names.has(m.id) ||
            !m.name || typeof m.name!=='string' || !m.title || typeof m.title!=='string')
          throw new Error('方块编号或名称不完整');
        names.set(m.id,m);
        counts.set(m.id,[0,0]);
      }
      for (let i=0;i<data.cells;i++) {
        if (omitted.has(i)) continue;
        const ids=[data.front[i],data.w2[i]];
        for (let side=0;side<2;side++) {
          if (ids[side]===65535) continue;
          const entry=counts.get(ids[side]);
          if (!entry) throw new Error('对照缺少当前地图的方块编号');
          entry[side]++;
        }
      }
      for (const m of materials) {
        const [front,inner]=counts.get(m.id);
        if (m.front!==front || m.inner!==inner || front+inner===0) throw new Error('方块数量已变化，请重新对照');
      }
      return {names,omitted,source};
    }
    function showRows() {
      if (!list() || !comparison) return;
      const q=input().value.trim().toLowerCase();
      const rows=[...comparison.names.values()].filter(m=>materialMatches(m,q))
        .sort((a,b)=>b.front+b.inner-a.front-a.inner || a.id-b.id);
      const n=comparison.omitted.size;
      note().textContent=rows.length+' / '+comparison.names.size+' 种 · '+
        (comparison.live?'本局地图 · 选择方块定位':n?'已排除两层对照有差异的 '+n+' 格':'前景和内层均与存档一致');
      list().innerHTML=rows.map(m=>materialButton(m,false,'map-mat')).join('') ||
        '<p class="help">没有符合条件的方块</p>';
      list().scrollTop=0;
    }
    async function open(force=false) {
      const data=resources.map.value;
      if (!data || !mapActive()) return;
      changed(data);
      if (force) reset();
      const version=++request;
      dialog('按名称查找方块',`<div class="saved-materials map-names">
        <div class="input-line"><label class="searchbox">${icon('search')}<input id="map-names-query" placeholder="搜索中文、名称或 #编号" aria-label="搜索地图方块" disabled></label>
        <button id="map-names-refresh" class="btn small" disabled>重新对照</button></div>
        <p id="map-names-note" class="help" role="status">正在对照本机存档中的两层地图…</p>
        <div class="saved-counts"><span>选择方块查看位置</span><span>前景</span><span>内层</span></div>
        <div id="map-names-list"></div></div>`);
      const target=list();
      const valid=()=>version===request && target===list() && mapActive();
      try {
        if(mapPalette.source()==='ready'){
          const names=new Map();
          for(const row of mapPalette.rows())if(row.count||row.inner){
            names.set(row.id,{id:row.id,title:row.label,name:row.key||'#'+row.id,front:row.count,inner:row.inner});
          }
          snapshot=data;
          comparison={live:true,names,omitted:new Set()};
          document.getElementById('map-names-refresh').hidden=true;
        }else if (!comparison) {
          snapshot=data;
          const result=await invoke('compare_map_materials',{width:data.width,height:data.height,front:data.front,inner:data.w2});
          if (!valid()) return;
          comparison=validate(data,result);
        }
        showRows();
        input().disabled=false;
        input().focus();
      } catch(error) {
        if (valid()) {
          snapshot=null;
          note().textContent=String(error?.message||error);
        }
      } finally {
        if (valid()) {
          document.getElementById('map-names-refresh').disabled=false;
          paintMap();
        }
      }
    }
    function choose(id) {
      const data=resources.map.value;
      changed(data);
      if (!comparison?.names.has(id) || !list() || !mapActive()) return;
      const cells=[];
      const m=comparison.names.get(id);
      for (let i=0;i<data.cells && cells.length<30;i++) {
        if (comparison.omitted.has(i)) continue;
        const point={col:i%data.width,row:Math.floor(i/data.width)};
        if (data.front[i]===id) cells.push({...point,layer:'front'});
        if (cells.length<30 && data.w2[i]===id) cells.push({...point,layer:'inner'});
      }
      list().closest('.dialog-overlay')?.remove();
      updateMapQuery(id);
      mapView.results={named:m.title,resource_id:id,cells,truncated:m.front+m.inner>cells.length};
      paintMapTools(data);
    }
    window.addEventListener('input',e=>{ if (e.target.id==='map-names-query') showRows(); },true);
    window.addEventListener('click',e=>{
      const b=e.target.closest('[data-map-names],#map-names-refresh,[data-map-mat]');
      if (!b || !mapActive()) return;
      e.preventDefault();
      e.stopImmediatePropagation();
      if (b.hasAttribute('data-map-mat')) choose(Number(b.dataset.mapMat));
      else open(b.id==='map-names-refresh');
    },true);
    function title(id,index) {
      if(mapActive() && mapPalette.name(id))return mapPalette.name(id);
      return comparison && !comparison.omitted.has(index) ? comparison.names.get(id)?.title || '' : '';
    }
    async function frontLabels(data) {
      const result=comparison || validate(data,await invoke('compare_map_materials',{
        width:data.width,height:data.height,front:data.front,inner:data.w2
      }));
      return [...result.names.values()];
    }
    return {reset,changed,title,frontLabels};
  })();

  function mapBlockId() {
    if(mapWriteEnabled&&mapView.pane==='tile')return frontEditor.choice();
    const value = document.getElementById('map-resource-id')?.valueAsNumber;
    return Number.isInteger(value) && value >= 0 && value < 65535 ? value : null;
  }
  function paintMapTools(data) {
    const id = mapBlockId(), favorites = resources.mapFavorites, ids = favorites.value?.ids;
    const favorite = document.querySelector('[data-map-favorite]');
    if (!favorite) return;
    favorite.disabled = !Array.isArray(ids) || id === null || mapView.saving;
    text('[data-map-favorite]', ids?.includes(id)?'取消收藏':mapWriteEnabled&&mapView.pane==='tile'?'收藏目标':'收藏当前');
    setHtml(document.getElementById('map-favs'), ids?.length ? ids.map(value =>
      `<button class="chip ${value === id ? 'active' : ''}" data-map-fav="${Number(value)}">${escape(mapNames.title(Number(value)))} #${Number(value)}</button>`).join('')
      : escape(favorites.error || (ids ? '暂无收藏' : '等待读取')));
    const find = document.querySelector('[data-map-find]');
    find.disabled = !data || id === null || mapView.finding;
    document.querySelector('[data-map-names]').disabled=!data;
    const results = mapView.results;
    const cells = results?.cells || [];
    setHtml(document.getElementById('map-results'), mapView.finding ? '正在查找…' :
      results?.error ? escape(results.error) : results ?
      '<p>' + (results.named?escape(results.named)+' · ':'') + (results.truncated ? '仅显示前 ' : '找到 ') + cells.length + ' 个位置</p>' +
      cells.map((cell,i) => `<button class="chip" data-map-hit="${i}">${cell.layer === 'inner' ? '内层' : '前景'} ${cell.col}, ${cell.row}</button>`).join('') : '');
    const workers = data?.dwarves || [];
    const notice=data?.dwarves_warning ? '<p class="help">'+escape(data.dwarves_warning)+'</p>' : '';
    setHtml(document.getElementById('map-dwarves'), notice+workers.map((d,i) =>
      `<button class="chip" data-map-dwarf="${i}">${escape(d.name)} · ${Number(d.col)}, ${Number(d.row)}</button>`).join('') || '<span class="help">未读到位置</span>');
  }
  function updateMapQuery(value,selectTarget=false) {
    mapView.search++;
    mapView.finding = false;
    mapView.results = null;
    mapView.query = String(value);
    if(selectTarget&&mapWriteEnabled&&value!==''&&value!=null){
      if(frontEditor.choose(Number(value)))mapToolPane('tile');
      else toast('该编号不在本局单格方块库内');
    }
    const input = document.getElementById('map-resource-id');
    if (input && input.value !== mapView.query) input.value = mapView.query;
    paintMapTools(resources.map.value);
  }
  window.addEventListener('input', event => {
    if (event.target.id === 'map-resource-id') updateMapQuery(event.target.value);
  }, true);
  window.addEventListener('change', event => {
    const field = {'map-layer':'layer','map-texture':'texture','map-objects':'objects','map-fog':'fog','map-workers':'workers'}[event.target.id];
    if (!field) return;
    if (field === 'fog' && event.target.disabled) return;
    if(field==='objects')mapViewport.refreshObjects();
    mapView[field] = field === 'layer' ? event.target.value : event.target.checked;
    if(field==='layer'){
      if(mapView.layer==='front'||mapView.layer==='w2'){
        if(!frontEditor.setLayer(mapView.layer==='w2'?'inner':'front'))
          mapView.layer=frontEditor.layer()==='inner'?'w2':'front';
        if(state.mapTool==='brush'&&frontEditor.choice()==null)state.mapTool='hand';
      }
      paintMap();
    }
    drawMap();
  }, true);
  async function findMapResource() {
    const id = mapBlockId(), data = resources.map.value;
    if (id === null || !data || mapView.finding) return;
    const version = ++mapView.search;
    mapView.finding = true;
    paintMapTools(data);
    try {
      const result = await invoke('map_find_resource',{resource_id:id, limit:30});
      if (version !== mapView.search) return;
      if (!result?.ok || (result.pid!=null && result.pid!==connection.pid) ||
          result.signature !== data.signature || result.resource_id !== id
          || !Array.isArray(result.cells) || !result.cells.every(cell => validCell(data,cell)))
        throw new Error(result?.error || '地图已变化，请刷新后重新查找');
      mapView.results = result;
    } catch (error) {
      if (version === mapView.search) mapView.results = {error:String(error.message || error)};
    } finally {
      if (version === mapView.search) {
        mapView.finding = false;
        if (mapActive()) paintMapTools(resources.map.value);
      }
    }
  }
  async function toggleMapFavorite() {
    const id = mapBlockId(), ids = resources.mapFavorites.value?.ids;
    if (id === null || !Array.isArray(ids) || mapView.saving) return;
    const values = ids.includes(id) ? ids.filter(value => value !== id) : [...ids, id];
    mapView.saving = true;
    paintMapTools(resources.map.value);
    try {
      const result = await invoke('save_map_favorite_blocks',{values});
      if (!result?.ok) throw new Error(result?.error || '保存失败');
      await load('mapFavorites',true);
    } catch (error) { reportIpc('save_map_favorite_blocks',error); }
    finally { mapView.saving = false; if (mapActive()) paintMapTools(resources.map.value); }
  }
  function inMapArea(row) {
    if (!mapView.filter) return true;
    const area = mapView.area, marker = mapView.markers?.find(d => d.address === row.address);
    return mapSelection.contains(area,marker);
  }
  async function creatureMapAction(locate) {
    const version=epoch,tab=state.creatureTab,source=resources.creatures.value;
    const target=focusedCreature;
    const current=()=>version===epoch && isCreaturePage() && state.creatureTab===tab;
    if(!locate && mapView.filter){mapView.filter=false;paintLists();return;}
    if(!locate && !mapView.area) return toast('请先在地图框选区域');
    const signature=mapView.signature;
    try {
      const data=await load('map',true);
      if(!current())return;
      const latest=await load('creatures',true);
      if(!current())return;
      if(!samePetWorld(source,latest)||!samePetWorld(data,latest)) return toast('本局或地图已变化，请重新读取');
      if (!locate) {
        if(!mapView.area || data.signature!==signature) return toast('地图已变化，请重新框选');
        mapView.filter=true;
        paintLists();
        return;
      }
      const row=latest.creatures?.find(item=>creatureKey(item)===target);
      if (focusedCreature!==target || !validCell(data,row)) return toast('生物位置已变化，请刷新列表');
      navigate('map');
      state.mapZoom=200;
      selectMapCells(row,row,true);
    } catch(error) { reportIpc('get_creature_list',error); }
  }
  async function dwarfMapAction(locate) {
    const address = selectedDwarf, version = epoch;
    if (!locate && mapView.filter) {
      mapView.filter = false;
      paintLists();
      return;
    }
    if (!locate && !mapView.area) return toast('请先在地图画布上选择范围');
    try {
      const result = await invoke('map_dwarf_markers');
      if (epoch !== version || !isCreaturePage() || state.creatureTab !== '矮人') return;
      if (!result?.ok || (result.pid!=null && result.pid!==connection.pid) ||
          !Array.isArray(result.dwarves)) throw new Error(result?.error || '位置读取失败');
      if (!locate) {
        if (result.dwarves_warning) return toast(result.dwarves_warning);
        if (!mapView.area || result.signature !== mapView.signature) {
          clearMapState();
          paintLists();
          return toast('地图已变化，请重新框选');
        }
        mapView.markers = result.dwarves;
        mapView.filter = true;
        paintLists();
        return;
      }
      if (selectedDwarf !== address) return;
      const marker = result.dwarves.find(row => row.address === address);
      if (!marker) return toast('当前地图没有这位矮人的位置');
      const data = await load('map', true);
      if (epoch !== version || !isCreaturePage() || state.creatureTab !== '矮人' || selectedDwarf !== address) return;
      if (!validCell(data,marker) || data.signature !== result.signature)
        return toast(resources.map.error || '地图已变化，请重新定位');
      const current = data.dwarves?.find(d => d.address === address);
      if (!validCell(data,current)) return toast('位置已失效，请刷新');
      navigate('map');
      state.mapZoom = 200;
      selectMapCells(current,current,true);
    } catch (error) { reportIpc('map_dwarf_markers',error); }
  }
  window.addEventListener('click', event => {
    const button = event.target.closest('[data-action="map-filter"],[data-action="locate-dwarf"],[data-map-find],[data-map-hit],[data-map-dwarf],[data-map-fav],[data-map-front-layer],[data-map-favorite],[data-map-tool],[data-map-reset]');
    if (!button) return;
    event.preventDefault(); event.stopImmediatePropagation();
    const key = button.dataset;
    if (key.action==='map-filter' && categoryForTab() && isCreaturePage()) return creatureMapAction(false);
    if (key.action) return dwarfMapAction(key.action === 'locate-dwarf');
    if (key.mapTool) {
      if(button.disabled)return;
      if(key.mapTool==='brush'){
        if(!mapWriteEnabled||frontEditor.choice()==null)return;
        mapToolPane('tile');
      }
      state.mapTool=key.mapTool;paintMap();return;
    }
    if ('mapReset' in key) {
      picks.length=0;pickMode='new';
      mapView.filter = false;
      state.mapCell = mapView.area = mapView.room = null;
      paintMap(); drawMap();
      return;
    }
    if('mapFrontLayer' in key){
      if(!mapWriteEnabled||mapBatchBusy||mapToggleBusy||!frontEditor.setLayer(key.mapFrontLayer))return;
      if(state.mapTool==='brush'&&frontEditor.choice()==null)state.mapTool='hand';
      mapView.layer=key.mapFrontLayer==='inner'?'w2':'front';
      mapToolPane('tile');paintMap();drawMap();return;
    }
    if ('mapFavorite' in key) return toggleMapFavorite();
    if ('mapFav' in key) return updateMapQuery(key.mapFav,true);
    if ('mapFind' in key) return findMapResource();
    const cell = 'mapDwarf' in key ? resources.map.value?.dwarves?.[key.mapDwarf] : mapView.results?.cells?.[key.mapHit];
    if (cell) {
      if ('mapHit' in key && frontEditor.setLayer(cell.layer==='inner'?'inner':'front'))mapView.layer = cell.layer === 'inner' ? 'w2' : 'front';
      state.mapZoom=Math.max(200,state.mapZoom);
      selectMapCells(cell,cell,true);
    }
  }, true);

  function paintMap() {
    if (!mapActive()) return;
    const data = resources.map.value;
    const canvas = document.getElementById('map-canvas');
    if (!canvas) return;
    mapPalette.update(data);
    if (canvas.lastMap !== data || canvas.lastFog !== mapView.fog) {
      canvas.lastMap = data;
      canvas.lastFog = mapView.fog;
      drawMap();
    }
    for (const tool of document.querySelectorAll('[data-map-tool]')) {
      tool.classList.toggle('active',tool.dataset.mapTool === state.mapTool);
    }
    canvas.style.cursor = mapView.drag?.right&&mapView.drag.moved?'grabbing':state.mapTool === 'hand' ? 'grab' : 'crosshair';
    paintSelection();
    canvas.setAttribute('aria-label',state.mapTool==='select'?'世界地图，左键框选，右键拖动平移，滚轮缩放':'世界地图，单击选格，右键取样，方向键微调选格');
    document.getElementById('map-layer').value = mapView.layer;
    document.getElementById('map-workers').checked = mapView.workers;
    paintMapVisibility();
    const objectCheck=document.getElementById('map-objects');
    if(objectCheck){objectCheck.checked=mapView.objects;objectCheck.disabled=['water','w2'].includes(mapView.layer);}
    document.getElementById('map-texture').checked=mapView.texture;
    document.getElementById('map-texture').disabled=mapView.layer==='water';
    const input = document.getElementById('map-resource-id');
    if (input.value !== mapView.query && input !== document.activeElement) input.value = mapView.query;
    text('#zoom-label', state.mapZoom + '%');
    paintMapTools(data);
    text('[data-map-pins]', pinGroup?.rows ? '标记 ' + pinGroup.rows.length : '地图标记');
    const notice = resources.map.error || '等待读取地图';
    text('#map-mode-label', !data ? notice : (mapWriteEnabled ? '编辑开启' : '只读') +
      (state.mapTool==='brush'?' · 连放 '+mapPalette.label(frontEditor.choice()):state.mapTool==='hand'?' · 拖动平移':' · Shift 追加 · Alt 减选 · 右键平移'));
    text('.page-heading p', !data ? notice : `${data.width} × ${data.height} · ${data.cells} 格 · 已探索 ${data.exploration}%`);
    const area = mapView.area, cell = state.mapCell;
    if(mapWriteEnabled){frontEditor.paint();if(mapView.pane==='area')areaEditor.paint();}
    if (!data || !area || !validCell(data,cell)) {
      text('#coordinate-text','未选择区域');
      text('#map-selection-details','单击地图选格 · 拖动画布平移');
      return;
    }
    const index = cell.row * data.width + cell.col;
    const label=id=>id===65535?'空':[mapPalette.name(id)||mapNames.title(id,index),'#'+id].filter(Boolean).join(' ');
    const count=mapSelection.size(area);
    text('#coordinate-text',`坐标 ${cell.col}, ${cell.row} · 前景 ${label(data.front[index])} · 内层 ${label(data.w2[index])}`);
    const coords=area.runs?'多选 · '+count+' 格':count===1?cell.col+', '+cell.row+' · 1 格':area.left+', '+area.top+' → '+area.right+', '+area.bottom+' · '+count+' 格';
    const chip=(key,id)=>{
      const layer=key==='前景'?'front':'inner',editable=mapWriteEnabled&&count===1;
      const attrs=editable?`data-map-front-layer="${layer}" aria-pressed="${layer===frontEditor.layer()}"`:
        `data-map-fav="${id}" ${id===65535?'disabled':''}`;
      return `<button class="mw-layer" type="button" title="${editable?'切换编辑层 · ':''}${key} ${escape(label(id))}" ${attrs}>
        <small>${key}</small><span>${id===65535?'':'<i data-mw-swatch="'+id+'"></i>'}${escape(label(id))}</span></button>`;
    };
    const details=document.getElementById('map-selection-details');
    setHtml(details,`<div class="mw-meta"><b>${coords}</b><span>水位 ${data.water[index]&31} · ${data.explored[index]?'已探索':'未探索'}</span></div>
      ${mapView.room?`<p data-room-overlay>${escape(mapView.room.siteName||roomMode(mapView.room))} ${mapView.room.occupied_cells} 格 · 仅作标记</p>`:''}
      <div class="mw-layer-row">${chip('前景',data.front[index])}${chip('内层',data.w2[index])}</div>
      <button type="button" class="mo-entry" data-map-items hidden>${icon('layers')}<strong>本格物件</strong><span>查看物件</span></button>`);
    mapItems.paint();
    mapPalette.swatches(details);
  }

  function paintCreatureStatusChip() {
    if (!isCreaturePage()) return;
    const chip = document.querySelector('[data-action="creature-filter"]');
    if (!chip) return;
    // 设计稿模板把文字写死成「全部状态」；任何一次重画都会冲掉筛选状态，
    // 所以每次 paint 都按 state 同步一次。
    const wanted = state.creatureStatus || '全部状态';
    if (chip.textContent !== wanted) chip.textContent = wanted;
    chip.classList.toggle('active', wanted !== '全部状态');
  }

  function paint() { paintLists(); disassembly.paint(); paintNumbers(); paintTime(); paintLocks(); paintGoldRule(); paintManaRule(); paintXpControl(); paintHistory(); paintSaves(); syncSaveSlots(); ensureSnapshots(); paintTech(); paintTechSide(); paintShop(); paintQuick(); paintRecipe(); paintMagic(); paintPortalDuration(); paintPortals(); paintSpecialEntities(); paintStructureCatalog(); paintPandora(); paintStructureScan(); paintEnhancements(); paintDirectorRuntime(); paintWorld(); paintOffline(); paintSnapshots(); savedGrid.paint(); paintMap(); paintMapEdit(); paintQuickAdd(); paintHidden(); paintCreatureBulk(); paintCreatureStatusChip(); paintWorldMapHonesty(); paintBackpackPanel(); paintTrainingProfiles(); paintPetControls(); paintUpdates(); paintLocalData(); paintDiagnostics(); ensureHistoryRows(); paintOverview(); paintChrome(); }
  function activeResource() {
    if ((isCreaturePage() && state.creatureTab === '矮人') || (state.page === 'creatures' && state.v2View === 'training')) return 'dwarves';
    if (petPage()) return 'pets';
    if (isCreaturePage() && categoryForTab()) return 'creatures';
    if (isItemPage() || trayActive()) return 'items';
    if (state.page === 'magic' && state.v2View === 'portals') return 'portals';
    if (state.page === 'map' && state.v2View === 'entities') return 'entities';
    if (state.page === 'overview') return 'gold';
    if (state.page === 'basics' && !state.v2View) return 'basics';
    return null;
  }
  function invalidate(reason) {
    disassembly.reset();
    itemArt.reset();
    playRecord?.reset();
    pandoraReservation=null;
    stopClockDrag();
    clearTimeout(petView.poll);
    Object.assign(petView,{world:null,target:null,poll:null,busy:false,expanded:false,message:'',confirmed:false});
    petView.recent.clear();
    document.querySelector('#pet-map-picker,[data-pet-confirm]')?.closest('.dialog-overlay')?.remove();
    const sync = document.getElementById('mana-sync');
    if (sync) sync.checked=false;
    portalDurationState=null;
    portalBusy.clear();
    portalClosePending=null;
    document.querySelector('[data-live-portal-close-confirm]')?.closest('.dialog-overlay')?.remove();
    document.querySelector('[data-live-entity-run]')?.closest('.dialog-overlay')?.remove();
    entityUI.dialog=null;entityUI.receipt=null;entityScope='all';entityGroup='';
    document.querySelector('.world-objects')?.closest('.dialog-overlay')?.remove();
    resetSnapshots();
    resetOffline();
    Object.assign(shopView,initialShopView());
    hiddenState.selections.clear();
    hiddenState.shown.clear();
    clearLocalHidden();
    resetBackpackPanel();
    document.querySelector('#dwarf-alias')?.closest('.dialog-overlay')?.remove();
    document.querySelector('#pt-review')?.closest('.dialog-overlay')?.remove();
    document.querySelector('[data-live-pet-health],[data-live-dwarf-spawn-confirm]')?.closest('.dialog-overlay')?.remove();
    const limit=document.getElementById('v2-pet-limit');
    if (limit) { limit.value=''; delete limit.dataset.draft; }
    recipeDrafts.clear();
    resetRecipeGrid(false);
    clearMapState();
    if (document.getElementById('template-preview')) document.getElementById('overlay-root').replaceChildren();
    epoch++;
    localDataState.version++;
    Object.assign(localDataState,{value:null,error:'',message:''});
    resetStructureScan();
    techDetail={key:'',value:null,loading:false,error:''};
    techStateSelection=null;
    state.techNodeIndex=0;
    document.querySelector('[data-live-complete-tech-confirm]')?.closest('.dialog-overlay')?.remove();
    for (const entry of Object.values(resources)) {
      entry.version++;
      Object.assign(entry, { value: null, error: reason || '', failed:false, loading: false, pending: null, time: 0 });
    }
    selectedDwarf = selectedItem = null;
    dwarfChecks.clear(); itemChecks.clear(); creatureChecks.clear(); focusedCreature = null;
    quickChecked.clear();
    document.querySelector('[data-confirm-common],[data-live-whole-apply]')?.closest('.dialog-overlay')?.remove();
    // 技能/装备缓存都带着上一局的内存地址，换进程后必须一起丢，
    // 否则会拿着旧地址去显示、甚至写进别的进程。
    skillData.clear(); skillAttempt.clear();
    equipData.clear(); equipAttempt.clear();
    clearWorkerCatalog();
    document.querySelector('[data-read-skills],#backpack-cap-input,#skill-prod')?.closest('.dialog-overlay')?.remove();
    clearResidentDialogs();
    resetScene();
    loadedPlan=null;
    directorRuntimeState.event = null;
    directorRuntimeState.error = reason || '';
    directorRuntimeState.loading = false;
    directorRuntimeState.pending = null;
    // 历史记录变了要允许下一次整页重画，否则撤销后界面不会更新。
    historyRowsCache.at = 0;
    historyRowsCache.signature = null;
    historyRowsCache.rows = null;
    historyRowsCache.error='';
    historyRowsCache.warning='';
    historyRowsCache.version++;
    logUI.notice='';
    enhancementState=null;
    spellLimits=null;
    pendingEffect=null;
    clearIpcNotice('set_ctw_enhancement');
    clearIpcNotice('toggle_other_feature');
  }
  function checkConnection(force) {
    if (connectionPending && !force) return connectionPending;
    const version = ++connectionVersion;
    let timeout;
    const wait=new Promise(resolve=>{
      timeout=setTimeout(()=>resolve({connected:false,issue:'timeout',reason:'连接检查超过 12 秒'}),12000);
    });
    const request=Promise.resolve().then(()=>invoke('connection_status',{}));
    const job = Promise.race([request,wait])
      .catch(error=>({connected:false,issue:'bridge',reason:String(error?.message||error)}))
      .then(result=>{
      clearTimeout(timeout);
      if(!result||typeof result.connected!=='boolean'||result.connected&&(!Number.isSafeInteger(result.pid)||result.pid<=0)){
        result={connected:false,issue:'bridge',reason:result?.reason||'未收到有效的进程信息'};
      }
      if (version !== connectionVersion) return;
      const next = result?.connected ? String(result.pid) : null;
      const nextBuild = result?.build ?? result?.read_only_build ?? null;
      const buildChanged = (connection.build ?? connection.read_only_build ?? null) !== nextBuild;
      const actualReadOnlyBuild=restrictedBuild(result);
      const worldChanged=next&&next===session&&(
        (result.world_session??null)!==(connection.world_session??null)||
        (result.issue==='world_pending')!==waitingForWorld());
      if (next !== session || worldChanged || buildChanged || !!actualReadOnlyBuild!==!!connection.actual_read_only_build ||
          (!next && connection.connected)) invalidate(result?.reason || '未连接游戏');
      session = next;
      if ((connection.read_only_build||temporarilyBlocked()) && result?.connected && !actualReadOnlyBuild && result.issue!=='world_pending') {
        for (const b of document.querySelectorAll('[data-read-guard]')) {
          b.disabled=false;
          b.title=b.dataset.readGuard;
          delete b.dataset.readGuard;
        }
      }
      connection = result ? {
        ...result,
        build: nextBuild,
        actual_read_only_build: actualReadOnlyBuild,
        read_only_build: actualReadOnlyBuild
      } : { connected: false, reason: '连接状态为空', build: null, read_only_build: null, actual_read_only_build: null, writable: false };
      if (!next) {
        for (const entry of Object.values(resources)) if (entry !== resources.saves && entry !== resources.recipes && entry !== resources.quick && entry !== resources.goldRule && entry !== resources.techFiles) entry.error = connection.reason || '未连接游戏';
      }
      paint();
      return connection;
    }).finally(() => { if (version === connectionVersion) connectionPending = null; });
    connectionPending = job;
    return job;
  }
  function load(key, force, petPanelOnly = false) {
    const entry = resources[key];
    if (!entry || (!['saves','recipes','quick','goldRule','techFiles','history'].includes(key) && !connection.connected)) return Promise.resolve();
    if (entry.pending && !force) return entry.pending;
    if (!force && entry.value && Date.now() - entry.time < (entry.ttl || 2500)) return Promise.resolve(entry.value);
    const version = ++entry.version, requestEpoch = epoch;
    entry.loading = true;
    entry.error = '';
    if (!petPanelOnly) paintChrome();
    if (key === 'entities') paintSpecialEntities();
    if (key === 'tech' && techPage()) paintTechSide();
    const job = Promise.resolve().then(() => key==='shop' ? readShopCatalog(entry,force) :
      invoke(entry.command, entry.args || {})).then(result => {
      if (version !== entry.version || requestEpoch !== epoch) return;
      if (['basics','gold','items','dwarves','time','map','tech','creatures','pets','petLimit','xpControl','goldRule','portals','magic','quick','shop','hidden'].includes(key) && connection.connected &&
          result?.pid!=null && result.pid!==connection.pid) {
        throw new Error('游戏进程已变化，已丢弃上一局读数，请刷新');
      }
      // 基础值允许部分成功：波次对象未加载时，仍可显示合法的金币/法力。
      // 法术目录在地址未定位时返回 ok:false 但 items 是有效定义表 —— 当作可用
      const partialOk = (key === 'basics' && result?.pid)
        || (key === 'pets' && Array.isArray(result?.houses))
        || (key === 'creatures' && (Array.isArray(result?.creatures) || Array.isArray(result?.pets)))
        || (key === 'magic' && Array.isArray(result?.items));
      if (!result || (!result.ok && !partialOk)) {
        throw new Error(result?.error || result?.errors?.join('；') || '读取失败');
      }
      if (key === 'map') {
        if (!result.signature || !Number.isInteger(result.width) || !Number.isInteger(result.height)
            || result.width <= 0 || result.height <= 0 || result.cells !== result.width * result.height
            || !['front','w2','water','explored','bg'].every(k => Array.isArray(result[k]) && result[k].length === result.cells))
          throw new Error('地图数据不完整');
        if (liveStructureScan && (liveStructureScan.signature!==result.signature ||
            liveStructureScan.structures.some(row=>!roomLayersCurrent(row,result)))) resetStructureScan();
        if (mapView.pid!==result.pid || mapView.signature !== result.signature || mapView.world_session!==(result.world_session||'')) clearMapState();
        else mapNames.changed(result);
        if(result.write_enabled===false&&!mapToggleBusy)mapWriteEnabled=false;
        mapView.pid=result.pid;
        mapView.signature = result.signature;
        mapView.world_session = result.world_session || '';
        result.exploration = Math.round(result.explored.filter(v => v === 1).length * 100 / result.cells);
        if (mapView.results?.cells?.some(hit => result[hit.layer === 'inner' ? 'w2' : 'front'][hit.row*result.width+hit.col] !== mapView.results.resource_id)) {
          mapView.results = null;
        }
      }
      if (key==='creatures' && entry.value && (result.pid!==entry.value.pid ||
          !result.world_session || result.world_session!==entry.value.world_session)) {
        creatureChecks.clear();
        focusedCreature=null;
        if(categoryForTab()) mapView.filter=false;
      }
      if (key==='hidden' && (!Number.isInteger(result.total) || result.total<0 ||
          !Array.isArray(result.rows) || result.rows.length!==result.hidden_count ||
          result.rows.some(row=>!row?.id || !Number.isInteger(row.index) || row.index<0 || row.index>=result.total ||
            !Number.isInteger(row.shop_count) || row.shop_count<1) ||
          new Set(result.rows.map(row=>row.index)).size!==result.rows.length))
        throw new Error('隐藏资源条目不完整或编号重复，请刷新');
      if(key==='hidden'&&result.inventory_summary){
        const summary=hiddenSummary(result.rows);
        if(!result.rows.every(row=>typeof row.id==='string'&&
          (row.stock===null||Number.isInteger(row.stock)&&row.stock>=0&&row.stock<=2_000_000_000)&&
          (row.price===null||Number.isInteger(row.price)&&row.price>0&&row.price<=100_000_000))||
          !Object.entries(summary).every(([k,n])=>result.inventory_summary[k]===n))
          throw new Error('隐藏资源的库存或标价统计不一致，请刷新');
      }
      if (key === 'tech') {
        if (!Array.isArray(result.nodes) || !result.nodes.length ||
            result.nodes.some(n=>!n.id || ![0,1,2].includes(n.state))) throw new Error('未读到有效科技节点');
        if (techIdentity(entry.value)!==techIdentity(result)) {
          techDetail={key:'',value:null,loading:false,error:''};
          techStateSelection=null;
          document.querySelector('[data-live-complete-tech-confirm]')?.closest('.dialog-overlay')?.remove();
        }
      }
      if (key === 'dwarves') {
        if (!Array.isArray(result.dwarves) || result.count!==result.dwarves.length ||
            (result.skipped!=null && (!Number.isInteger(result.skipped) || result.skipped<0)) ||
            result.dwarves.some(row=>!row?.address || !Number.isInteger(row.index)) ||
            new Set(result.dwarves.map(dwarfKey)).size!==result.dwarves.length ||
            new Set(result.dwarves.map(row=>row.index)).size!==result.dwarves.length)
          throw new Error('矮人返回格式错误');
        if(entry.value && (entry.value.world_session!==result.world_session ||
            entry.value.roster_key!==result.roster_key || entry.value.pid!==result.pid)){
          clearResidentDialogs();
          resetBackpackPanel();
          skillData.clear();skillAttempt.clear();equipData.clear();equipAttempt.clear();
          clearWorkerCatalog();
        }
        updateDwarfRoster(entry.value?.dwarves,result.dwarves);
        if (force && isCreaturePage()) {
          clearWorkerCatalog();
          skillData.clear(); skillAttempt.clear();
          equipData.clear(); equipAttempt.clear();
        }
      }
      if (key==='pets') {
        const valid=(rows,count)=>Array.isArray(rows) && rows.length===count &&
          rows.every(row=>typeof row?.address==='string' && row.address) &&
          new Set(rows.map(row=>row.address)).size===rows.length;
        if (!valid(result.houses,result.house_count) || (result.ok && !valid(result.pets,result.pet_count)))
          throw new Error('宠物或宠物屋数据不完整，请刷新');
      }
      if (key==='items' && (!Array.isArray(result.items) ||
          !Number.isInteger(result.slots) || result.slots<1 || result.slots>10000 ||
          !Number.isInteger(result.stocked) || result.stocked<0 || result.stocked>result.slots ||
          result.items.some(i=>!i?.slot || typeof i.name_en!=='string' || !i.name_en.trim() || !Number.isInteger(i.qty) || i.qty<0) ||
          new Set(result.items.map(i=>i.slot)).size!==result.items.length ||
          result.items.filter(i=>i.qty>0).length!==result.stocked ||
          (result.skipped!==undefined ?
            (!Number.isInteger(result.skipped) || result.skipped<0 || !result.items.length ||
             result.items.length+result.skipped!==result.slots ||
             (result.skipped>0 && (typeof result.inventory_warning!=='string' || !result.inventory_warning.trim())) ||
             result.items.some(i=>!Number.isInteger(i.index) || i.index<0 || i.index>=result.slots) ||
             new Set(result.items.map(i=>i.index)).size!==result.items.length ||
             new Set(result.items.map(i=>i.name_en.toLowerCase())).size!==result.items.length) :
            (result.items.length!==result.slots && result.items.length!==result.stocked))) )
        throw new Error('库存读数不完整，请刷新');
      if (key==='portals' && portalDurationState?.error && force && !portalDurationState.writing)
        portalDurationState=null;
      if (key === 'portals' && (!Array.isArray(result.portals) ||
          result.portals.some(p=>!Number.isSafeInteger(p?.object) || p.object<=0 || !number(p.timer) || p.timer<0) ||
          new Set(result.portals.map(p=>p.object)).size!==result.portals.length))
        throw new Error('传送门列表返回格式错误');
      if (key === 'entities' && (!Array.isArray(result.rows)||result.rows.some(row=>typeof row?.id!=='string'||!row.id.trim())||
          new Set(result.rows.map(row=>row.id)).size!==result.rows.length)) throw new Error('特殊实体目录返回格式错误');
      if ((key==='items'||key==='quick') && entry.value &&
          ['pid','world_session','catalog_token'].some(name=>entry.value[name]!==result[name])) {
        if(key==='items'){
          itemChecks.clear();selectedItem=null;
          const panel=document.getElementById('item-inspector');
          if(panel)panel.renderedItem=null;
        } else quickChecked.clear();
      }
      if (key==='itemLocks' && (!Array.isArray(result.locked) ||
          result.locked.some(r=>typeof r?.name!=='string' || !r.name.trim() || !stockQty(r.qty)) ||
          new Set(result.locked.map(r=>r.name.toLowerCase())).size!==result.locked.length))
        throw new Error('库存锁定状态无效，请刷新');
      if (key==='recipes' && force && !recipeSavePending && !document.getElementById('recipe-confirm'))
        resetRecipeGrid();
      entry.value = result;
      if(key==='hidden'){syncLocalHidden();syncVisibility();}
      if(key==='items'&&localHidden.token&&(result.catalog_token!==localHidden.token ||
          (result.world_session??null)!==localHidden.world))clearLocalHidden();
      entry.failed = false;
      entry.time = Date.now();
      return result;
    }).catch(error => {
      if (version !== entry.version || requestEpoch !== epoch) return;
      if (key === 'map' && liveStructureScan) resetStructureScan();
      if (key === 'map' && (entry.value || mapView.signature)) clearMapState();
      if (key==='dwarves') {
        clearResidentDialogs(); resetBackpackPanel();
        updateDwarfRoster(entry.value?.dwarves,[]);
      }
      if (key==='hidden') clearLocalHidden();
      entry.failed = true;
      entry.value = null;
      entry.error = String(error?.message || error);
    }).finally(() => {
      if (version !== entry.version || requestEpoch !== epoch) return;
      entry.loading = false;
      entry.pending = null;
      if (petPanelOnly) paintPetControls();
      else paint();
    });
    entry.pending = job;
    return job;
  }
  function refreshActive(force = false) {
    return checkConnection(force).then(status => {
      if(state.page==='creatures'&&state.v2View==='forge')forgePanel.update(force);
      if(state.page==='world'&&state.v2View==='weather')weatherPanel.update(force);
      if (!status?.connected||status.issue==='world_pending') return Promise.all([load('history',force),load('saves',force),techPage() && load('techFiles',force),recipeActive() && load('recipes',force),quickActive() && load('quick',force),goldPage() && load('goldRule',force)]);
      const jobs = [];
      jobs.push(load('history', force));
      jobs.push(load('saves', force));
      const key = activeResource();
      if (key && state.page !== 'overview' &&
          !(key==='pets' && !force && (petView.poll || petView.busy))) jobs.push(load(key, force));
      // 物品页的分类/单价/状态三列需要这两个数据源
      if (state.page === 'items') {
        jobs.push(load('categories', force));
        jobs.push(load('itemStates', force));
        if (isItemPage() || trayActive()) jobs.push(load('itemLocks', force));
        if (techPage()) jobs.push(load('tech', force),load('techFiles', force),load('skills',force));
        if (shopActive()) jobs.push(load('shop', force));
        if (quickActive()) {
          jobs.push(load('quick', force));
          if (!connection.read_only_build) jobs.push(load('itemLocks', force));
        }
        if (state.v2View === 'recipes') {
          jobs.push(load('recipes', force));
          jobs.push(load('items', force));
        }
      }
      // 基础功能页同时需要昼夜时间与计时锁定状态
      // 总览页的四张统计卡要法力与矮人数
      if (state.page === 'overview') {
        jobs.push(load('gold', force));
        const basics=load('basics',force);
        jobs.push(basics,load('dwarves',force),load('time',force),load('tech',force));
        const preview=basics.then(data=>refreshOverviewPreview(data,force));
        if(force)jobs.push(preview);
      }
      if (state.page === 'magic') jobs.push(load('magic', force));
    if (state.page === 'items' && (state.v2View === 'hidden' || isItemPage()&&localHidden.shown.size)) jobs.push(load('hidden', force));
      // 居民页读取生物页签计数，培养与宠物页各自独立读取。
      if (isCreaturePage() && key!=='creatures') jobs.push(load('creatures', force));
      if (isCreaturePage() && state.creatureTab==='矮人'&&!connection.read_only_build&&!vitalLockBusy)
        jobs.push(load('vitalLocks',force));
      if (petPage() && !currentPetGenerationBuild() && !connection.read_only_build) jobs.push(load('petLimit',force));
      if ((state.page === 'world' && !state.v2View || mapActive() || state.page === 'overview') &&
          worldControlsWritable() && !pendingEffect?.key) {
        const patches = load('patches', force && !resources.patches.pending);
        jobs.push(patches);
        // Release the page refresh as soon as its ordinary controls are ready.
        if (state.page === 'world') patches.then(() => loadSpellLimits(force));
      }
      if (state.page === 'world' && state.v2View === 'rates' && worldControlsWritable() &&
          (force || !enhancementState || enhancementState.away || enhancementState.loading))
        jobs.push(loadEnhancements());
      if (state.page === 'world' && (!state.v2View || state.v2View === 'director')) jobs.push(loadDirectorRuntime(force));
      // 实体目录和结构工作台也需要当前地图会话，生成/放置提交必须携带
      // 同一进程、地图签名和世界会话。仅把地图作为背景读取，不改变目录视图。
      if (state.page==='map' && (mapRequested || (mapActive() && (force || (!resources.map.value && !resources.map.pending && !resources.map.failed))))) {
        jobs.push(load('map', force), load('mapFavorites', force));
        mapRequested = false;
      }
      if (state.page === 'basics' && !state.v2View) {
        jobs.push(load('time', force));
        jobs.push(load('locks', force));
        if (!connection.read_only_build) jobs.push(load('xpControl',force));
      }
      if (goldPage()) jobs.push(load('basics', force),load('time',force),load('locks', force),load('xpControl', force),load('goldRule', force));
      if (state.page==='world'&&state.v2View==='pandora')jobs.push(load('locks',force));
      return Promise.all(jobs);
    });
  }

  function xpWindow(r) {
    if (!r) return null;
    const {xp,level,level_start_xp}=r, next_xp=r.next_xp??r.xp_next;
    return [xp,level,level_start_xp,next_xp].every(Number.isSafeInteger) &&
      level>0 && level_start_xp>=0 && (level===1)===(level_start_xp===0) && level_start_xp<=xp && xp<next_xp ?
      {xp,level,level_start_xp,next_xp}:null;
  }
  function xpNeedsReview(r) {
    return !!r && ((!!xpUnconfirmed && xpUnconfirmed===r.world_session) || r.native_pending===true);
  }
  function confirmXpRefresh(version,result,basics=null){
    if(!xpUnconfirmed||version!==epoch||xpBusy||!result?.ok||!liveWorld(result)||
        result.native_pending!==false||result.world_session!==xpUnconfirmed||!xpWindow(result))return;
    if(basics){
      const view=xpWindow(basics);
      if(!view||!timerContext(basics,result)||!Object.keys(view).every(k=>view[k]===result[k]))return;
    }
    xpUnconfirmed=null;
    clearIpcNotice('xp_apply_progress');
    paintXpControl();paintLocks();paintNumbers();
  }
  function xpEnabled(r) {
    return !!timerContext(resources.locks.value,r) && !!xpWindow(r) && !xpBusy &&
      !xpNeedsReview(r) && resources.locks.value?.locks?.xp?.enabled===false;
  }
  function directLevelSource(basics) {
    const xp=resources.xpControl.value;
    if (!xpEnabled(xp) || !xp?.target_supported || !Number.isSafeInteger(xp.max_level) ||
        xp.level>=xp.max_level || !timerContext(basics,xp)) return null;
    const shown=xpWindow(basics);
    return shown && Object.keys(shown).every(key=>shown[key]===xp[key]) ? xp : null;
  }
  function xpSource(field,r) {
    if (!field) return;
    const key=[epoch,r?.world_session,r?.level,r?.level_start_xp,r?.xp_next??r?.next_xp].join('/');
    if (field.dataset.xpSource!==key) {
      delete field.dataset.draft;
      field.value='';
      field.dataset.xpSource=key;
    }
  }
  function xpResult(reply,expected,action,value) {
    const after=xpWindow(reply?.after);
    if (!after || !reply.readback_ok || reply.before?.level!==expected.level ||
        reply.before?.xp!==expected.xp || reply.before?.next_xp!==expected.next_xp ||
        reply.before?.level_start_xp!==expected.level_start_xp) return false;
    const gain=action==='next' || action==='level';
    if (gain) {
      const level=action==='next'?expected.level+1:value;
      return typeof reply.native==='boolean' && after.level===level && after.xp===after.level_start_xp &&
        after.xp===reply.requested_xp && (level===expected.level+1?after.xp===expected.next_xp:after.xp>expected.next_xp);
    }
    if (after.level!==expected.level || after.level_start_xp!==expected.level_start_xp || after.next_xp!==expected.next_xp) return false;
    if (action==='next_minus_one') return after.xp===expected.next_xp-1;
    const raw=expected.level_start_xp+(expected.next_xp-expected.level_start_xp)*value/100;
    const rounded=raw%1===0.5 && Math.floor(raw)%2===0?Math.floor(raw):Math.round(raw);
    return after.xp===Math.min(rounded,expected.next_xp-1);
  }
  function paintXpControl() {
    const balance=document.getElementById('live-xp-balance');
    if (!balance) return;
    const xp=resources.xpControl.value, lock=resources.locks.value?.locks?.xp;
    const review=xpNeedsReview(xp);
    const writable=xpEnabled(xp);
    const atMax=xp?.target_supported && xp.level>=xp.max_level;
    text('#live-xp-balance',xp?.ok?'Lv.'+xp.level+' · '+integer(xp.xp)+' / '+integer(xp.next_xp)+' EXP':
      resources.xpControl.error || '等待读取');
    text('#live-xp-status',review?'上次升级结果未确认，请先核对游戏后刷新经验。':
      lock?.enabled?'经验已锁定在 '+integer(lock.target)+'，请先解除锁定':
      lock?.error || (xp?.ok?'本级起点 '+integer(xp.level_start_xp)+' · 进度 '+fixed(xp.progress_percent)+'%'+
        (xp.target_supported?' · 最高 '+xp.max_level+' 级':' · 目标等级不可用'):'等级状态未读取'));
    for (const id of ['v2-level-target','v2-xp-progress']) {
      const field=document.getElementById(id);
      xpSource(field,xp);
      if (field) field.disabled=!writable || (id==='v2-level-target' && (!xp?.target_supported || atMax));
    }
    for (const button of document.querySelectorAll('[data-level-add]'))
      button.disabled=!writable || !xp?.target_supported || atMax;
    for (const action of ['apply-v2-level','apply-progress','next-xp','next-level']) {
      const button=document.querySelector('[data-v2="'+action+'"]');
      if (button) button.disabled=!writable || (action==='apply-v2-level' && (!xp?.target_supported || atMax)) ||
        (action==='next-level' && atMax);
    }
  }

  window.addEventListener('click',e=>{
    const more=e.target.closest('[data-xp-detail]');
    if(!more||state.page!=='basics'||state.v2View)return;
    e.preventDefault();e.stopImmediatePropagation();
    dialog('经验与等级', '<section class="rule-card xp-quick-form">'+extraAdjustments()[1]+'</section>');
    paintXpControl();
    if(connection.connected&&!resources.xpControl.value)void load('xpControl',true);
  },true);
  async function xpLock() {
    const xp=resources.xpControl.value, ctx=timerContext(resources.locks.value,xp);
    const lock=resources.locks.value?.locks?.xp;
    if (!ctx || xpBusy || typeof lock?.enabled!=='boolean') return;
    const enabled=!lock.enabled, expected=enabled?xpWindow(xp):null, version=epoch;
    if (enabled && (!expected || xpNeedsReview(xp))) return;
    xpBusy=true;
    paintLocks();paintNumbers();paintXpControl();
    try {
      const reply=await invoke('toggle_xp_lock',{...ctx,enabled,expected});
      if (!worldCurrent(version,'xpControl',ctx)) return;
      if (!worldReply(reply,ctx) || reply.kind!=='xp' || reply.enabled!==enabled || (enabled && reply.target!==expected.xp))
        throw new Error(reply?.error || '经验锁结果未确认');
      const state=await load('locks',true);
      if (!worldCurrent(version,'locks',ctx)) return;
      if (state?.locks?.xp?.enabled!==enabled || (enabled && state.locks.xp.target!==expected.xp))
        throw new Error('经验锁状态未确认，请刷新');
      toast(enabled?'经验锁定在 '+integer(expected.xp):'经验锁定已关闭');
    } catch(e) {
      if (worldCurrent(version,'xpControl',ctx)) reportIpc('toggle_xp_lock',e);
    } finally {
      xpBusy=false;paintLocks();paintNumbers();paintXpControl();
    }
  }

  window.addEventListener('click',async event=>{
    const button=event.target.closest('[data-action="apply-level"],[data-v2="apply-v2-level"],[data-v2="apply-progress"],[data-v2="next-xp"],[data-v2="next-level"],[data-v2="refresh-xp"],[data-level-add]');
    if (!button) return;
    event.preventDefault(); event.stopImmediatePropagation();
    if (xpBusy || button.disabled) return;
    const direct=button.dataset.action==='apply-level';
    const key=direct?'basics':'xpControl', version=epoch;
    const xp=direct?directLevelSource(resources.basics.value):resources.xpControl.value;
    if (button.dataset.v2==='refresh-xp') {
      const result=await load('xpControl',true);
      confirmXpRefresh(version,result);
      paintXpControl();paintLocks();paintNumbers();
      return;
    }
    const ctx=liveWorld(xp), expected=xpWindow(xp);
    if (!ctx || !expected || !xpEnabled(xp)) return;
    if (button.hasAttribute('data-level-add')) {
      if (xp.target_supported) document.getElementById('v2-level-target').value=
        String(Math.min(xp.max_level,xp.level+Number(button.dataset.levelAdd)));
      return;
    }
    const action=direct?'level':({'apply-v2-level':'level','apply-progress':'progress',
      'next-xp':'next_minus_one','next-level':'next'})[button.dataset.v2];
    const field=action==='level'?document.getElementById(direct?'level-target':'v2-level-target')
      :action==='progress'?document.getElementById('v2-xp-progress'):null;
    const value=field?field.valueAsNumber:null;
    if (field && !number(value)) return toast('请输入有效数值');
    if (action==='level' && (!Number.isInteger(value) || value<=expected.level || (xp.target_supported && value>xp.max_level)))
      return toast('请选择高于当前等级的有效目标，降级请用基础副本');
    if (action==='progress' && (value<0 || value>99)) return toast('本级进度需在 0 至 99% 之间');
    xpBusy=true;
    paintXpControl();paintNumbers();paintLocks();
    try {
      const result=await invoke('xp_apply_progress',{...ctx,expected,action,value});
      if (!worldCurrent(version,key,ctx)) return;
      if (!result?.ok) {
        if (result?.retry_safe===false || result?.submitted) xpUnconfirmed=ctx.world_session;
        reportIpc('xp_apply_progress',result?.error||'经验操作失败');
        return;
      }
      if (!worldReply(result,ctx) || !xpResult(result,expected,action,value))
        throw new Error('目标经验或等级读回不符');
      clearIpcNotice('xp_apply_progress');
      if (field) delete field.dataset.draft;
      toast(result.changed===false?'经验无需变化':'已核对 Lv.'+result.after.level+' · '+integer(result.after.xp)+' EXP');
      await Promise.all([load('xpControl',true),load('basics',true)]);
    } catch(error) {
      if (!worldCurrent(version,key,ctx)) return;
      xpUnconfirmed=ctx.world_session;
      reportIpc('xp_apply_progress','结果未确认，请先核对游戏 · '+(error?.message||error));
    } finally {xpBusy=false;paintXpControl();paintNumbers();paintLocks();}
  },true);

  let manaRuleBusy=false;
  const validPair=(cur,max)=>number(cur) && number(max) && cur>=0 && cur<=max && max>0 && max<=100000000;
  const validMana=r=>validPair(r?.mana_current,r?.mana_max);
  const sameMana=(a,b)=>number(a) && number(b) && Math.fround(a)===Math.fround(b);
  function manaDraft(box,r) {
    box.dataset.draft=String(epoch);
    box.dataset.world=r.world_session;
    box.dataset.cap=String(r.mana_max);
  }
  function paintManaInput(r) {
    const input=document.getElementById('mana-max'), mode=document.getElementById('mana-mode');
    const sync=document.getElementById('mana-sync');
    if (!mode || !input || !sync) return;
    const ctx=liveWorld(r), valid=validMana(r), old=r.mana_restore;
    const ready=ctx && valid && !manaRuleBusy;
    const locks=resources.locks.value?.locks;
    const currentLock=!!locks?.mana?.enabled;
    const maxLock=!!locks?.mana_max?.enabled;
    if (!ctx || !valid || input.dataset.world!==ctx.world_session || input.dataset.cap!==String(r.mana_max)) {
      delete input.dataset.draft;
      mode.value='max-set';
      sync.checked=false;
      input.dataset.world=ctx?.world_session||'';
      input.dataset.cap=String(r.mana_max);
    }
    mode.hidden=!ctx;
    mode.disabled=!ready;
    document.getElementById('mana-label').hidden=!!ctx;
    const maximum=mode.value.startsWith('max-');
    const op=mode.value.replace('max-','');
    sync.parentElement.hidden=!maximum;
    sync.disabled=!ready || !maximum || currentLock || maxLock;
    if (sync.disabled && !manaRuleBusy) sync.checked=false;
    if (input.dataset.draft!==String(epoch)) input.value=valid?r.mana_max:'';
    input.setAttribute('aria-label',mode.selectedOptions[0].textContent);
    input.max=op==='percent'?'100':'100000000';
    input.min=op==='add'?'-100000000':'0';
    const restore=document.querySelector('[data-action="restore-mana"]');
    restore.hidden=!ctx || !valid || !validPair(old?.current,old?.maximum);
    if (!restore.hidden) restore.title='恢复到 '+fixed(old.current)+' / '+fixed(old.maximum);
    document.getElementById('mana-note').hidden=!restore.hidden;
    text('#mana-note',maximum?'当前法力 / 法力上限':op==='percent'?'按法力上限计算':op==='add'?'输入正数或负数':'不超过法力上限');
    const button=document.querySelector('[data-action="apply-mana"]');
    button.disabled=input.disabled=!ready || (maximum?maxLock:currentLock);
    document.querySelector('[data-action="fill-mana"]').disabled=!ready || currentLock;
    restore.disabled=!ready;
  }
  window.addEventListener('input',event=>{
    if (!event.target.matches('#mana-mode,#mana-max,#mana-sync')) return;
    const r=resources.basics.value, box=document.getElementById('mana-max');
    if (!box || !liveWorld(r) || !validMana(r)) return;
    if (event.target.id==='mana-mode') {
      box.value={'max-set':r.mana_max,'max-add':0,'max-multiply':1,set:r.mana_current,add:0,percent:100}[event.target.value];
      document.getElementById('mana-sync').checked=false;
    }
    manaDraft(box,r);
    paintManaInput(r);
  },true);
  function manaTargets(r,op,n,sync) {
    const cur=Math.fround(r.mana_current), max=Math.fround(r.mana_max);
    if (op==='restore') return [r.mana_restore?.current,r.mana_restore?.maximum];
    if (op==='fill') return [max,max];
    if (!number(n) || Math.abs(n)>100000000 || (op!=='add' && n<0) || (op==='percent' && n>100)) return [];
    if (sync!=null) {
      const target={set:n,add:max+n,multiply:max*n}[op];
      if (!(target>0 && target<=100000000)) return [];
      const cap=Math.fround(target);
      return [sync?cap:Math.min(cur,cap),cap];
    }
    return [Math.fround(Math.max(0,Math.min(max,{set:n,add:cur+n,percent:max*n/100}[op]))),max];
  }
  async function manaApply(operation,value,syncCurrent) {
    const r=resources.basics.value, ctx=liveWorld(r), version=epoch;
    if (!ctx || !validMana(r) || manaRuleBusy) return;
    const maximum=syncCurrent!=null, restore=operation==='restore';
    const command=maximum?'mana_apply_max_operation':'mana_apply_operation';
    const [cur,cap]=manaTargets(r,operation,value,syncCurrent);
    if (!validPair(cur,cap)) return toast('请检查法力、上限或比例');
    const payload={...ctx,operation,expected_current:r.mana_current,expected_max:r.mana_max};
    if (value!=null) payload.value=value;
    if (maximum) payload.sync_current=syncCurrent;
    if (restore) Object.assign(payload,{value:cur,restore_max:cap});
    manaRuleBusy=true;
    paintNumbers();paintManaRule();paintLocks();
    try {
      const reply=await invoke(command,payload);
      if (!worldCurrent(version,'basics',ctx)) return;
      if (!worldReply(reply,ctx) || reply.readback_ok!==true || !sameMana(reply.before_current,r.mana_current) ||
          !sameMana(reply.before_max,r.mana_max) || !sameMana(reply.current,cur) || !sameMana(reply.maximum,cap))
        throw new Error(reply?.error||'法力或上限未确认，请重新核对');
      const input=document.getElementById('mana-max');
      if (input) {delete input.dataset.draft;document.getElementById('mana-mode').value='max-set';}
      toast(reply.changed===false?'法力无需变化':(restore?'法力已恢复至 ':'法力 ')+fixed(reply.current)+' / '+fixed(reply.maximum));
    } catch(error) {
      if (worldCurrent(version,'basics',ctx)) reportIpc(command,error);
    } finally {
      if (worldCurrent(version,'basics',ctx)) await Promise.all([load('basics',true),load('locks',true)]);
      manaRuleBusy=false;paintNumbers();paintManaRule();paintLocks();
    }
  }
  window.addEventListener('click',event=>{
    const btn=event.target.closest('[data-action="apply-mana"],[data-action="fill-mana"],[data-action="restore-mana"]');
    if (!btn) return;
    event.preventDefault(); event.stopImmediatePropagation();
    if (btn.disabled || btn.hidden || manaRuleBusy || connection.read_only_build) return;
    if (btn.dataset.action==='fill-mana') return manaApply('fill');
    if (btn.dataset.action==='restore-mana') return manaApply('restore');
    const box=document.getElementById('mana-max'), mode=document.getElementById('mana-mode');
    const r=resources.basics.value;
    if (!box || !mode || box.disabled || !liveWorld(r) || box.dataset.world!==r.world_session ||
        box.dataset.cap!==String(r.mana_max)) return toast('本局或上限已变化，请重新确认');
    manaApply(mode.value.replace('max-',''),box.valueAsNumber,
      mode.value.startsWith('max-')?document.getElementById('mana-sync').checked:undefined);
  },true);

  function manaRuleInputs() {
    const low = document.getElementById('v2-mana-low')?.valueAsNumber;
    const restore = document.getElementById('v2-mana-restore')?.valueAsNumber;
    return number(low) && number(restore) && low >= 0 && low < restore && restore <= 100
      ? {low_percent:low, restore_percent:restore} : null;
  }

  function paintManaRule() {
    const basics=resources.basics.value;
    const ctx=timerContext(resources.locks.value,basics);
    const writable=!!ctx;
    const maximum=basics?.mana_max;
    const available=connection.connected && validMana(basics);
    const locked=resources.locks.value?.locks?.mana?.enabled===true;
    const low = document.getElementById('v2-mana-low');
    if (!goldPage() || !low) return;
    const restore = document.getElementById('v2-mana-restore');
    const rule = resources.locks.value?.mana_reserve;
    const known = typeof rule?.enabled === 'boolean' && number(rule.low_percent) &&
      number(rule.restore_percent) && rule.low_percent >= 0 && rule.low_percent < rule.restore_percent &&
      rule.restore_percent <= 100;
    if (low.dataset.world!==basics?.world_session) {
      delete low.dataset.draft;
      low.dataset.world=basics?.world_session||'';
    }
    if (low.dataset.draft !== String(epoch)) {
      low.value = known ? rule.low_percent : 30;
      restore.value = known ? rule.restore_percent : 80;
    }
    text('#rule-mana-current', fixed(available ? basics.mana_current : null));
    text('#rule-mana-max', fixed(available ? maximum : null));
    const values = manaRuleInputs();
    const amount = p => (maximum*p/100).toLocaleString('en-US',{maximumFractionDigits:3});
    text('#rule-mana-preview', !available ? '法力上限未读取' : !values ? '请填写有效比例，补回比例需高于阈值' :
      `低于 ${amount(values.low_percent)} 法力时，补到 ${amount(values.restore_percent)}`);
    text('#rule-mana-status', !known ? '保留状态未确认' : rule.error || (locked?'当前法力已锁定，请先解除':rule.enabled
      ? `已启用 · 低于 ${rule.low_percent}% 补至 ${rule.restore_percent}%` : '保留规则未启用'));
    text('#rule-mana-hint', !connection.connected ? '未连接游戏' : connection.read_only_build ? '当前版本只读，可调整比例查看计算结果' : !writable ? '请刷新本局规则' :
      !available ? '请刷新法力读数' : '快捷设置会立即调整当前法力');
    const apply = document.querySelector('[data-v2="apply-reserve"]');
    apply.textContent = known && rule.enabled ? '更新保留' : '启用保留';
    apply.disabled = !writable || !available || !known || !values || locked || manaRuleBusy;
    document.querySelector('[data-v2="stop-reserve"]').disabled = !writable || !known || !rule.enabled || manaRuleBusy;
    for (const b of document.querySelectorAll('[data-mana-percent]'))
      b.disabled = !writable || !available || locked || manaRuleBusy;
  }

  window.addEventListener('input',event=>{
    if (!event.target.matches('#v2-mana-low,#v2-mana-restore')) return;
    document.getElementById('v2-mana-low').dataset.draft=String(epoch);
    paintManaRule();
  },true);

  window.addEventListener('click', async event => {
    const button = event.target.closest('[data-v2="apply-reserve"],[data-v2="stop-reserve"],[data-cancel-old-reserve],[data-mana-percent]');
    if (!button || !(goldPage()||state.page==='basics'&&button.hasAttribute('data-cancel-old-reserve'))) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    if (button.disabled || manaRuleBusy || connection.read_only_build || !connection.connected) return;
    const percent = button.dataset.manaPercent;
    const enabled = button.dataset.v2 === 'apply-reserve';
    if(button.hasAttribute('data-cancel-old-reserve')&&resources.locks.value?.mana_reserve?.enabled!==true)return;
    const values = manaRuleInputs();
    if (enabled && !values) return;
    if (percent != null && !['0','25','50','100'].includes(percent)) return;
    if (percent!=null) return manaApply('percent',Number(percent));
    const ctx=timerContext(resources.locks.value,resources.basics.value);
    if (!ctx) return;
    const version=epoch, command='set_mana_reserve_rule';
    manaRuleBusy=true;
    paintManaRule();paintLocks();
    try {
      const result=await invoke(command,{...ctx,enabled,...(enabled?values:{})});
      if (!worldCurrent(version,'basics',ctx)) return;
      if (!worldReply(result,ctx) || result.enabled!==enabled) throw new Error(result?.error||'法力保留状态未确认');
      const state=await load('locks',true);
      if (!worldCurrent(version,'locks',ctx)) return;
      const rule=state?.mana_reserve;
      if (rule?.enabled!==enabled || (enabled && (rule.low_percent!==values.low_percent ||
          rule.restore_percent!==values.restore_percent))) throw new Error('保留规则状态未确认，请刷新');
      toast(enabled?'法力保留已启用':'法力保留已停用');
    } catch(error) {
      if (worldCurrent(version,'basics',ctx)) reportIpc(command,error);
    } finally {
      if (version===epoch) await load('basics',true);
      manaRuleBusy=false;
      paintManaRule();paintNumbers();paintLocks();
    }
  }, true);

  // This reference stays usable offline. Never merge equal names.
  window.addEventListener('click',async event=>{
    const button=event.target.closest('[data-dwarf-catalog]');
    if (!button || !isCreaturePage() || button.hidden) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    dialog('矮人姓名与技能','<div class="dwarf-catalog"><p class="help">正在读取内置目录…</p></div>');
    const box=document.querySelector('.dwarf-catalog');
    try {
      const result=await invoke('get_dwarf_spawn_options',{catalog_only:true});
      if (!box?.isConnected) return;
      const groups={male:result?.names?.male,female:result?.names?.female,skills:result?.skills};
      if (!result?.ok || result.catalog_only!==true || result.source!=='embedded' ||
          Object.entries(groups).some(([key,items])=>!Array.isArray(items) || !items.length ||
             items.some((it,i)=>!it?.name || (key==='skills'?!it.id:it.index!==i))))
        throw new Error(result?.error || '内置姓名或技能目录不完整');
      const labels={male:'男',female:'女',skills:'个人技能'};
      let tab='male';
      box.innerHTML=`<div class="row-between"><div class="segmented">${Object.entries(groups).map(([key,rows])=>
        `<button data-name-tab="${key}">${labels[key]} · ${rows.length}</button>`).join('')}</div><button class="btn soft" id="arrival-open">新增方案</button></div>
        <label class="searchbox">${icon('search')}<input id="dwarf-catalog-search" placeholder="搜索姓名、序号、中文或技能 ID" aria-label="检索姓名与技能"></label>
        <div id="dwarf-catalog-rows"></div><p id="dwarf-catalog-note" class="help"></p>`;
      const list=box.querySelector('#dwarf-catalog-rows'), search=box.querySelector('input');
      if(box.querySelector('#arrival-open'))box.querySelector('#arrival-open').onclick=()=>arrivalPlan(result);
      function renderRows() {
        const q=search.value.trim().toLowerCase();
        const skills=tab==='skills';
        const rows=groups[tab].filter(r=>r.name.toLowerCase().includes(q) ||
          (skills?r.id.toLowerCase().includes(q):String(r.index)===q.replace(/^#/,'')));
        for (const b of box.querySelectorAll('[data-name-tab]')) {
          b.classList.toggle('active',tab===b.dataset.nameTab);
          b.setAttribute('aria-pressed',String(tab===b.dataset.nameTab));
        }
        list.innerHTML=rows.map(row=>
          `<div><small>${escape(skills?row.id:'#'+row.index)}</small>${escape(row.name)}</div>`).join('') ||
          '<p class="help">没有符合条件的条目</p>';
        list.scrollTop=0;
        text('#dwarf-catalog-note',rows.length+' 条 · '+(skills ? '技能名称与培养页一致。' :
          '序号从 0 开始。相同姓名按原始序号分列。'));
      }
      search.oninput=renderRows;
      for (const b of box.querySelectorAll('[data-name-tab]')) b.onclick=()=>{
        tab=b.dataset.nameTab;
        search.value='';
        renderRows();
      };
      renderRows();
      search.focus();
    } catch(error) {if (box?.isConnected) box.textContent=String(error?.message||error);}
  },true);

  let spawnBusy=false;
  function refreshDwarfSpawnNames() {
    const gender=document.getElementById('dwarf-spawn-gender')?.value;
    const select=document.getElementById('dwarf-spawn-name');
    if(!select || !gender) return;
    const options=select.closest('.dwarf-spawn-dialog')?.spawnOptions;
    select.disabled=gender==='random';
    const names=options?.names?.[gender]||[];
    select.innerHTML='<option value="-1">'+(select.disabled?'游戏随机分配':'不指定姓名')+'</option>'+
      names.map(row=>`<option value="${escape(row.index)}">${escape(row.name)}</option>`).join('');
    select.value='-1';
  }

  function showDwarfSpawnDialog(options) {
    const count=Number.isInteger(options.resident_count)?options.resident_count:dwarves().length;
    dialog('生成矮人',
      '<div class="dwarf-spawn-dialog">'+
      '<div class="row-between"><span>从主仓库到达</span><span class="tag">当前 '+count+' 位居民</span></div>'+
      '<div class="dwarf-spawn-options"><label class="field"><span>性别</span><select id="dwarf-spawn-gender">'+
      '<option value="random">随机</option><option value="male">男</option><option value="female">女</option></select></label>'+
      '<label class="field"><span>姓名</span><select id="dwarf-spawn-name"></select></label></div>'+
      (options.spawn_skills_enabled===true?'<div data-dwarf-spawn-skill></div>':'<p class="help">'+escape(options.skill_error||'技能由游戏随机分配。')+'</p>')+
      '<p class="dwarf-spawn-result" data-dwarf-spawn-result role="status">'+escape(options.ready_note||'')+'</p>'+
      '<div class="dwarf-spawn-actions"><button type="button" class="btn" data-action="close-dialog">取消</button>'+
      '<button type="button" class="btn primary" data-live-dwarf-spawn-confirm="1">确认生成</button></div></div>');
    const root=document.querySelector('.dwarf-spawn-dialog');
    root.spawnOptions=options;
    refreshDwarfSpawnNames();
    if(options.spawn_skills_enabled===true) {
      const confirmButton=root.querySelector('[data-live-dwarf-spawn-confirm]');
      const message=root.querySelector('[data-dwarf-spawn-result]');
      const check=()=>{
        if(root.submitted)return;
        const valid=root.picker.isValid();
        const error=valid && skillLimitError(root.picker.values().length,options.spawn_skill_limit,options.growth_note);
        confirmButton.disabled=spawnBusy || !valid || !!error;
        message.textContent=error || options.ready_note || '';
      };
      root.picker=window.CTWPersonalSkills.mount(root.querySelector('[data-dwarf-spawn-skill]'),
        {catalog:options.skills,mode:'spawn',limit:options.spawn_skill_limit,onChange:check});
      check();
    }
  }

  async function requestDwarfSpawnDialog(button,gender=null) {
    if(connection.read_only_build || !connection.connected || spawnBusy || !button || button.disabled) return;
    const version=epoch;
    button.disabled=true;
    try {
      const result=await invoke('get_dwarf_spawn_options');
      if(version!==epoch || !button.isConnected) return;
      if(!result?.ok || result.catalog_only || result.generation_supported===false)
        throw Error(result?.error||'当前世界未就绪，请刷新居民列表');
      if(result.pid!=null && result.pid!==connection.pid) throw Error('游戏已切换，请刷新居民列表');
      if(!connection.read_only_build){
        showDwarfSpawnDialog(result);
        const field=document.getElementById('dwarf-spawn-gender');
        if(field&&(gender==='female'||gender==='male')){
          field.value=gender;refreshDwarfSpawnNames();
        }
      }
    } catch(error) {
      if(version===epoch) toast('读取矮人生成选项失败，'+(error?.message||error));
    } finally {
      if(button.isConnected && version===epoch) button.disabled=!!connection.read_only_build;
    }
  }

  window.addEventListener('change',e=>{
    if(e.target.id==='dwarf-spawn-gender') refreshDwarfSpawnNames();
  },true);
  window.addEventListener('click',async event=>{
    const open=event.target.closest('[data-action="spawn-dwarf"],[data-spawn-dwarf]');
    const confirm=event.target.closest('[data-live-dwarf-spawn-confirm]');
    if(!open&&!confirm) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    if(open) return requestDwarfSpawnDialog(open);
    const root=confirm.closest('.dwarf-spawn-dialog');
    if(!root || root.submitted || spawnBusy || confirm.disabled || !connection.connected || connection.read_only_build) return;
    const version=epoch,options=root.spawnOptions;
    const resultBox=root.querySelector('[data-dwarf-spawn-result]');
    const gender=root.querySelector('#dwarf-spawn-gender').value;
    const index=Number(root.querySelector('#dwarf-spawn-name').value);
    const name=gender!=='random' && Number.isInteger(index) && index>=0 ? {gender,index}:null;
    let skills=[];
    try {
      if(options.spawn_skills_enabled===true) {
        skills=root.picker.values();
        const error=skillLimitError(skills.length,options.spawn_skill_limit,options.growth_note);
        if(error)throw Error(error);
        if(skills.length && !liveWorld(options))throw Error('指定技能前请重新读取生成选项。');
      }
    }catch(error){resultBox.textContent=String(error?.message||error);return;}
    const payload={gender,name,skills};
    if(options?.world_session && Number.isInteger(options?.pid)){
      payload.expected_pid=options.pid;
      payload.expected_world_session=options.world_session;
    }
    const previous=new Set(dwarves().map(row=>row.address.toLowerCase()));
    spawnBusy=root.submitted=true;
    root.picker?.setBusy(true);
    for (const control of root.querySelectorAll('select,button')) control.disabled=true;
    resultBox.textContent='等待居民从主仓库到达…';
    let canRetry=false;
    try{
      const result=await invoke('spawn_native_dwarf',payload);
      if(version!==epoch) return;
      if(!result?.ok){
        canRetry=result?.ok===false && !result.created && !result.confirmed && !result.queued && result.retry_safe!==false;
        if(!canRetry) await load('dwarves',true);
        throw Error((result?.created?'居民已到达，':'')+(result?.error||'请核对居民列表，勿重复提交'));
      }
      const address=typeof result.address==='string'?result.address.toLowerCase():'';
      const receiptOK=result.created!==false && result.confirmed!==false &&
        (result.pid==null || result.pid===connection.pid) &&
        (result.world_session==null || result.world_session===options.world_session) &&
        (!skills.length || (result.confirmed===true && result.skills_applied===true &&
          worldReply(result,options) && sameSlotValues(result.skills,skills)));
      resultBox.textContent='正在核对新增居民和技能…';
      if(receiptOK && address && !previous.has(address))selectedDwarf=result.address;
      const roster=await load('dwarves',true);
      if(version!==epoch)return;
      const found=roster?.dwarves.find(d=>d.address.toLowerCase()===address);
      if(!receiptOK || !found || previous.has(address) ||
          (payload.expected_world_session && !worldReply(roster,options)))
        throw Error('请核对新增居民和技能，勿重复生成');
      const inspector=isCreaturePage() && state.creatureTab==='矮人';
      if(inspector) {
        selectedDwarf=dwarfKey(found);
        dwarfSearch='';
        const input=document.getElementById('dwarf-search');
        if(input)input.value='';
        state.creatureStatus='全部状态';
        mapView.filter=false;
        paintLists();
        document.querySelector('#dwarf-body tr[aria-selected="true"]')?.scrollIntoView({block:'nearest'});
      }
      if(skills.length) {
        // 档案刷新时复用本次详情读取，其他入口单独核对新居民。
        let actual;
        if(inspector) {
          await skillAttempt.get(found.address)?.pending;
          actual=skillData.get(found.address);
        }else{
          const detail=await invoke('read_dwarf_skills',{address:found.address}).catch(()=>null);
          if(worldReply(detail,options) && sameDwarfRead(detail,found))actual=detail.skills;
        }
        if(version!==epoch)return;
        if(resources.dwarves.value!==roster || !sameSlotValues(actual,skills))
          throw Error('居民已到达，刷新后未能确认指定技能，请核对居民档案，勿重复生成。');
      }
      if(root.isConnected)root.closest('.dialog-overlay')?.remove();
      toast(`已生成 ${escape(result.name||found.name||'1 位矮人')}，${result.before_count} → ${result.after_count} 位`+skillCleanupWarning(result)+skillRecordNote(result));
    }catch(error){
      if(version===epoch){
        const msg=String(error?.message||error);
        if(root.isConnected) resultBox.textContent=msg;else toast(msg);
      }
    }finally{
      spawnBusy=false;
      if(root.isConnected){
        const cancel=root.querySelector('[data-action="close-dialog"]');
        cancel.disabled=false;
        if(!canRetry) cancel.textContent='关闭';
        if(canRetry){
          root.submitted=false;
          root.picker?.setBusy(false);
          for(const control of root.querySelectorAll('#dwarf-spawn-gender,#dwarf-spawn-name,[data-live-dwarf-spawn-confirm]'))
            control.disabled=control.id==='dwarf-spawn-name' && gender==='random';
        }
      }
    }
  },true);

  window.addEventListener('click',event=>{
    const button=event.target.closest('[data-inv-open],#offline-residents,#offline-basics,#offline-drops,#saved-collect-open,[data-action="basic-copy"]');
    if(!button || button.disabled || (button.id==='offline-residents' ? !window.CTWSavedResidents : !window.CTWInventoryCopy)) return;
    event.preventDefault();event.stopImmediatePropagation();
    const common={slotLabel,invoke,dialog,integer,escape};
    if(button.id==='saved-collect-open'){
      window.CTWSavedDrops.choose({...common,isCurrent:()=>button.isConnected&&state.page==='magic'&&!state.v2View});
      return;
    }
    if(button.dataset.action==='basic-copy'){
      const page=state.page;
      window.CTWSaveBasics.choose({...common,isCurrent:()=>button.isConnected&&state.page===page});
      return;
    }
    if(button.dataset.invOpen==='quick'){
      const quick=quickCopyScope();
      if(!quick || quickBusy || itemBatchBusy || itemLockBusy) return;
      const snapshot=JSON.stringify(quick);
      window.CTWInventoryCopy({...common,requested:quick.entries,quick,
        isCurrent:()=>button.isConnected && quickActive() && JSON.stringify(quickCopyScope())===snapshot});
      return;
    }
    if(button.dataset.invOpen==='disk' || button.id==='offline-residents'||button.id==='offline-basics'||button.id==='offline-drops'){
      const slot=activeSlot(),key=slotKey(slot),version=offlineCache.version;
      if(!slot||offlineCache.key!==key||offlineCache.pending) return;
      const tab=offlineCache.tab,data=offlineCache.data;
      const isCurrent=()=>button.isConnected && key===slotKey(activeSlot()) && version===offlineCache.version &&
        state.page==='saves' && state.v2View==='inventory' && tab===offlineCache.tab && data===offlineCache.data;
      if(button.id==='offline-drops'){
        if(data?.ok&&data.file===offlineCache.file&&data.sha256)window.CTWSavedDrops.open({...common,slot,data,isCurrent});
      }else if(button.id==='offline-residents'){
        if(data?.ok && data.file===offlineCache.file && data.sha256) window.CTWSavedResidents({...common,
          source:{...slotArgs(slot),file:data.file,sha256:data.sha256},label:slotLabel(slot),isCurrent,
          openHealth:()=>{if(isCurrent())window.CTWSaveProject({...common,slot,data,isCurrent,healthFirst:true});}});
      }else if(tab==='tech'||button.id==='offline-basics'){
        if(window.CTWSaveProject && data?.ok)window.CTWSaveProject({...common,slot,data,isCurrent,basicsFirst:button.id==='offline-basics'});
      }else if(data?.ok) window.CTWInventoryCopy({...common,slot,sourceFile:data.file,sourceHash:data.sha256,isCurrent});
      return;
    }
    const version=epoch,pid=connection.pid;
    if(!isItemPage()||!connection.read_only_build||!connection.connected)return;
    const single=button.dataset.invOpen==='single';
    const selectedKeys=()=>single?[selectedItem]:[...itemChecks].sort();
    const keys=new Set(selectedKeys()),signature=JSON.stringify([...keys]);
    if(!keys.size)return;
    const requested=inventory().filter(item=>keys.has(itemKey(item))).map(item=>({id:item.name_en,qty:item.qty}));
    const counts=new Map();
    for(const row of inventory())counts.set(itemId(row),(counts.get(itemId(row))||0)+1);
    if(requested.length!==keys.size||requested.some(o=>!o.id||counts.get(o.id.toLowerCase())!==1)){
      toast('所选物品有缺失或重名，请重新选择');return;
    }
    const input=document.getElementById(single?'item-amount':'bulk-amount');
    const initial=input?.value||'';
    if(single&&(!initial||!Number.isInteger(input.valueAsNumber)||input.valueAsNumber<0||input.valueAsNumber>2000000000)){
      toast('请输入 0 至 20 亿的整数');return;
    }
    window.CTWInventoryCopy({...common,requested,initial,isCurrent:()=>isItemPage()&&
      version===epoch&&pid===connection.pid&&connection.connected&&signature===JSON.stringify(selectedKeys())});
  },true);

  const disassembly=window.CTWDisassemblyList({
    inventory,itemId,itemKey,stockSource,itemLock,stockBusy,escape,itemPicture,paginate:resourcePage,toast,
    available:()=>Number(connection.build)===27594712&&!connection.read_only_build,
    sourceMessage:()=>!connection.connected?'连接游戏并载入存档后可选择分解。':
      Number(connection.build)!==27594712||connection.read_only_build?'当前版本仅可管理清单，分解支持 Steam 27594712。':
      resources.items.error||resources.itemLocks.error||'正在核对本局库存与数量锁定状态…',
    open:(keys,root)=>dismantleInventory(false,keys,root)
  });
  window.addEventListener('click',event=>{
    const button=event.target.closest('[data-ds-save]');
    if(!button||button.disabled||!isItemPage())return;
    event.preventDefault();event.stopImmediatePropagation();
    const ids=button.dataset.dsSave==='single'?new Set([selectedItem]):itemChecks;
    const rows=inventory().filter(r=>ids.has(itemKey(r)));
    if(!rows.length||rows.length!==ids.size)return toast('所选物品已变化，请重新选择');
    disassembly.add(rows);
    if(button.dataset.dsSave!=='single'){itemChecks.clear();if(itemFilter==='checked')itemFilter='';}
    paintLists();
  },true);

  function dismantleInventory(single,listKeys,root) {
    const onPage=()=>root?trayActive()&&root.isConnected:isItemPage();
    if(!onPage()||stockBusy()||document.getElementById('inventory-dismantle'))return;
    const ctx=stockSource(), version=epoch;
    if(!ctx)return toast('请刷新本局库存和数量锁定状态');
    const keys=listKeys??(single?new Set([selectedItem]):new Set(itemChecks));
    if(!keys.size)return toast('请先勾选要分解的物品');
    const catalog=inventory(),picks=catalog.filter(item=>keys.has(itemKey(item)));
    if(picks.length!==keys.size||new Set(picks.map(itemId)).size!==picks.length)
      return toast('所选物品已变化，请重新选择');
    const active=()=>onPage()&&stockCurrent(version,'items',ctx)&&!!stockSource();
    window.CTWDismantle({
      invoke,ctx,picks,catalog,escape,picture:itemPicture,active,reply:r=>stockReply(r,ctx),
      begin(plan){
        if(stockBusy()||!active())return false;
        const now=new Map(inventory().map(v=>[itemKey(v),v]));
        if(plan.some(({r})=>{
          const key=itemKey(r),row=now.get(key);
          return !row||row.qty!==r.before||itemLock(row)||
            !(root?disassembly.checked(row):single?selectedItem===key:itemChecks.has(key));
        }))return false;
        itemBatchBusy=true;paintLists();return true;
      },
      async finish(done){
        try{
          if(!stockCurrent(version,'items',ctx))return;
          if(root)disassembly.reset();
          for(const item of picks)if(done.has(item.name_en))itemChecks.delete(itemKey(item));
          if(!itemChecks.size&&itemFilter==='checked')itemFilter='';
          await refreshStock();
          if(resources.tech.value)await load('tech',true);
          if(resources.items.failed)throw Error('库存刷新失败');
        }finally{itemBatchBusy=false;paintLists();paintQuick();disassembly.paint();}
      }
    }).catch(e=>toast(e?.message||'分解窗口未能打开'));
  }
  window.addEventListener('click',event=>{
    const button=event.target.closest('[data-dismantle-open]');
    if(!button||button.disabled)return;
    event.preventDefault();event.stopImmediatePropagation();
    dismantleInventory(button.dataset.dismantleOpen==='single');
  },true);

  function reviewItemBatch() {
    const qty = quantityInput(document.getElementById('bulk-amount'));
    const ctx=stockSource();
    if (stockBusy() || !ctx || !isItemPage()) return;
    if (!itemChecks.size) return toast('请先勾选物品');
    if (qty === null) return toast('请输入 0 至 99999 的整数');
    const chosen = () => inventory().filter(item => itemChecks.has(itemKey(item)));
    const makeSettings = rows => Object.fromEntries(rows.map(item => [
      item.name_en, {qty, slot: item.slot, before: item.qty}
    ]));
    const rows = chosen(), settings = makeSettings(rows), version = epoch;
    if (rows.some(i=>!stockQty(i.qty) || !stockSlot(i.slot))) return toast('勾选项原数量或位置无效，请重新确认');
    if (rows.length !== itemChecks.size || new Set(rows.map(itemId)).size !== rows.length)
      return toast('勾选物品有缺失或重名，请重新选择');
    if (!resources.itemLocks.value) return toast('请先刷新并确认锁定状态');
    if (rows.some(item => itemLock(item) && itemLock(item).qty !== qty))
      return toast('勾选项中有数量锁定，请先解除锁定');
    const visible = new Set(filteredItemsLive().map(({item}) => itemKey(item)));
    const hidden = rows.filter(item => !visible.has(itemKey(item))).length;
    dialog('确认批量设置库存', '<p>将已选 <b>' + rows.length + ' 项</b>的数量统一设为 <b>' + qty + '</b>。'
      + (hidden ? '<strong class="gold">其中 ' + hidden + ' 项在当前筛选外。</strong>' : '') + '</p>'
      + '<div id="bulk-review">' + rows.map(item => '<div class="detail-key"><span>'
        + escape(item.name_cn || item.name_en) + ' · ' + escape(item.name_en)
        + (visible.has(itemKey(item)) ? '' : '（筛选外）') + '</span><b>' + integer(item.qty) + ' → ' + qty + '</b></div>').join('')
      + '</div><div class="input-line">' + btn('取消','close-dialog')
      + '<button class="btn primary" data-confirm-items>确认设置 ' + rows.length + ' 项</button></div>');
    const confirm = document.querySelector('[data-confirm-items]');
    confirm.onclick = async () => {
      if (stockBusy() || !confirm.isConnected) return;
      document.getElementById('overlay-root').replaceChildren();
      if (!isItemPage() || !stockCurrent(version,'items',ctx) || !stockSource()
          || quantityInput(document.getElementById('bulk-amount')) !== qty
          || !resources.itemLocks.value || rows.some(item => itemLock(item) && itemLock(item).qty !== qty)
          || rows.length !== itemChecks.size || JSON.stringify(makeSettings(chosen())) !== JSON.stringify(settings))
        return toast('会话、库存或选择已变化，请重新确认');
      itemBatchBusy = true;
      paintLists();
      try {
        const result = await invoke('apply_item_quick_selection', {...ctx, settings});
        if (!stockCurrent(version,'items',ctx)) return;
        if (!stockVerified(result,ctx,settings))
          throw new Error(result?.error || '返回结果与勾选数量不一致，请刷新核对');
        for (const item of rows) itemChecks.delete(itemKey(item));
        if (!itemChecks.size && itemFilter === 'checked') itemFilter = '';
        clearIpcNotice('apply_item_quick_selection');
        toast('已核对 '+result.applied+' 项，变更 '+result.changed_values+' 项');
      } catch (error) {
        if (stockCurrent(version,'items',ctx)) reportIpc('apply_item_quick_selection', error);
      } finally {
        try { if (stockCurrent(version,'items',ctx)) await refreshStock(); }
        finally {itemBatchBusy=false;paintLists();paintQuick();}
      }
    };
  }

  async function updateItemMark(command, args, message, button) {
    if (flagBusy) return;
    flagBusy = true;
    const version = epoch;
    paintLists();
    try {
      const result = await invoke(command, args);
      if (!result?.ok) throw new Error(result?.error || '标记保存失败');
      if (button?.isConnected) document.getElementById('overlay-root').replaceChildren();
      if (version !== epoch) return;
      toast(message(result));
      await load('itemStates', true);
    } catch (error) {
      if (version === epoch) reportIpc(command, error);
    } finally {
      flagBusy = false;
      paintLists();
    }
  }

  window.addEventListener('click', event => {
    const button = event.target.closest('[data-action="favorites"],[data-action="item-favorites"],[data-action="favorite-item"],[data-flag-toggle],[data-item-note]');
    if (!button) return;
    const action = button.dataset.action;
    event.preventDefault(); event.stopImmediatePropagation();
    if (action === 'favorites' || action === 'item-favorites') {
      itemFilter = action === 'item-favorites' && itemFilter === 'fav' ? '' : 'fav';
      if (action === 'favorites' || !isItemPage()) {
        state.itemTab = '库存'; state.itemCategory = '全部'; state.itemSearch = '';
        navigate('items');
      } else paintLists();
      return;
    }
    if (!isItemPage() || flagBusy) return;
    const item = selected(selectedItem, inventory(), itemKey);
    if (button.hasAttribute('data-item-note') && item) {
      const version = epoch, original = noteOf(item);
      dialog('物品备注', '<label class="field"><span>' + escape(item.name_cn || item.name_en)
        + '</span><textarea id="item-note" rows="5" style="width:100%;resize:vertical" placeholder="留空保存可删除备注"></textarea></label>'
        + '<button class="btn primary full" data-save-note>保存备注</button>');
      const input = document.getElementById('item-note'), save = document.querySelector('[data-save-note]');
      input.value = original;
      save.onclick = () => {
        if (epoch !== version || !resources.itemStates.value || original !== noteOf(item))
          return toast('备注或会话已变化，请重新打开');
        updateItemMark('set_proof', {name_en: item.name_en, text: input.value.trim()},
          () => input.value.trim() ? '备注已保存' : '备注已清除', save);
      };
      return;
    }
    const flag = button.dataset.flagToggle || 'fav';
    const command = {fav: 'toggle_fav', world: 'toggle_world', scrap: 'toggle_scrap'}[flag];
    const id = button.dataset.flagItem || item?.name_en;
    if (command && id) updateItemMark(command, {name_en: id},
      result => (result.enabled ? '已设为' : '已取消') + ITEM_FLAGS.find(pair => pair[0] === flag)[1]);
  }, true);

  window.addEventListener('change', event => {
    if (event.target.id !== 'item-status' || !isItemPage()) return;
    event.stopImmediatePropagation();
    if (event.target.value === 'all') {
      showEmptyInventory = true;
      itemFilter = '';
    } else if (event.target.value === '' || event.target.value === 'stocked') {
      showEmptyInventory = false;
      itemFilter = '';
    } else {
      showEmptyInventory = false;
      itemFilter = event.target.value;
    }
    paintLists();
  }, true);

  const SKILL_FIELDS = [
    ['prod','生产率','craft'], ['harden','硬化','harden'],
    ['mana','法力','mana'], ['educ','可教育性','educ']
  ];
  let libraryDialog=null, libraryRequest=0;
  const validSkillLevel=value=>Number.isInteger(value)&&value>=0&&value<=9999;
  // Keys come from the game files. "healt" is the actual library ID.
  const libraryIds=['library_craft','library_healt','library_mana','library_skill'];
  const libraryEffect=['提高全体矮人的生产速度','提高全体矮人的生命值','加快法力恢复','提高全体矮人的技能水平上限'];
  const libraryIndex=node=>libraryIds.indexOf(String(node?.id||'').toLowerCase());
  let nodeLibraryBusy=false;
  function validLibrary(r){
    const expected=r?.expected;
    return r?.ok===true&&!!liveWorld(r)&&(!connection.world_session||r.world_session===connection.world_session)&&
      !!expected&&Number.isSafeInteger(expected.address)&&expected.address>0&&expected.pid===r.pid&&
      expected.world_session===r.world_session&&expected.levels?.length===4&&
      SKILL_FIELDS.every(([key],i)=>validSkillLevel(r[key])&&r[key]===expected.levels[i]);
  }
  function paintLibraryNode(side,node){
    const host=side.querySelector('[data-library-editor]'),i=libraryIndex(node);
    host.hidden=i<0;
    if(i<0){host.replaceChildren();host.stamp=null;host.expected=null;return;}
    const entry=resources.skills,r=entry.value;
    const [key,label]=SKILL_FIELDS[i],level=r?.[key]??node.library_level;
    const snapshot=validLibrary(r)?r.expected:null;
    const stale=snapshot&&Number.isInteger(node.library_level)&&level!==node.library_level;
    const ready=!!snapshot&&!stale&&!connection.read_only_build;
    const locked=nodeLibraryBusy||techBusy||entry.loading||resources.tech.loading;
    const feedback=connection.read_only_build?'当前版本只能查看全局技能等级。':
      stale?'本局等级已更新，请重新读取。':entry.error||(!snapshot?(entry.loading?'正在读取技能等级…':'未能确认本局等级，请重新读取。'):'');
    const stamp=JSON.stringify([epoch,i,level,ready,feedback,snapshot]);
    if(stamp!==host.stamp){
      host.stamp=stamp;host.expected=ready?snapshot:null;host.index=i;
      host.innerHTML=`<div class="row-between"><h3>全局技能</h3><strong class="gold">${validSkillLevel(level)?'Lv.'+level:'未读取'}</strong></div>
        <p class="help">${libraryEffect[i]}。</p>
        ${ready?`<label class="field"><span>目标等级</span>
          <div class="outfit-row"><input type="number" id="library-target" aria-label="${label}目标等级" min="${level?1:0}" max="9999" step="1" value="${level}">
            <button type="button" class="btn soft small" data-library-node="up">升一级</button></div></label>
          <button type="button" class="btn primary full" data-library-node="save">应用等级</button>`:''}
        <p class="help" role="status" data-node-skill-status>${escape(feedback)}</p>
        <div class="row-between"><button type="button" class="textbtn" data-library-node="refresh">重新读取</button>
          <button type="button" class="textbtn" data-library-all>调整全部四项</button></div>`;
    }
    for(const b of host.querySelectorAll('input,button'))b.disabled=locked||b.dataset.libraryNode==='up'&&level>=9999;
  }
  async function setNodeLevel(button){
    const host=button.closest('[data-library-editor]');
    if(!host||host.hidden||button.disabled||nodeLibraryBusy||techBusy||!techPage()||!liveTech())return;
    if(button.dataset.libraryNode==='refresh'){
      await Promise.all([load('skills',true),load('tech',true)]);
      return;
    }
    const expected=host.expected,i=host.index,stamp=host.stamp,status=host.querySelector('[data-node-skill-status]');
    const skill=resources.skills.value;
    const node=resources.tech.value?.nodes?.[state.techNodeIndex||0];
    if(!expected||libraryIndex(node)!==i||!validLibrary(skill)||JSON.stringify(skill.expected)!==JSON.stringify(expected)){
      status.textContent='等级或存档已变化，请重新读取。';return;
    }
    const input=host.querySelector('#library-target'),levels=[...expected.levels];
    const up=button.dataset.libraryNode==='up',target=up?levels[i]+1:input.valueAsNumber;
    if(!validSkillLevel(target)||(!target&&levels[i]>0)){input.focus();status.textContent='请输入 1 至 9999 的整数。';return;}
    if(target===levels[i]){status.textContent='当前已是该等级。';return;}
    levels[i]=target;
    const action=up?'native_skill_upgrade':'apply_skill_targets';
    const args=up?{expected,skill_key:SKILL_FIELDS[i][2]}:{expected,...Object.fromEntries(SKILL_FIELDS.map(([key],j)=>[key,levels[j]]))};
    const version=epoch;
    nodeLibraryBusy=true;status.textContent='正在核对…';paintTechSide();
    try{
      const reply=await invoke(action,args);
      if(version!==epoch)return;
      if(!worldReply(reply,expected)||reply.verified!==true||reply.levels?.length!==4||
        !levels.every((v,j)=>reply.levels[j]===v))throw Error(reply?.error||'全局技能等级读回不符，请重新读取');
      clearIpcNotice(action);toast(SKILL_FIELDS[i][1]+'已调整为 '+target+' 级');
      techDetail={key:'',value:null,loading:false,error:''};
      await Promise.all([load('skills',true),load('tech',true),load('history',true)]);
    }catch(e){
      if(version===epoch&&host.isConnected&&stamp===host.stamp){
        status.textContent=String(e?.message||e);reportIpc(action,e);
      }
    }finally{
      nodeLibraryBusy=false;paintTechSide();
    }
  }
  window.addEventListener('click',e=>{
    const b=e.target.closest('[data-library-node]');
    if(!b)return;
    e.preventDefault();e.stopImmediatePropagation();setNodeLevel(b);
  },true);
  function showLibrary(r,version,view){
    if(!r?.ok)throw Error(r?.error||'未读到全局技能');
    if(r.pid!=null&&r.pid!==connection.pid)throw Error('全局技能所属进程已变化，请刷新');
    if(connection.read_only_build){
      dialog('全局技能','<div data-read-skills>'+SKILL_FIELDS.map(([key,label])=>
        '<div class="detail-key"><span>'+label+'</span><b>'+escape(String(r[key]??'—'))+'</b></div>'
      ).join('')+'</div>');
      return;
    }
    const expected=r.expected;
    if(!validLibrary(r))
      throw Error('技能数据或本局信息不完整，请刷新');
    const fields=SKILL_FIELDS.map(([key,label,skill],index)=>{
      const v=expected.levels[index];
      return '<label class="field"><span>'+label+' · 当前 '+v+' 级</span>'+
        '<div class="row-between"><input id="skill-'+key+'" type="number" step="1" min="'+(v?1:0)+'" max="9999" value="'+v+'">'+
        '<button type="button" class="btn small soft" data-native-skill-upgrade="'+skill+'"'+(v>=9999?' disabled':'')+'>升一级</button></div></label>';
    }).join('');
    dialog('全局技能','<p class="help">升一级只调整该项。统一输入目标等级后，点「应用技能」保存。</p>'+
      '<div class="stack" data-library-fields>'+fields+'</div><p class="help" role="status" data-library-feedback></p>'+
      btn('应用技能','confirm-skills','primary'));
    const panel=document.querySelector('[data-library-fields]')?.closest('.dialog');
    libraryDialog={panel,expected,version,view,busy:false};
  }

  async function changeLibrary(button,skill){
    const ctx=libraryDialog;
    if(!ctx||ctx.busy||button.disabled||!ctx.panel?.contains(button))return;
    const {panel,expected,version,view}=ctx;
    const current=()=>ctx===libraryDialog && panel.isConnected && version===epoch &&
      techPage() && state.v2View===view && !!liveTech() && !!liveWorld(expected);
    const status=panel.querySelector('[data-library-feedback]');
    if(!current())return void(status.textContent='当前连接已变化，请重新打开。');
    const levels=expected.levels.slice();
    const args={expected};
    if(skill){
      const i=SKILL_FIELDS.findIndex(row=>row[2]===skill);
      if(i<0||levels[i]>=9999)return;
      levels[i]++;
      args.skill_key=skill;
    }else{
      for(const [i,[key,label]] of SKILL_FIELDS.entries()){
        const input=panel.querySelector('#skill-'+key);
        const goal=input?.valueAsNumber;
        if(!validSkillLevel(goal)||(!goal&&expected.levels[i]>0)){
          status.textContent=label+'请输入 1 至 9999 的整数。';
          input?.focus();
          return;
        }
        args[key]=levels[i]=goal;
      }
      if(levels.every((v,i)=>v===expected.levels[i]))return void(status.textContent='等级没有变化。');
    }
    const name=skill?'native_skill_upgrade':'apply_skill_targets';
    const controls=[...panel.querySelectorAll('input:enabled,button:enabled:not([data-action="close-dialog"])')];
    ctx.busy=true;
    controls.forEach(el=>el.disabled=true);
    status.textContent='提交中…';
    try{
      const result=await invoke(name,args);
      if(!current())return;
      if(!worldReply(result,expected)||result.verified!==true||result.levels?.length!==4||
         !levels.every((v,i)=>result.levels[i]===v))throw Error(result?.error||'技能读回与目标不符，请刷新');
      clearIpcNotice(name);
      panel.closest('.dialog-overlay')?.remove();
      toast('已核对全局技能等级');
      techDetail={key:'',value:null,loading:false,error:''};
      await Promise.all([load('skills',true),load('tech',true),load('history',true)]);
    }catch(error){
      if(current()){
        status.textContent=String(error?.message||error);
        reportIpc(name,error);
      }
    }finally{
      ctx.busy=false;
      if(current())controls.forEach(el=>el.disabled=false);
    }
  }
  window.addEventListener('click',event=>{
    if(!techPage())return;
    const edit=event.target.closest('[data-library-all],[data-v2="edit-skills"]');
    const submit=event.target.closest('[data-native-skill-upgrade],[data-action="confirm-skills"],[data-v2="confirm-skills"]');
    if(!edit&&!submit)return;
    event.preventDefault();event.stopImmediatePropagation();
    if(!liveTech()||nodeLibraryBusy||techBusy)return;
    if(submit)return changeLibrary(submit,submit.dataset.nativeSkillUpgrade);
    if(!connection.connected)return toast('请先连接游戏');
    const stamp=epoch,view=state.v2View,request=++libraryRequest;
    const current=()=>stamp===epoch&&techPage()&&liveTech()&&view===state.v2View&&request===libraryRequest;
    invoke('get_skills').then(reply=>{
      if(current())showLibrary(reply,stamp,view);
    }).catch(e=>{if(current())reportIpc('get_skills',e);});
  },true);

  function paintQuickAdd() {
    if (state.page !== 'items' || state.v2View) return;

    for(const b of document.querySelectorAll('.bulkbar [data-ds-save],.bulkbar [data-bulk-category]')){
      b.disabled=!itemChecks.size||stockBusy();
    }
  }

  // 分类只写本地偏好。保存时使用弹窗打开时记录的物品 ID。
  function categoryGroups(data,prefix='') {
    const custom=[...new Set((data?.custom||[]).filter(Boolean))];
    const normal=new Set((data?.automatic||[]).map(r=>r.name));
    for(const name of Object.values(CATEGORY_TABS).flat())normal.add(name);
    for(const row of inventory())normal.add(categoryOf(row));
    for(const name of custom)normal.delete(name);
    const options=values=>values.map(name=>'<option value="'+prefix+escape(name)+'">'+escape(name)+'</option>').join('');
    return (custom.length?'<optgroup label="自定义">'+options(custom)+'</optgroup>':'')+
      '<optgroup label="游戏与内置分类">'+options([...normal].filter(Boolean))+'</optgroup>';
  }
  const exactType=()=>typeof state.itemCategory==='string'&&state.itemCategory.startsWith('=')?state.itemCategory.slice(1):'';
  function categoryTypes(){
    return exactType()?[exactType()]:CATEGORY_TABS[state.itemCategory];
  }
  function paintCategoryFilter(){
    const filter=document.getElementById('item-category-filter');
    if(!filter)return;
    const data=resources.categories.value,items=resources.items.value;
    if(filter.data!==data||filter.items!==items){
      filter.data=data;filter.items=items;
      filter.innerHTML='<option value="">细分分类</option>'+categoryGroups(data);
    }
    filter.value=exactType();
    if(exactType()&&!filter.value&&data&&items)state.itemCategory='全部';
    filter.classList.toggle('active',!!exactType());
  }
  window.addEventListener('change',event=>{
    if(event.target.id!=='item-category-filter'||!isItemPage())return;
    event.stopImmediatePropagation();
    state.itemCategory=event.target.value?'='+event.target.value:'全部';
    paintLists();
  },true);
  async function refreshCategories(){
    for(const k of ['shop','categories','items']){
      const entry=resources[k];
      entry.time=0;
      if(entry.pending){entry.version++;entry.pending=null;entry.loading=false;}
    }
    await Promise.all([load('categories',true),load('items',true)]);
    paintLists();
  }
  window.addEventListener('click',async event=>{
    const button=event.target.closest('[data-bulk-category],[data-edit-category]');
    if(!button||!isItemPage()||button.disabled)return;
    event.preventDefault();event.stopImmediatePropagation();
    const bulk=button.hasAttribute('data-bulk-category');
    const keys=bulk?new Set(itemChecks):new Set([button.dataset.editCategory||selectedItem]);
    const rows=inventory().filter(r=>keys.has(itemKey(r)));
    if(!rows.length||rows.length!==keys.size)return toast('库存已变动，请重新选择');
    const ids=[...new Set(rows.map(itemId))];
    const title=bulk?'批量归类':'修改分类';
    dialog(title,'<p class="help" id="category-loading">读取分类…</p>');
    const loading=document.getElementById('category-loading');
    try{
      const data=resources.categories.value?.ok?resources.categories.value:await invoke('get_category_catalog');
      if(!loading?.isConnected)return;
      if(!data?.ok)throw Error(data?.error||'分类读取失败，请刷新后重试');
      const overrides=ids.map(id=>Object.hasOwn(data.overrides||{},id)?data.overrides[id]:'');
      const mixed=overrides.some(s=>s!==overrides[0]);
      const head=bulk?'已勾选 '+ids.length+' 种物品':(rows[0].name_cn||rows[0].name_en)+' · 当前分类 '+categoryOf(rows[0]);
      dialog(title,'<form id="category-editor"><p class="help">'+escape(head)+'</p>'+
        '<label class="field"><span>目标分类</span><select id="bulk-category-select" required>'+
        (mixed?'<option value="" disabled>请选择分类</option>':'')+
        '<option value="auto">恢复自动分类</option><option value="create">＋ 新建分类并应用</option>'+
        categoryGroups(data,'value:')+'</select></label>'+
        '<label class="field" hidden><span>新分类名</span><input id="category-inline" maxlength="48" placeholder="输入分类名"></label>'+
        '<p class="help">仅影响本工具的库存和商店。恢复自动分类后，优先使用游戏中的物品分类。</p>'+
        '<p id="category-result" class="help" role="alert"></p><button type="submit" class="btn primary full" data-save-category>保存分类</button></form>');
      const form=document.getElementById('category-editor'),select=form.querySelector('select'),input=form.querySelector('input');
      const err=form.querySelector('#category-result'),save=form.querySelector('[type=submit]');
      select.value=mixed?'':overrides[0]?'value:'+overrides[0]:'auto';
      select.onchange=()=>{
        input.required=select.value==='create';
        input.parentElement.hidden=!input.required;
        if(input.required)input.focus();
        err.textContent='';
      };
      form.onsubmit=async e=>{
        e.preventDefault();
        if(save.disabled||!select.value)return;
        const category=select.value==='auto'?'':select.value==='create'?input.value.trim():select.value.slice(6);
        if(select.value==='create'&&!category){err.textContent='请输入分类名';return;}
        save.disabled=true;err.textContent='正在保存…';
        try{
          const result=await invoke('save_item_categories',{item_ids:ids,category});
          if(!result?.ok||result.count!==ids.length)throw Error(result?.error||'分类未保存，请重试');
          if(form.isConnected)form.closest('.dialog-overlay')?.remove();
          if(isItemPage()&&state.itemCategory!=='全部')state.itemCategory='全部';
          await refreshCategories();
          toast(category?'已将 '+result.count+' 项归到「'+category+'」':'已恢复 '+result.count+' 项的自动分类');
        }catch(ex){err.textContent=ex?.message||String(ex);save.disabled=false;}
      };
    }catch(ex){if(loading?.isConnected)loading.textContent=ex?.message||String(ex);}
  },true);

  /* 分类管理：列出自动分类和自定义分类，支持添加 / 改名 / 删除。 */
  function refreshTranslations() {
    for (const key of ['items','quick','shop','categories','recipes']) {
      const entry=resources[key];
      if (!entry) continue;
      entry.time=0;
      if (entry.pending) {entry.version++; entry.pending=null; entry.loading=false;}
    }
    recipePanel.data=null;
    if (isItemPage()) load('items',true);
    if (state.page==='items' && state.v2View==='quick') load('quick',true);
    if (recipeActive()) load('recipes',true);
  }

  async function translationPreview(importing) {
    const command=importing?'import_translations':'export_translations';
    dialog(importing?'导入自定义译名':'导出自定义译名','<section id="translation-preview">正在核对文件…</section>');
    const panel=document.getElementById('translation-preview');
    try {
      const plan=await invoke(command,{});
      if (!panel.isConnected) return;
      if (!plan?.ok || !plan.preview || !plan.revision) throw new Error(plan?.error || '无法核对译本');
      const ready=importing ? plan.merged>0 : plan.count>0 && !plan.unchanged;
      const summary=importing ?
        `新增 ${plan.added} 项 · 覆盖 ${plan.replaced} 项 · 相同 ${plan.unchanged} 项` :
        !plan.count?'还没有自定义译名，现有文件会保留。':plan.unchanged?'译名与文件一致，无需导出。':
        `导出 ${plan.count} 个译名。${plan.exists?'先备份现有文件，再替换。':'将新建文件。'}`;
      const rows=(plan.changes||[]).map(row=>`<div class="detail-key"><span>${escape(row.id)}</span><b>${escape(row.before??'新增')} → ${escape(row.after)}</b></div>`).join('');
      panel.innerHTML=`<p>UTF-8 · 每行填写 物品 ID=中文名</p><p class="mono">${escape(plan.path)}</p>
        <p>${escape(summary)}</p><div class="translation-diff">${rows}</div>
        <div class="row-between"><button class="textbtn" data-category-manage>返回分类与翻译</button>
        ${ready?'<button class="btn primary" data-confirm-translation>确认'+(importing?'导入':'导出')+'</button>':''}</div>`;
      const confirm=panel.querySelector('[data-confirm-translation]');
      if (!confirm) return;
      confirm.onclick=async ()=>{
        if (confirm.disabled) return;
        confirm.disabled=true;
        try {
          const result=await invoke(command,{expected_revision:plan.revision});
          if (!result?.ok || result.preview!==false) throw new Error(result?.error || '请重新核对译本');
          if (importing) refreshTranslations();
          const message=importing ? `已合并 ${result.merged} 项，共 ${result.total} 个自定义译名` : `已导出 ${result.count} 个自定义译名`;
          if (!panel.isConnected) return toast(message);
          panel.innerHTML=`<b>${escape(message)}</b><p>${escape(result.path)}</p>`+
            (result.backup?'<p>原译本备份　'+escape(result.backup)+'</p>':'')+
            '<button class="textbtn" data-category-manage>返回分类与翻译</button>';
        } catch(e) {
          if (!panel.isConnected) return toast(String(e?.message||e));
          panel.innerHTML='<p>'+escape(e?.message||e)+'</p><button class="textbtn" data-category-manage>返回分类与翻译</button>';
        }
      };
    } catch(e) {
      panel.innerHTML='<p>'+escape(e?.message||e)+'</p><button class="textbtn" data-category-manage>返回分类与翻译</button>';
    }
  }

  window.addEventListener('click',event=>{
    const button=event.target.closest('[data-translation]');
    if (!button) return;
    event.preventDefault();event.stopImmediatePropagation();
    translationPreview(button.dataset.translation==='import');
  },true);

  function openCategoryManager() {
    dialog('分类与翻译','<div id="category-pending">正在读取分类…</div>');
    const pending=document.getElementById('category-pending');
    invoke('get_category_catalog').then(result => {
      if (!pending.isConnected) return;
      if (!result || !result.ok) {
        pending.textContent=result?.error || '读不到分类';
        return;
      }
      const automatic = (result.automatic || [])
        .map(row => `<div class="detail-key"><span>${escape(row.name)}</span><b>${result.counts_available ? escape(row.count)+' 个' : '—'}</b></div>`)
        .join('');
      const custom = (result.custom || []).length
        ? (result.custom || []).map(name =>
            `<div class="detail-key"><span>${escape(name)}</span>` +
            `<b>${result.counts_available?escape(result.counts?.[name]||0)+' 个 ':''}<button class="textbtn" data-cat-rename="${escape(name)}">改名</button>` +
            `<button class="textbtn" data-cat-delete="${escape(name)}">删除</button></b></div>`
          ).join('')
        : '<p class="help">还没有自定义分类</p>';
      dialog('分类与翻译',
        `<div class="row-between" id="translation-tools"><b>自定义译名 · ${escape(result.translation_count)} 项</b>
          <div><button class="btn soft" data-translation="import">导入译本…</button>
          <button class="btn soft" data-translation="export">导出译本…</button></div></div>
          <details class="category-counts"><summary>自动分类 · ${result.counts_available ? escape(result.item_total)+' 个物品' : '暂未读取库存'}</summary>${automatic}</details>` +
        `<h3 style="font-size:13px;margin:16px 0 6px">自定义分类</h3>${custom}` +
        `<label class="field" style="margin-top:14px"><span>新分类名</span>` +
        `<input id="new-category" type="text" maxlength="24"></label>` +
        btn('添加','add-category','primary'));
    }).catch(error => { if (pending.isConnected) pending.textContent=String(error?.message||error); });
  }

  window.addEventListener('click', event => {
    const manageBtn = event.target.closest('[data-category-manage],[data-v2="classification"]');
    if (!manageBtn) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    openCategoryManager();
  }, true);

  window.addEventListener('click', event => {
    const addBtn = event.target.closest('[data-action="add-category"],[data-v2="add-category"]');
    if (!addBtn) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    const box = document.getElementById('new-category');
    const name = box ? box.value.trim() : '';
    if (!name) { reportIpc('add_category', '分类名不能为空'); return; }
    invoke('add_category', { name }).then(result => {
      if (result && result.ok) {
        if (typeof toast === 'function') toast(`已添加分类「${name}」`);
        load('categories', true);
        openCategoryManager();
      } else {
        reportIpc('add_category', (result && result.error) || '添加失败');
      }
    }).catch(error => reportIpc('add_category', error));
  }, true);

  window.addEventListener('click', event => {
    const delBtn = event.target.closest('[data-cat-delete]');
    if (!delBtn) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    const name = delBtn.dataset.catDelete;
    invoke('delete_category', { name }).then(result => {
      if (result && result.ok) {
        if (typeof toast === 'function') toast(`已删除分类「${name}」`);
        if(exactType()===name)state.itemCategory='全部';
        refreshCategories();
        openCategoryManager();
      } else {
        reportIpc('delete_category', (result && result.error) || '删除失败');
      }
    }).catch(error => reportIpc('delete_category', error));
  }, true);

  window.addEventListener('click', event => {
    const renBtn = event.target.closest('[data-cat-rename]');
    if (!renBtn) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    const oldName = renBtn.dataset.catRename;
    dialog('重命名分类',
      `<label class="field"><span>新名字</span>` +
      `<input id="rename-category" type="text" maxlength="24" value="${escape(oldName)}"></label>` +
      btn('保存','confirm-category-rename','primary'));
    state.renameCategory = oldName;
  }, true);

  window.addEventListener('click', event => {
    const okBtn = event.target.closest('[data-action="confirm-category-rename"],[data-v2="confirm-category-rename"]');
    if (!okBtn) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    const box = document.getElementById('rename-category');
    const newName = box ? box.value.trim() : '';
    const oldName = state.renameCategory;
    if (!oldName || !newName || newName === oldName) return;
    invoke('rename_category', { old_name: oldName, new_name: newName }).then(result => {
      if (result && result.ok) {
        if (typeof toast === 'function') toast(`「${oldName}」→「${newName}」`);
        if(exactType()===oldName)state.itemCategory='='+newName;
        refreshCategories();
        openCategoryManager();
      } else {
        reportIpc('rename_category', (result && result.error) || '改名失败');
      }
    }).catch(error => reportIpc('rename_category', error));
  }, true);

  /* 改中文名：写进配置的 custom_translations，界面上的名字立刻跟着变。 */
  window.addEventListener('click', event => {
    const renameBtn = event.target.closest('[data-rename-item]');
    if (!renameBtn) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    const item = selected(selectedItem, inventory(), itemKey);
    if (!item) return;
    const current = item.name_cn || '';
    dialog('改中文名',
      `<p class="help">物品 ID 是 <b>${escape(item.name_en)}</b>。改的是显示名，不动游戏内存。</p>` +
      `<label class="field"><span>中文名</span>` +
      `<input id="rename-value" type="text" value="${escape(current)}" maxlength="40"></label>` +
      btn('保存','confirm-rename-item','primary'));
    state.renameItem = item;
  }, true);

  window.addEventListener('click', event => {
    const okBtn = event.target.closest('[data-action="confirm-rename-item"],[data-v2="confirm-rename-item"]');
    if (!okBtn) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    const box = document.getElementById('rename-value');
    const value = box ? box.value.trim() : '';
    const item = state.renameItem;
    if (!item) return;
    if (!value) {
      reportIpc('save_translation', '中文名不能为空');
      return;
    }
    invoke('save_translation', { name_en: item.name_en, name_cn: value }).then(result => {
      if (result && result.ok) {
        document.getElementById('overlay-root').innerHTML = '';
        if (typeof toast === 'function') toast(`${item.name_en} → ${value}`);
        refreshTranslations();
      } else {
        reportIpc('save_translation', (result && result.error) || '保存失败');
      }
    }).catch(error => reportIpc('save_translation', error));
  }, true);

  /* 设计稿每次 render() 都会重建 .inspector，把注入的按钮冲掉。
     光靠 3 秒一次的 paint() 会有空窗期，点击可能正好落在空窗里，
     所以用 MutationObserver 在 DOM 变化后立刻补回来。 */
  if (typeof MutationObserver === 'function') {
    let quickAddPending = false;
    const quickAddObserver = new MutationObserver(changes => {
      // Pure text updates (notably the clock during a drag) cannot replace
      // a toolbar. Only check the added controls after an element change.
      if (quickAddPending || !changes.some(c=>
        Array.prototype.some.call(c.addedNodes,n=>n.nodeType===1) ||
        Array.prototype.some.call(c.removedNodes,n=>n.nodeType===1))) return;
      quickAddPending = true;
      Promise.resolve().then(() => {
        quickAddPending = false;
        // The paint helpers themselves update the observed subtree. Pause the
        // observer while they run so a single render cannot schedule an
        // endless mutation -> paint -> mutation loop.
        quickAddObserver.disconnect();
        try { paintQuickAdd(); paintCreatureStatusChip(); paintWorldMapHonesty(); paintBackpackCapacity(); paintBackpackPanel(); paintTrainingProfiles(); paintUpdates(); paintEquipmentButton(); paintCreatureBulk(); } catch (error) { /* 渲染中途忽略 */ }
        finally { startObserve(); }
      });
    });
    const startObserve = () => {
      const target = document.getElementById('main') || document.body;
      if (target) quickAddObserver.observe(target, { childList: true, subtree: true });
    };
    if (document.body) startObserve();
    else document.addEventListener('DOMContentLoaded', startObserve);
  }

  window.addEventListener('click', event => {
    const addBtn = event.target.closest('[data-quick-add]');
    if (!addBtn || !isItemPage()) return;
    event.preventDefault(); event.stopImmediatePropagation();
    const item=selected(selectedItem,inventory(),itemKey);
    if (!item) return;
    const version=epoch;
    load('quick',true).then(()=>{
      if (version!==epoch || !isItemPage() || selectedItem!==itemKey(item)) return;
      const found=resources.quick.value?.items.find(row=>row.id.toLowerCase()===item.name_en.toLowerCase());
      if (!resources.quick.value) return toast(resources.quick.error || '清单未读取');
      editQuick(found || {id:item.name_en,title:item.name_cn||item.name_en,qty:item.qty});
    });
  }, true);

  /* 矮人背包：属性抽屉里加一个「背包容量」入口。
     容量是已验证的写入（BASE_CAPACITY 0x1E8，上限 1～256）。 */
  function paintBackpackCapacity() {
    if (state.page !== 'creatures' || state.v2View) return;
    const panel = document.querySelector('.inspector');
    if (!panel || panel.querySelector('[data-backpack-cap]')) return;
    const anchor = panel.querySelector('[data-action="edit-dwarf"]');
    if (!anchor) return;
    anchor.insertAdjacentHTML('beforebegin',
      '<button class="btn soft full" data-backpack-cap="1" style="margin-bottom:8px">背包容量…</button>');
  }

  async function showWorkerPack(dwarf) {
    const source=epoch;
    dialog('背包容量','<div class="worker-pack" role="status">正在读取背包…</div>');
    const box=document.querySelector('.worker-pack');
    const current=()=>box?.isConnected && source===epoch && isCreaturePage() &&
      state.creatureTab==='矮人' && workerIdentity(dwarf)===workerIdentity(selected(selectedDwarf,dwarves(),dwarfKey));
    try {
      const result=await invoke('get_dwarf_backpack',{idx:dwarf.index});
      if (!current()) return;
      const {capacity,items}=readPack(result,dwarf);
      const rows=items.map(item=>`<li>${escape(item.name || item.name_en || String(item.id))}</li>`).join('');
      box.innerHTML=`<div class="detail-key"><span>${escape(dwarf.name)} · 已装 / 基础容量</span>`+
        `<b>${items.length} / ${capacity}</b></div>${rows?'<ul>'+rows+'</ul>':'<p class="help">背包为空</p>'}`;
      box.setAttribute('data-read-pack','');
      box.insertAdjacentHTML('beforeend','<p class="help">基础容量不计装备加成。</p>');
    } catch (error) {
      if (current()) box.textContent=String(error?.message || error);
    } finally {
      if (!current()) box?.closest('.dialog-overlay')?.remove();
    }
  }

  window.addEventListener('click', event => {
    const capBtn = event.target.closest('[data-backpack-cap]');
    if (!capBtn) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    const dwarf = selected(selectedDwarf,dwarves(),dwarfKey) || dwarves()[Number(state.creature)];
    if (!dwarf) {
      if (typeof toast === 'function') toast('请先选择一个矮人');
      return;
    }
    if (connection.read_only_build) {
      showWorkerPack(dwarf);
      return;
    }
    const source=epoch, request=captureResident(dwarf);
    if(!request)return toast('请先刷新居民名单');
    invoke('get_dwarf_backpack', { idx: dwarf.index }).then(result => {
      if (!currentResident(request) || !isCreaturePage() || state.creatureTab!=='矮人' || dwarfKey(dwarf) !== selectedDwarf) return;
      const {capacity,items:contents}=readPack(result,selected(selectedDwarf,dwarves(),dwarfKey));
      const used=contents.length;
      dialog('背包容量',
        `<p class="help">${escape(dwarf.name || dwarf.native_name || '矮人')} 当前上限 <b>${capacity}</b>，` +
        `已装 <b>${used}</b>。上限范围 1 ～ 256。</p>` +
        `<label class="field"><span>新的上限</span>` +
        `<input id="backpack-cap-input" type="number" min="1" max="256" value="${capacity}"></label>` +
        btn('应用','confirm-backpack-cap','primary'));
      pendingPack={...request,capacity,used};
    }).catch(error => { if (source === epoch) reportIpc('get_dwarf_backpack', error); });
  }, true);

  window.addEventListener('click', event => {
    const okBtn = event.target.closest('[data-action="confirm-backpack-cap"],[data-v2="confirm-backpack-cap"]');
    if (!okBtn) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    const target=document.getElementById('backpack-cap-input')?.valueAsNumber;
    if(!Number.isInteger(target)||target<1||target>256)return toast('背包上限要在 1 至 256 之间');
    if(!currentResident(pendingPack))return toast('居民或存档已变化，请重新选择');
    if(target<pendingPack.used)return toast('目标上限不能小于已装物品数量');
    void setResidentPack(okBtn,pendingPack,target);
  },true);

  async function setResidentPack(button,request,target){
    if(button.disabled || !currentResident(request) || !Number.isSafeInteger(request.capacity))return;
    const {idx,address,owner,capacity}=request;
    button.disabled=true;
    try{
      const result=await invoke('set_dwarf_backpack_capacity',{idx,address,target,expected:capacity,owner});
      if(!currentResident(request))return;
      if(!confirmedResident(result,request)||result.idx!==idx||result.after!==target||result.before!==capacity)
        throw new Error(result?.error||'背包容量读回不符，请刷新');
      if(pendingPack===request)pendingPack=null;
      button.closest('.dialog-overlay')?.remove();
      toast('背包上限已设为 '+target);
      await load('dwarves',true);
    }catch(e){
      if(currentResident(request))reportIpc('set_dwarf_backpack_capacity',e);
    }finally{if(button.isConnected)button.disabled=false;}
  }

  // 背包只对应下拉框中的一名矮人，与批量培养勾选分开。
  const backpackPanelCache = { key: '', owner: '', source: null, value: null, error: '', draft: null, token: 0 };
  let pendingBackpackAll = null;
  function resetBackpackPanel(owner = '') {
    const cache = backpackPanelCache;
    Object.assign(cache,{ key:'',owner,source:null,value:null,error:'',draft:null,token:cache.token+1 });
    pendingBackpackAll = null;
    document.querySelector('[data-action="confirm-backpack-all"]')?.closest('.dialog-overlay')?.remove();
  }

  function sameDwarfRead(result, dwarf) {
    return !!dwarf && (result?.pid == null || result.pid === connection.pid) &&
      (result?.world_session==null || result.world_session===resources.dwarves.value?.world_session) &&
      (result?.idx == null || result.idx === dwarf.index) &&
      (result?.gender == null || result.gender === dwarf.gender) &&
      (result?.address == null || String(result.address).toLowerCase() === dwarf.address.toLowerCase()) &&
      result?.hero?.id===dwarf.hero?.id && result?.hero?.serial===dwarf.hero?.serial &&
      (result?.native_name == null || result.native_name === (dwarf.native_name ?? dwarf.name));
  }
  function readPack(result, dwarf) {
    if (!result?.ok) throw new Error(result?.error || '读不到背包');
    if (!sameDwarfRead(result,dwarf)) throw new Error('游戏进程或矮人已变化，请刷新');
    const capacity = result.capacity ?? result.base_capacity;
    if (!Number.isInteger(capacity) || capacity < 0 || capacity > 256 || !Array.isArray(result.items) ||
        (result.count != null && result.count !== result.items.length)) throw new Error('背包数据不完整，请刷新');
    return {capacity,items:result.items};
  }
  function packOwner() {
    const list=dwarves();
    return selected(backpackPanelCache.owner,list,dwarfKey) || selected(selectedDwarf,list,dwarfKey) || list[0];
  }
  function paintBackpackPanel() {
    if (state.page !== 'creatures' || state.v2View !== 'training') return;
    const box = document.getElementById('backpack-cap');
    const owner = document.getElementById('pack-owner');
    if (!box || !owner) return;
    const cache=backpackPanelCache;
    const dwarf=packOwner();
    const key=dwarf ? JSON.stringify([epoch,resources.dwarves.value?.world_session,
      resources.dwarves.value?.roster_key,workerIdentity(dwarf)]) : '';
    if (cache.key !== key) {
      resetBackpackPanel(dwarf?.address);
      cache.key=key;
    }
    setTrainingHtml(owner,dwarves().map(d=>`<option value="${escape(d.address)}">${escape(d.name || '矮人 #'+d.index)}</option>`).join(''));
    owner.disabled=!dwarf;
    if (dwarf && owner.value!==dwarf.address) owner.value=dwarf.address;
    const viewOnly=!!connection.read_only_build;
    const ready=!!dwarf && !!cache.value && connection.connected;
    for (const button of document.querySelectorAll('.training-pack button')) {
      button.hidden=viewOnly;
      button.disabled=viewOnly || !ready || (button.dataset.v2==='backpack-all' && resources.dwarves.value?.skipped>0);
    }
    box.disabled=viewOnly || !ready;
    paintBagEntry();
    const value=cache.draft ?? String(cache.value?.capacity ?? '');
    if (box.value!==value) box.value=value;
    const readout=document.getElementById('pack-readout');
    const names=cache.value?.items.map(item=>item.name || item.name_en || '物品 #'+item.id).join('、');
    const actual=ready && cache.draft!=null && String(cache.value.capacity)!==cache.draft ? ' · 当前容量 '+cache.value.capacity : '';
    const message=!dwarf ? '暂无可查看的矮人' : cache.error || (ready ?
      `已装 ${cache.value.items.length} 件${actual}${names?' · '+names:''}` : '正在读取背包…');
    text('#pack-readout',message);
    readout.title=message;
    if (!dwarf || !connection.connected || cache.source===resources.dwarves.value) return;
    cache.source=resources.dwarves.value;
    const token=++cache.token;
    invoke('get_dwarf_backpack',{idx:dwarf.index}).then(result=>{
      if (token!==cache.token) return;
      cache.value=readPack(result,dwarf);
      cache.error='';
    }).catch(error=>{
      if (token!==cache.token) return;
      cache.value=null;
      cache.draft=null;
      cache.error=String(error?.message || error);
    }).finally(()=>{ if (token===cache.token) paintBackpackPanel(); });
  }
  window.addEventListener('change', event=>{
    if (event.target.id!=='pack-owner') return;
    resetBackpackPanel(event.target.value);
    paintBackpackPanel();
  },true);
  window.addEventListener('input', event=>{
    if (event.target.id==='backpack-cap' && !event.target.disabled && !connection.read_only_build)
      backpackPanelCache.draft=event.target.value;
  },true);

  let bagSubmitting=false;
  function paintBagEntry(){
    for(const b of document.querySelectorAll('[data-bag-open]')){
      const roster=b.dataset.bagOpen==='roster';
      b.hidden=roster&&(state.creatureTab!=='矮人'||!!state.v2View)||!!connection.read_only_build;
      const supported=connection.build===27594712;
      b.disabled=bagSubmitting||!supported||!vitalSource()||!connection.connected;
      b.title=!supported?'一键回仓仅支持 Steam 27594712':
        roster?'将已勾选或全体矮人的背包物品交回仓库':'查看当前矮人或全体可回仓物品';
    }
  }
  window.addEventListener('click',event=>{
    const b=event.target.closest('[data-bag-open]');
    if(!b||b.disabled||b.hidden||bagSubmitting||state.page!=='creatures')return;
    event.preventDefault();event.stopImmediatePropagation();
    const owner=vitalSource(),version=epoch;
    if(!owner||connection.read_only_build||connection.build!==27594712)return toast('请先刷新当前存档的居民名单。');
    const roster=b.dataset.bagOpen==='roster';
    const focus=roster?selected(selectedDwarf,dwarves(),dwarfKey):packOwner();
    const chosen=dwarves().filter(d=>dwarfChecks.has(dwarfKey(d)));
    const current=()=>state.page==='creatures'&&sameVitals(owner,version)&&!connection.read_only_build&&connection.build===27594712;
    window.CTWBagWarehouse.open({dialog,owner,selected:chosen,focus,roster,invoke,current,escape,picture:itemPicture,
      notify:message=>toast(escape(message)),
      markBusy:yes=>{bagSubmitting=yes;paintBagEntry();},
      refresh:async()=>{
        const who=backpackPanelCache.owner;
        resetBackpackPanel(who);
        await Promise.all([load('dwarves',true),refreshStock()]);
        if(current())paintBackpackPanel();
      }
    });
  },true);

  function backpackPanelTarget() {
    const box = document.getElementById('backpack-cap');
    if (!box || box.disabled || connection.read_only_build || !connection.connected) return null;
    const target = Number(box.value);
    if (!Number.isInteger(target) || target < 1 || target > 256) {
      if (typeof toast === 'function') toast('背包上限要在 1 ～ 256 之间');
      return null;
    }
    return Math.round(target);
  }

  window.addEventListener('click', event => {
    const applyBtn = event.target.closest('[data-action="backpack-selected"],[data-v2="backpack-selected"]');
    if (!applyBtn) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    const target = backpackPanelTarget();
    if (target === null) return;
    const dwarf = packOwner();
    if (!dwarf) {
      if (typeof toast === 'function') toast('请先选择一个矮人');
      return;
    }
    const request=captureResident(dwarf);
    if(!request||!backpackPanelCache.value)return toast('请先刷新居民和背包');
    void setResidentPack(applyBtn,{...request,capacity:backpackPanelCache.value.capacity},target);
  }, true);

  window.addEventListener('click', event => {
    const allBtn = event.target.closest('[data-action="backpack-all"],[data-v2="backpack-all"]');
    if (!allBtn) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    const target = backpackPanelTarget();
    if (target === null) return;
    const owner=vitalSource();
    if(!owner)return toast('请先完整读取本局居民');
    pendingBackpackAll={target,owner,version:epoch,count:dwarves().length};
    dialog('全体背包容量',
      '<p class="help">作用范围是当前所有矮人，独立于左侧已选对象。' +
      '先检查每位居民的已装数量。任何一人的物品装不下，整批保持原容量。</p>' +
      `<p class="help">目标上限：<b>${target}</b></p>` +
      btn('确认全体范围', 'confirm-backpack-all', 'primary'));
  }, true);

  window.addEventListener('click', event => {
    const confirmBtn = event.target.closest('[data-action="confirm-backpack-all"],[data-v2="confirm-backpack-all"]');
    if (!confirmBtn) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    if (pendingBackpackAll === null || connection.read_only_build || !connection.connected || resources.dwarves.value?.skipped>0) {
      if (typeof toast === 'function') toast('缺少目标上限，请重新输入');
      return;
    }
    const {target,owner,version:source,count}=pendingBackpackAll;
    pendingBackpackAll=null;
    if(!sameVitals(owner,source)||confirmBtn.disabled)return toast('名单已变化，请重新确认');
    confirmBtn.disabled=true;
    invoke('set_all_dwarf_backpack_capacity',{target,owner}).then(result=>{
      if(!sameVitals(owner,source))return;
      if(worldReply(result,owner)&&result.roster_key===owner.roster_key&&result.readback_ok===true&&
         result.target===target&&result.count===count&&!result.failed?.length){
        confirmBtn.closest('.dialog-overlay')?.remove();
        if (typeof toast === 'function') {
          toast(`已把 ${result.count} 位矮人的背包上限设为 ${target}`);
        }
        if (backpackPanelCache.draft===String(target)) backpackPanelCache.draft=null;
        load('dwarves', true);
      } else {
        const failed = result && Array.isArray(result.failed) && result.failed.length
          ? result.failed[0].error
          : (result && result.error) || '写入失败';
        reportIpc('set_all_dwarf_backpack_capacity', failed);
      }
    }).catch(error => {
      if(sameVitals(owner,source))reportIpc('set_all_dwarf_backpack_capacity',error);
    }).finally(()=>{confirmBtn.closest('.dialog-overlay')?.remove();});
  }, true);

  const outfits=window.CTWOutfits({
    invoke,escape,toast,roster:dwarves,avatar:dwarfAvatar,sameDwarfRead,itemPicture,reportIpc,clearIpcNotice,
    getSession:()=>({
      active:state.page==='creatures'&&state.v2View==='training',epoch,pid:connection.pid,
      connected:connection.connected&&!waitingForWorld(),readOnly:!!connection.read_only_build||temporarilyBlocked(),
      failed:resources.dwarves.failed,error:resources.dwarves.error,loaded:!!resources.dwarves.value,
      skipped:resources.dwarves.value?.skipped,warning:resources.dwarves.value?.warning
    }),
    onApplied:()=>{equipData.clear();equipAttempt.clear();load('dwarves',true);load('history',true);}
  });
  const training=outfits.state,paintTrainingProfiles=outfits.paint;
  window.addEventListener('input',event=>{
    if(event.target.id==='v2-pet-limit')event.target.dataset.draft='1';
  },true);
  window.addEventListener('click',event=>{
    if(state.page==='creatures'&&state.v2View==='training'&&event.target.closest('[data-action="refresh"]'))outfits.refresh();
  },true);

  function setTrainingHtml(node, html) {
    if (!node || node.trainingHtml === html) return;
    node.trainingHtml = html;
    node.innerHTML = html;
  }

  function workerIdentity(row) {
    return row && JSON.stringify([row.index,row.address,row.native_name ?? row.name,row.gender,row.name_key,row.hero?.id,row.hero?.serial]);
  }
  function updateDwarfRoster(previous,next) {
    const workers=new Map((next || []).map(row=>[dwarfKey(row),workerIdentity(row)]));
    for (const row of previous || []) {
      const key=dwarfKey(row);
      if (workers.get(key)===workerIdentity(row)) continue;
      if (key===selectedDwarf) {
        clearWorkerCatalog();
        document.querySelector('#dwarf-alias')?.closest('.dialog-overlay')?.remove();
      }
      skillData.delete(key); skillAttempt.delete(key);
      equipData.delete(key); equipAttempt.delete(key);
      if (training.targets.delete(key)) {
        training.preview=null;
        training.message='所选矮人已变化，请重新选择并预览';
        training.version++;
      }
    }
  }
  // Separate from the game write queue. Updating metadata must never block edits or navigation.
  const updater = window.CTWUpdateCenter.create({invoke:rawInvoke,dialog,escape,toast});
  function paintUpdates(){updater.paint();}

  window.addEventListener('click', event => {
    const button = event.target.closest('[data-tool-view]');
    if (!button) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    navigate('tools', button.dataset.toolView || '');
  }, true);

  window.addEventListener('click',event=>{
    const sessions=event.target.closest('[data-test-slots]');
    if(sessions&&!sessions.disabled){
      event.preventDefault();event.stopImmediatePropagation();
      dialog('独立副本槽','<section id="save-project"></section>');
      const viewer=document.getElementById('save-project');
      const page=state.page,section=state.v2View;
      window.CTWSlotSession({viewer,invoke,current:()=>viewer.isConnected&&state.page===page&&state.v2View===section,
        back:()=>viewer.closest('.dialog')?.querySelector('[data-action="close-dialog"]')?.click()});
      viewer.querySelector('#ss-back').textContent='返回存档';
      return;
    }
    const button=event.target.closest('[data-retained-project]');
    if(!button||button.disabled||!window.CTWRetainedProject)return;
    event.preventDefault();event.stopImmediatePropagation();
    const page=state.page,section=state.v2View;
    const isCurrent=()=>state.page===page&&section===state.v2View;
    window.CTWRetainedProject({dialog,invoke,escape,integer,isCurrent});
  },true);

  window.addEventListener('click',event=>{
    const button=event.target.closest('[data-chronicle-log]');
    if(!button||button.disabled||!window.CTWSavedChronicle)return;
    event.preventDefault();event.stopImmediatePropagation();
    const version=localDataState.version,page=state.page,section=state.v2View;
    const direct=button.dataset.chronicleLog==='slot',slot=direct?activeSlot():null;
    if(direct&&!slot)return;
    const isCurrent=()=>version===localDataState.version&&page===state.page&&section===state.v2View;
    const back=direct?null:()=>document.querySelector('#main [data-world-diag]')?.click();
    window.CTWSavedChronicle({slot,slotLabel,dialog,invoke,escape,isCurrent,back});
  },true);

  window.addEventListener('click',event=>{
    const button=event.target.closest('[data-quest-log]');
    if(!button||button.disabled||!window.CTWQuestLog)return;
    event.preventDefault();event.stopImmediatePropagation();
    const version=localDataState.version;
    const direct=button.dataset.questLog==='slot';
    const slot=direct?activeSlot():null;
    if(direct&&!slot)return;
    const page=state.page,section=state.v2View;
    const isCurrent=()=>version===localDataState.version && state.page===page && section===state.v2View;
    const back=direct?null:()=>document.querySelector('#main [data-world-diag]')?.click();
    window.CTWQuestLog({slot,slotLabel,dialog,invoke,escape,isCurrent,back,
      live:button.dataset.questLog==='live',connection:()=>({...connection})});
  },true);

  window.addEventListener('click',event=>{
    const button=event.target.closest('[data-world-fields]');
    if(!button||button.disabled||!window.CTWLiveFields)return;
    event.preventDefault();event.stopImmediatePropagation();
    const page=state.page,section=state.v2View;
    window.CTWLiveFields({dialog,invoke,escape,connection:()=>({...connection}),
      isCurrent:()=>page===state.page&&section===state.v2View});
  },true);

  function showQuestDefinitions(host,tasks) {
    const rows=Array.isArray(tasks.definitions) ? tasks.definitions : [];
    const errors=Array.isArray(tasks.errors) ? tasks.errors : [];
    const sources=[...new Set(rows.map(q=>q.source))];
    const actions={dig_property:'采集',dig_tunnel:'挖掘隧道',build_block:'建造',kill:'击败',dig_res:'挖掘资源',
      use_device:'使用设施',house_activate:'激活房屋',food_to_table:'食物上桌',house_area:'房屋面积',deep:'深度',
      put_to_char_inv:'装备物品',collect:'收集',find_hidden:'发现隐藏物品',craft:'制作'};
    const fields={count:'数量',prop:'属性',block:'方块',series:'连续',creatures:'生物',area:'面积',class:'类别',resources:'资源',exp:'经验'};
    const format=attrs=>Object.entries(attrs||{}).map(([k,v])=>
      (Object.hasOwn(fields,k)?fields[k]:k)+' '+v).join(' · ');
    const index=rows.map(q=>{
      const needs=(q.requirements||[]).map(n=>[Object.hasOwn(actions,n.type)?actions[n.type]:n.type,format(n.attributes)].filter(Boolean).join(' · '));
      const rewards=(q.rewards||[]).map(format).filter(Boolean);
      const search=[q.id,q.title,q.tech,q.description,q.source,...needs,...rewards].join(' ').toLowerCase();
      return {q,needs,rewards,search};
    });
    host.innerHTML=`<div class="quest-title"><div class="help">${escape(tasks.game_root||'本地任务文件')} · 仅查看定义，未读取本局进度</div>
      <button class="btn" data-quest-log="definitions">查看存档任务</button>
      <button class="btn" data-chronicle-log="definitions">存档事件</button>
      <button class="btn soft" data-quest-log="live">本局任务</button></div>
      <div class="quest-filters">
        <input id="quest-filter" type="search" aria-label="搜索任务" placeholder="搜索任务、科技、条件或奖励">
        <select id="quest-source" aria-label="任务来源"><option value="">全部来源</option>
          ${sources.map(s=>`<option>${escape(s)}</option>`).join('')}</select>
        <span id="quest-count" role="status"></span>
      </div>
      ${errors.length?`<details class="quest-errors" ${rows.length?'':'open'}><summary>${errors.length} 项读取提示</summary>${errors.map(escape).join('<br>')}</details>`:''}
      <div id="quest-list"></div>`;
    const input=host.querySelector('#quest-filter'), menu=host.querySelector('#quest-source');
    const renderList=()=>{
      const terms=input.value.trim().toLowerCase().split(/\s+/);
      const matches=index.filter(({q,search})=>(!menu.value || menu.value===q.source) && terms.every(t=>search.includes(t)));
      host.querySelector('#quest-count').textContent=matches.length+' / '+rows.length;
      const list=host.querySelector('#quest-list');
      list.innerHTML=matches.map(({q,needs,rewards})=>`<details>
        <summary><b>${escape(q.title||q.id)}</b> <span class="mono">${escape(q.id)}</span><span class="tag">${escape(q.source)}</span></summary>
        ${q.description?`<p>${escape(q.description)}</p>`:''}
        ${q.tech?`<div>关联科技 · ${escape(q.tech)}</div>`:''}
        <div>条件 · ${needs.map(escape).join('<br>')||'文件未列出'}</div>
        <div>奖励 · ${rewards.map(escape).join('<br>')||'文件未列出'}</div>
      </details>`).join('') || `<p class="help">${rows.length?'没有匹配的任务':'未读到任务定义'}</p>`;
      list.scrollTop=0;
    };
    input.oninput=menu.onchange=renderList;
    renderList();
    input.focus();
  }

  window.addEventListener('click', async event => {
    const btn = event.target.closest('[data-world-diag]');
    if (!btn) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    if (btn.disabled || !invoke) return;
    const version=localDataState.version;
    btn.disabled=true;
    btn.dataset.pending='1';
    dialog('任务定义','<section id="quest-browser">正在读取本地任务…</section>');
    const host=document.getElementById('quest-browser');
    try {
      const report=await invoke('get_world_diagnostics',{});
      if (!host.isConnected || version!==localDataState.version) return;
      if (!report?.ok || !report.tasks) throw new Error(report?.error || '没有任务数据');
      showQuestDefinitions(host,report.tasks);
    } catch (error) {
      host.textContent='读取失败：'+(error?.message || error);
    } finally {
      delete btn.dataset.pending;
      btn.disabled=false;
      paintLocalData();
    }
  }, true);

  async function manaLock(kind) {
    const ctx=timerContext(resources.locks.value,resources.basics.value);
    const lock=resources.locks.value?.locks?.[kind];
    if (!ctx || manaRuleBusy || typeof lock?.enabled!=='boolean') return;
    const version=epoch, enabled=!lock.enabled, max=kind==='mana_max';
    const command=max?'set_mana_max_lock':'toggle_mana_lock';
    const payload={...ctx,enabled};
    if (max) payload.target=enabled?resources.basics.value.mana_max:null;
    manaRuleBusy=true;
    paintLocks();paintManaRule();paintNumbers();
    try {
      const result=await invoke(command,payload);
      if (!worldCurrent(version,'basics',ctx)) return;
      if (!worldReply(result,ctx) || result.enabled!==enabled || result.kind!==kind ||
          (enabled && (!number(result.target) || (max && !sameMana(result.target,payload.target)))))
        throw new Error(result?.error||'法力锁定结果未确认');
      const state=await load('locks',true);
      if (!worldCurrent(version,'locks',ctx)) return;
      if (state?.locks?.[kind]?.enabled!==enabled ||
          (enabled && !sameMana(state.locks[kind].target,result.target))) throw new Error('法力锁状态已变化，请刷新');
      toast((max?'法力上限':'当前法力')+(enabled?'已锁定在 '+fixed(result.target):'已解锁'));
    } catch(error) {
      if (worldCurrent(version,'basics',ctx)) reportIpc(command,error);
    } finally {
      if (version===epoch) await load('basics',true);
      manaRuleBusy=false;
      paintLocks();paintManaRule();paintNumbers();
    }
  }

  // A stale export can finish on disk, but it must never replace the next session's status.
  window.addEventListener('click',async event=>{
    const button=event.target.closest('[data-preflight-export]');
    if (!button) return;
    event.preventDefault();event.stopImmediatePropagation();
    const output=document.querySelector('[data-report-result]');
    const version=epoch, ticket=diagCache.version, pid=connection.connected?connection.pid:0;
    const current=()=>version===epoch && ticket===diagCache.version && output?.isConnected && button.isConnected;
    button.disabled=true;
    output.textContent='正在生成预检报告…';
    try {
      const result=await invoke('export_connection_preflight_report');
      if (!current()) return;
      if (!result?.ok) throw new Error(result?.error||'未取得预检报告');
      if (typeof result.json_path!=='string' || typeof result.text_path!=='string' ||
          !result.json_path.endsWith('.json') || result.json_path.slice(0,-5)+'.txt'!==result.text_path)
        throw new Error('未确认配对的 JSON 与 TXT 文件');
      if (result.report && result.report.connection?.pid!==pid) {
        output.textContent='导出期间游戏会话变化，请重新核对报告中的进程。';
        return;
      }
      output.textContent=`已导出 · ${result.json_path} ｜ ${result.text_path}`;
    } catch(error) {
      if (current()) output.textContent='导出失败 · '+(error?.message||error);
    } finally {button.disabled=false;}
  },true);

  const diagCache = {version:0, epoch:-1, page:null, rows:null};
  function paintDiagnostics(force = false) {
    if (state.page !== 'tools' || state.v2View !== 'diagnostics') return;
    const panel = document.getElementById('diagnostic-summary');
    if (!panel || (!force && diagCache.page === panel && diagCache.epoch === epoch)) return;
    const version = ++diagCache.version;
    diagCache.epoch = epoch;
    diagCache.page = panel;
    diagCache.rows = null;
    panel.textContent = '正在读取版本和各模块状态…';
    text('#diag-status','检查中');
    paintChrome();
    text('#diagnostic-world','等待读取');
    text('[data-report-result]','');
    const refresh = document.querySelector('[data-diag-refresh]');
    refresh.disabled = true;
    const read = name => Promise.resolve().then(() => invoke(name)).catch(error => ({error:String(error?.message || error)}));
    Promise.all(['get_connection_preflight_report','read_time','read_embedded_data'].map(read))
      .then(([report,time,embedded]) => {
        if (version !== diagCache.version || diagCache.epoch !== epoch || !panel.isConnected) return;
        // Use exactly the basic readings checked by the report, even when only some fields succeeded.
        const basics=report?.doctor?.basics;
        const rows=[report,basics,time,embedded];
        const pid=connection.pid;
        const wrongSession=report?.connection && (!!report.connection.connected!==!!connection.connected ||
          (connection.connected && (report.connection.pid!==pid ||
            (report.doctor?.checked_pid!=null && report.doctor.checked_pid!==pid))));
        const wrongBuild=report?.fingerprint?.recognized && report.fingerprint.runtime_read_only===true &&
          connection.build!=null && String(report.fingerprint.build_id)!==String(connection.build);
        if (!report?.connection?.connected) {
          rows[1]=rows[2]=null;
        }
        if (wrongSession || wrongBuild || (connection.connected && [basics,time].some(r=>r?.pid!=null && r.pid!==pid))) {
          const error='游戏会话或版本已变化，已丢弃本次读数，请重新检查';
          rows[0]={ok:false,error,connection:{connected:connection.connected,pid}};
          rows[1]={};
          rows[2]={};
        }
        diagCache.rows = rows;
        refresh.disabled = false;
        renderDiagnostics();
        paintChrome();
      });
  }

  window.addEventListener('click', event => {
    if (!event.target.closest('[data-diag-refresh]')) return;
    event.preventDefault(); event.stopImmediatePropagation();
    checkConnection(true).then(()=>paintDiagnostics(true));
  }, true);

  function renderDiagnostics() {
    if (state.page !== 'tools' || state.v2View !== 'diagnostics') return;
    const head = document.getElementById('diagnostic-summary');
    if (!head || !diagCache.rows || head !== diagCache.page) return;
    const [report, basics, time, embedded] = diagCache.rows;
    const fingerprint = report?.fingerprint || {}, doctor = report?.doctor;
    const fields = rows => rows.map(([label,value,problem]) =>
      `<div class="detail-key${problem ? ' diag-problem' : ''}" data-diag-real><span>${escape(label)}</span><b style="font-family:inherit;overflow-wrap:anywhere;text-align:right;max-width:72%">${escape(value ?? '未读取')}</b></div>`).join('');
    const checks = Array.isArray(doctor?.checks) ? doctor.checks : [];
    const out = [
      ['进程连接',report?.connection?.connected ? '已连接 · PID ' + report.connection.pid : '未连接'],
      ['Steam 构建',fingerprint.build_id],
      ['版本匹配',fingerprint.recognized ? fingerprint.edition : fingerprint.exe_sha256 ? '未收录版本' : '未确认'],
      ['只读检查',doctor?.summary || report?.error || '无法获取报告'],
      ...checks.filter(row => row.state!=='ok' || !['process','module'].includes(row.key))
        .map(row => [row.label, (row.state === 'ok' ? '' : '失败 · ') + row.detail, row.state!=='ok'])
    ];
    if (report?.runtime_capabilities_state) out.push(['实时数据',report.runtime_capabilities_state]);
    if (fingerprint.runtime_writable === true) out.push(['本局权限','可编辑 · 直接写入已开放']);
    else if (fingerprint.runtime_read_only) out.push(['本局权限','仅支持读取 · 写入未验证']);
    if (report?.save_state) out.push(['本地存档目录',report.save_state]);
    const advice = report?.runtime_capabilities?.guidance;
    head.innerHTML = fields(out) + (advice && !report?.ok ? '<p class="help">'+escape(advice)+'</p>' : '') +
      '<details><summary>进程、文件指纹与路径</summary>' +
      fields([...checks.filter(row=>row.state==='ok' && ['process','module'].includes(row.key))
        .map(row=>[row.label,row.detail]),['SHA-256',fingerprint.exe_sha256],['游戏文件',fingerprint.exe_path]]) + '</details>';
    text('#diag-status', report?.ok ? '通过' : '待核对');
    const result = [
      ['金币',basics?.gold],['法力',basics?.mana_current],['等级',basics?.level],['经验',basics?.xp],
      ['波次倒计时', number(basics?.timer_seconds) ? Math.round(basics.timer_seconds) + ' 秒' : null],
      ['昼夜',time?.ok ? '第 ' + time.day_count + ' 天' : time?.error || '未读取'],
      ['内嵌结构',embedded?.structures ? `网格已核验 ${embedded.valid_structures} / ${embedded.structures}` : null],['内嵌科技树',embedded?.tech_trees],
      ['检查时间',report?.created_at]
    ];
    const notes = checks.some(row=>row.key==='basics') ? [] :
      [basics?.error,...(Array.isArray(basics?.errors) ? basics.errors : [])].filter(Boolean);
    document.getElementById('diagnostic-world').innerHTML = fields(result)
      + notes.map(value => '<p class="help">' + escape(value) + '</p>').join('');
  }

  const stockTotals=['total','applied','changed_values','added','increased','decreased','cleared','unchanged','skipped'];
  function validWhole(r,ctx,quantity,preview) {
    if (!stockReply(r,ctx) || r.quantity!==quantity || !/^[a-f0-9]{64}$/.test(r.snapshot||'') ||
        stockTotals.some(k=>!Number.isInteger(r[k]) || r[k]<0 || r[k]>10000) ||
        !r.applied || r.total!==r.applied+r.skipped ||
        r.changed_values!==r.added+r.increased+r.decreased+r.cleared ||
        r.changed_values+r.unchanged!==r.applied || r.changed!==r.changed_values ||
        (quantity===0?r.changed_values!==r.cleared:!!r.cleared)) return false;
    if (!preview) return r.preview===true && r.readback_ok===false && r.written===0;
    return r.preview===false && r.readback_ok===true && r.written===r.changed_values &&
      r.snapshot===preview.snapshot && stockTotals.every(k=>r[k]===preview[k]);
  }
  function wholeInventoryDialog() {
    const ctx=stockSource('quick'), version=epoch;
    if(!ctx || stockBusy() || !quickActive()) return;
    dialog('设置全库数量','<section id="whole-review">'+
      '<p>范围包括零库存物品和金币，忽略列表勾选。超过 99999 的原数量将保留。</p>'+
      '<label class="field"><span>每项的目标数量</span><input id="live-whole-qty" type="number" min="0" max="99999" value="1000"></label>'+
      '<div role="status" aria-live="polite" style="margin:14px 0"></div>'+
      '<button class="btn soft full" data-live-whole-preview>预览影响范围</button>'+
      '<button class="btn primary full" data-live-whole-apply hidden disabled>确认设置</button></section>');
    const panel=document.getElementById('whole-review'),input=panel.querySelector('input');
    const preview=panel.querySelector('[data-live-whole-preview]'),apply=panel.querySelector('[data-live-whole-apply]');
    const status=panel.querySelector('[role="status"]');
    const current=()=>panel.isConnected && quickActive() && stockCurrent(version,'quick',ctx) && !!stockSource('quick');
    let plan=null;
    function reset(message='') {
      plan=null;
      preview.hidden=false;
      preview.disabled=quantityInput(input)===null || !current();
      apply.disabled=true;apply.hidden=true;
      status.textContent=message || (quantityInput(input)===null?'请输入 0 至 99999 的整数':'预览后才能确认。');
    }
    input.oninput=()=>reset();
    async function run(commit) {
      if (stockBusy() || !current()) return reset('库存来源已变化，请重新打开');
      const quantity=quantityInput(input), prior=plan;
      if (quantity===null || (commit && (!prior || prior.quantity!==quantity || !prior.changed_values))) return reset();
      quickBusy=true;input.disabled=preview.disabled=apply.disabled=true;paintQuick();
      try{
        const args={...ctx,quantity};
        const r=commit?await invoke('set_all_item_quantities',{...args,snapshot:prior.snapshot}):
          await invoke('preview_all_item_quantities',args);
        if (!stockCurrent(version,'quick',ctx)) return reset('库存来源已变化，请重新打开');
        if (!validWhole(r,ctx,quantity,commit?prior:null))
          throw new Error(r?.error || '全库统计与确认结果不一致，请刷新核对');
        if (commit) {
          panel.closest('.dialog-overlay')?.remove();
          toast('已处理全库物品 '+r.applied+' 项，变更 '+r.written+' 项，跳过 '+r.skipped+' 项');
        } else if (current() && quantity===quantityInput(input)) {
          plan=r;
          status.innerHTML='<b>共 '+r.total+' 项，将变更 '+r.changed_values+' 项</b>'+
            '<div class="detail-key"><span>从零补入 '+r.added+'</span><span>增加 '+r.increased+'</span><span>减少 '+r.decreased+'</span></div>'+
            '<div class="detail-key"><span>清零 '+r.cleared+'</span><span>未变 '+r.unchanged+'</span><span>保留 '+r.skipped+'</span></div>';
          preview.hidden=!!r.changed_values;
          apply.hidden=apply.disabled=!r.changed_values;
          apply.textContent=quantity===0?'确认清零 '+r.cleared+' 项':'确认将 '+r.changed_values+' 项设为 '+quantity;
        } else reset();
      } catch(e) {
        if(stockCurrent(version,'quick',ctx)) {
          const reason=String(e?.message||e);
          if(panel.isConnected)reset(reason);else toast(reason);
        }
      } finally {
        try {if(commit && stockCurrent(version,'quick',ctx)) await refreshStock();}
        finally {
          quickBusy=false;input.disabled=false;preview.disabled=!current() || quantityInput(input)===null;
          paintQuick();paintLists();
        }
      }
    }
    preview.onclick=()=>run(false);
    apply.onclick=()=>run(true);
    reset();
  }

  /* 常用物资页的全库数量入口。 */
  window.addEventListener('click', event => {
    const wholeInventory = event.target.closest('[data-v2="whole-inventory"]');
    if (!wholeInventory) return;
    if (!connection.connected || connection.read_only_build) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    wholeInventoryDialog();
  }, true);

  /* 地图编辑：写入开关、全图探索、按半径填充。 */
  let mapWriteEnabled = false, mapToggleBusy = false, mapBatchBusy = false;
  const mapPalette=window.CTWMapPalette({
    invoke,currentMapSession,sameWorld:sameObjectWorld,
    changed:()=>{if(mapActive()){paintMap();paintMapEdit();mapViewport.queue();}else if(state.page==='overview')paintOverviewWorld();},
    draw:()=>{
      if(mapActive()){mapPalette.swatches(document.querySelector('.map-workspace'));mapViewport.queue();}
      sceneGallery?.update();
      document.getElementById('structure-placer')?.dispatchEvent(new Event('map-textures'));
      document.getElementById('structure-gates')?.dispatchEvent(new Event('map-textures'));
    }
  });
  const sceneGallery=window.CTWSceneGallery?.(mapPalette);
  const mapViewport=window.CTWMapViewport({
    state,view:mapView,data:()=>resources.map.value,active:mapActive,blocks:mapPalette,
    readScenery:()=>invoke('map_scenery',{}),onSceneDraw:()=>mapItems.paint(),
    select:selectMapCells,sample:id=>{if(!areaEditor.sample(id))frontEditor.pick(id);},paintRoom:drawRoomLayers,pins:()=>pinGroup?.rows,
    edit:()=>mapWriteEnabled
  });
  window.drawMap=mapViewport.draw;
  const frontEditor=window.CTWMapFront({
    blocks:mapPalette,icon,favorites:()=>resources.mapFavorites.value?.ids||[],
    activate:()=>mapToolPane('tile'),
    read:()=>({data:resources.map.value,point:state.mapCell,area:mapView.area}),
    canEdit:()=>mapActive() && mapWriteEnabled && !mapBatchBusy && !mapToggleBusy &&
      objectWritable() && sameObjectWorld(resources.map.value,mapView) && !!currentMapSession(),
    names:mapNames.frontLabels,sample:id=>{updateMapQuery(id);paintMap();},currentMapSession,sameWorld:sameObjectWorld,invoke,
    reload:()=>load('map',true),toast,
    onBusy:()=>paintMapEdit(),
    showLayer:key=>{
      if(!mapActive())return;
      const next=key==='inner'?'w2':mapView.layer==='both'?'both':'front';
      if(next===mapView.layer)return;
      mapView.layer=next;
      paintMap();
      drawMap();
    }
  });

  const areaEditor=window.CTWMapArea({
    read:()=>({data:resources.map.value,area:mapView.area,pane:mapView.pane,drag:mapView.drag}),
    enabled:()=>mapWriteEnabled&&mapActive(),
    ready:()=>mapActive()&&mapWriteEnabled&&!mapToggleBusy&&!mapBatchBusy&&!frontEditor.busy()&&
      objectWritable()&&sameObjectWorld(resources.map.value,mapView)&&!!currentMapSession(),
    editor:frontEditor,blocks:mapPalette,icon,invoke,session:currentMapSession,sameWorld:sameObjectWorld,
    dialog,escape,toast,reload:()=>load('map',true),
    setBusy:busy=>{mapBatchBusy=busy;paintMapEdit();},
    after:plan=>{
      if(plan.front||plan.inner)mapView.layer=plan.front&&plan.inner?'both':plan.front?'front':'w2';
      else if(plan.water!=null)mapView.layer='water';
      else if(plan.explored!=null && mapView.layer==='water')mapView.layer='both';
      if(mapView.layer==='w2'||mapView.layer==='front')frontEditor.setLayer(mapView.layer==='w2'?'inner':'front');
    },
    redraw:()=>{if(mapActive()){paintMap();drawMap();}}
  });
  const mapItems=window.CTWMapItems({
    read:()=>({map:resources.map.value,area:mapView.area}),
    hits:a=>mapViewport.objectsIn(a,mapSelection),selection:mapSelection,
    active:()=>mapActive()&&currentObjectBuild()&&!!currentMapSession()&&sameObjectWorld(resources.map.value,mapView),
    current:()=>connection.connected&&resources.map.value?.pid===connection.pid&&
      (!connection.world_session||connection.world_session===mapView.world_session),
    sameWorld:sameObjectWorld,writeReady:()=>mapWriteEnabled&&objectWritable(),
    busy:()=>mapBatchBusy||mapToggleBusy||entityUI.pending||frontEditor.busy(),
    bind:value=>{mapBatchBusy=value;paintMapEdit();mapItems.paint()},
    scanRows:entitySnapshot,validSerial:objectSerial,invoke,dialog,escape,toast,
    refresh:async previous=>{
      if(!sameObjectWorld(mapView,previous))return;
      resources.entities.value=null;
      mapViewport.refreshObjects();
      const next=await load('map',true);
      if(!sameObjectWorld(next,previous))throw Error('本局发生变化');
      if(mapActive()){paintMap();drawMap();}
    }
  });
  window.addEventListener('click',event=>{
    if(!event.target.closest?.('[data-map-items]'))return;
    event.preventDefault();event.stopImmediatePropagation();
    mapItems.open();
  },true);

  function mapToolPane(tab) {
    if(tab!=='area')frontEditor.closePicker();
    if(!['tile','locate','area'].includes(tab)||!mapWriteEnabled)tab='locate';
    if(tab!=='tile'&&state.mapTool==='brush')state.mapTool='hand';
    mapView.pane=tab;
    const aside=document.querySelector('.map-inspector');
    if(!aside)return;
    for(const b of aside.querySelectorAll('[data-mw-tab]')){
      b.hidden=!mapWriteEnabled && b.dataset.mwTab!=='locate';
      b.setAttribute('aria-pressed',String(b.dataset.mwTab===tab));
    }
    for(const pane of aside.querySelectorAll('[data-mw-pane]')){
      pane.hidden=pane.dataset.mwPane!==tab;
    }
    if(tab==='tile')frontEditor.renderRows();
    if(tab==='area')areaEditor.paint();
  }
  window.addEventListener('click',event=>{
    const button=event.target.closest('[data-mw-tab]');
    if(!button||!mapActive())return;
    event.preventDefault();event.stopImmediatePropagation();
    const tab=button.dataset.mwTab;
    if(tab==='area')state.mapTool='select';
    else if(state.mapTool==='select'&&mapView.pane==='area')state.mapTool='hand';
    mapToolPane(tab);paintMap();
  },true);
  window.addEventListener('keydown',e=>{
    if(!mapActive())return;
    if(e.target.id==='map-resource-id'&&e.key==='Enter'){e.preventDefault();findMapResource();}
    if(e.key==='Escape'&&state.mapTool==='brush'){
      state.mapTool='hand';paintMap();
    }
  },true);
  function paintMapEdit(){
    if(!mapActive())return;
    const aside=document.querySelector('.map-inspector'),toggle=document.querySelector('[data-map-write-toggle]');
    if(!aside||!toggle)return;
    const pending=frontEditor.busy()||mapBatchBusy||mapToggleBusy;
    mapItems.paint();
    toggle.classList.toggle('on',mapWriteEnabled);
    toggle.setAttribute('aria-checked',String(mapWriteEnabled));
    toggle.disabled=!resources.map.value||!currentMapSession()||pending||!objectWritable();
    const brush=document.querySelector('[data-map-tool="brush"]');
    brush.hidden=!mapWriteEnabled;
    if(!mapWriteEnabled){
      if(state.mapTool==='brush')state.mapTool='hand';
      frontEditor.closePicker();
      aside.querySelector('[data-map-front]')?.remove();
      const area=aside.querySelector('.mw-area');
      if(area.childElementCount)area.replaceChildren();
      mapToolPane('locate');return;
    }
    frontEditor.paint();
    areaEditor.paint();
    for(const b of aside.querySelectorAll('[data-map-fill],[data-map-explore-all]'))b.disabled=pending;
    mapToolPane(mapView.pane||'tile');
  }

  window.addEventListener('click', async event => {
    const toggle = event.target.closest('[data-map-write-toggle]');
    if (!toggle) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    const fromEntities=!!toggle.closest('#entity-tools');
    const source=fromEntities?entitySession():resources.map.value;
    if (mapToggleBusy||toggle.disabled||!source||!objectWritable()||
        (fromEntities&&(!entityPage()||entityUI.pending)))return;
    const next=!(mapWriteEnabled&&sameObjectWorld(source,mapView)),version=epoch;
    const current=()=>version===epoch&&objectWritable()&&sameObjectWorld(source,mapView)&&
      (!fromEntities||sameObjectWorld(source,entitySession()));
    mapToggleBusy = true;
    paintMapEdit();paintSpecialEntities();
    try{
      if(fromEntities&&next){
        // Direct entry to the catalog does not require a full map until editing is requested.
        const map=await load('map',true);
        if(!entityPage()||!toggle.isConnected)return;
        if(!sameObjectWorld(source,map)||!current())throw Error('地图与实体目录不一致，请刷新后重新开启编辑');
      }
      const owner=currentMapSession(source);
      if(next&&!owner)throw Error('请先刷新当前地图');
      const result=await invoke('set_map_write_enabled',{enabled:next,...(next?owner:{})});
      if (!current()) {
        mapWriteEnabled=false;
        if (result?.write_enabled) await invoke('set_map_write_enabled', {enabled: false});
        return;
      }
      if (!result?.ok || result.write_enabled !== next || (next&&!sameObjectWorld(result,source))){
        if(next&&result?.write_enabled)await invoke('set_map_write_enabled',{enabled:false});
        throw new Error(result?.error || '地图身份已变化，请先刷新');
      }
      mapWriteEnabled = next;
      const box=mapView.area;
      mapView.pane=next?(box&&(box.left!==box.right||box.bottom!==box.top)?'area':'tile'):'locate';
      if(next&&mapActive()){
        const aside=document.querySelector('.map-inspector');
        if(aside)aside.scrollTop=0;
      }
      toast(next?'已开启地图编辑，单击选格':'地图编辑已关闭');
    }catch(error){reportIpc('set_map_write_enabled',error);}
    finally{
      mapToggleBusy = false;
      paintMapEdit();
      if(next&&mapWriteEnabled&&mapActive()&&frontEditor.choice()==null&&mapView.query!=='')frontEditor.choose(Number(mapView.query));
      paintMap();
      paintSpecialEntities();
    }
  }, true);

  // The range pane now owns full-map exploration, preview and undo.
  window.addEventListener('click', event => {
    if (!event.target.closest('[data-map-fill]')) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    const data = resources.map.value;
    const cell = state.mapCell;
    if (!data || !data.ok || !cell) {
      if (typeof toast === 'function') toast('先在地图上点一个格子');
      return;
    }
    const radius = document.getElementById('map-radius')?.valueAsNumber;
    if (!mapWriteEnabled || !Number.isInteger(radius) || radius < 1 || radius > 6)
      return toast('请开启编辑并填写 1 至 6 的整数半径');
    const blockId = data.front[cell.row * data.width + cell.col];
    if (blockId === 65535) return toast('当前格前景为空，请重新选择');
    const cells = [];
    for (let row = cell.row - radius; row <= cell.row + radius; row++) {
      for (let col = cell.col - radius; col <= cell.col + radius; col++) {
        if (!validCell(data,{row,col})) continue;
        const i = row * data.width + col;
        if (data.front[i] === blockId) continue;
        cells.push({row,col,front:blockId,expected_front:data.front[i],inner:data.w2[i],bg:data.bg[i],preserve_water:true});
      }
    }
    if (!cells.length) return toast('范围内的前景已相同');
    if (cells.length > 128) return toast('范围超过 128 格，请缩小半径');
    const version = epoch;
    dialog('确认前景填充', '<p>以 ' + cell.col + ', ' + cell.row + ' 为中心，半径 ' + radius +
      ' 格。将 ' + cells.length + ' 格的前景替换为 #' + blockId + '，保留内层、背景和水位。本局可逐格恢复。</p>'
      + btn('取消','close-dialog') + '<button class="btn primary" data-confirm-map-fill>确认填充</button>');
    document.querySelector('[data-confirm-map-fill]').onclick = async () => {
      document.getElementById('overlay-root').replaceChildren();
      if(frontEditor.busy()||mapBatchBusy||!currentMapSession(data))return;
      mapBatchBusy=true;paintMapEdit();
      try {
        const current = await load('map', true);
        if (version !== epoch || !mapActive() || !mapWriteEnabled || !sameObjectWorld(current,data)
            || state.mapCell !== cell || current.front[cell.row*data.width+cell.col] !== blockId
            || cells.some(({row,col}) => ['front','w2','bg'].some(k => {
              const index = row*data.width+col;
              return current[k][index] !== data[k][index];
            }))) return toast('地图或选区已发生变化，请重新确认');
        const result = await invoke('map_apply_cells',{cells,...currentMapSession(data)});
        if(version!==epoch)return;
        const updated=await load('map',true);
        if (!result?.ok || !result.verified || result.cells !== cells.length || !sameObjectWorld(result,data) ||
            !sameObjectWorld(updated,data) || cells.some(c=>updated.front[c.row*data.width+c.col]!==blockId))
          throw new Error(result?.error || '前景填充结果不符，请刷新核对');
        toast('已填充 ' + result.cells + ' 格前景');
      } catch (error) { if(version===epoch)reportIpc('map_apply_cells',error); }
      finally { mapBatchBusy=false;paintMapEdit(); }
    };
  }, true);

  /* 结构工具：先显示当前存档里真实生效的房间（UnderRoom 向量），
     再附上磁盘上的结构文件目录。两者是不同东西，必须分开标。 */
  window.addEventListener('click', event => {
    const btn = event.target.closest('[data-action="map-structures"]');
    if (!btn) return;
    event.preventDefault(); event.stopImmediatePropagation();
    navigate('map','structures');
  },true);

  function entitySnapshot(result, map, pid) {
    const rows=result?.entities;
    const worldSession=map?.world_session;
    const complete=result?.ok && result.state==='verified' && result.precise!==true &&
      result.pid===pid && result.signature===map?.signature && result.world_session===worldSession &&
      /^[a-f0-9]{64}$/.test(worldSession||'') && result.transient_failures===0 &&
      Array.isArray(rows) && result.count===rows.length && rows.length<=20000;
    if (!complete) throw new Error(result?.error || '对象列表不完整或地图已变化，请重新读取');
    const seen=new Set(),serials=new Set();
    for (const item of rows) {
      if (!validCell(map,item) || !item.id || typeof item.id!=='string' ||
          !/^0x[0-9a-f]+$/i.test(item.address) || seen.has(item.address.toLowerCase())||
          (objectSerial(item.serial)&&serials.has(item.serial)))
        throw new Error('对象重复或坐标无效，请重新读取');
      seen.add(item.address.toLowerCase());
      if(objectSerial(item.serial))serials.add(item.serial);
    }
    return rows;
  }

  async function showWorldObjects(type='',managed=false) {
    if(entityUI.pending)return;
    const modern=currentObjectBuild();
    let catalog=entityPage()?entitySession():null;
    const initialKind=catalog?.rows.find(row=>row.id===type);
    const title=managed?'特殊对象 · 复制与删除':type&&modern?
      escape(initialKind?.name||type)+' · 定位与管理':type?'地图对象位置':'选区实体管理';
    dialog(title,`<section class="world-objects">
      <div class="row-between"><span class="help" data-object-status>正在读取地图…</span><button class="btn small soft" data-object-refresh>刷新</button></div>
      <div class="object-tools"><input type="search" data-object-search aria-label="查找独立对象" placeholder="名称、ID 或 #编号">
        ${modern?'<select data-object-kind aria-label="按对象类型筛选"><option value="">全部类型</option></select>':''}
        <select data-object-scope aria-label="对象范围"><option value="area">当前选区</option><option value="all">全图锚点</option></select></div>
      <div class="object-groups"></div>
      <div class="object-plan" hidden>
        <div class="row-between"><b data-object-selected>已选 0 项</b><button class="textbtn" data-object-clear>清除选择</button></div>
        <div class="object-options"><select data-object-action aria-label="预览类型"><option value="remove">移除预览</option><option value="copy">复制预览</option></select>
          <div data-object-destination hidden><input type="number" data-object-left min="0" step="1" placeholder="起点 X" aria-label="复制起点 X">
          <input type="number" data-object-top min="0" step="1" placeholder="起点 Y" aria-label="复制起点 Y"></div>
          <button class="btn soft" data-object-preview>核对所选</button></div>
        <div data-object-pick-map hidden></div>
        ${modern?'<div class="object-risk" data-object-warning role="status" hidden></div>':''}
        <div data-object-result role="status" hidden></div>
        <div class="object-options"><button class="btn" data-object-check hidden>重新比对</button>
          <button class="btn" data-object-export hidden>导出对照表</button>
          <button class="btn soft" data-object-apply hidden>应用到本局…</button>
          <button class="btn" data-object-cancel hidden>取消</button>
          <button class="btn primary" data-object-confirm hidden></button></div>
      </div><p class="help">只核对锚点和勾选项。预览不改变本局，不判断物体全部占位。点击坐标定位一格。</p></section>`);
    const host=document.querySelector('.world-objects');
    const status=host.querySelector('[data-object-status]'),list=host.querySelector('.object-groups');
    const scope=host.querySelector('[data-object-scope]'),input=host.querySelector('[data-object-search]');
    const refresh=host.querySelector('[data-object-refresh]');
    const version=epoch, pid=connection.pid;
    const saved=mapView.area?{...mapView.area}:null, signature=mapView.signature,savedWorld=mapView.world_session;
    const kinds=new Map();
    const kindFilter=host.querySelector('[data-object-kind]');
    let exactType=modern?type:'';
    let worldSession=catalog?.world_session||savedWorld||'';
    let rows=[],loaded=false,serial=0,signatureAtRead='',area=null,waiting=false;
    scope.value=type||managed?'all':'area';
    input.value=modern?'':type;
    const active=t=>version===epoch&&pid===connection.pid&&t===serial&&host.isConnected&&modern===currentObjectBuild();
    const inScope=o=>scope.value==='all'||mapSelection.contains(area,o);
    const checked=new Set();
    let snapshot=null,review=null,confirming=null,copyMap=null;
    const groupName=id=>modern?kinds.get(id)?.name||id:oldObjectNames.get(id);
    const recognized=id=>liveObjectType(kinds.get(id));
    const singleOnly=o=>singleObject(kinds.get(o.id));
    const compatible=indices=>!modern||indices.size<2||![...indices].some(i=>singleOnly(rows[i]));
    const controls=host.querySelector('.object-plan'),message=host.querySelector('[data-object-result]');
    const find=k=>host.querySelector('[data-object-'+k+']');
    const destination=()=>find('action').value==='copy';
    const scopeArea=()=>scope.value==='area'?mapSelection.box(area):{left:0,top:0,right:snapshot.width-1,bottom:snapshot.height-1};
    const position=o=>`${o.col}, ${o.row}`;
    const label=o=>position(o)+(objectSerial(o.serial)?' · #'+o.serial:'');
    const sameInstance=(a,b)=>a.address.toLowerCase()===b.address.toLowerCase()&&a.id===b.id&&
      a.col===b.col&&a.row===b.row&&(a.serial??null)===(b.serial??null);
    const canUse=(o,copy,total=1)=>{
      if(!modern)return oldObjectNames.has(o.id);
      const data=entitySession();
      if(!sameObjectWorld(snapshot,data)||!objectSerial(o.serial)||o.registered!==true||o.item_id!==o.id||
         /^0x0+$/i.test(o.address))return false;
      const kind=data===catalog?kinds.get(o.id):data.rows.find(row=>row.id===o.id);
      return liveObjectType(kind)&&(total===1||!singleObject(kind))&&
        (copy?entityCanCopy(data,kind):kind.live_remove===true&&o.removable===true&&
          kind.available===true&&kind.supported!==false);
    };
    const selectedKinds=()=>new Set([...checked].map(i=>rows[i].id));
    function selectionWarning(){
      const notes=new Map();
      for(const id of selectedKinds()){
        const risk=objectWarning(kinds.get(id));
        if(!risk)continue;
        if(!notes.has(risk))notes.set(risk,[]);
        notes.get(risk).push(groupName(id));
      }
      return [...notes].map(([note,names])=>names.join('、')+' · '+note).join('\n');
    }
    function selectionProblem(){
      if(!modern||!checked.size)return '';
      if(!compatible(checked))return '包含仅限单个操作的对象，请单独选择。';
      if(destination()&&[...checked].some(i=>!canUse(rows[i],true,checked.size)&&!legacyObjectRow(kinds.get(rows[i].id))))
        return '所选对象中有不可复制的实例。请取消勾选，或点击“全选可复制”重新选择。';
      return '';
    }
    const manager=modern?window.CTWObjectManager.mount({
      host,managed,canUse,checked,valid:validCell,cell:directorCell,find,copy:destination,
      groupName,singleOnly,compatible,onChange:()=>updatePlan(true),filter:()=>paintObjects(),
      overview:map=>{mapPalette.update(map);return mapViewport.overview(map,'both',false);}
    }):null;
    const sourceOrder=(v,targets)=>!modern||(
      (v.source_serials==null?!v.custom_copy:Array.isArray(v.source_serials)&&
        v.source_serials.length===targets.length&&v.source_serials.every((id,i)=>(id??null)===(targets[i].serial??null)))&&
      v.source.every((o,i)=>o.id===targets[i].id&&o.col===targets[i].col&&o.row===targets[i].row));
    const applicable=v=>v?.can_apply===true&&mapWriteEnabled&&!mapToggleBusy&&objectWritable()&&
      pid===connection.pid&&sameObjectWorld(snapshot,mapView)&&checked.size===v.source.length&&
      (v.action.kind==='copy')===destination()&&checked.size<=32&&sourceOrder(v,selectedNow())&&
      [...checked].every(i=>canUse(rows[i],v.action.kind==='copy',checked.size))&&
      (!modern||[...selectedKinds()].every(id=>sameObjectRules(kinds.get(id),
        entitySession()?.rows.find(row=>row.id===id))));
    function visible(o) {
      const q=input.value.trim().toLowerCase();
      if(!inScope(o)||manager?.onlyLive()&&!recognized(o.id)||exactType&&o.id!==exactType)return false;
      if(modern&&/^\d+\s*[,，]\s*\d+$/.test(q))return q.split(/[,，]/).map(Number).join(',')===o.col+','+o.row;
      if(modern&&/^#?\d+$/.test(q))return objectSerial(o.serial)&&Number(q.replace('#',''))===o.serial;
      return !modern&&type&&(q===type.toLowerCase()||q===groupName(type))?o.id.toLowerCase()===type.toLowerCase():
        (q.startsWith('#')?objectSerial(o.serial)&&q==='#'+o.serial:
          [o.name,o.id,groupName(o.id),kinds.get(o.id)?.group,kinds.get(o.id)?.category]
            .some(k=>String(k||'').toLowerCase().includes(q)));
    }
    function updatePlan(reset=false){
      if (reset) {review=confirming=null; message.replaceChildren();message.hidden=true;}
      controls.hidden=!loaded || !snapshot || (scope.value==='area' && !area);
      const count=checked.size;
      find('selected').textContent='已选 '+count+' 项';
      find('destination').hidden=!destination();
      for (const k of ['left','top','action']) find(k).disabled=waiting;
      find('clear').disabled=waiting || !count;
      find('check').disabled=find('export').disabled=waiting || !loaded || !review;
      const editable=applicable(review);
      if(!editable||confirming!==review)confirming=null;
      find('check').hidden=find('export').hidden=!review||!!confirming;
      find('apply').hidden=!editable||!!confirming;
      find('apply').disabled=waiting||!editable;
      find('cancel').hidden=find('confirm').hidden=!confirming;
      find('cancel').disabled=find('confirm').disabled=waiting||!confirming;
      const restriction=selectionProblem();
      if(modern){
        const warning=find('warning'),note=selectionWarning();
        warning.hidden=!note;
        warning.textContent=note?'操作前请注意\n'+note:'';
        kindFilter.disabled=waiting||!loaded;
      }
      manager?.update(snapshot,rows,waiting,review,confirming,restriction);
      if(review?.custom_copy===true&&review.exportable===true)find('export').hidden=find('check').hidden;
      const picker=find('pick-map');
      const on=modern&&destination()&&loaded&&!!snapshot&&count>0&&count<=32&&
        [...checked].every(i=>canUse(rows[i],true,count));
      picker.hidden=!on;
      if(on&&copyMap?.map!==snapshot){
        picker.innerHTML=placementTools();
        copyMap={map:snapshot,button:find('preview'),copy:selectedNow,manager,kinds,invalidate:()=>updatePlan(true),
          source:{pid,signature:snapshot.signature,world_session:worldSession,
            occupied_cells:rows.map(o=>[o.col,o.row])}};
        placementPreview(copyMap,snapshot);
      }
      const blocked=on&&(!copyMap.checkCells||copyMap.checkCells());
      find('preview').disabled=waiting||!count||count>(modern?32:512)||!loaded||!!confirming||!!blocked||!!restriction;
      for(const b of list.querySelectorAll('[data-object-one]'))b.disabled=waiting;
      const order=new Map([...checked].map((i,n)=>[i,n+1]));
      for (const b of list.querySelectorAll('[data-object-pick]')){
        const i=Number(b.dataset.objectPick);
        b.disabled=waiting;
        b.checked=checked.has(i);
        if(modern)b.nextElementSibling.textContent=order.get(i)||'';
      }
    }
    function selectedNow(){
      return [...checked].map(i=>{
        const {id,address,col,row,serial}=rows[i];
        return {id,address,col,row,...(objectSerial(serial)?{serial}:{})};
      });
    }
    function showPlan(v,extra=''){
      const shared=v.shared.length?' · 同格保留 '+v.shared.length+' 项':'';
      const summary=`仅预览 · ${v.action.kind==='copy'?'复制':'移除'} ${v.source.length} 项 · 全图 ${v.before} → ${v.after} · 区内未选 ${v.inside} · 区外 ${v.outside}${shared}`;
      const targets=selectedNow();
      const line=(o,i)=>`<div>${modern?(i+1)+' · ':''}${escape(groupName(o.id)||o.id)}　(${label(targets[i])})${v.copies.length?' → ('+position(v.copies[i])+')':''}</div>`;
      if(!extra&&modern&&!applicable(v))extra=!mapWriteEnabled?'请先开启地图编辑，再重新核对。':
        v.action.kind==='copy'?(placementProblem(resources.entities.value)||'请核对可生成的物品类型和原对象编号。'):
          '仅可删除本局登记、编号已确认且允许单独移除的对象。受保护的实例将保留。';
      message.innerHTML=`<strong>${escape(summary)}</strong><div class="object-plan-items">${v.source.map(line).join('')}</div>`+
        (extra?`<span>${escape(extra)}</span>`:'');
      message.hidden=false;
    }
    async function runPlan(mode){
      if (!loaded || waiting || !checked.size || !snapshot || selectionProblem() || (mode!=='preview' && !review)) return;
      const ticket=++serial;
      busy(true);
      const copy=destination(),targets=selectedNow(),bounds=scopeArea(),explicit=manager?.explicit();
      const operation=copy?{kind:'copy',left:explicit?.[0]?.col??find('left').valueAsNumber,
        top:explicit?.[0]?.row??find('top').valueAsNumber}:{kind:'remove'};
      const current=()=>active(ticket)&&sameObjectWorld(snapshot,mapView);
      try{
        if (!current()) throw Error('地图已变化，请刷新对象列表');
        if(targets.some(t=>!inScope(t)))throw Error('选中对象超出当前范围，请重新选择。');
        if(explicit&&explicit.length!==targets.length)throw Error('请为每个复制对象选择有效落点');
        if (copy && !validCell(snapshot,{col:operation.left,row:operation.top})) throw Error('请输入有效的复制起点坐标');
        const r=mode==='preview'?await invoke('preview_object_selection',
          {pid,signature:snapshot.signature,world_session:snapshot.world_session,area:bounds,
            selected:targets,action:operation,...(explicit?{copy_points:explicit}:{})}):
          await invoke('recheck_object_selection',{key:review.key,export:mode==='export'});
        if (!active(ticket)) return;
        if (!r?.ok) throw Error(r?.error||'对象核对失败');
        const x0=Math.min(...targets.map(o=>o.col)),y0=Math.min(...targets.map(o=>o.row));
        const occupied=new Set(rows.map(position));
        const validCopy=(o,i)=>{
          const expected=explicit?explicit[i]:{col:operation.left+targets[i].col-x0,row:operation.top+targets[i].row-y0};
          if(!validCell(snapshot,o)||o.id!==targets[i].id||o.col!==expected.col||
             o.row!==expected.row||occupied.has(position(o)))return false;
          occupied.add(position(o));return true;
        };
        if (!current() || !r.read_only || r.executed!==false || r.pid!==pid ||
            r.signature!==snapshot.signature || r.world_session!==worldSession ||
            typeof r.key!=='string' || !r.key || (mode!=='preview'&& r.key!==review.key) ||
            !Object.keys(bounds).every(k=>bounds[k]===r.area?.[k]) ||
            !Object.keys(operation).every(k=>r.action?.[k]===operation[k]) ||
            !Array.isArray(r.source) || !Array.isArray(r.shared) || !Array.isArray(r.copies) ||
            r.source.length!==targets.length || r.copies.length!==(copy?targets.length:0) ||
            (r.custom_copy===true)!==!!explicit||!sourceOrder(r,targets)||
            (explicit&&JSON.stringify(explicit)!==JSON.stringify(manager.explicit()))||
            r.source.some((o,i)=>o.id!==targets[i].id || o.col!==targets[i].col || o.row!==targets[i].row||
              (o.serial!=null&&o.serial!==targets[i].serial)) ||
            !r.copies.every(validCopy) || r.before!==rows.length ||
            ![r.before,r.after,r.inside,r.outside].every(n=>Number.isInteger(n)&&n>=0) ||
            r.before!==r.inside+r.outside+targets.length || r.after!==r.before+(copy?1:-1)*targets.length)
          throw Error('预览与所选对象不一致，请刷新');
        review=r;
        let extra='';
        if(mode!=='preview'){
          if (!r.actual || !Array.isArray(r.actual.missing) || !Array.isArray(r.actual.unexpected) || !Array.isArray(r.replaced))
            throw Error('对象复核明细不完整');
          if (r.same_instances!==true) {
            extra=`相对预览前，减少 ${r.actual.missing.length} 项，新增 ${r.actual.unexpected.length} 项，同格实例变化 ${r.replaced.length} 项。请刷新后重新选择。`;
            review=null;
          } else if (mode==='export'){
            if (typeof r.path!=='string'||!r.path.endsWith('.json')) throw Error('未取得导出路径');
            extra='对照表已导出至 '+r.path+(modern?'。离线只核对类别、坐标和数量，不能确认同一实例。':'');
          } else extra='重新读取后，清单和对象实例均未变化。';
        }
        showPlan(r,extra);
      }catch(e) {
        if (!active(ticket)) return;
        review=null;
        message.textContent=String(e?.message||e);message.hidden=false;
      }finally { if (active(ticket)) busy(false); }
    }
    find('clear').onclick=()=>{checked.clear();updatePlan(true);};
    function chooseDestination(){
      if(!modern&&destination()&&snapshot&&validCell(snapshot,state.mapCell)&&!find('left').value&&!find('top').value){
        find('left').value=state.mapCell.col;find('top').value=state.mapCell.row;
      }
      updatePlan(true);
    }
    find('action').onchange=chooseDestination;
    find('left').oninput=find('top').oninput=()=>manager?manager.manual():updatePlan(true);
    find('preview').onclick=()=>runPlan('preview');
    find('check').onclick=()=>runPlan('check');
    find('export').onclick=()=>runPlan('export');
    find('apply').onclick=()=>{
      if(waiting||!review||find('apply').hidden||!active(serial))return;
      if(!applicable(review))return updatePlan(true);
      confirming=review;
      const copy=review.action.kind==='copy';
      find('confirm').textContent='确认'+(copy?'复制':modern?'删除':'移除')+' '+review.source.length+' 项';
      showPlan(review,copy?(modern?'原件保留。副本由游戏重新初始化，不继承原件的进度或内容。':'原件保留。孵化进度和宝箱内容由游戏重新初始化。'):
        '只删除清单中的对象，保留同格其余对象和方块。此操作无法撤销。');
      updatePlan();
    };
    find('cancel').onclick=()=>{if(confirming&&!waiting){confirming=null;showPlan(review);updatePlan();}};
    find('confirm').onclick=async event=>{
      if(event.detail>1||waiting||!active(serial)||!confirming||confirming!==review)return;
      if(!applicable(review))return updatePlan(true);
      const prior=review, count=prior.source.length,ticket=++serial;
      confirming=review=null;
      busy(true);
      message.textContent='正在复核本局对象和保留项…';
      let result='未能确认执行结果，请刷新检查。',partial=null;
      if(modern){entityUI.pending=true;if(entityPage())paintSpecialEntities();}
      try{
        if(modern){
          const latest=await load('entities',true);
          if(!active(ticket))return;
          if(!latest||!applicable(prior)){
            const reason=prior.action.kind==='copy'&&placementProblem(latest);
            throw Error((reason||'本局、对象编号或可用状态已变化')+'，未提交');
          }
          const scan=await invoke('scan_map_world_objects',{precise:false});
          if(!active(ticket))return;
          const now=new Map(entitySnapshot(scan,snapshot,pid).map(o=>[o.address.toLowerCase(),o]));
          if(!applicable(prior)||[...checked].some(i=>{
            const before=rows[i],after=now.get(before.address.toLowerCase());
            return !after||!sameInstance(before,after)||!canUse(after,prior.action.kind==='copy',count);
          }))throw Error('本局、对象编号或可用状态已变化，未提交');
        }
        const r=await invoke('apply_object_selection',{key:prior.key,action:prior.action,count});
        if(!active(ticket))return;
        const copy=prior.action.kind==='copy',targets=selectedNow();
        const bound=sameObjectWorld(snapshot,mapView)&&(!modern||sameObjectWorld(snapshot,entitySession()))&&
          r?.key===prior.key&&r.pid===pid&&r.signature===prior.signature&&
          r.world_session===worldSession&&r.requested===count&&
          Number.isInteger(r.verified)&&Number.isInteger(r.attempted)&&
          r.verified>=0&&r.attempted>=r.verified&&r.attempted<=count&&
          Object.keys(prior.action).every(k=>r.action?.[k]===prior.action[k]);
        if(!bound){
          if(!r?.ok&&r?.error&&!r.verified&&!r?.objects?.length)throw Error(r.error);
          throw Error('回读与确认的对象批次不符');
        }
        let detail='';
        if(modern){
          const seen=new Set(),landed=new Set(),occupied=new Set(rows.map(o=>o.row*snapshot.width+o.col));
          const old=new Set(rows.map(o=>o.serial).filter(objectSerial));
          if(!Array.isArray(r.objects)||r.objects.length!==r.verified||!r.objects.every((o,i)=>{
            const from=targets[i],to=copy?prior.copies[i]:from;
            if(!objectSerial(o?.serial)||seen.has(o.serial)||o.id!==to.id||o.col!==to.col||!validCell(snapshot,o))return false;
            seen.add(o.serial);
            if(!copy)return o.serial===from.serial&&o.row===to.row;
            const cell=o.row*snapshot.width+o.col;
            if(landed.has(cell)||occupied.has(cell))return false;
            landed.add(cell);
            return !old.has(o.serial)&&o.source_serial===from.serial&&
              (o.row===to.row||o.row===objectLanding(snapshot,to,occupied,kinds.get(from.id)));
          }))throw Error('回读的对象编号或落点不匹配');
          const first=r.objects[0];
          if(first)detail=r.verified===1?' · #'+first.serial+' ('+position(first)+')':
            ' · '+r.objects.slice(0,4).map(o=>'#'+o.serial).join('、')+(r.verified>4?' 等':'');
        }
        if(r.ok!==true){
          if(modern&&r.verified>0&&r.verified<count)partial=r.objects;
          throw Error('已回读 '+r.verified+' / '+count+' 项。'+(r.error||'本局操作未确认'));
        }
        if(r.verified!==count||r.attempted!==count||r.error)throw Error('回读与确认的对象批次不符');
        result='已'+(copy?'复制':'移除')+'并逐项回读 '+count+' 项，未选对象不变'+detail;
        if(currentObjectBuild()){
          entityUI.receipt={pid,signature:snapshot.signature,world_session:worldSession,text:result};
          checked.clear();loaded=false;busy(false);
          find('action').value='remove';
          await read();
          if(host.isConnected&&epoch===version){
            status.textContent=result+(loaded?'':' · '+status.textContent);
            if(loaded)manager.receipt(r.objects,copy,targets);
          }
          return;
        }
      }catch(e){result=String(e?.message||e).replace(/[。；]+$/,'')+'。请刷新核对后再操作。';}
      finally{
        if(modern){entityUI.pending=false;if(entityPage())paintSpecialEntities();}
      }
      if(!active(ticket))return;
      checked.clear();list.replaceChildren();loaded=false;snapshot=null;rows=[];
      busy(false);status.textContent=result;
      if(partial)manager.interrupted(partial,prior.action.kind==='copy');
      if(resources.map)resources.map.value=null;
      entityUI.receipt=null;
      if(entityPage())load('entities',true);
    };
    list.onchange=e=>{
      const b=e.target.closest('[data-object-pick]');
      if (!b || waiting || !loaded) return;
      const index=Number(b.dataset.objectPick);
      if (!rows[index] || !visible(rows[index])) return;
      if (b.checked&&modern&&checked.size>=32){
        b.checked=false;status.textContent='一次最多操作 32 项，请取消部分选择再勾选。';return;
      }
      if(b.checked&&!compatible(new Set([...checked,index]))){
        b.checked=false;status.textContent='包含仅限单个操作的对象，请先清空选择再单独勾选。';return;
      }
      if (b.checked) checked.add(index);else checked.delete(index);
      updatePlan(true);
    };
    function rowActions(index){
      const o=rows[index];
      if(!modern)return '';
      // These objects have a dedicated confirmation on the canvas, even
      // when they have no entry in the bulk placement/copy catalog.
      if(o.map_single===true&&o.map_removable===true)
        return '<span class="om-protected">点坐标后在地图上单独核对</span>';
      if(!mapWriteEnabled||!recognized(o.id))return '';
      const reason=!objectSerial(o.serial)||o.registered!==true||o.item_id!==o.id?'登记未确认':
        o.removable!==true?'删除受保护':!canUse(o,false)?'未开放删除':'';
      const button=(kind,name)=>'<button type="button" class="textbtn" data-object-one="'+index+'" data-object-'+kind+'-one '+(waiting?'disabled':'')+'>'+name+'</button>';
      return (canUse(o,true)?button('copy','复制'):'')+(canUse(o,false)?button('remove','删除'):
        '<span class="om-protected">'+reason+'</span>');
    }
    function paintObjects() {
      if (!loaded) return;
      if(kindFilter){
        const counts=new Map();
        for(const o of rows)if(inScope(o)&&(!manager.onlyLive()||recognized(o.id)))
          counts.set(o.id,(counts.get(o.id)||0)+1);
        if(exactType&&!counts.has(exactType))counts.set(exactType,0);
        kindFilter.replaceChildren(new Option('全部类型',''),...Array.from(counts,([id,n])=>{
          const option=new Option(groupName(id)+' · '+n,id);
          option.title=id;
          return option;
        }));
        kindFilter.value=exactType;
      }
      for (const i of checked) if (!rows[i] || !visible(rows[i])) checked.delete(i);
      const groups=new Map();
      let n=0;
      for (const [i,o] of rows.entries()) {
        if (!visible(o)) continue;
        if (!groups.has(o.id)) groups.set(o.id,[]);
        groups.get(o.id).push(i);n++;
      }
      manager?.show(Array.from(groups.values()).flat());
      updatePlan(true);
      const selected=scope.value==='area';
      const bounds=selected&&area?.runs?'多选 · '+mapSelection.size(area)+' 格':
        selected && area ? (area.right-area.left+1)+' × '+(area.bottom-area.top+1)+' 格' : selected?'未选择范围':'全图';
      status.textContent=bounds+' · '+groups.size+' 类 · '+n+' 个锚点'+
        (modern&&snapshot&&!catalog?' · 目录未确认，仅可定位和核对，请刷新':'');
      if (selected && !area) {
        status.textContent='未选择范围';
        list.innerHTML='<div class="empty-state">请回到地图框选范围，或切换到全图锚点。</div><button class="btn soft" data-object-map>返回地图框选</button>';
        return;
      }
      const display=o=>(modern&&kinds.get(o.id)?.name)||o.name||groupName(o.id)||o.id;
      list.innerHTML=Array.from(groups,([id,indices])=>`<details><summary>${escape(display(rows[indices[0]]))}
        <span class="help">${escape(id)}</span><b>× ${indices.length}</b></summary><div class="object-coordinates"></div></details>`).join('') ||
        '<div class="empty-state">范围内没有符合条件的对象锚点</div>';
      const members=Array.from(groups.values());
      list.querySelectorAll('details').forEach((d,i)=>{
        d.ontoggle=()=>{
          const panel=d.querySelector('.object-coordinates');
          if (d.open && !panel.childElementCount) panel.innerHTML=members[i].map(index=>
            `<span class="object-pair"><input type="checkbox" data-object-pick="${index}" ${checked.has(index)?'checked':''} ${waiting?'disabled':''}
            aria-label="选择 ${escape(display(rows[index]))} ${label(rows[index])}">
            ${modern?'<span class="om-pin" aria-hidden="true">'+(checked.has(index)?[...checked].indexOf(index)+1:'')+'</span>':''}<button class="chip" data-object-focus="${index}" title="在大地图定位">${label(rows[index])}</button>${rowActions(index)}</span>`).join('');
        };
        if(modern&&(groups.size===1||(manager.onlyLive()&&n<=512)||
          members[i].some(index=>checked.has(index))))d.open=true;
      });
    }
    const busy=value=>{
      refresh.disabled=input.disabled=scope.disabled=waiting=value;
      for (const b of list.querySelectorAll('[data-object-focus]')) b.disabled=value;
      updatePlan();
    };
    async function read(focus) {
      if (waiting) return;
      const ticket=++serial;
      busy(true);loaded=false;
      status.textContent=focus?'正在复核对象位置…':'正在读取地图和对象…';
      if (!focus) {list.replaceChildren();rows=[];checked.clear();snapshot=null;copyMap=null;manager?.reset();updatePlan(true);}
      try {
        if (!connection.connected) throw new Error('请连接游戏并进入地图');
        const map=await load('map',true);
        if (!active(ticket)) return;
        if (!map?.signature || map.pid!==pid) throw new Error('地图信息不可用，请刷新');
        if(!map.world_session||(worldSession&&worldSession!==map.world_session)||
           (catalog&&!sameObjectWorld(catalog,map)))throw Error('本局已变化，请关闭并重新选择对象');
        worldSession=map.world_session;
        if (focus && signatureAtRead!==map.signature) throw new Error('地图已变化，已放弃定位');
        area=saved && savedWorld===worldSession && signature===map.signature && validCell(map,{col:saved.left,row:saved.top}) &&
          validCell(map,{col:saved.right,row:saved.bottom}) ? saved : null;
        if (!focus && !type && scope.value==='area' && !area) {
          loaded=true;paintObjects();return;
        }
        const result=await invoke('scan_map_world_objects',{precise:false});
        if (!active(ticket)) return;
        if (!sameObjectWorld(map,mapView)) throw new Error('地图已变化，已放弃本次读取');
        rows=entitySnapshot(result,map,pid);
        signatureAtRead=map.signature;snapshot=map;
        if(!focus&&modern){
          // The map selection can open before the catalog page has ever been visited.
          if(!sameObjectWorld(entitySession(),map)||!catalog||ticket>1)await load('entities',true);
          if(!active(ticket))return;
          if(!sameObjectWorld(map,mapView))throw Error('地图已变化，请重新选择');
          const current=entitySession();
          catalog=sameObjectWorld(current,map)?current:null;
          kinds.clear();
          for(const row of catalog?.rows||[])kinds.set(row.id,row);
        }
        if (focus) {
          const now=rows.find(o=>sameInstance(o,focus));
          if (!now || !inScope(now)) throw new Error('对象已变化或离开选区，请重新读取');
          host.closest('.dialog-overlay').remove();
          navigate('map');
          if(now.map_single===true)mapToolPane('tile');
          state.mapZoom=200;selectMapCells(now,now,true);return;
        }
        loaded=true;paintObjects();
      } catch(error) {
        if (!active(ticket)) return;
        status.textContent=String(error.message||error);list.replaceChildren();rows=[];checked.clear();snapshot=null;updatePlan(true);
      } finally { if (active(ticket)) busy(false); }
    }
    refresh.onclick=()=>read();
    input.oninput=paintObjects;
    if(kindFilter)kindFilter.onchange=()=>{if(!waiting){exactType=kindFilter.value;paintObjects();}};
    scope.onchange=()=>read();
    list.onclick=e=>{
      if (e.target.closest('[data-object-map]')){
        host.closest('.dialog-overlay').remove();navigate('map');return;
      }
      const quick=e.target.closest('[data-object-one]');
      if(quick&&!waiting&&loaded&&!quick.disabled){
        const idx=Number(quick.dataset.objectOne),copy=quick.hasAttribute('data-object-copy-one');
        if(!rows[idx]||!visible(rows[idx])||!canUse(rows[idx],copy))return;
        checked.clear();checked.add(idx);
        find('action').value=copy?'copy':'remove';
        chooseDestination();
        if(!copy)runPlan('preview');
        else find('left').focus({preventScroll:true});
        return;
      }
      const b=e.target.closest('[data-object-focus]');
      if (b && loaded && !waiting && rows[b.dataset.objectFocus]) return read(rows[b.dataset.objectFocus]);
      if(modern&&!waiting&&loaded&&!e.target.closest('input,button')){
        const choice=e.target.closest('.object-pair')?.querySelector('[data-object-pick]');
        if(choice&&!choice.disabled)choice.click();
      }
    };
    await read();
  }

  window.addEventListener('click',event=>{
    if(event.target.closest('[data-object-archive]')){
      event.preventDefault();event.stopImmediatePropagation();
      window.CTWObjectArchive({dialog,invoke,escape,objectLabel:portalMarkerName});
      return;
    }
    const button=event.target.closest('[data-v2="selected-entities"],[data-object-manage],[data-object-type],[data-action="map-entities"]');
    if (!button) return;
    event.preventDefault();event.stopImmediatePropagation();
    if (button.dataset.action==='map-entities') return navigate('map','entities');
    showWorldObjects(button.dataset.objectType||'',button.hasAttribute('data-object-manage'));
  },true);

  /* 矮人装备：8 个槽的真实下拉。设计稿的槽位是只读展示，这里做成可编辑。 */
  const EQUIP_SLOTS = [
    ['item_1', '饰品 1', 'item'],
    ['helmet', '头盔', 'helmet'],
    ['pick', '镐', 'pick'],
    ['armor', '盔甲', 'armor'],
    ['weapon', '武器', 'weapon'],
    ['boots', '鞋子', 'boots'],
    ['item_2', '饰品 2', 'item'],
    ['axe', '斧', 'axe']
  ];

  // Editing a local label is independent from the in-game attributes form.
  const aliasOf=d=>d.name===d.native_name?'':(d.name||'');
  window.addEventListener('click',event=>{
    const button=event.target.closest('[data-resident-plan]');
    if(!button || button.disabled || !window.CTWResidentPlan)return;
    event.preventDefault();event.stopImmediatePropagation();
    const current=()=>selected(selectedDwarf,dwarves(),dwarfKey);
    const row=current(),pid=connection.pid,version=epoch;
    if(!canName(row))return toast('请先刷新居民名单');
    window.CTWResidentPlan({name_key:row.name_key,pid,name:row.name,invoke,escape,dialog,slotLabel,
      editable:()=>version===epoch && connection.connected && connection.pid===pid && !connection.read_only_build,
      onApplied:()=>{
        if(version!==epoch||connection.pid!==pid)return;
        const key=dwarfKey(row);
        skillData.delete(key);skillAttempt.delete(key);
        equipData.delete(key);equipAttempt.delete(key);
        clearWorkerCatalog();
        training.preview=null;training.version++;
        load('items',true);load('dwarves',true);
      },
      isCurrent:()=>version===epoch && connection.connected && connection.pid===pid &&
        isCreaturePage() && state.creatureTab==='矮人' && current()?.name_key===row.name_key});
  },true);

  function arrivalPlan(catalog,prior=null){
    const pid=connection.pid,version=epoch,online=connection.connected;
    dialog('新增居民 · 方案与观察',`<section id="arrival-plan">
      <div class="sb-row"><select id="ar-gender" aria-label="性别"><option value="male">男</option><option value="female">女</option></select>
      <select id="ar-name" aria-label="内置姓名"></select><button class="btn" id="ar-back">返回目录</button></div>
      <p class="help">最多 3 项个人技能。内置目录仅供规划，实际可用性由游戏决定。</p>
      ${[0,1,2].map(i=>`<div class="sb-row"><select id="ar-key${i}" aria-label="技能 ${i+1}"><option value="">不指定技能</option>
        ${catalog.skills.map(s=>`<option value="${escape(s.id)}">${escape(s.name)}</option>`).join('')}</select>
        <input type="number" min="0" max="100000" step="any" aria-label="技能 ${i+1} 目标" id="ar-value${i}" value="10" disabled></div>`).join('')}
      <div class="sb-row"><button class="btn primary" id="ar-plan" ${online?'':'hidden'}>核对新增方案</button><button class="btn" id="ar-apply" disabled ${online?'':'hidden'}>执行新增 1 人</button><button class="btn" id="ar-compare" disabled ${online?'':'hidden'}>对照当前名单</button>
        <button class="btn soft" id="ar-files">对照存档…</button></div>
      <p class="help" id="ar-note" role="status">核对姓名和技能后确认新增。提交后会自动核对名单、姓名、性别和技能。</p>
      <div id="ar-review"></div></section>`);
    const host=document.getElementById('arrival-plan'),el=id=>host.querySelector('#ar-'+id);
    const current=()=>version===epoch&&isCreaturePage();
    const same=()=>current()&&pid===connection.pid&&connection.connected&&host.isConnected;
    let ticket=null,busy=false;
     const invalidate=()=>{ticket=null;el('compare').disabled=true;el('apply').disabled=true;el('note').textContent='确认新增前请先核对方案。';el('review').textContent='';};
    const names=()=>el('name').replaceChildren(...catalog.names[el('gender').value].map(n=>new Option(n.name+' #'+n.index,n.index)));
    const adjust=()=>{
      for(const node of host.querySelectorAll('button,select,input'))node.disabled=busy;
       el('compare').disabled=busy||!ticket;
       el('apply').disabled=busy||!ticket;
      for(let i=0;i<3;i++)el('value'+i).disabled=busy||!el('key'+i).value;
    };
    if(prior)el('gender').value=prior.name.gender;
    names();
    if(prior){
      el('name').value=String(prior.name.index);
      for(const [i,s] of prior.inputs.entries()){
        el('key'+i).value=s.id;el('value'+i).value=s.value;
      }
      if(same()&&prior.ticket){
        ticket=prior.ticket;el('review').textContent=prior.review;el('note').textContent=prior.note;
      }
    }
    adjust();
    host.oninput=e=>{invalidate();if(e.target===el('gender'))names();adjust();};
    el('back').onclick=()=>document.querySelector('[data-dwarf-catalog]')?.click();
    function proposal(){
      const name={gender:el('gender').value,index:Number(el('name').value)};
      const inputs=[0,1,2].map(i=>({id:el('key'+i).value,value:el('value'+i).value}));
      const skills=inputs.flatMap(({id},i)=>id?[{id,value:el('value'+i).valueAsNumber}]:[]);
      if(new Set(skills.map(s=>s.id)).size!==skills.length||skills.some(s=>!Number.isFinite(s.value)||s.value<0||s.value>100000))
        throw Error('技能不能重复，数值需为 0 至 100000。');
      return {name,skills,inputs,ticket,review:el('review').textContent,note:el('note').textContent};
    }
    el('files').onclick=()=>{
      if(busy||!current()||!host.isConnected)return;
      try{
        const plan=proposal();
        window.CTWSavedArrivals({invoke,escape,dialog,slotLabel,isCurrent:current,catalog,
          name:plan.name,skills:plan.skills,back:()=>arrivalPlan(catalog,plan)});
      }catch(e){el('note').textContent=String(e?.message||e);}
    };
    const run=async compare=>{
      if(busy||!same())return;
      busy=true;if(!compare)invalidate();adjust();el('note').textContent='正在核对名单…';
      try{
        if(compare){
          const r=await invoke('compare_arrival',{token:ticket});
          if(!same())return;
          if(!r?.ok||r.pid!==pid||r.token!==ticket||r.applied!==false||r.read_only!==true)throw Error(r?.error||'前后名单不一致');
          const m=r.member;
          el('note').textContent=`当前 ${r.count} 人 · 新增 ${r.added}，离开 ${r.left}。`+(m?
            `观察到 ${m.name}（${m.gender}），姓名${m.name_ok?'相符':'不同'}，性别${m.gender_ok?'相符':'不同'}。`+
            m.skills.map(s=>`${catalog.skills.find(v=>v.id===s.id)?.name||s.id} ${s.actual??'未持有'} / ${s.target}${s.matched?' ✓':''}`).join('、'):
            '仅在恰好新增一人且无人离开时核对个人详情。');
          return;
        }
        const {name:{gender,index},skills}=proposal();
        const base=await invoke('get_arrival_roster');
        if(!same())return;
        if(!base?.ok||base.pid!==pid||base.skipped)throw Error(base?.error||'本局名单不完整');
        const r=await invoke('preview_arrival',{revision:base.revision,name:{gender,index},skills});
        if(!same())return;
        if(!r?.ok||r.pid!==pid||r.read_only!==true||r.applied!==false||!r.token||r.before!==base.count||r.after!==base.count+1||
          r.candidate?.name!==catalog.names[gender][index].name||r.candidate.index!==index||r.candidate.gender!==(gender==='male'?'男':'女')||
          r.candidate.skills.length!==skills.length||skills.some((s,i)=>r.candidate.skills[i].id!==s.id||r.candidate.skills[i].value!==s.value))throw Error(r?.error||'新增方案与选择不符');
        ticket=r.token;
        el('review').textContent=`${r.candidate.name}（${r.candidate.gender}） · ${r.before} → ${r.after} 人 · 名单中有 ${r.same_name} 位同名居民。`;
        el('note').textContent='方案已核对，未生成居民。可以稍后读取名单作对照。';
      }catch(e){if(same()){invalidate();el('note').textContent=String(e?.message||e);}}
      finally{busy=false;if(same())adjust();}
    };
     el('apply').onclick=async()=>{
       if(busy||!same()||!ticket)return;
       busy=true;adjust();el('note').textContent='正在执行新增并核对居民名单…';
       try{
         const r=await invoke('apply_arrival',{token:ticket});
         if(!same())return;
         if(!r?.ok||r.applied!==true||r.read_only!==false||r.confirmed!==true)throw Error(r?.error||'新增已提交但未能确认');
         el('note').textContent=`新增已完成，当前名单 ${r.after} 人，姓名、性别和技能均已核对。`;
         el('review').textContent='';ticket=null;el('compare').disabled=true;el('apply').disabled=true;
       }catch(e){if(same())el('note').textContent=String(e?.message||e);}
       finally{busy=false;if(same())adjust();}
     };
     el('plan').onclick=()=>run(false);el('compare').onclick=()=>run(true);
  }
  const canName=d=>!!d && /^[a-f0-9]{64}$/.test(d.name_key) && !resources.dwarves.value?.skipped;
  let vitalBusy=false;
  const vitalKeys=['x','y','hp','sat'];
  const vitalTools='[data-action="heal"],[data-action="feed"],[data-action="heal-one"],[data-action="feed-one"],[data-action="edit-dwarf"]';
  function vitalSource() {
    const list=resources.dwarves.value, ctx=liveWorld(list);
    if (!ctx || !list.ok || list.skipped!==0 || !list.count || list.count!==list.dwarves?.length ||
        !/^[a-f0-9]{64}$/.test(list.roster_key||'') || list.dwarves.some((d,i)=>d.index!==i)) return null;
    return {...ctx,roster_key:list.roster_key};
  }
  function sameVitals(ctx,version) {
    const current=vitalSource();
    return version===epoch && current && current.pid===ctx.pid &&
      current.world_session===ctx.world_session && current.roster_key===ctx.roster_key;
  }
  function canRestore(d,field) {
    if (field==='hp') return number(d?.hp) && d.hp>=0 && number(d.max_hp) && d.hp<d.max_hp && d.max_hp<=100000;
    return number(d?.satiety) && d.satiety>=0 && d.satiety<foodLimit(d);
  }
  let vitalLockBusy=false;
  function paintVitalLocks(){
    const panel=document.querySelector('.resident-locks');
    if(!panel)return;
    const active=isCreaturePage()&&state.creatureTab==='矮人';
    panel.hidden=!active;
    if(!active)return;
    const roster=resources.dwarves.value,locks=resources.vitalLocks.value,ctx=liveWorld(roster);
    const usable=ctx&&worldReply(locks,ctx);
    for(const b of panel.querySelectorAll('[data-vital-lock]')){
      const kind=b.dataset.vitalLock,s=usable&&locks[kind],known=typeof s?.enabled==='boolean';
      const enabled=known&&s.enabled;
      b.disabled=vitalLockBusy||vitalBusy||!known||(!enabled&&!vitalSource());
      b.setAttribute('aria-checked',String(enabled));b.classList.toggle('on',enabled);
      const name=kind==='hp'?'生命':'饱食度';
      b.title=!known?resources.vitalLocks.error||'正在核对本局状态':s.error||
        (enabled?'点击解除全体矮人'+name+'锁定':'持续补满全体存活矮人的'+name+'，换局或退出工具后停止');
    }
  }
  window.addEventListener('click',async e=>{
    const b=e.target.closest('[data-vital-lock]');
    if(!b)return;
    e.preventDefault();e.stopImmediatePropagation();
    if(b.disabled||vitalLockBusy||vitalBusy||!isCreaturePage()||state.creatureTab!=='矮人')return;
    const ctx=liveWorld(resources.dwarves.value),sample=resources.vitalLocks.value;
    const kind=b.dataset.vitalLock,version=epoch;
    if(!ctx||!worldReply(sample,ctx)||!['hp','satiety'].includes(kind)||typeof sample[kind]?.enabled!=='boolean')return;
    const enabled=!sample[kind].enabled;
    if(enabled&&!vitalSource())return toast('请先刷新完整的矮人名单');
    vitalLockBusy=true;paintVitalLocks();
    const name=kind==='hp'?'生命':'饱食度';
    try{
      const r=await invoke('set_vital_lock',{kind,enabled,expected_pid:ctx.pid,expected_world_session:ctx.world_session});
      if(!worldCurrent(version,'dwarves',ctx))return;
      if(!worldReply(r,ctx)||r[kind]?.enabled!==enabled)throw Error(r?.error||r?.[kind]?.error||'矮人锁定状态未确认');
      const status=await load('vitalLocks',true);
      if(!worldCurrent(version,'dwarves',ctx))return;
      if(!worldReply(status,ctx)||status[kind]?.enabled!==enabled)throw Error(status?.[kind]?.error||'未读到最新锁定状态');
      if(b.isConnected)toast('全体矮人'+name+(enabled?'已锁定':'已解除锁定'));
      if(enabled&&isCreaturePage())await load('dwarves',true);
    }catch(error){
      if(worldCurrent(version,'dwarves',ctx)){
        if(b.isConnected)reportIpc('set_vital_lock',error);
        await load('vitalLocks',true);
      }
    }finally{vitalLockBusy=false;paintVitalLocks();}
  },true);
  function paintVitals() {
    paintVitalLocks();
    const ready=!!vitalSource(), selectedRow=selected(selectedDwarf,dwarves(),dwarfKey);
    for (const button of document.querySelectorAll(vitalTools)) {
      const action=button.dataset.action;
      const field=action.startsWith('heal')?'hp':'sat';
      const eligible=action==='edit-dwarf'?!!selectedRow:action.endsWith('-one')?
        canRestore(selectedRow,field):dwarves().some(d=>canRestore(d,field));
      button.disabled=vitalBusy || !ready || !eligible;
    }
    const form=document.querySelector('#worker-vitals');
    if (form) form.dispatchEvent(new Event('rostercheck'));
  }
  function checkVitalsReply(r,ctx,index,fields,mode,rows) {
    const bulk=mode!=null;
    if (!worldReply(r,ctx) || r.roster_key!==ctx.roster_key || r.readback_ok!==true ||
        !Array.isArray(r.changes) || !Array.isArray(r.skipped) || r.count!==r.changes.length ||
        !Number.isInteger(r.unchanged) || r.unchanged<0 || r.total!==(bulk?rows.length:1) ||
        r.count+r.skipped.length+r.unchanged!==r.total || (!bulk && r.skipped.length)) return false;
    const confirmed=r.confirmed;
    if (bulk ? confirmed?.mode!==mode : (confirmed?.index!==index || !confirmed.fields ||
        vitalKeys.some(k=>fields[k]==null ? confirmed.fields[k]!=null :
          !number(confirmed.fields[k]) || Math.fround(confirmed.fields[k])!==Math.fround(fields[k])))) return false;
    const seen=new Set();
    for (const i of r.skipped) {
      if (!Number.isInteger(i) || !rows[i] || seen.has(i)) return false;
      seen.add(i);
    }
    for (const c of r.changes) {
      const i=c?.index, d=rows[i];
      if (!Number.isInteger(i) || !d || seen.has(i) || (!bulk && i!==index) || !c.before || !c.after) return false;
      seen.add(i);
      const goals=bulk?{[mode]:mode==='hp'?d.max_hp:foodLimit(d)}:fields;
      const keys=Object.keys(c.after).filter(k=>c.after[k]!=null);
      if (!keys.length || Object.keys(c.before).some(k=>c.before[k]!=null && !keys.includes(k))) return false;
      if (keys.some(k=>!vitalKeys.includes(k) || !number(c.before[k]) || !number(c.after[k]) ||
          !number(goals[k]) || Math.fround(c.after[k])!==Math.fround(goals[k]) || c.before[k]===c.after[k])) return false;
    }
    return true;
  }
  async function submitVitals(ctx,index,fields,mode=null,form=null) {
    const version=epoch, rows=dwarves(), bulk=mode!=null;
    if (vitalBusy || !sameVitals(ctx,version)) return;
    const command=bulk?'heal_all_dwarves':'write_dwarf_fields';
    vitalBusy=true;paintVitals();
    try {
      const result=bulk?await invoke('heal_all_dwarves',{...ctx,mode}):
        await invoke('write_dwarf_fields',{...ctx,index,...fields});
      if (!sameVitals(ctx,version)) return;
      if (!checkVitalsReply(result,ctx,index,fields,mode,rows))
        throw new Error(result?.error || '人物或属性读回不符，请核对本局');
      clearIpcNotice(command);
      if (form?.isConnected) form.closest('.dialog-overlay')?.remove();
      const skipped=result.skipped.map(i=>rows[i].name).slice(0,3);
      toast(bulk?('已恢复 '+result.count+' 位 · 未变 '+result.unchanged+' 位'+
        (skipped.length?' · 跳过 '+result.skipped.length+' 位（'+skipped.join('、')+(result.skipped.length>3?'…':'')+'）':'')):
        (result.count?'已核对「'+rows[index].name+'」的属性':'属性无需变化'));
    } catch(e) {
      if (sameVitals(ctx,version)) reportIpc(command,e);
    } finally {
      // The command already returned a verified batch readback. Unlock the
      // controls immediately, then refresh the full roster in the background.
      vitalBusy=false;
      paintVitals();
      if (sameVitals(ctx,version)) {
        void Promise.all([load('dwarves',true),load('history',true)])
          .catch(error=>reportIpc(command,error));
      }
    }
  }
  function editVitals(ctx,d) {
    const version=epoch, owner=workerIdentity(d);
    const initial={x:d.x,y:d.y,hp:d.hp,sat:d.satiety};
    const limits={x:20000,y:20000,hp:d.max_hp,sat:foodLimit(d)};
    const label={x:'X 坐标',y:'Y 坐标',hp:'生命值',sat:'饱食度'};
    const controls=vitalKeys.map(key=>{
      const val=initial[key], max=limits[key], valid=number(val) && val>=0 && number(max) && val<=max;
      return '<label class="field"><span>'+label[key]+(key==='hp'||key==='sat'?' / '+(number(max)?max:'—'):'')+
        '</span><input type="number" step="any" min="0" data-vital="'+key+'" '+
        (valid?'value="'+val+'" max="'+max+'"':'placeholder="无法核对" disabled')+'></label>';
    });
    const suffix=dwarves().some(r=>r.index!==d.index && r.name===d.name)?' · 名单第 '+(d.index+1)+' 位':'';
    dialog('编辑矮人属性','<section id="worker-vitals"><div class="row-between"><b>'+escape(d.name)+suffix+
      '</b><button class="textbtn" data-local-alias '+(canName(d)?'':'disabled')+'>本地昵称</button></div>'+
      '<div class="grid2" style="margin:14px 0">'+controls.join('')+'</div>'+
      '<div class="row-between"><output role="status"></output>'+
      '<button class="btn primary" data-action="edit-dwarf-confirm" disabled>应用属性</button></div></section>');
    const form=document.getElementById('worker-vitals'), save=form.querySelector('[data-action="edit-dwarf-confirm"]');
    const inputs=Array.from(form.querySelectorAll('[data-vital]')), note=form.querySelector('output');
    const check=()=>{
      const valid=sameVitals(ctx,version) && isCreaturePage() && state.creatureTab==='矮人' &&
        owner===workerIdentity(selected(selectedDwarf,dwarves(),dwarfKey));
      form.querySelector('[data-local-alias]').disabled=!valid || vitalBusy || !canName(d);
      const fields={};
      let problem='';
      for (const box of inputs) {
        const k=box.dataset.vital;
        if (!number(initial[k]) || !number(limits[k]) || initial[k]<0 || initial[k]>limits[k]) continue;
        box.disabled=!valid || vitalBusy;
        const n=box.valueAsNumber;
        if (!number(n) || n<0 || n>limits[k]) {problem=label[k]+'需在 0 至 '+limits[k]+' 之间';break;}
        if (Math.fround(n)!==Math.fround(initial[k])) fields[k]=n;
      }
      const keys=Object.keys(fields);
      save.disabled=!valid || vitalBusy || !!problem || !keys.length;
      note.textContent=!valid?'世界或人物已变化，请重新打开':vitalBusy?'正在核对…':problem ||
        (keys.length?'将更新'+keys.map(k=>label[k]).join('、'):'只提交改动过的属性');
      return fields;
    };
    form.oninput=check;
    form.addEventListener('rostercheck',check);
    save.onclick=()=>{
      const fields=check();
      if (!save.disabled) void submitVitals(ctx,d.index,fields,null,form);
    };
    check();
  }
  window.addEventListener('click',event=>{
    const button=event.target.closest(vitalTools);
    if (!button) return;
    event.preventDefault();event.stopImmediatePropagation();
    if (button.disabled || vitalBusy) return;
    const ctx=vitalSource();
    if (!ctx) return toast('请先刷新完整的矮人名单');
    const action=button.dataset.action;
    const mode=action.startsWith('heal')?'hp':'sat';
    if (action==='heal' || action==='feed') {
      if (dwarves().some(d=>canRestore(d,mode))) void submitVitals(ctx,null,null,mode);
      return;
    }
    const d=selected(selectedDwarf,dwarves(),dwarfKey);
    if (!d || !isCreaturePage() || state.creatureTab!=='矮人') return;
    if (action==='edit-dwarf') return editVitals(ctx,d);
    if (canRestore(d,mode)) void submitVitals(ctx,d.index,{[mode]:mode==='hp'?d.max_hp:foodLimit(d)});
  },true);

  let savingAlias=false;
  window.addEventListener('click',event=>{
    const trigger=event.target.closest('[data-local-alias]');
    if (!trigger || !isCreaturePage() || !connection.connected || savingAlias) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    const d=selected(selectedDwarf,dwarves(),dwarfKey);
    if (!canName(d)) return;
    const source=epoch, pid=connection.pid, expected=aliasOf(d);
    const hint=d.name_hint;
    dialog('本地昵称',`<section id="dwarf-alias">
      <div class="detail-key"><span>游戏原名</span><b>${escape(d.native_name)} · ${escape(d.gender)}</b></div>
      <label class="field"><span>在 Mod 中显示的名字</span><input id="alias-value" autocomplete="off" placeholder="留空恢复原名" maxlength="96"></label>
      ${hint?.value?`<div class="alias-hint"><span>${hint.source==='legacy'?'旧记录仅有编号':'以前的同名记录'} · ${escape(hint.value)}</span><button class="textbtn" id="alias-use">填入</button></div>`:''}
      <p>不会更改游戏姓名。更换世界或人物身份变化后，需要重新确认昵称。</p>
      <div id="alias-status" role="status"></div>
      <div class="alias-buttons"><button class="btn" id="alias-reset">恢复原名</button><button class="btn primary" id="alias-save">保存昵称</button></div>
      </section>`);
    const host=document.getElementById('dwarf-alias');
    const input=host.querySelector('#alias-value'),save=host.querySelector('#alias-save');
    const reset=host.querySelector('#alias-reset'),use=host.querySelector('#alias-use');
    const message=host.querySelector('#alias-status');
    const current=()=>{
      const row=selected(selectedDwarf,dwarves(),dwarfKey);
      return host.isConnected && source===epoch && pid===connection.pid && isCreaturePage() &&
        canName(row) && d.name_key===row.name_key && row.index===d.index && aliasOf(row)===expected;
    };
    const value=()=>input.value.trim()===d.native_name?'':input.value.trim();
    const update=()=>{
      const text=value();
      const error=!current()?'居民或昵称已更新，请重新打开档案':
        Array.from(text).length>48?'昵称最多 48 个字符':
        text && dwarves().some(row=>row.name_key!==d.name_key && [row.native_name,row.name].some(s=>
          s?.trim().toLowerCase()===text.toLowerCase()))?'该名字已被其他居民使用':'';
      save.disabled=!!error || text===expected || savingAlias;
      input.disabled=savingAlias;
      reset.disabled=savingAlias || !input.value;
      if (use) use.disabled=savingAlias;
      message.textContent=error || (savingAlias?'正在保存昵称…':'');
      save.textContent=!text && expected?'确认恢复原名':'保存昵称';
    };
    reset.onclick=()=>{input.value='';update();input.focus();};
    if (use) use.onclick=()=>{input.value=hint.value;update();input.focus();};
    input.oninput=update;
    input.onkeydown=e=>{if (e.key==='Enter'&&!e.isComposing) { e.preventDefault(); save.click(); }};
    input.value=expected;update();
    setTimeout(()=>{if (host.isConnected){input.focus();input.select();}},35);
    save.onclick=async()=>{
      update();
      if (save.disabled) return;
      const name=value();
      savingAlias=true; update();
      let error='';
      try {
        const r=await invoke('set_dwarf_name',{index:d.index,identity:d.name_key,expected,name});
        if (!r?.ok) throw Error(r?.error||'保存昵称失败');
        if (!r.local_only || r.identity!==d.name_key || r.pid!==pid || r.index!==d.index || r.local_name!==name)
          throw Error('返回的居民或昵称与选择不一致，请刷新');
        if (current()) {
          host.closest('.dialog-overlay')?.remove();
          toast(name?'本地昵称已保存':'已恢复原名');
        }
        if (source===epoch) {
          reloadLog();
          await load('dwarves',true);
        }
      } catch(e) {error=String(e?.message||e);}
      finally {
        savingAlias=false;
        if (host.isConnected) {update(); if (error) message.textContent=error;}
      }
    };
  },true);

  // Reuse the same per-session catalog as the eight equipment labels. Do not
  // offer an empty edit form when the selected build only supports reads.
  window.addEventListener('click',async event=>{
    const trigger=event.target.closest('[data-view-equipment]');
    if (!trigger || !isCreaturePage() || !connection.read_only_build) return;
    event.preventDefault(); event.stopImmediatePropagation();
    const source=epoch, worker=selected(selectedDwarf,dwarves(),dwarfKey);
    if (!worker) return;
    dialog('装备目录','<section class="equip-catalog"><p class="help">正在读取本局装备…</p></section>');
    const box=document.querySelector('.equip-catalog');
    const current=()=>source===epoch && box?.isConnected && workerIdentity(worker)===
      workerIdentity(selected(selectedDwarf,dwarves(),dwarfKey));
    try {
      const catalog=await equipmentCatalog();
      if (!current()) { box?.closest('.dialog-overlay')?.remove(); return; }
      if (!catalog?.ok || !catalog.by_index) throw new Error(catalog?.error || '装备目录不可用');
      const classes=new Map(EQUIP_SLOTS.map(([,title,key])=>[key,key==='item'?'饰品':title]));
      const rows=Object.entries(catalog.by_index);
      const fileOnly=catalog.file_only??[];
      const snapshot=equipData.get(worker.address);
      const equipped=new Set((snapshot||[]).map(slot=>slot.value).filter(id=>id>=0));
      const available=Array.from(new Set(rows.map(([,row])=>row.class))).sort();
      const options=available.map(key=>`<option value="${escape(key)}">${escape(classes.get(key)||key)}</option>`).join('');
      box.innerHTML=`<div class="equip-tools"><label class="searchbox">${icon('search')}
        <input id="equip-search" aria-label="搜索装备" placeholder="搜索装备名称、英文 ID 或 #编号"></label>
        <select id="equip-class" aria-label="装备分类"><option value="">本局全部</option>
        <option value="current">当前装备</option>${options}
        ${fileOnly.length?`<option value="files">仅文件定义 · ${fileOnly.length}</option>`:''}</select></div>
        <span id="equip-count" class="help" role="status"></span><div id="equip-rows"></div>`;
      const query=box.querySelector('input'), filter=box.querySelector('select'), list=box.querySelector('#equip-rows');
      const draw=()=>{
        const q=query.value.trim().toLowerCase(), group=filter.value;
        const files=group==='files';
        const sourceRows=files?fileOnly.map(row=>['',row]):rows;
        const hits=sourceRows.filter(([index,row])=>{
          if (!files && (group==='current' ? !equipped.has(row.value) : group && group!==row.class)) return false;
          if (files && q.startsWith('#')) return false;
          return q.startsWith('#') ? index===q.slice(1) : [row.name,row.id,index].some(v=>String(v||'').toLowerCase().includes(q));
        });
        box.querySelector('#equip-count').textContent=files ? '仅文件定义 · '+hits.length+' / '+fileOnly.length+' 项 · 本局没有匹配的编号' :
          (worker.name||'未命名')+' · '+hits.length+' / '+rows.length+' 件 · 本局编号'+(fileOnly.length?' · 另有 '+fileOnly.length+' 项仅文件定义':'');
        list.innerHTML=hits.map(([index,row])=>`<div ${files?'data-file-equipment':'data-equip-entry="'+index+'"'}>
          <span><b>${escape(row.name||row.id)}</b><small>${escape(row.id)}</small></span>
          <span>${escape(classes.get(row.class)||row.class)}</span>
          <span class="mono ${equipped.has(row.value)?'gold':''}">${files?'—':'#'+index}</span></div>`).join('') ||
          '<p class="help">'+(group==='current' && !snapshot?'装备尚未确认，请重新读取':'没有符合条件的装备')+'</p>';
        list.scrollTop=0;
      };
      query.oninput=draw; filter.onchange=draw; draw(); query.focus();
    } catch(error) {
      if (current()) box.textContent=String(error?.message||error);
    }
  },true);

  function paintEquipmentButton() {
    if (state.page !== 'creatures' || state.v2View) return;
    const panel = document.querySelector('.inspector');
    if (!panel || panel.querySelector('[data-equip-edit]')) return;
    const anchor = panel.querySelector('[data-action="edit-dwarf"]');
    if (!anchor) return;
    anchor.insertAdjacentHTML('beforebegin',
      '<button class="btn soft full" data-equip-edit="1" style="margin-bottom:8px">编辑装备…</button>');
  }

  window.addEventListener('click',async event=>{
    const trigger=event.target.closest('[data-equip-edit]');
    if(!trigger)return;
    event.preventDefault();event.stopImmediatePropagation();
    if(trigger.disabled || connection.read_only_build)return;
    const dwarf=selected(selectedDwarf,dwarves(),dwarfKey), request=captureResident(dwarf);
    if(!request)return toast('请先刷新并选择一名居民');
    const current=()=>currentResident(request)&&isCreaturePage()&&state.creatureTab==='矮人'&&selectedDwarf===request.address;
    trigger.disabled=true;
    try{
      const [catalog,detail]=await Promise.all([equipmentCatalog(),
        invoke('read_dwarf_equipment',{address:request.address})]);
      if(!current())return;
      if(!catalog?.ok||catalog.read_only||!validEquipmentCatalog(catalog))
        throw new Error(catalog?.error||'请重新读取装备目录');
      if(!detail?.ok||!sameDwarfRead(detail,dwarf)||!Array.isArray(detail.slots)||detail.slots.length!==8)
        throw new Error(detail?.error||'请重新读取居民装备');
      const before=new Map(detail.slots.map(row=>[row.key,row.value]));
      const rows=EQUIP_SLOTS.map(([key,title,cls])=>{
        const value=before.get(key);
        if(!Number.isInteger(value)||value< -1)throw new Error(title+'原值不完整');
        const items=(catalog.by_class?.[cls]||[]).filter(r=>r.class===cls&&Number.isInteger(r.value)&&r.value>=0);
        const choices=new Map([[-1,'（取下）'],...items.map(r=>[r.value,r.name||r.id])]);
        if(!choices.has(value))choices.set(value,'当前装备 #'+value+'（保留）');
        const options=[...choices].map(([v,label])=>'<option value="'+v+'"'+
          (v===value?' selected':'')+'>'+escape(label)+'</option>').join('');
        return '<label class="field"><span>'+title+'</span><select id="equip-'+key+'">'+options+'</select></label>';
      }).join('');
      dialog('编辑装备','<p class="help">'+escape(dwarf.name||dwarf.native_name||'矮人')+
        ' · 仅应用调整过的装备，未更改的槽位保持原样。</p>'+
        '<div class="equipment-edit-fields">'+rows+'</div>'+btn('应用装备','confirm-equip-edit','primary'));
      pendingEquipment={...request,before};
    }catch(error){if(current())reportIpc('get_dwarf_equipment_catalog',error);}
    finally{trigger.disabled=false;}
  },true);

  window.addEventListener('click',async event=>{
    const ok=event.target.closest('[data-action="confirm-equip-edit"]');
    if(!ok)return;
    event.preventDefault();event.stopImmediatePropagation();
    const request=pendingEquipment;
    if(ok.disabled)return;
    if(!currentResident(request))return toast('居民或存档已变化，请重新选择');
    const {before,address,owner}=request, slots=[];
    const wanted=new Map(before);
    for(const [key]of EQUIP_SLOTS){
      const box=document.getElementById('equip-'+key);
      if(!box || box.value==='' || !Number.isSafeInteger(Number(box.value)))return toast('请核对装备栏');
      const value=Number(box.value);
      if(value!==before.get(key)){slots.push([key,value]);wanted.set(key,value);}
    }
    if(!slots.length)return toast('装备没有变化');
    ok.disabled=true;
    try{
      const r=await invoke('write_dwarf_equipment',{address,slots,expected:[...before],owner});
      if(pendingEquipment!==request||!currentResident(request))return;
      if(!confirmedResident(r,request) || r.written!==slots.length ||
          [...wanted].some(([k,v])=>r.after?.[k]!==v))
        throw new Error(r?.error||'八个装备槽的读回与目标不一致，请刷新');
      pendingEquipment=null;
      ok.closest('.dialog-overlay')?.remove();
      equipAttempt.delete(address);equipData.delete(address);
      toast('已更新 '+slots.length+' 个装备槽');
      await load('dwarves',true);
    }catch(error){
      if(pendingEquipment===request)reportIpc('write_dwarf_equipment',error);
    }finally{ok.disabled=false;}
  },true);

  /* 法术参数：把右栏输入框里的值写进游戏。
     地址由后端按定义重算，前端不传地址。 */
  window.addEventListener('click', async event => {
    const btn=event.target.closest('[data-magic-apply]');
    if(!btn)return;
    event.preventDefault();
    event.stopImmediatePropagation();
    const source=resources.magic.value, owner=liveWorld(source), spell=source?.items?.[state.spellIndex];
    if(btn.disabled || applyingSpell || !owner || !spell?.located || !btn.isConnected)return;
    const changes=[];
    for(const input of btn.closest('#magic-inspector').querySelectorAll('[data-magic-field]')){
      const field=input.dataset.magicField;
      const def=spell.fields?.find(row=>row.name===field && row.located);
      if (!def || input.dataset.magicId!==spell.id)return toast('法术列表已变化，请刷新');
      const v=input.valueAsNumber;
      if(!input.value.trim() || !Number.isFinite(v) || Math.abs(v)>100000 ||
          (def.type!=='float' && !Number.isInteger(v)) || (field==='use_mana' && v<0) ||
          (spell.id==='magic_light' && ['radius','light_radius'].includes(field) && (v<1 || v>64))){
        input.focus();
        return toast('请填写有效的'+(def.label||field)+(def.type==='float'?'数值':'整数'));
      }
      const convert=def.type==='float'?Math.fround:Number;
      if(def.value==null || convert(v)!==convert(def.value))changes.push({field,value:v,convert});
    }
    if(!changes.length)return toast('参数没有变化');
    const version=epoch;
    const current=()=>worldCurrent(version,'magic',owner);
    applyingSpell=spell.id;
    paintMagic();
    let done=0;
    try{
      for(const job of changes){
        if(!current())return;
        const result=await invoke('set_magic_value',{magic_id:spell.id,field:job.field,value:job.value,
          expected_pid:owner.pid,expected_world_session:owner.world_session});
        if(!current())return;
        if(!result?.ok || !result.verified || result.pid!==owner.pid || result.world_session!==owner.world_session ||
          result.magic_id!==spell.id || result.field!==job.field || !number(result.after) ||
          job.convert(result.after)!==job.convert(job.value))
          throw new Error(result?.error||'法术参数读回与提交值不符，请刷新核对');
        done++;
      }
      clearIpcNotice('set_magic_value');
      toast('已应用 '+done+' 个参数');
    } catch(e) {
      if(current())reportIpc('set_magic_value',(done?'已确认 '+done+' 项，后续已停止。':'')+String(e?.message||e));
    } finally {
      applyingSpell=null;
      paintMagic();
      if(current())void load('magic',true);
    }
  },true);

  /* 隐藏资源的勾选状态。放在闭包里，不污染设计稿的 state。 */
  const hiddenState={selections:new Set(),shown:new Set(),owner:'',busy:false,pageRows:[]};
  function toggleHiddenRows(rows, selected, key) {
    const clear = rows.every(row=>selected.has(key(row)));
    for (const row of rows) clear ? selected.delete(key(row)) : selected.add(key(row));
  }
  const hiddenList=keys=>Array.from(keys).sort((a,b)=>a-b);
  const sameHidden=(a,b)=>Array.isArray(a) && a.length===b.length && a.every((n,i)=>n===b[i]);
  function visibilitySource() {
    const data=resources.hidden.value, ctx=liveWorld(data);
    if (!ctx || !data.ok || !/^[0-9a-f]{64}$/.test(data.catalog_token||'') ||
        !Array.isArray(data.shown) || !data.shown.every(n=>Number.isInteger(n)&&n>=0&&n<data.total) ||
        new Set(data.shown).size!==data.shown.length) return null;
    return {...ctx,catalog_token:data.catalog_token};
  }
  function syncVisibility() {
    const ctx=visibilitySource(),owner=ctx?JSON.stringify(ctx):'';
    if (hiddenState.owner!==owner) {
      hiddenState.selections.clear();
      hiddenState.owner=owner;
    }
    hiddenState.shown=new Set(ctx?resources.hidden.value.shown:[]);
    if(!ctx) hiddenState.selections.clear();
  }
  // These local rows have no live slot and never enter inventory(), itemChecks,
  // bulk writes, recipe stock or the count of stocked items.
  const localHidden={picked:new Set(),shown:new Set(),token:null,world:null};
  const localKey=r=>JSON.stringify([r.index,r.id]);
  const localData=()=>connection.read_only_build&&connection.connected&&resources.hidden.value?.pid===connection.pid&&
    /^[0-9a-f]{64}$/.test(resources.hidden.value?.catalog_token||'')&&resources.hidden.value?.inventory_summary?resources.hidden.value:null;
  function clearLocalHidden(){
    localHidden.picked.clear();localHidden.shown.clear();localHidden.token=null;localHidden.world=null;
    if(itemFilter==='temporary')itemFilter='';
  }
  function syncLocalHidden(){
    const data=localData();
    if(!data||localHidden.token!==data.catalog_token||localHidden.world!==(data.world_session??null))clearLocalHidden();
    if(!data)return;
    localHidden.token=data.catalog_token;
    localHidden.world=data.world_session??null;
    const lookup=new Map(data.rows.map(r=>[localKey(r),r]));
    for(const k of localHidden.picked)if(lookup.get(k)?.stock==null)localHidden.picked.delete(k);
    for(const k of localHidden.shown)if(lookup.get(k)?.stock!==0)localHidden.shown.delete(k);
    if(!localHidden.shown.size&&itemFilter==='temporary')itemFilter='';
  }
  function localInventoryRows(filtered=true){
    const data=localData(),stock=resources.items.value;
    if(!data||!localHidden.shown.size||data.catalog_token!==stock?.catalog_token||stock.pid!==connection.pid||
        (stock.world_session??null)!==localHidden.world||
        data.total!==stock.slots||filtered&&itemFilter&&itemFilter!=='temporary')return [];
    const existing=new Set(stock.items.map(itemId)),q=(state.itemSearch||'').trim().toLowerCase();
    const types=categoryTypes();
    return data.rows.filter(r=>localHidden.shown.has(localKey(r))&&r.stock===0&&!existing.has(r.id.toLowerCase())&&
      (!filtered||(!types||types.includes(r.category))&&(!q||[r.id,r.name,'#'+r.index].join(' ').toLowerCase().includes(q))));
  }
  function temporaryRows(rows){
    return rows.map(r=>`<tr data-local-item="${r.index}">
      <td title="仅在本工具显示">${icon('eye')}</td>
      <td><div class="item-cell"> ${itemPicture(r.id,r.name,r.index)}<div><b>${escape(r.name||r.id)}</b><small>${escape(r.id)}</small></div></div></td>
      <td>${escape(r.category||'其它')}</td><td class="number" title="已核对零库存">0</td><td class="number">${integer(r.price)}</td>
      <td><button class="textbtn" data-local-copy="${r.index}">编辑副本</button><button class="textbtn" data-local-hide="${r.index}">移除</button></td>
    </tr>`).join('');
  }
  function localSelection(){
    return (localData()?.rows||[]).filter(r=>localHidden.picked.has(localKey(r))&&r.stock!=null);
  }
  function paintLocalHidden(visible, matches){
    const data=localData(),panel=document.getElementById('hidden-local');
    panel.hidden=document.getElementById('hl-page').hidden=!data;
    for(const opt of document.querySelectorAll('#hidden-scope [data-local-filter]'))opt.hidden=!data;
    if(!data)return;
    const picked=localSelection(),shown=localHidden.shown;
    const usable=visible.filter(r=>r.stock!=null), eligible=matches.filter(r=>r.stock!=null);
    const lock=resources.hidden.loading;
    const button=(id,disabled,title)=>{
      const el=document.getElementById('hl-'+id);
      el.disabled=!!(lock||disabled);
      if(title)el.textContent=title;
    };
    const allPicked=rows=>rows.length&&rows.every(r=>localHidden.picked.has(localKey(r)));
    button('page',!usable.length,allPicked(usable)?'取消本页':'全选本页');
    button('pick',!eligible.length,allPicked(eligible)?'取消匹配项':'全选匹配项');
    button('clear',!picked.length);
    const additions=picked.filter(r=>r.stock===0&&!shown.has(localKey(r))).length;
    button('show',!additions,additions?'在库存临时显示 '+additions+' 项':'在库存临时显示');
    button('copy',!picked.length||!window.CTWInventoryCopy);
    button('inventory',!shown.size,'查看临时显示（'+shown.size+'）');
    const remove=picked.filter(r=>shown.has(localKey(r))).length;
    button('restore',!shown.size||picked.length&&!remove,picked.length?'移除所选':'全部移除');
    text('#hl-note','跨页已选 '+picked.length+' 项 · 临时显示 '+shown.size+' 项');
  }
  function localBox(row){
    if(!localData())return '';
    const chosen=localHidden.picked.has(localKey(row)),shown=localHidden.shown.has(localKey(row));
    const label=row.stock==null?'库存未确认，不能选择':row.stock>0?'已有库存，可转入副本':shown?'已临时显示':'仅在工具库存内显示';
    return `<input type="checkbox" data-local-pick="${row.index}" ${chosen?'checked':''} ${row.stock==null||resources.hidden.loading?'disabled':''}
        aria-label="选择${escape(row.name||row.id)}" title="${label}">${shown?'<span class="hl-mark" title="已临时显示">'+icon('eye')+'</span>':''}`;
  }
  window.addEventListener('change',event=>{
    const input=event.target.closest('[data-local-pick]');
    if(!input||input.disabled||!localData())return;
    event.stopImmediatePropagation();
    const row=hiddenState.pageRows.find(r=>r.index===Number(input.dataset.localPick));
    if(row?.stock==null)return;
    if(input.checked)localHidden.picked.add(localKey(row));else localHidden.picked.delete(localKey(row));
    paintHidden();
  },true);
  window.addEventListener('click',event=>{
    const button=event.target.closest('#hl-page,#hidden-local button,[data-local-copy],[data-local-hide]');
    if(!button||button.disabled||!localData())return;
    event.preventDefault();event.stopImmediatePropagation();
    const action=button.id;
    if(action==='hl-page'||action==='hl-pick'){
      const rows=action==='hl-page'?hiddenState.pageRows:filteredHiddenRows();
      toggleHiddenRows(rows.filter(r=>r.stock!=null),localHidden.picked,localKey);
    }else if(action==='hl-clear'){
      localHidden.picked.clear();
    }else if(action==='hl-show'){
      const chosen=localSelection();
      for(const row of chosen)if(row.stock===0)localHidden.shown.add(localKey(row));
      localHidden.picked.clear();
    }else if(action==='hl-restore'){
      const selected=localSelection();
      if(selected.length)for(const row of selected)localHidden.shown.delete(localKey(row));
      else localHidden.shown.clear();
      localHidden.picked.clear();
    }else if(action==='hl-inventory'){
      itemFilter='temporary';state.itemTab='库存';state.itemCategory='全部';state.itemSearch='';
      navigate('items');return;
    }else if(button.hasAttribute('data-local-hide')){
      const row=localInventoryRows().find(r=>r.index===Number(button.dataset.localHide));
      if(row)localHidden.shown.delete(localKey(row));
      if(!localHidden.shown.size&&itemFilter==='temporary')itemFilter='';
      paintLists();return;
    }else if(action==='hl-copy'||button.hasAttribute('data-local-copy')){
      const batch=action==='hl-copy',version=epoch,token=localHidden.token,world=localHidden.world;
      const rows=()=>batch?localSelection():localInventoryRows().filter(r=>r.index===Number(button.dataset.localCopy));
      const initial=rows(),signature=JSON.stringify(initial.map(localKey));
      if(!initial.length||!window.CTWInventoryCopy)return;
      if(new Set(initial.map(r=>r.id.toLowerCase())).size!==initial.length){toast('所选物品编号重复，请刷新');return;}
      window.CTWInventoryCopy({slotLabel,invoke,dialog,integer,escape,requested:initial.map(r=>({id:r.id,qty:r.stock})),
        isCurrent:()=>epoch===version&&localData()?.catalog_token===token&&localHidden.world===world&&
          (batch?state.page==='items'&&state.v2View==='hidden':isItemPage())&&JSON.stringify(rows().map(localKey))===signature});
      return;
    }
    syncLocalHidden();paintHidden();
  },true);

  const hiddenStock=row=>row.stock==null?'unknown':row.stock===0?'empty':'stocked';
  function hiddenSummary(rows){
    const stats={stocked:0,empty:0,unknown:0,priced:0};
    for(const row of rows){stats[hiddenStock(row)]++;if(row.price!=null)stats.priced++;}
    return stats;
  }
  function filteredHiddenRows() {
    const query=document.getElementById('hidden-filter')?.value.trim().toLowerCase();
    const data=resources.hidden.value;
    const filter=data?.inventory_summary?document.getElementById('hidden-scope')?.value:'all';
    return (data?.rows||[]).filter(row=>{
      if(filter==='picked'||filter==='shown'){
        if(!localHidden[filter].has(localKey(row)))return false;
      }else if(filter!=='all'&&filter!==hiddenStock(row)&&filter!==(row.price==null?'unpriced':'priced'))return false;
      if(query?.startsWith('#'))return query==='#'+row.index;
      return !query||[row.id,row.name].some(label=>String(label||'').toLowerCase().includes(query));
    });
  }

  function paintHidden() {
    if (state.page!=='items' || state.v2View!=='hidden') return;
    const panel=document.getElementById('hidden-panel');
    if (!panel) return;
    const entry=resources.hidden, data=entry.value;
    const body=panel.querySelector('tbody');
    const ready=connection.connected && Array.isArray(data?.rows);
    const canChange=ready && !!visibilitySource(), blocked=hiddenState.busy||entry.loading;
    const hiddenScope=panel.querySelector('#hidden-scope');
    if(!localData()&&['picked','shown'].includes(hiddenScope.value))hiddenScope.value='all';
    const matches=ready?filteredHiddenRows():null;
    const filterKey=JSON.stringify([epoch,data?.pid,data?.world_session,data?.catalog_token,
      document.getElementById('hidden-filter').value,hiddenScope.value]);
    const visible=resourcePage('hidden',matches,filterKey,paintHidden,hiddenState.busy);
    hiddenState.pageRows=visible;
    paintLocalHidden(visible,matches);
    const ids=new Set((data?.rows||[]).map(row=>Number(row.index)));
    for (const id of hiddenState.selections) if (!ids.has(id) || !canChange) hiddenState.selections.delete(id);
    const selected=hiddenState.selections.size;
    const stateText=!connection.connected?'未连接':connection.read_only_build?'本局只读':ready?'已读取':'未读取';
    const summary=ready&&data.inventory_summary;
    const help=entry.error || data?.inventory_error || (!connection.connected?'连接游戏后可读取隐藏资源。':
      localData()?'仅在 Mod 库存中补列零库存项。有货物品已在列表中，未确认的物品不能勾选。':connection.read_only_build?'隐藏资源也可能已有库存。标价按整包计，不能据此判断商店是否有货。':
      '此处仅记录资源可见性，不会改变库存或解锁科技。');
    text('#hidden-mode',stateText);
    const visibilityWarning=data?.unknown_visibility>0?'有 '+data.unknown_visibility+' 项可见性未确认。':'';
    text('#hidden-note',[help,data?.inventory_warning,visibilityWarning].filter(Boolean).join(' '));
    const stats=data?.tech_state_histogram;
    text('#hidden-tech',!ready?'—':data.tech_error || (stats && Number.isInteger(data.tech_count) &&
      [0,1,2].every(k=>Number.isInteger(stats[k])) && stats[2]===data.tech_done &&
      stats[0]+stats[1]+stats[2]===data.tech_count ?
        `已完成 ${stats[2]} / ${data.tech_count} 项 · 可研究 ${stats[1]} 项 · 锁定 ${stats[0]} 项`:'科技进度未核实'));
    text('#hidden-count',ready?integer(data.rows.length)+' 项':'—');
    text('#hidden-total',ready?integer(data.total)+' 项':'—');
    const scope=document.getElementById('hidden-scope');
    scope.disabled=!summary||entry.loading;
    if(ready&&!summary)scope.value='all';
    document.getElementById('hidden-summary').hidden=!summary;
    text('#hidden-summary',summary?`有库存 ${summary.stocked} · 库存为零 ${summary.empty} · 未确认 ${summary.unknown} · 有标价 ${summary.priced}`:'');
    text('#hidden-panel .catalog-toolbar .help',ready?`匹配 ${matches.length} / ${data.rows.length} 项`:stateText);
    text('#hidden-selected',selected);
    const all=panel.querySelector('[data-v2="hidden-select-all"]');
    all.hidden=!canChange;
    all.disabled=!canChange || blocked || !visible.length;
    const allChecked=rows=>rows?.length&&rows.every(r=>hiddenState.selections.has(r.index));
    all.textContent=allChecked(visible)?'取消本页':'全选本页';
    const matched=document.getElementById('hidden-matches');
    matched.disabled=!canChange || blocked || !matches?.length;
    matched.textContent=allChecked(matches)?'取消匹配项':'全选匹配项';
    document.getElementById('hidden-clear').disabled=!canChange || blocked || !selected;
    panel.querySelector('.bulkbar').hidden=!canChange;
    panel.querySelector('[data-v2="show-hidden"]').disabled=!canChange || blocked || !selected;
    document.getElementById('hidden-restore').hidden=!canChange;
    const restore=document.querySelector('[data-v2="restore-hidden"]');
    restore.disabled=!canChange || blocked || !hiddenState.shown.size;
    if(canChange)restore.textContent=hiddenState.shown.size?'恢复本局已显示的 '+hiddenState.shown.size+' 项':'恢复原始显示状态';
    document.querySelector('[data-v2="refresh-hidden"]').disabled=!connection.connected || blocked;
    body.inert=!!hiddenState.busy;
    panel.querySelector('th:first-child').hidden=!canChange;
    const rows=visible.map(row=>{
      const index=Number(row.index);
      const box=canChange?`<td><input type="checkbox" data-hidden-check="${index}" ${hiddenState.selections.has(index)?'checked':''} aria-label="选择${escape(row.name||row.id)}"></td>`:'';
      return `<tr data-hidden-row="${index}">${box}<td>${localBox(row)}<div class="item-cell">${itemPicture(row.id,row.name,index)}<div><b>${escape(row.name||row.id)}</b><small class="mono">${escape(row.id)}</small></div></div></td>
        <td>${integer(row.shop_count)}</td><td>${summary&&row.price!=null?integer(row.price):'—'}</td>
        <td data-hidden-stock="${summary?hiddenStock(row):'unknown'}">${summary&&row.stock!=null?integer(row.stock):'未确认'}</td>
        <td class="muted">#${index}</td></tr>`;
    }).join('') || `<tr><td colspan="${canChange?6:5}"><div class="empty-state">${escape(entry.error||(!ready?
      connection.connected?'正在读取隐藏资源…':'未连接游戏':data.rows.length?'没有匹配的资源':'本局没有符合条件的隐藏资源'))}</div></td></tr>`;
    if (body.rendered!==rows) {body.innerHTML=rows;body.rendered=rows;}
  }

  document.addEventListener('input',event=>{
    if (event.target.id!=='hidden-filter') return;
    paintHidden();
  });
  window.addEventListener('change', event => {
    if(event.target.id==='hidden-scope'){
      paintHidden();
      return;
    }
    const box = event.target.closest('input[data-hidden-check]');
    if (!box || hiddenState.busy || !visibilitySource()) return;
    const index=Number(box.dataset.hiddenCheck);
    if (!Number.isInteger(index)) return;
    if (box.checked) hiddenState.selections.add(index);
    else hiddenState.selections.delete(index);
    paintHidden();
  }, true);

  window.addEventListener('click',event=>{
    const refresh=event.target.closest('[data-v2="refresh-hidden"]');
    const all=event.target.closest('[data-v2="hidden-select-all"],#hidden-matches,#hidden-clear');
    if (!refresh && !all) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    if (!connection.connected) return;
    if (refresh) {
      if (!resources.hidden.loading) load('hidden',true);
      return;
    }
    if (!visibilitySource() || hiddenState.busy || all.disabled) return;
    if (all.id==='hidden-clear') hiddenState.selections.clear();
    else toggleHiddenRows(all.id==='hidden-matches'?filteredHiddenRows():hiddenState.pageRows,
      hiddenState.selections,row=>row.index);
    paintHidden();
  },true);

  window.addEventListener('click',event=>{
    const trigger=event.target.closest('[data-v2="show-hidden"],[data-v2="restore-hidden"]');
    if(!trigger)return;
    event.preventDefault();event.stopImmediatePropagation();
    const source=visibilitySource(),version=epoch,show=trigger.dataset.v2==='show-hidden';
    if(!source || trigger.disabled || hiddenState.busy || resources.hidden.loading)return;
    const indices=hiddenList(show?hiddenState.selections:hiddenState.shown);
    if(!indices.length)return;
    const prior=hiddenList(hiddenState.shown);
    const expected=show?hiddenList(new Set([...prior,...indices])):[];
    const current=()=>version===epoch && JSON.stringify(source)===JSON.stringify(visibilitySource());
    const command=show?'unlock_selected_resources':'restore_map_resource_visibility';
    const labels=new Map(resources.hidden.value.rows.map(r=>[r.index,r.name||r.id]));
    dialog(show?'显示所选资源':'恢复本局显示状态',
      '<p>只更新以下 '+indices.length+' 项的显示标记，库存和标价保持原值。</p>'+
      '<div id="visibility-review" style="max-height:40vh;overflow:auto;margin:12px 0">'+
      indices.map(i=>'<div class="detail-key"><span>'+escape(labels.get(i)||'本局已显示')+'</span><b>#'+i+'</b></div>').join('')+
      '</div><button class="btn primary full" data-confirm-visibility>确认'+(show?'显示':'恢复')+' '+indices.length+' 项</button>');
    const button=document.querySelector('[data-confirm-visibility]');
    button.onclick=async()=>{
      if (hiddenState.busy || !button.isConnected) return;
      button.closest('.dialog-overlay').remove();
      if (!current() || resources.hidden.loading || state.v2View!=='hidden' ||
          !sameHidden(hiddenList(hiddenState.shown),prior) ||
          !sameHidden(hiddenList(show?hiddenState.selections:hiddenState.shown),indices))
        return toast('世界、目录或选择已变化，请重新核对');
      hiddenState.busy=true;paintHidden();
      try{
        const result=show?await invoke('unlock_selected_resources',{source,resource_ids:indices}):
          await invoke('restore_map_resource_visibility',{source,indices});
        if (!current()) return;
        if (!stockReply(result,source) || result.readback_ok!==true || result.visible!==show ||
            !sameHidden(result.indices,indices) || !sameHidden(result.shown,expected) ||
            result.requested!==indices.length || !Number.isInteger(result.changed) ||
            result.changed<0 || result.changed>indices.length || (show&&result.changed!==indices.length))
          throw Error(result?.error||'资源显示状态读回不符，请刷新核对');
        await load('hidden',true);
        if (!current()) return;
        const ids=new Set(resources.hidden.value.rows.map(r=>r.index));
        if (!sameHidden(hiddenList(hiddenState.shown),expected) || indices.some(i=>ids.has(i)===show))
          throw Error('刷新后的资源列表与操作不符，请重新核对');
        clearIpcNotice(command);
        toast((show?'已显示 ':'已恢复 ')+indices.length+' 项资源');
      }catch(e){
        if(current()){
          reportIpc(command,e);
          await load('hidden',true);
        }
      } finally {hiddenState.busy=false;paintHidden();}
    };
  },true);

  // An explicit preflight is always required, including a single click on the map.
  const isSphinx=row=>!!row&&(row.species_id||row.id)==='scorpio_sphinx'&&hasCreatureCell(row)&&Number.isSafeInteger(row.serial)&&row.serial>0;
  let animalSubmitting=false;
  function showCreatureSpawnAction(spawn){
    if(!spawn)return;
    let button=document.getElementById('ground-animal-picker');
    if(!button){
      button=document.createElement('button');button.type='button';
      button.className='btn soft';button.id='ground-animal-picker';
      button.innerHTML=icon('plus')+' 自由生成';
      button.title='指定生物和出生点，支持自由多点与批量排列';
      button.onclick=openAnimalPicker;
    }
    if(button.nextElementSibling!==spawn)spawn.before(button);
    button.hidden=!!connection.read_only_build||!connection.connected;
    button.disabled=creatureBusy||animalSubmitting||!resources.creatures.value?.world_session;
  }
  async function openAnimalPicker(resume=null){
    if(!isCreaturePage()||creatureBusy||animalSubmitting||connection.read_only_build)return;
    const version=epoch;
    dialog('自由生成生物','<div id="cm-loading" class="help">正在读取当前世界…</div>');
    const loading=document.getElementById('cm-loading'), panel=loading.closest('.dialog');
    const current=()=>panel.isConnected && isCreaturePage() && version===epoch;
    try{
      const source=await load('creatures',true);
      if(!current())return;
      if(!source?.ok||!source.world_session||!source.pid||source.creatures_error)
        throw Error(source?.error||source?.creatures_error||'请先进入存档并读取生物名单');
      const owner={pid:source.pid,world_session:source.world_session};
      const same=()=>current()&&samePetWorld(source,resources.creatures.value)&&!connection.read_only_build;
      const terrain=await invoke('get_ground_animal_map',owner);
      if(!current())return;
      if(!same()||!samePetWorld(source,terrain))throw Error(terrain?.error||'本局已切换，请刷新后重新选点');
      if(resume?.sphinxTarget){
        const target=resume.sphinxTarget,actual=terrain.catalog?.find(c=>c.id==='scorpio_sphinx')?.sphinx;
        if(resume.pid!==owner.pid||resume.id!==owner.world_session||actual?.serial!==target.serial||
          actual.col!==target.col||actual.row!==target.row)throw Error('未能确认原来的斯芬克斯，请刷新生物名单。');
        resume={pid:owner.pid,id:owner.world_session,width:terrain.width,height:terrain.height,
          idSelected:'scorpio_sphinx',ready:true,group:'boss',term:'',mode:'one'};
      }
      loading.outerHTML=window.CTWCreaturePicker.form();
      window.CTWCreaturePicker.mount({dialog:panel,owner,map:terrain,resume,invoke,current:same,notify:text=>toast(escape(text)),
        onDedicated:({type,key})=>{
          if(animalSubmitting||!same())return;
          const close=()=>panel.querySelector('[data-action="close-dialog"]')?.click();
          if(type==='dwarf'){
            const btn=document.querySelector('#main [data-action="spawn-dwarf"]');
            if(!btn||btn.disabled)return toast('当前无法生成居民，请先刷新名单。');
            close();requestDwarfSpawnDialog(btn,key);
          }else if(type==='pet'&&petTypeKnown(key)){
            close();petView.pendingKind=key;
            creatureChecks.clear();focusedCreature=null;dwarfSearch='';
            navigate('creatures','pets');
          }else if(type==='statue'){
            close();state.itemTab='库存';state.itemCategory='全部';state.itemSearch=key;
            itemFilter='';showEmptyInventory=true;
            const target=inventory().find(item=>itemId(item)===key);
            selectedItem=target?itemKey(target):null;
            navigate('items','');
          }
        },
        onBusy:active=>{animalSubmitting=active;const btn=document.getElementById('ground-animal-picker');if(btn)btn.disabled=active;},
        onDone:async reload=>{if(version!==epoch)return;if(reload){await openAnimalPicker(reload);return;}await load('creatures',true);}
      });
    }catch(e){
      if(!current())return;
      const message=String(e?.message||e);
      if(loading.isConnected)loading.textContent=message;
      else dialog('自由生成生物','<p class="help">'+escape(message)+'</p>');
    }
  }

  function paintCreatureBulk() {
    if (!isCreaturePage()) return;
    const isDwarf = state.creatureTab === '矮人';
    const bar = document.querySelector('.creature-toolbar');
    if (!bar) return;
    bar.querySelector('.chips').hidden = !isDwarf;
    const scope = bar.querySelector('[data-action="map-filter"]');
    scope.hidden=!isDwarf && !(categoryForTab() && (mapView.filter || resources.creatures.value?.creatures?.some(hasCreatureCell)));
    scope.classList.toggle('active', mapView.filter);
    const caption = mapView.filter ? '当前选区' : '整张地图';
    if (scope.textContent.trim() !== caption) scope.innerHTML = icon('map') + ' ' + caption;
    const care = document.querySelector('.creature-batch');
    if (care) care.hidden = !isDwarf || !!connection.read_only_build;
    const take=bar.closest('.panel')?.querySelector('[data-forge-selected]');
    if(take){
      take.hidden=isDwarf||!categoryForTab()||connection.build!==27594712;
      take.disabled=creatureBusy||!worldControlsWritable()||!creatureChecks.size;
    }
    const action = document.querySelector('[data-v2="creature-operations"]');
    if (action) {
      action.hidden=isDwarf||!!connection.read_only_build;
      action.disabled=creatureBusy||!!connection.read_only_build||!creatureChecks.size;
      text('[data-v2="creature-operations"]','批量操作（'+creatureChecks.size+'）');
    }
    const search = document.getElementById('dwarf-search');
    if (search) search.placeholder = isDwarf ? '搜索姓名或性别' : '搜索名称、ID、编号或坐标';
    const columns = isDwarf ? ['姓名', '生命值', '饱食度', '状态'] : ['名称 / ID', '生命值', '分类', '地图格'];
    document.querySelectorAll('.creature-table th').forEach((th, i) => {
      if (i && th.textContent !== columns[i-1]) th.textContent = columns[i-1];
    });
  }

  function selectedCreatures() {
    return visibleCreatures().filter(row => canSelectCreature(row) && creatureChecks.has(creatureKey(row)));
  }
  window.addEventListener('click', event => {
    if (!isCreaturePage() || !categoryForTab()) return;
    if (event.target.closest('[data-sphinx-manage]')) {
      event.preventDefault();event.stopImmediatePropagation();
      const row=visibleCreatures().find(item=>creatureKey(item)===focusedCreature);
      const source=resources.creatures.value;
      if(!isSphinx(row)||!source?.world_session)return toast('请刷新生物名单。');
      return openAnimalPicker({pid:source.pid,id:source.world_session,sphinxTarget:{serial:row.serial,col:row.col,row:row.row}});
    }
    if (event.target.closest('[data-locate-creature]')) {
      event.preventDefault();event.stopImmediatePropagation();
      return creatureMapAction(true);
    }
    const box = event.target.closest('[data-creature-entry-check],[data-creature-checkall]');
    if (!box) return;
    event.stopImmediatePropagation();
    for (const row of visibleCreatures()) {
      if (box.dataset.creatureEntryCheck && box.dataset.creatureEntryCheck !== row.entry) continue;
      if (canSelectCreature(row) && box.checked) creatureChecks.add(creatureKey(row));
      else creatureChecks.delete(creatureKey(row));
    }
    paintLists();
  }, true);

  window.addEventListener('click', event => {
    if (!isCreaturePage()) return;
    const row = event.target.closest('[data-creature-entry]');
    if (row && !event.target.closest('input')) {
      event.stopImmediatePropagation();
      const data = visibleCreatures().find(item => item.entry === row.dataset.creatureEntry);
      if (data) focusedCreature = creatureKey(data);
      paintLists();
      return;
    }
    if(event.target.closest('[data-forge-selected]')){
      event.preventDefault();event.stopImmediatePropagation();
      if(!categoryForTab()||creatureBusy||!worldControlsWritable()||connection.build!==27594712)return;
      const selection=selectedCreatures(), snap=resources.creatures.value;
      if(!selection.length||!snap||!snap.world_session)return toast('请刷新并勾选本局生物。');
      forgePanel.take(snap,selection);
      navigate('creatures','forge');return;
    }
    if (!event.target.closest('[data-v2="creature-operations"]')) return;
    event.preventDefault(); event.stopImmediatePropagation();
    const rows = selectedCreatures(), version = epoch, tab = state.creatureTab;
    if(connection.read_only_build)return;
    if (!categoryForTab() || !rows.length || creatureBusy) return;
    const openedRead = resources.creatures.value;
    const openedPid = openedRead?.pid;
    const openedWorldSession = openedRead?.world_session;
    if (!Number.isInteger(openedPid) || !/^[a-f0-9]{64}$/.test(openedWorldSession || '') ||
        !rows.every(row => typeof row.creature_token === 'string' && row.creature_token &&
          typeof row.object === 'string' && typeof row.vtable === 'string')) {
      toast('当前生物列表缺少本局身份，请先刷新后再试');
      return;
    }
    const openedSelection = rows.map(creatureKey);
    const special=rows.filter(row=>['altar_shaman','altar_shaman_mods','big_plant','scorpio_sphinx'].includes(row.species_id||row.id));
    dialog('确认生物批量操作', '<p>将以下 ' + rows.length + ' 个' + escape(tab)
       + '的生命值设为 0，此操作无法撤销。</p>'
      + (special.length?'<p class="help">包含 '+special.length+' 个特殊生物，归零可能触发死亡、掉落或场景变化。请核对下方名称和坐标。</p>':'')
      + '<div style="max-height:38vh;overflow:auto">'
      + rows.map(item => '<div class="detail-key"><span>' + escape(item.species_name||item.name) + ' · '
        + escape(hasCreatureCell(item) ? '地图格 '+creatureLocation(item)+' #'+item.serial : item.entry) + '</span><b>' + fixed(item.hp) + ' → 0</b></div>').join('')
      + '</div><div class="input-line" style="margin-top:16px">' + btn('取消', 'close-dialog')
      + '<button class="btn" data-confirm-creatures>确认归零</button></div>');
    const confirm = document.querySelector('[data-confirm-creatures]');
    confirm.onclick = async () => {
      if (creatureBusy || !confirm.isConnected) return;
      document.getElementById('overlay-root').replaceChildren();
      creatureBusy = true;
      paintCreatureBulk();
      try {
        await load('creatures', true);
        if (version!==epoch || !isCreaturePage() || tab!==state.creatureTab) return;
        const creatureRead = resources.creatures.value;
        if (creatureRead?.pid !== openedPid || creatureRead?.world_session !== openedWorldSession ||
            connection.pid !== openedPid)
          return toast('本局或生物列表已变化，请重新核对');
        if (JSON.stringify(openedSelection)!==JSON.stringify(selectedCreatures().map(creatureKey)))
          return toast('生物列表或选择已变化，请重新核对');
        // 提交完整对象摘要。Rust 端会在同一暂停帧内再次扫描并核对身份。
        const batchArgs = {
          pid: openedPid,
          world_session: openedWorldSession,
          creatures: rows.map(row => ({
            entry: row.entry, object: row.object, vtable: row.vtable,
            id: row.id, category: row.category, creature_token: row.creature_token
          }))
        };
        const result = await invoke('set_creature_health_batch', batchArgs);
        if (version !== epoch) return;
        if (!result?.ok || result.zeros !== rows.length || result.verified !== true ||
            result.pid !== openedPid || result.world_session !== openedWorldSession) {
          const detail = result?.failures?.[0]?.error || result?.error || '请刷新核对';
          throw new Error('已完成 ' + (result?.zeros || 0) + ' / ' + rows.length + '，' + detail);
        }
        creatureChecks.clear();
        toast('已完成 ' + result.zeros + ' 项');
      } catch (error) {
        if (version === epoch) reportIpc('set_creature_health_batch', error);
      } finally {
        creatureBusy = false;
        if (version === epoch) await load('creatures', true);
        paintLists();
      }
    };
  }, true);

  // 在最早的捕获阶段处理这些真实列表，避免旧设计稿的事件重画演示数组。
window.addEventListener('click', event => {
    const target = event.target;
    const portalRefresh = target.closest('[data-live-portals-refresh]');
    if (portalRefresh && state.page === 'magic' && state.v2View === 'portals') {
      event.preventDefault(); event.stopImmediatePropagation();
      document.querySelectorAll('[data-portal-seconds]').forEach(box=>delete box.dataset.draft);
      load('portals', true);
      return;
    }
    const portalConfirm = target.closest('[data-live-portal-close-confirm]');
    if (portalConfirm && portalClosePending !== null) {
      event.preventDefault(); event.stopImmediatePropagation();
      const objectAddr = portalClosePending;
      portalClosePending = null;
      document.getElementById('overlay-root').innerHTML = '';
      const expected=portalConfirm.listAtPrompt;
      const row=expected?.portals?.find(p=>String(p.object)===objectAddr);
      if(!portalStillPresent(expected,row)) return toast('当前魔法门已变化，请重新选择');
      runPortalCommand('close_portal', objectAddr, {},
        result => result.message || '已请求关闭传送门，游戏恢复运行后会清理对象');
      return;
    }
    const portalCloseAllConfirm = target.closest('[data-live-portal-close-all-confirm]');
    if (portalCloseAllConfirm && state.page === 'magic' && state.v2View === 'portals') {
      event.preventDefault(); event.stopImmediatePropagation();
      document.getElementById('overlay-root').innerHTML = '';
      runPortalCloseAll(portalCloseAllConfirm.listAtPrompt);
      return;
    }
    const portalCloseAll = target.closest('[data-live-portal-close-all]');
    if (portalCloseAll && state.page === 'magic' && state.v2View === 'portals') {
      event.preventDefault(); event.stopImmediatePropagation();
      if (portalBusy.size > 0) {
        toast('上一项魔法门操作仍在处理中，请稍后再操作');
        return;
      }
      const count = Array.isArray(resources.portals.value?.portals)
        ? resources.portals.value.portals.length : 0;
      if (!count) {
        toast('当前没有可关闭的魔法门');
        return;
      }
      dialog('关闭全部魔法门',
        `<p>将按当前列表逐个复核并关闭 ${count} 个魔法门，完成后重新读取列表。</p>` +
        '<button class="btn danger-outline" data-live-portal-close-all-confirm="1">确认关闭全部</button>');
      document.querySelector('[data-live-portal-close-all-confirm]').listAtPrompt=resources.portals.value;
      return;
    }
    const portalClose = target.closest('[data-live-portal-close]');
    if (portalClose && state.page === 'magic' && state.v2View === 'portals') {
      event.preventDefault(); event.stopImmediatePropagation();
      if (portalBusy.size > 0) {
        toast('上一项魔法门操作仍在处理中，请稍后再操作');
        return;
      }
      portalClosePending = portalClose.dataset.livePortalClose;
      const index=resources.portals.value?.portals?.findIndex(p=>String(p.object)===portalClosePending);
      if(!(index>=0)){portalClosePending=null;return toast('当前魔法门已变化，请重新选择');}
      const portal=resources.portals.value.portals[index];
      const location=Number.isInteger(portal.col)&&Number.isInteger(portal.row)?' · 地图格 ('+portal.col+', '+portal.row+')':'';
      dialog('关闭魔法传送门',
        '<p>将重新校验该对象并把倒计时置零，游戏恢复运行后会自行清理对象。此操作只针对选中的魔法门，不会结束红门事件。</p>' +
        '<p class="mono">魔法门 '+(index+1)+location+'</p>' +
        '<button class="btn danger-outline" data-live-portal-close-confirm="1">确认关闭</button>');
      document.querySelector('[data-live-portal-close-confirm]').listAtPrompt=resources.portals.value;
      return;
    }
    const portalSet = target.closest('[data-live-portal-set]');
    if (portalSet && state.page === 'magic' && state.v2View === 'portals') {
      event.preventDefault(); event.stopImmediatePropagation();
      const objectAddr = portalSet.dataset.livePortalSet;
      const input = document.querySelector(`[data-portal-seconds="${CSS.escape(objectAddr)}"]`);
      const seconds = Number(input?.value);
      if (!Number.isFinite(seconds) || seconds < 1) {
        toast('倒计时必须是不小于 1 秒的有效数字');
        return;
      }
      runPortalCommand('set_portal_timer', objectAddr, {seconds},
        result => `魔法门倒计时已设为 ${Math.floor(result.timer)} 秒`);
      return;
    }
    const portalAdd = target.closest('[data-live-portal-add]');
    if (portalAdd && state.page === 'magic' && state.v2View === 'portals') {
      event.preventDefault(); event.stopImmediatePropagation();
      runPortalCommand('add_portal_time', portalAdd.dataset.livePortalAdd, {seconds: 60},
        result => `魔法门已增加至 ${Math.floor(result.timer)} 秒`);
      return;
    }
    const portalLock = target.closest('[data-live-portal-lock]');
    if (portalLock && state.page === 'magic' && state.v2View === 'portals') {
      event.preventDefault(); event.stopImmediatePropagation();
      runPortalCommand('toggle_portal_lock', portalLock.dataset.livePortalLock, {},
        result => result.locked ? '已锁定魔法门倒计时' : '已解除魔法门倒计时锁定');
      return;
    }
    const row = target.closest('tr[data-dwarf],tr[data-item]');
    const button = target.closest('button');
    const refresh = button?.dataset.action === 'refresh';
    if (refresh && (activeResource() || mapActive())) {
      event.preventDefault(); event.stopImmediatePropagation();
      if (state.page === 'map') {mapRequested=true;mapPalette.refresh();}
      const review=state.page==='basics'&&!state.v2View&&xpUnconfirmed&&!xpBusy;
      const stamp=epoch, job=refreshActive(true);
      if(review)Promise.resolve(job).then(()=>{
        if(state.page==='basics'&&!state.v2View&&resources.basics.value)
          confirmXpRefresh(stamp,resources.xpControl.value,resources.basics.value);
      });
      return;
    }
    const recipeSourceButton=target.closest('[data-recipe-source]');
    if(recipeSourceButton && recipeActive()){
      event.preventDefault();event.stopImmediatePropagation();
      const source=recipeGridCache.data;
      if(recipeSavePending || !source?.ok || resources.recipes.loading)return;
      const options=recipeAlternatives(source), chosen=options[recipeSourceButton.dataset.recipeSource];
      if(!validGrid(chosen) || !validGrid(state.recipeGrid))return;
      const pickedAmount=alternativeAmount(source,recipeSourceButton.dataset.recipeSource);
      if(!Object.keys(options).some(k=>sameDraft(source,k,state.recipeGrid,recipeAmount()))){
        source.scratch=state.recipeGrid.slice();
        source.scratchAmount=recipeAmount();
      }
      state.recipeGrid=chosen.slice();
      recipeGridCache.amount=pickedAmount;
      paintRecipe();
      return;
    }
    // 配方编辑：选中格位
    const cellBtn = target.closest('[data-craft-cell]');
    if (cellBtn && state.page === 'items' && state.v2View === 'recipes') {
      event.preventDefault(); event.stopImmediatePropagation();
      state.recipeCell = Number(cellBtn.dataset.craftCell) || 0;
      paintRecipe();
      return;
    }
    const clearCell = target.closest('[data-v2="clear-recipe-cell"]');
    if (clearCell && state.page === 'items' && state.v2View === 'recipes') {
      event.preventDefault(); event.stopImmediatePropagation();
      if (state.recipeGrid && !recipeSavePending) {
        state.recipeGrid[state.recipeCell || 0] = '';
        paintRecipe();
      }
      return;
    }
    // 配方编辑：把材料填进选中格位
    const materialBtn = target.closest('[data-material-id]');
    if (materialBtn && state.page === 'items' && state.v2View === 'recipes') {
      event.preventDefault(); event.stopImmediatePropagation();
      if (!state.recipeGrid || recipeSavePending) return;
      const index = state.recipeCell || 0;
      const id = materialBtn.dataset.materialId || '';
      state.recipeGrid[index] = state.recipeGrid[index] === id ? '' : id;
      paintRecipe();
      return;
    }
    const syncBtn = target.closest('[data-v2="sync-recipe-file"]');
    if (syncBtn && recipeActive()) {
      event.preventDefault(); event.stopImmediatePropagation();
      confirmRecipeFile();
      return;
    }
    // 配方编辑：当前游戏里的配方单独保存。
    const runtimeSave = target.closest('[data-v2="save-runtime-recipe"]');
    if (runtimeSave && state.page === 'items' && state.v2View === 'recipes') {
      event.preventDefault(); event.stopImmediatePropagation();
      const name = state.recipeName;
      const original = recipeGridCache.data;
      const grid = state.recipeGrid?.slice(), amount=recipeAmount();
      if (recipeSavePending || resources.recipes.loading || !writableRecipe(original) || !canSendAmount(original,amount) ||
          connection.read_only_build || recipeGridCache.name !== name || !validGrid(grid)) return;
      const growth=recipeGrowth(original,grid);
      if (growth.error) return;
      recipeSavePending = true;
      paintRecipe();
      const request = {
        recipe_name: name,
        grid,
        expected_revision: original.revision
      };
      if(liveQuantityReady(original)&&amount!==original.liveCount)request.output_count=amount;
      if (Number.isInteger(original.pid)) request.expected_pid = original.pid;
      if (typeof original.world_session === 'string' && original.world_session)
        request.expected_world_session = original.world_session;
      invoke('save_recipe_grid', request).then(result => {
        if (!result?.ok) {
          reportIpc('save_recipe_grid', result?.error || '保存失败');
          return;
        }
        const growthFailed=growth.needed && (result.expanded!==true || result.capacity!==9);
        const wrongQuantity=liveQuantityReady(original)&&(result.output_count!==amount||
          result.output?.toLowerCase()!==original.product.toLowerCase());
        if(wrongQuantity || growthFailed || result.readback_ok!==true || result.pid!==original.pid || result.world_session!==original.world_session ||
            !result.revision || !sameRecipeGrid(grid,result.grid) ||
            result.recipe?.toLowerCase()!==original.id.toLowerCase()){
          reportIpc('save_recipe_grid','保存结果与本局或目标配方不符，请刷新后核对');
          return;
        }
        if (recipeGridCache.name === name && recipeGridCache.data === original) {
          clearIpcNotice('save_recipe_grid');
          recipeGridCache.data = { ...original, ...result, liveCount:liveQuantityReady(original)?amount:null };
          if (state.recipeGrid?.every((value, index) => value === grid[index])) {
            state.recipeGrid = result.grid.slice();
          }
        }
        if (typeof toast === 'function') toast(result.message || '已保存到本局');
      }).catch(error => reportIpc('save_recipe_grid', error)).finally(() => {
        recipeSavePending = false;
        paintRecipe();
      });
      return;
    }
    // 配方编辑：选中一条配方，中间九宫格跟着换
    const recipeOption = target.closest('[data-recipe-name]');
    if (recipeOption && state.page === 'items' && state.v2View === 'recipes') {
      event.preventDefault(); event.stopImmediatePropagation();
      if(recipeSavePending)return;
      recipePanel.key = recipeOption.dataset.recipeKey;
      paintRecipe();
      return;
    }
    const saveButton = target.closest('[data-live-slot],[data-snapshot-id],[data-save-confirm],[data-v2="refresh-saves"],[data-v2="backup-slot"],[data-v2="open-save-folder"],[data-v2="verify-snapshot"],[data-v2="compare-snapshot"],[data-v2="restore-snapshot"]');
    if (saveButton && state.page === 'saves' && !state.v2View) {
      event.preventDefault(); event.stopImmediatePropagation();
      saveAction(saveButton); return;
    }
    const offlineButton = target.closest('[data-offline-tab],[data-offline-item],[data-offline-select],[data-v2="refresh-offline"],[data-v2="prepare-offline"],[data-v2="confirm-offline"],[data-save-apply]');
    if (offlineButton && state.page === 'saves' && state.v2View === 'inventory') {
      event.preventDefault(); event.stopImmediatePropagation();
      offlineAction(offlineButton); return;
    }
    // 地图：点画布选中格子（设计稿按 184×100 算、方块名写死「石头」）
    const mapCanvasHit = target.closest('#map-canvas');
    if (mapCanvasHit && state.page === 'map' && !state.v2View) {
      event.preventDefault(); event.stopImmediatePropagation();
      const data = resources.map.value;
      if (!data || !data.ok) return;
      if (mapCanvasHit.skipClick) { mapCanvasHit.skipClick = false; return; }
      const cell = mapPoint(event,mapCanvasHit);
      if(cell){
        if(state.mapTool==='select'){
          finishPick({start:cell,operation:pickOperation(event),before:mapView.area,world:mapView.world_session},cell);
          return;
        }
        selectMapCells(cell);
        if(state.mapTool==='brush'&&mapWriteEnabled)frontEditor.place();
      }
      return;
    }
    // The design's refresh button only displays a toast. Refresh the actual
    // home-page resources and coalesce repeated clicks until they settle.
    if (state.page === 'world' && !state.v2View && target.closest('#main .heading-actions [data-action="refresh"]')) {
      event.preventDefault(); event.stopImmediatePropagation();
      if (pendingEffect || resources.patches.loading) return;
      const operation = pendingEffect = {};
      paintWorld();
      refreshActive(true).finally(() => {
        if (pendingEffect === operation) {
          pendingEffect = null;
          paintWorld();
        }
      });
      return;
    }
    const visibilitySwitch = target.closest('[data-map-visibility]');
    if (visibilitySwitch && mapActive()) {
      event.preventDefault(); event.stopImmediatePropagation();
      if (!visibilitySwitch.disabled && sceneVisibility(resources.map.value) != null)
        updateWorldEffect('reveal_map', '临时全图可见');
      return;
    }
    const patchSwitch = target.closest('.live-world .toggle-row .switch');
    if (patchSwitch && state.page === 'world' && !state.v2View) {
      event.preventDefault(); event.stopImmediatePropagation();
      const label = patchSwitch.getAttribute('aria-label');
      const limitKey = patchSwitch.closest('.toggle-row').dataset.limitKey;
      if (limitKey) {
        if (!patchSwitch.disabled && SPELL_LIMIT_KEYS.has(limitKey)) updateSpellLimit(limitKey, label);
        return;
      }
      const key = PATCH_BY_LABEL[label];
      if (!patchSwitch.disabled && key && patchSwitch.dataset.patchKey === key)
        updateWorldEffect(key, label);
      return;
    }
    // 魔法卡片：选中后右栏换参数表
    const spellCard = target.closest('[data-spell-index]');
    if (spellCard && state.page === 'magic') {
      event.preventDefault(); event.stopImmediatePropagation();
      state.spellIndex = Number(spellCard.dataset.spellIndex) || 0;
      paintMagic();
      return;
    }
    // 科技树节点：选中后右栏跟着变
    const neighbor=target.closest('[data-tech-neighbor],[data-tech-context]');
    if (neighbor && techPage()) {
      event.preventDefault();event.stopImmediatePropagation();
      const idx=Number(neighbor.dataset.techNeighbor??neighbor.dataset.techContext);
      const grid=document.querySelector('.tech-tree-grid');
      if(!grid.techModel?.nodes[idx])return;
      if(liveTech())state.techNodeIndex=idx;else techFileIndex=idx;
      techStateSelection=null;
      document.getElementById('tech-filter').value='';
      paintTech();paintTechSide();
      techBoard.show(grid,idx,true);
      return;
    }
    const techCard = target.closest('[data-tech-node]');
    if (techCard && state.page === 'items' && state.v2View === 'tech') {
      event.preventDefault(); event.stopImmediatePropagation();
      if (!liveTech()) {
        techFileIndex=Number(techCard.dataset.techNode);
        paintTechSide();return;
      }
      state.techNodeIndex = Number(techCard.dataset.techNode) || 0;
      techStateSelection = null;
      paintTechSide();
      return;
    }
    const techStateButton = target.closest('[data-tech-state]');
    if (techStateButton && state.page === 'items' && state.v2View === 'tech') {
      event.preventDefault(); event.stopImmediatePropagation();
      if (!techBusy && liveTech() && techMatches.length) {
        techStateSelection = Number(techStateButton.dataset.techState);
        paintTechSide();
      }
      return;
    }
    const applyTech = target.closest('[data-v2="apply-tech-node"]');
    if (applyTech && state.page === 'items' && state.v2View === 'tech') {
      event.preventDefault(); event.stopImmediatePropagation();
      if (techBusy || !liveTech() || !techMatches.length || resources.tech.loading) return;
      const data = resources.tech.value;
      const node = data?.nodes?.[state.techNodeIndex || 0];
      const desired = techStateSelection === null ? node?.state : techStateSelection;
      if (libraryIndex(node)>=0||nodeLibraryBusy)return;
      if (!node || techDetail.key!==node.id || !techDetail.value || !Number.isInteger(desired)) {
        toast('节点详情尚未读取完成');
        return;
      }
      if (desired === node.state) {
        toast('节点已经是目标状态');
        return;
      }
      techBusy = true;
      paintTechSide();
      const request = {node_id: node.id, state: desired};
       if (Number.isInteger(data.pid)) request.expected_pid = data.pid;
       if (typeof data.world_session === 'string' && data.world_session) request.expected_world_session = data.world_session;
       if (typeof data.tree_key === 'string' && data.tree_key) request.expected_tree_key = data.tree_key;
      invoke('set_tech_node_state', request).then(result => {
        if (!result?.ok) throw new Error(result?.error || '科技节点写入失败');
        toast(result.message || `已更新 ${node.title || node.id}`);
        techStateSelection = null;
        techDetail = {key: '', value: null, loading: false, error: ''};
        load('tech', true);
      }).catch(error => reportIpc('set_tech_node_state', error))
        .finally(() => { techBusy = false; paintTechSide(); });
      return;
    }
    const completeTech = target.closest('[data-v2="complete-tech"]');
    if (completeTech && state.page === 'items' && state.v2View === 'tech') {
      event.preventDefault(); event.stopImmediatePropagation();
      if (techBusy || !liveTech() || resources.tech.loading) return;
      const request=techBatchSource();
      if(!request)return;
      dialog('完成全部科技', '<p class="help">将逐项完成本局全部科技。节点状态变化时会停止，已完成的节点保留。</p>' +
        '<div class="inline-note" style="margin-top:13px">执行前请确认当前存档可恢复，结果会按节点返回。</div>' +
        '<button class="btn primary" data-live-complete-tech-confirm>确认全部范围</button>');
      const confirm=document.querySelector('[data-live-complete-tech-confirm]');
      if(confirm)techConfirmations.set(confirm,{request,version:epoch,stamp:techIdentity(resources.tech.value)});
      return;
    }
    const completeConfirm = target.closest('[data-live-complete-tech-confirm]');
    if (completeConfirm && state.page === 'items' && state.v2View === 'tech') {
      event.preventDefault(); event.stopImmediatePropagation();
      document.getElementById('overlay-root').innerHTML = '';
      const captured=techConfirmations.get(completeConfirm);
      techConfirmations.delete(completeConfirm);
      if (techBusy || !liveTech() || resources.tech.loading) return;
      if (!captured || captured.version!==epoch || !techBatchSource() ||
          captured.stamp!==techIdentity(resources.tech.value))return toast('世界或科技进度已变化，请重新确认');
      techBusy = true;
      paintTechSide();
      const {request,version}=captured;
      invoke('unlock_all_technology',request).then(result => {
        if(version!==epoch || resources.tech.value?.world_session!==request.expected_world_session)return;
        if (result?.protocol_error || (!result?.ok && !Array.isArray(result?.failed)))
          throw new Error(result?.error || '全部科技写入失败');
        if(result.pid!==request.expected_pid || result.world_session!==request.expected_world_session ||
           result.tree_key!==request.expected_tree_key)throw new Error('科技操作的返回记录不符，请刷新后核对');
        const failed = Array.isArray(result.failed) ? result.failed.length : 0;
        const changed = Number.isInteger(result.changed) ? result.changed : 0;
        const already = Number.isInteger(result.already_done_count) ? result.already_done_count : 0;
        const pending = Number.isInteger(result.pending_count) ? result.pending_count : changed + failed;
        toast(failed || result.unprocessed?.length
          ? `已完成 ${changed} 个，已跳过 ${already} 个，${failed} 个失败，${result.unprocessed?.length || 0} 个未处理`
          : `已完成 ${changed} 个，已跳过 ${already} 个，共 ${pending} 个待处理`);
        techDetail = {key: '', value: null, loading: false, error: ''};
        return load('tech', true);
      }).catch(error => {
        if (version!==epoch) return;
        reportIpc('unlock_all_technology', error);
        return load('tech',true);
      })
        .finally(() => { techBusy = false; paintTechSide(); });
      return;
    }
    const pageButton = target.closest('[data-item-page]');
    if (pageButton && isItemPage()) {
      event.preventDefault(); event.stopImmediatePropagation();
      turnItemPage(pageButton.dataset.itemPage);
      return;
    }
    // 物品页分类标签：切换筛选
    const categoryTab = target.closest('[data-category]');
    if (categoryTab && isItemPage()) {
      event.preventDefault(); event.stopImmediatePropagation();
      state.itemCategory = categoryTab.dataset.category || '全部';
      paintLists();
      return;
    }
    if (isItemPage() && target.closest('[data-clear-checked],[data-action="apply-bulk"]')) {
      event.preventDefault(); event.stopImmediatePropagation();
      if (target.closest('[data-clear-checked]')) {
        itemChecks.clear();
        if (itemFilter === 'checked') itemFilter = '';
        paintLists();
      } else reviewItemBatch();
      return;
    }
    const applyItem = target.closest('[data-action="apply-item"]');
    const lockItem = target.closest('.toggle-row .switch[aria-label="锁定数量"]');
    if ((applyItem || lockItem) && isItemPage()) {
      event.preventDefault(); event.stopImmediatePropagation();
      void requestStockRow(selected(selectedItem,inventory(),itemKey),!!lockItem);
      return;
    }
    // 快捷加量按钮：把增量加到目标数量输入框
    const increment=target.closest('[data-copy-increment]');
    if(increment&&isItemPage()&&connection.read_only_build){
      event.preventDefault();event.stopImmediatePropagation();
      const input=document.getElementById('item-amount'),next=input?.valueAsNumber+Number(increment.dataset.copyIncrement);
      if(!Number.isInteger(next)||input.valueAsNumber<0||next>2000000000)return toast('增量将超出 0 至 20 亿的整数范围');
      input.value=String(next);return;
    }
    const addChip = target.closest('[data-item-add]');
    if (addChip && isItemPage()) {
      event.preventDefault(); event.stopImmediatePropagation();
      const input = document.getElementById('item-amount');
      if (!input) return;
      const row=selected(selectedItem,inventory(),itemKey);
      const current=input.value.trim()==='' ? row?.qty : input.valueAsNumber;
      const delta=Number(addChip.dataset.itemAdd);
      if(input.disabled || !stockRowReady(row))return;
      if(!Number.isInteger(current)||current<0||current>99999||!Number.isSafeInteger(delta)||delta<0)
        return toast('请输入 0 至 99999 的整数');
      input.value=String(Math.min(99999,current+delta));
      input.dispatchEvent(new Event('input',{bubbles:true}));
      return;
    }
    const reentry = target.closest('[data-reentry-entry]');
    if (reentry) {
      event.preventDefault(); event.stopImmediatePropagation();
      const id = Number(reentry.dataset.reentryEntry);
      const row=historyRowsCache.rows?.find(r=>r.id===id);
      if (!connection.connected || !row || !['pending','mismatch'].includes(logStatus(row)[1]) ||
          logUI.busy || reentry.disabled) return;
      const session=epoch;
      logUI.busy=true;
      paintHistory();
      invoke('confirm_runtime_operation_reentry', {operation_id:id}).then(result => {
        if (session!==epoch) return;
        if (result?.operation_id!=null && result.operation_id!==id) throw new Error('返回的操作编号不一致，请刷新');
        logUI.notice=result?.message || result?.error || (result?.ok?'重进复核一致':'无法复核');
        if (typeof toast==='function') toast(logUI.notice);
      }).catch(error => {
        if (session!==epoch) return;
        logUI.notice=String(error.message||error);
        reportIpc('confirm_runtime_operation_reentry',error);
      }).finally(()=>{
        logUI.busy=false;
        reloadLog();
        paintHistory();
      });
      return;
    }
    // 「最近更改」面板里每条的撤销按钮
    const entryUndo = target.closest('[data-undo-entry]');
    if (entryUndo) {
      event.preventDefault(); event.stopImmediatePropagation();
      const id = Number(entryUndo.dataset.undoEntry);
      const row=historyRowsCache.rows?.find(r=>r.id===id);
      if (entryUndo.disabled || !canHistoryChange(row) || !row.undoable) return;
      logUI.busy=true;paintHistory();
      invoke('undo_operation', { id }).then(result => {
        if (result && result.ok) {
          if (typeof toast === 'function') toast('已撤销');
          historyRowsCache.at = 0;
          invalidate('已撤销');
          refreshActive(true);
        } else {
          reportIpc('undo_operation', result?.error || '撤销失败');
        }
      }).catch(error => reportIpc('undo_operation', error))
        .finally(()=>{logUI.busy=false;paintHistory();});
      return;
    }
    // 底栏撤销/重做：用历史里记录的载荷还原
    const undoButton = target.closest('footer [data-action="undo"],footer [data-action="redo"]');
    if (undoButton) {
      event.preventDefault(); event.stopImmediatePropagation();
      const isUndo = undoButton.dataset.action === 'undo';
      const entry = resources.history.value?.[isUndo ? 'undo' : 'redo'];
      if (!entry) {
        if (typeof toast === 'function') toast(isUndo ? '没有可撤销的操作' : '没有可重做的操作');
        return;
      }
      if (undoButton.disabled || !canHistoryChange(entry)) return;
      logUI.busy=true;paintHistory();
      invoke(isUndo ? 'undo_operation' : 'redo_operation', { id: entry.id }).then(result => {
        if (result && result.ok) {
          if (typeof toast === 'function') toast((isUndo ? '已撤销：' : '已重做：') + entry.title);
          historyRowsCache.at = 0;
          invalidate('已' + (isUndo ? '撤销' : '重做'));
          refreshActive(true);
        } else {
          reportIpc(isUndo ? 'undo_operation' : 'redo_operation', result?.error || '操作失败');
        }
      }).catch(error => reportIpc(isUndo ? 'undo_operation' : 'redo_operation', error))
        .finally(()=>{logUI.busy=false;paintHistory();});
      return;
    }
    const goldAction=target.closest('[data-add-gold],[data-action="apply-gold"],[data-action="restore-gold"]');
    if (goldAction && state.page==='basics' && !state.v2View) {
      event.preventDefault(); event.stopImmediatePropagation();
      const field=document.getElementById('gold-target'), mode=document.getElementById('gold-mode');
      const r=resources.basics.value;
      if (!field || goldApplying || goldBusy || goldAction.disabled || !liveWorld(r) || !goldValid(r.gold)) return;
      if (field.dataset.draft && (field.dataset.draft!==String(epoch) || field.dataset.world!==r.world_session ||
          field.dataset.balance!==String(r.gold))) {
        paintNumbers();
        return toast('本局或余额已变化，请重新填写');
      }
      const chip=goldAction.dataset.addGold;
      if (chip) {
        const operation=chip==='double'?'multiply':'add';
        const value=chip==='double'?2:Number(chip);
        const after=goldAmount(r.gold,operation,value);
        if (!goldValid(after)) return toast('请输入 0 到 20 亿的整数');
        submitGold('basics','gold_apply_operation',{operation,value,expected:r.gold},
          result=>result.before===r.gold && result.after===after,
          result=>toast('金币 '+integer(result.before)+' → '+integer(result.after)));
        return;
      }
      const restore=goldAction.dataset.action==='restore-gold';
      const operation=restore?'restore':mode.value, value=restore?r.gold_restore:field.valueAsNumber;
      const after=restore?value:goldAmount(r.gold,operation,value);
      if (!goldValid(after) || (restore && goldAction.hidden)) return toast('请检查金币数量或倍率，数量需为整数');
      submitGold('basics','gold_apply_operation',{operation,value,expected:r.gold},
        result=>result.before===r.gold && result.after===after,
        result=>{
          delete field.dataset.draft;
          toast((restore?'金币已恢复至 ':'金币已更新为 ')+integer(result.after));
        });
      return;
    }
    const quickGold=target.closest('[data-action="quick-gold"]');
    if (quickGold) {
      event.preventDefault(); event.stopImmediatePropagation();
      if (quickGold.disabled || goldApplying || goldBusy || !connection.connected || connection.read_only_build) return;
      const key=state.page==='overview' || !liveWorld(resources.basics.value) ? 'gold' : 'basics';
      if (!liveWorld(resources[key].value)) return toast('请先刷新本局金币');
      submitGold(key,'add_gold',{delta:1000},
        r=>goldValid(r.before) && r.after===goldAmount(r.before,'add',1000),
        r=>toast('金币 '+integer(r.before)+' → '+integer(r.after)));
      return;
    }
    const goldQuick=target.closest('[data-v2-gold-quick],[data-v2="apply-gold-direct"]');
    if (goldQuick && goldPage()) {
      event.preventDefault(); event.stopImmediatePropagation();
      const r=resources.basics.value;
      if (goldQuick.disabled || goldBusy || goldApplying || !liveWorld(r) || !goldValid(r?.gold)) return;
      let operation='add', value;
      if (goldQuick.matches('[data-v2="apply-gold-direct"]')) {
        const input=document.getElementById('v2-gold-direct-target');
        if(!input||input.dataset.goldSource!==[epoch,r.pid,r.world_session,r.gold].join('/')){
          paintGoldRule();
          return toast('金币或世界已变化，请重新输入');
        }
        value=input.valueAsNumber;
        operation='set';
        if (!goldValid(value)) return toast('请输入 0 到 20 亿的整数');
      } else {
        const chip=goldQuick.dataset.v2GoldQuick;
        operation=chip==='double'?'multiply':'add';
        value=chip==='double'?2:Number(chip);
      }
      const after=goldAmount(r.gold,operation,value);
      if (!goldValid(after)) return toast('请输入 0 到 20 亿的整数');
      submitGold('basics','gold_apply_operation',{operation,value,expected:r.gold},
        result=>result.before===r.gold && result.after===after,
        result=>toast('金币 '+integer(result.before)+' → '+integer(result.after)));
      return;
    }
    const goldButton=target.closest('[data-v2="apply-gold-rule"],[data-v2="stop-gold-rule"],[data-v2="save-rule-profile"],[data-gold-preset]');
    if (goldButton && goldPage()) {
      event.preventDefault(); event.stopImmediatePropagation();
      if (goldBusy || goldButton.disabled) return;
      const {goldPreset,v2}=goldButton.dataset;
      if (goldPreset) return fillGold(resources.goldRule.value?.builtins?.[goldPreset]);
      if (v2==='save-rule-profile') return goldLibrary();
      const enabled=v2==='apply-gold-rule';
      const inputs=enabled?goldRuleInputs():{mode:'floor',floor:null,ceiling:null,fixed:null};
      if (!inputs) return toast('请填写 0 到 20 亿的整数，区间上限不能低于目标');
      submitGold('goldRule','set_gold_economy_rule',{enabled,...inputs},
        r=>r.kind==='gold' && r.enabled===enabled && (!enabled || Object.entries(inputs).every(([k,v])=>r.rule?.[k]===v)),
        ()=>toast(enabled?'规则已启用':'规则已停用'));
      return;
    }
    // 生物状态筛选：设计稿只有一个 chip，点一次换一个状态。
    // 只提供能从真实读数判定的三档；「空闲」没有可靠数据来源，不做。
    const statusChip = target.closest('[data-action="creature-filter"]');
    if (statusChip && isCreaturePage()) {
      event.preventDefault(); event.stopImmediatePropagation();
      const cycle = ['全部状态', '健康', '受伤', '饥饿'];
      const current = state.creatureStatus || '全部状态';
      const next = cycle[(cycle.indexOf(current) + 1) % cycle.length];
      state.creatureStatus = next;
      // render() 会用设计稿模板重建整页，chip 的文字会被重置成「全部状态」，
      // 所以必须等重建之后再设一次。
      render();
      const fresh = document.querySelector('[data-action="creature-filter"]');
      if (fresh) {
        fresh.textContent = next;
        fresh.classList.toggle('active', next !== '全部状态');
      }
      return;
    }
    // 金币 / 法力 / 经验三个资源锁。设计稿里有开关，原来点了没反应。
    const resourceLock = {
      '锁定金币数量': 'toggle_gold_lock',
      '锁定当前法力': 'toggle_mana_lock',
      '锁定经验数值': 'toggle_xp_lock'
    }[target.closest('.lock-strip .switch')?.getAttribute('aria-label') || ''];
    if (resourceLock) {
      const sw = target.closest('.lock-strip .switch');
      event.preventDefault(); event.stopImmediatePropagation();
      if (sw.disabled || connection.read_only_build || !connection.connected) return;
      if (resourceLock==='toggle_gold_lock') return toggleGoldLock();
      if (resourceLock==='toggle_mana_lock') return manaLock('mana');
      return xpLock();
    }
    // 计时锁定开关：锁定的是「当前值」，不是让用户再填一个数
    const lockSwitch = target.closest('.lock-strip .switch');
    if (lockSwitch && (state.page==='basics'||state.page==='world'&&state.v2View==='pandora')) {
      event.preventDefault(); event.stopImmediatePropagation();
      if (lockSwitch.disabled || connection.read_only_build || !connection.connected) return;
      const kind = LOCK_LABELS[lockSwitch.getAttribute('aria-label') || ''];
      if (!kind || (state.page==='world'&&kind!=='pandora')) return;
      if (kind==='game_time'&&dragging) return toast('请先松开时间滑块');
      const current=resources.locks.value?.locks?.[kind];
      if (typeof current?.enabled!=='boolean') return;
      if (kind==='mana_max') return manaLock(kind);
      const enabled=!current.enabled && !current.pending;
      let value = null;
      if (kind === 'game_time') value = resources.time.value?.current;
      else if (kind === 'game_speed') value = resources.time.value?.speed;
      else if (kind === 'countdown') value = resources.basics.value?.timer_seconds;
      if (enabled && kind!=='pandora' && !number(value)) return toast('当前值还没读到，无法锁定');
      const version=epoch;
      const command='set_timer_lock';
      const ctx=timerContext(resources.locks.value,timerSource(kind));
      if (!ctx || (kind==='pandora' && enabled && !resources.locks.value.pandora_supported)) return;
      lockSwitch.dataset.pending='1';
      lockSwitch.disabled=true;
      const job=setTimerLock(ctx,kind,enabled,value);
      job.then(result=>{
        if (version!==epoch || !worldCurrent(version,'locks',ctx)) return;
        if (!result?.ok) toast(result?.error || '锁定操作失败');
        else if (result.pending) toast('正在核对无盒倒计时，可再次点击取消');
      }).catch(error=>{if (version===epoch) reportIpc(command,error);}).finally(async()=>{
        if (version===epoch) await load('locks',true);
        delete lockSwitch.dataset.pending;
        paintLocks();paintTime();
        if(kind==='pandora'&&pandoraPage?.isConnected)paintPandora();
      });
      return;
    }
    if (isCreaturePage() && !categoryForTab() && target.matches('[data-creature-checkall]')) {
      event.stopImmediatePropagation();
      for (const input of document.querySelectorAll('[data-creature-check]')) {
        const d = dwarves()[Number(input.closest('[data-dwarf]').dataset.dwarf)];
        if (d) target.checked ? dwarfChecks.add(dwarfKey(d)) : dwarfChecks.delete(dwarfKey(d));
      }
      paintLists(); return;
    }
    if (isItemPage() && target.id === 'select-all-items') {
      event.stopImmediatePropagation();
      for (const { item } of inventoryPage().rows) target.checked ? itemChecks.add(itemKey(item)) : itemChecks.delete(itemKey(item));
      paintLists(); return;
    }
    if (!row || !(isCreaturePage() || isItemPage())) return;
    event.stopImmediatePropagation();
    if (row.dataset.dwarf !== undefined) {
      const d = dwarves()[Number(row.dataset.dwarf)];
      if (!d) return;
      if (target.matches('[data-creature-check]')) target.checked ? dwarfChecks.add(dwarfKey(d)) : dwarfChecks.delete(dwarfKey(d));
      else selectedDwarf = dwarfKey(d);
    } else {
      const item = inventory()[Number(row.dataset.item)];
      if (!item) return;
      if (target.matches('[data-check]')) target.checked ? itemChecks.add(itemKey(item)) : itemChecks.delete(itemKey(item));
      else selectedItem = itemKey(item);
    }
    paintLists();
  }, true);
  window.addEventListener('input', event => {
    if (event.target.id === 'dwarf-search' && isCreaturePage()) {
      event.stopImmediatePropagation();
      dwarfSearch = event.target.value;
      paintLists();
    }
    if (event.target.id === 'item-search' && isItemPage()) {
      event.stopImmediatePropagation();
      state.itemSearch = event.target.value;
      paintLists();
    }
  }, true);
  window.addEventListener('keydown', event => {
    if (event.key === 'Enter' && event.target.id === 'item-page' && isItemPage()) {
      event.preventDefault(); event.stopImmediatePropagation();
      turnItemPage('go');
      return;
    }
    if ((event.key === 'Enter' || event.key === ' ') &&
        event.target.matches('tr[data-dwarf],tr[data-item],tr[data-creature-entry]') && (isCreaturePage() || isItemPage())) {
      event.preventDefault(); event.stopImmediatePropagation(); event.target.click();
    }
  }, true);

  /* 「最近更改」面板：设计稿用 state.history 渲染假条目（已被清空）。
     这里覆盖 historyRows，改成读真实历史；内容只来自缓存，不逐帧改 DOM。 */
  const logUI={query:'',filter:'',notice:'',busy:false,exporting:false};
  const logFlags={
    unverified:['原存档或对象未确认','unverified'],
    pending_reentry:['待重进复核','pending'],undo_pending_reentry:['撤销待复核','pending'],
    reentry_confirmed:['复核一致','confirmed'],reentry_mismatch:['复核不一致','mismatch']
  };
  function canHistoryChange(row) {
    return !!row && !row.previous_session && !logUI.busy && connection.connected &&
      (!connection.read_only_build || (row.kind==='name' && row.scope!=='runtime'));
  }
  function logStatus(row) {
    return logFlags[row.verification_state] || [row.redoable?'已撤销':'已记录','recorded'];
  }
  function paintLog() {
    const body=document.getElementById('log-body');
    if (!body) return;
    const cache=historyRowsCache;
    const rows=cache.rows||[];
    const input=document.getElementById('log-search');
    const filter=document.getElementById('log-filter');
    if (input.value!==logUI.query) input.value=logUI.query;
    if (filter.value!==logUI.filter) filter.value=logUI.filter;
    const q=logUI.query.trim().toLowerCase();
    const shown=rows.filter(row=>{
      const [name,status]=logStatus(row);
      const selected=logUI.filter==='undo'?row.undoable:logUI.filter==='redo'?row.redoable:
        logUI.filter==='previous'?row.previous_session===true:!logUI.filter || status===logUI.filter;
      return selected && [row.kind,row.title,row.before,row.after,name].join(' ').toLowerCase().includes(q);
    });
    const pending=rows.filter(row=>logStatus(row)[1]==='pending').length;
    const prior=rows.filter(row=>row.previous_session).length;
    const session=resources.history.value;
    text('#log-count',shown.length+' / '+rows.length+' 条 · '+pending+' 条待复核');
    text('#log-note',cache.error || cache.warning || logUI.notice || (prior?'以前会话的 '+prior+' 条记录仅供复核，不能撤销或重做。请确认进入原存档。':connection.read_only_build?'只读模式下可查看记录、导出和复核。':
      connection.connected?'复核一致仅表示当前读数与目标相符。':'连接游戏后可复核，已保留本次会话的记录。'));
    const redo=document.querySelector('[data-log-redo]');
    redo.disabled=!session?.ok || !canHistoryChange(session.redo) ||
      !rows.some(r=>r.redoable && r.id===session.redo?.id);
    redo.title=redo.disabled?'当前没有可用的重做操作':session.redo.title;
    document.querySelector('[data-log-export]').disabled=logUI.exporting || !rows.length || !!cache.error;
    const empty=cache.error?'记录暂不可用，请刷新':!cache.rows?'正在读取记录…':!rows.length?'本次会话暂无修改':'没有符合条件的记录';
    const html=shown.map(row=>{
      const [state,style]=logStatus(row);
      const id=row.id, info=row.review;
      const scope=row.previous_session?'以前会话 · 仅复核':row.scope==='runtime'?'游戏内操作':row.kind==='name'?'本地昵称':'本次会话';
      const at=new Date(row.at_ms);
      const date=at.toLocaleTimeString('zh-CN',{hour12:false});
      const day=row.previous_session?'<small>'+escape(at.toLocaleDateString('zh-CN'))+'</small>':'';
      const summary=info?(info.was_undo?'撤销后':'操作后')+' · '+info.different+' / '+info.checked+' 项不同':'';
      const action=(style==='pending'||style==='mismatch')?
        `<button class="btn small soft" data-reentry-entry="${id}" ${!connection.connected||logUI.busy?'disabled':''}>${style==='mismatch'?'重新复核':'重进复核'}</button>`:'';
      const review=info?`<button class="textbtn" data-log-details="${id}">明细</button>`:'';
      const undo=row.undoable&&!row.previous_session?`<button class="textbtn" data-undo-entry="${id}" ${canHistoryChange(row)?'':'disabled'}>撤销</button>`:'';
      return `<tr data-log-row="${id}"><td class="mono">${escape(date)}${day}</td>
        <td><b>${escape(row.title)}</b><small>${scope}</small></td>
        <td>${escape(row.before)} → ${escape(row.after)}</td>
        <td class="log-${style}">${state}${summary?'<small>'+escape(summary)+'</small>':''}</td>
        <td><div class="log-actions">${review+action+undo||'<span class="help">仅记录</span>'}</div></td></tr>`;
    }).join('');
    setHtml(body,html||`<tr><td colspan="5" class="empty-state">${escape(empty)}</td></tr>`);
  }

  async function showLogDetails(id) {
    const row=historyRowsCache.rows?.find(r=>r.id===id);
    if (!row?.review) return;
    const marker=JSON.stringify(row.review);
    dialog('复核明细','<section class="log-comparison">正在读取明细…</section>');
    const host=document.querySelector('.log-comparison');
    try {
      const result=await invoke('get_operation_review',{operation_id:id});
      if (!host.isConnected) return;
      const items=result?.comparisons;
      const current=historyRowsCache.rows?.find(r=>r.id===id);
      if (!result?.ok || result.entry?.id!==id || marker!==JSON.stringify(result.entry.review)
          || marker!==JSON.stringify(current?.review) || !Array.isArray(items) ||
          items.length!==row.review.checked || items.filter(r=>r.matched===false).length!==row.review.different ||
          !items.every(r=>r && typeof r.label==='string' && typeof r.matched==='boolean' &&
             Number.isFinite(r.expected) && (r.actual===null || Number.isFinite(r.actual))))
        throw new Error(result?.error || '复核结果已变化或不完整，请刷新记录');
      const diff=row.review.different;
      host.innerHTML=`<h4>${escape(row.title)} · ${row.review.was_undo?'撤销后':'操作后'}</h4>
        <div class="row-between"><span>核对 ${items.length} 项 · ${diff} 项不同</span>
        <label><input type="checkbox" data-log-diff ${diff?'checked':'disabled'}> 只看差异</label></div>
        <div class="log-table"><table class="v2-table"><thead><tr><th>核对项</th><th>预期值</th><th>读回值</th><th>结果</th></tr></thead><tbody></tbody></table></div>
        <p class="help">${escape(new Date(row.review.at_ms).toLocaleString('zh-CN',{hour12:false}))} · 请确认复核时进入的是原存档。</p>`;
      const filter=host.querySelector('[data-log-diff]');
      const show=()=>setHtml(host.querySelector('tbody'),items.filter(r=>!filter.checked||!r.matched).map(r=>
        `<tr><td>${escape(r.label)}</td><td>${escape(r.expected)}</td><td>${r.actual===null?'未读到':escape(r.actual)}</td><td class="${r.matched?'log-confirmed':'log-mismatch'}">${r.matched?'一致':'不同'}</td></tr>`).join(''));
      filter.onchange=show;
      show();
    } catch(error) {if(host.isConnected) host.textContent=String(error.message||error);}
  }

  function reloadLog() {
    historyRowsCache.at=0;
    ensureHistoryRows();
    load('history',true);
  }

  window.addEventListener('input',e=>{
    if (e.target.id==='log-search') {logUI.query=e.target.value;paintLog();}
  },true);
  window.addEventListener('change',e=>{
    if (e.target.id==='log-filter') {logUI.filter=e.target.value;paintLog();}
  },true);
  window.addEventListener('click',async e=>{
    const b=e.target.closest('[data-log-export],[data-log-refresh],[data-log-details],[data-log-redo]');
    if (!b) return;
    e.preventDefault();e.stopImmediatePropagation();
    if (b.disabled) return;
    if (b.hasAttribute('data-log-refresh')) {logUI.notice='';return reloadLog();}
    if (b.hasAttribute('data-log-details')) return showLogDetails(Number(b.dataset.logDetails));
    if (b.hasAttribute('data-log-redo')) return document.querySelector('footer [data-action="redo"]')?.click();
    if (logUI.exporting) return;
    logUI.exporting=true;paintLog();
    try {
      const result=await invoke('export_operation_history');
      if (!result?.ok || !result.path || !Number.isInteger(result.count)) throw new Error(result?.error||'导出失败');
      logUI.notice='已导出 '+result.count+' 条记录 · '+result.path;
    } catch(error) {logUI.notice='导出失败 · '+String(error.message||error);}
    finally {logUI.exporting=false;paintLog();}
  },true);

  const historyRowsCache = { rows: null, at: 0, signature: null, version:0, error:"", warning:"" };
  function historyRowsLive() {
    const rows = historyRowsCache.rows;
    if (!rows || !rows.length) {
      return '<div class="empty-state" style="padding:8px 0">'+escape(historyRowsCache.error||'本次会话暂无修改')+'</div>';
    }
    return rows.slice(0, 4).map(row => {
      let time = '—';
      try {
        time = new Date(row.at_ms).toLocaleTimeString('zh-CN', { hour12: false });
      } catch (ignored) {}
      const change = row.before === row.after
        ? escape(row.after)
        : escape(row.before) + ' → ' + escape(row.after);
      const undo = row.undoable && !row.previous_session
        ? `<button data-undo-entry="${row.id}">撤销</button>` : '';
      const verification = row.verification_state === 'pending_reentry' ||
        row.verification_state === 'undo_pending_reentry'
        ? `<button data-reentry-entry="${row.id}">重进复核</button>`
        : row.verification_state === 'reentry_confirmed'
          ? '<span class="tiny-state">已复核</span>'
          : row.verification_state === 'reentry_mismatch'
            ? '<span class="tiny-state">复核不一致</span>' : '';
      return `<div class="entry"><time>${time}</time>` +
        `<span class="entry-title">${row.previous_session?'以前 · ':''}${escape(row.title)}</span>` +
        `<span class="change">${change}</span>${verification}${undo}</div>`;
    }).join('');
  }

  /* 操作历史每次刷新都会读一遍。原来无论有没有变化都整页 render()，
     结果每两三秒把 #main 整个重建一次：焦点、正在输入的值、滚动位置全丢。
     只有历史真的变了才重画。 */
  function historySignature(rows) {
    return (rows || []).map(row => [
      row.id, row.kind, row.scope, row.title, row.before, row.after, row.undoable, row.redoable,
      row.verification_state,row.previous_session,row.at_ms,JSON.stringify(row.review)
    ].join(':')).join('|');
  }

  function ensureHistoryRows() {
    if (Date.now() - historyRowsCache.at < 2000) return;
    historyRowsCache.at = Date.now();
    const version=++historyRowsCache.version;
    const changed=()=>{
      const recent=document.querySelector('.overview-bottom .history-list');
      if (recent) setHtml(recent,historyRowsLive());
      paintHistory();
    };
    invoke('get_operation_history').then(result => {
      if (version!==historyRowsCache.version) return;
      const rows=result?.history;
      if (!result?.ok || !Array.isArray(rows) || rows.length>40 || !rows.every(row=>Number.isSafeInteger(row?.id) && row.id>0) ||
          new Set(rows.map(r=>r.id)).size!==rows.length) throw new Error(result?.error||'操作记录不完整');
      const next=historySignature(rows);
      const warning=result.journal_warning||'';
      if (historyRowsCache.signature===next && !historyRowsCache.error && historyRowsCache.warning===warning) return;
      historyRowsCache.warning=warning;
      historyRowsCache.error='';
      historyRowsCache.signature=next;
      historyRowsCache.rows=rows;
      changed();
    }).catch(error=>{
      if (version!==historyRowsCache.version) return;
      historyRowsCache.rows=null;
      historyRowsCache.signature=null;
      historyRowsCache.error=String(error.message||error);
      changed();
    });
  }

  creatureRows = creatureRowsLive;
  creatureInspector = creatureInspectorLive;
  itemTableRows = itemRowsLive;
  itemInspector = itemInspectorLive;
  historyRows = historyRowsLive;
  // Offer the first support below an unobstructed cell. Only an explicit
  // click on the ground shortcut changes the user's requested coordinate.
  function objectFloor(map,point,occupied){
    if(!validCell(map,point))return null;
    const {col,row}=point,width=map.width;
    for(let y=row;y<map.height;y++){
      const index=y*width+col;
      if(occupied.has(index))return null;
      if(map.front[index]!==65535)return y>row?y-1:null;
    }
    return null;
  }
  function objectLanding(map,point,occupied,kind){
    return canFall(kind)&&!fragile(kind)?objectFloor(map,point,occupied):null;
  }
  function objectCellProblem(map,cell,occupied,kind){
    if(!validCell(map,cell))return '越界';
    const index=cell.row*map.width+cell.col;
    if(occupied.has(index))return '已有对象';
    if(map.front[index]!==65535)return '有前景方块';
    if(fragile(kind)){
      const below=map.front[index+map.width];
      if(!Number.isInteger(below)||below<0||below>=65535)
        return '下方没有实心支撑，陷阱下落会损坏，请选择紧贴地面的空格';
    }
    return '';
  }
  function placementTools(){
    return '<div id="entity-placement"><div class="entity-maps"><canvas tabindex="0" data-placement-map aria-label="全图选点，方向键微调"></canvas>'+
      '<canvas tabindex="0" data-placement-zoom aria-label="局部选格，方向键微调"></canvas></div>'+
      '<div class="row-between help"><span data-placement-note role="status"></span><span class="entity-adjust">'+
      '<button type="button" class="textbtn" data-placement-up disabled>上移一格</button>'+
      '<button type="button" class="textbtn" data-placement-down disabled>下移一格</button>'+
      '<button type="button" class="textbtn" data-placement-ground hidden>贴地</button></span>'+
      '<span data-placement-hover class="mono"></span></div></div>';
  }
  function placementPreview(ctx,map){
    const popup=ctx.button.closest('.dialog');
    const panel=popup.querySelector('#entity-placement'),canvas=panel.querySelector('canvas');
    const note=panel.querySelector('[data-placement-note]'),pos=panel.querySelector('[data-placement-hover]');
    if(!ctx.copy)popup.classList.add('entity-place-dialog');
    const ground=panel.querySelector('[data-placement-ground]');
    const up=panel.querySelector('[data-placement-up]'),down=panel.querySelector('[data-placement-down]');
    const zoom=panel.querySelector('[data-placement-zoom]'),lens=zoom.getContext('2d');
    const x=popup.querySelector(ctx.copy?'[data-object-left]':'#entity-col');
    const y=popup.querySelector(ctx.copy?'[data-object-top]':'#entity-row');
    up.onclick=()=>choose(x.valueAsNumber,y.valueAsNumber-1);
    down.onclick=()=>choose(x.valueAsNumber,y.valueAsNumber+1);
    if(!sameObjectWorld(ctx.source,map)||!map?.ok||!Array.isArray(map.front)||
        map.width*map.height!==map.front.length||!map.width||!map.height||map.front.length>200000){
      panel.querySelector('.entity-maps').hidden=true;
      note.textContent='地图读数不完整，请关闭并重新读取。';
      ctx.button.disabled=true;
      return;
    }
    const {width:w,height:h}=map;
    x.max=String(w-1);y.max=String(h-1);
    const manager=ctx.manager,occupied=new Set(),numbered=ctx.isBatch||manager;
    const size=numbered?13:17,tile=numbered?32:20;
    let batch=null;
    zoom.width=zoom.height=size*tile;
    lens.imageSmoothingEnabled=false;
    let left=0,top=0,points=[];
    const base=document.createElement('canvas'),bg=base.getContext('2d'),pen=canvas.getContext('2d');
    base.width=w;base.height=h;
    const scale=Math.max(1,Math.min(32,Math.ceil(1000/w),Math.floor(1600/h)));
    canvas.width=scale*w;canvas.height=scale*h;
    pen.imageSmoothingEnabled=false;
    mapPalette.update(map);
    bg.fillStyle='#17282e';bg.fillRect(0,0,w,h);
    bg.drawImage(mapViewport.overview(map,'both',false),0,0,w,h);
    function loadOccupied(data){
      occupied.clear();
      for(const [col,row] of data.occupied_cells||[]){
        if(validCell(map,{col,row}))occupied.add(row*w+col);
      }
    }
    loadOccupied(ctx.source);
    let activeIndex=0,sourceKinds=[];
    const kindAt=i=>ctx.copy?sourceKinds[i]:ctx.kind;
    const problem=(cell,i=activeIndex)=>objectCellProblem(map,cell,occupied,kindAt(i));
    function detail(col,row,active,issues){
      const origin=(v,n)=>Math.min(Math.max(n-size,0),Math.max(0,v-(size>>1)));
      left=origin(col,w);top=origin(row,h);
      lens.fillStyle='#0e1316';lens.fillRect(0,0,zoom.width,zoom.height);
      const cols=Math.min(size,w),rows=Math.min(size,h);
      lens.drawImage(base,left,top,cols,rows,0,0,cols*tile,rows*tile);
      lens.strokeStyle='#0b13195e';lens.lineWidth=1;
      lens.beginPath();
      for(let i=0;i<=size;i++){
        lens.moveTo(i*tile+.5,0);lens.lineTo(i*tile+.5,zoom.height);
        lens.moveTo(0,i*tile+.5);lens.lineTo(zoom.width,i*tile+.5);
      }
      lens.stroke();
      for(let j=0;j<rows;j++)for(let i=0;i<cols;i++){
        if(!occupied.has((j+top)*w+i+left))continue;
        lens.fillStyle='#a1ddff';
        lens.fillRect(i*tile+4,j*tile+4,tile-8,tile-8);
      }
      if(manager)for(const [i,src] of ctx.copy().entries()){
        const px=(src.col-left)*tile,py=(src.row-top)*tile;
        lens.strokeStyle='#63eee4';lens.lineWidth=2.5;
        lens.strokeRect(px+1,py+1,tile-2,tile-2);
        lens.fillStyle='#16222d';lens.font='bold 19px sans-serif';
        lens.textAlign='center';lens.textBaseline='middle';
        lens.fillText(String(i+1),px+tile/2,py+tile/2+1);
      }
      for(const [i,cell] of points.entries()){
        if(!validCell(map,cell))continue;
        const px=(cell.col-left)*tile,py=(cell.row-top)*tile;
        lens.fillStyle=issues[i]?'#ff7168':'#ffce75';
        lens.fillRect(px+2,py+2,tile-4,tile-4);
        if(numbered){
          lens.fillStyle='#171b20';lens.font='bold 19px sans-serif';
          lens.textAlign='center';lens.textBaseline='middle';
          lens.fillText(String(i+1),px+tile/2,py+tile/2+1);
        }
        if(i===active){
          lens.strokeStyle='#fff';lens.lineWidth=batch?3:2;
          lens.strokeRect(px+1,py+1,tile-2,tile-2);
        }
      }
    }
    function paint(data){
      if(data)loadOccupied(data);
      pen.drawImage(base,0,0,canvas.width,canvas.height);
      const dot=Math.max(7,scale);
      for(const i of occupied){
        const px=(i%w+.5)*scale,py=(Math.floor(i/w)+.5)*scale;
        pen.fillStyle='#132732';pen.fillRect(px-dot/2-1,py-dot/2-1,dot+2,dot+2);
        pen.fillStyle='#a1ddff';pen.fillRect(px-dot/2,py-dot/2,dot,dot);
      }
      const args={col:x.valueAsNumber,row:y.valueAsNumber};
      const plan=batch?.plan()||manager?.shape();
      let message=plan?.message||'';
      points=[];
      if(plan)points=plan.points;
      else if(!Number.isSafeInteger(args.col)||!Number.isSafeInteger(args.row))message='请点选地图或填写整数坐标';
      else if(ctx.copy){
        const members=ctx.copy();
        const x0=Math.min(...members.map(o=>o.col)),y0=Math.min(...members.map(o=>o.row));
        points=members.map(o=>({col:args.col+o.col-x0,row:args.row+o.row-y0}));
        if(!points.length)message='请选择要复制的对象';
      }else points=[args];
      const active=plan?.active??0;
      activeIndex=active;
      if(ctx.copy)sourceKinds=ctx.copy().map(o=>ctx.kinds.get(o.id));
      const selected=plan?points[active]:args,canMove=validCell(map,selected)&&!plan?.editing&&!plan?.message;
      up.disabled=x.disabled||!canMove||selected.row===0;
      down.disabled=x.disabled||!canMove||selected.row===h-1;
      const issues=points.map(problem);
      const floors=points.map((cell,i)=>issues[i]?null:objectLanding(map,cell,occupied,kindAt(i)));
      // Reserve the whole drop path. A stationary object can be in that path
      // even when the two final coordinates would have been different.
      const reserved=new Map();
      for(const [i,cell] of points.entries()){
        if(issues[i])continue;
        const end=floors[i]??cell.row;
        for(let y=cell.row;y<=end;y++){
          const index=y*w+cell.col,other=reserved.get(index);
          if(other===undefined){reserved.set(index,i);continue;}
          const why=end===(floors[other]??points[other].row)?'可能落到同一格':'下落路径重叠';
          issues[other]=issues[i]=why;
          if(!message)message='第 '+(other+1)+'、'+(i+1)+' 点'+why+'，请分开';
        }
      }
      const focus=plan?.focus||manager?.lensFocus()||(validCell(map,selected)?selected:{col:Math.floor(w/2),row:Math.floor(h/2)});
      detail(focus.col,focus.row,active,issues);
      pen.lineWidth=Math.max(3,canvas.width/320,canvas.height/130);pen.strokeStyle='#dbe7f2d9';
      pen.strokeRect(left*scale,top*scale,Math.min(size,w)*scale,Math.min(size,h)*scale);
      if(manager)for(const src of ctx.copy()){
        const px=(src.col+.5)*scale,py=(src.row+.5)*scale;
        pen.strokeStyle='#64f7e5';pen.lineWidth=2.5;
        pen.beginPath();pen.arc(px,py,Math.max(8,scale*.64),0,Math.PI*2);pen.stroke();
      }
      for(const [i,cell] of points.entries()){
        const why=issues[i];
        if(why&&(!message||manager&&validCell(map,cell)&&message.startsWith('请为 ')))
          message=(numbered?'第 '+(i+1)+' 点 ':'')+'('+cell.col+', '+cell.row+') '+why;
        if(!validCell(map,cell))continue;
        const cx=(cell.col+.5)*scale,cy=(cell.row+.5)*scale,r=Math.max(batch?5:4,scale*.48);
        pen.fillStyle=why?'#ff7469':'#ffce75';
        pen.strokeStyle='#10161c';pen.lineWidth=1;
        pen.beginPath();pen.arc(cx,cy,r,0,Math.PI*2);pen.fill();pen.stroke();
      }
      if(numbered&&validCell(map,selected)){
        const dx=(selected.col+.5)*scale,dy=(selected.row+.5)*scale;
        pen.strokeStyle='#fff';pen.lineWidth=2.5;
        pen.beginPath();pen.arc(dx,dy,Math.max(8,scale*.65),0,Math.PI*2);pen.stroke();
      }
      const floor=floors[active];
      const slide=canMove&&(points.length===1||batch?.free()||manager?.separate())&&floor!=null&&floor>selected.row;
      ground.hidden=!slide;ground.disabled=x.disabled;
      if(slide)ground.textContent='贴地至 '+selected.col+', '+floor;
      ground.onclick=()=>{if(slide&&!x.disabled)choose(selected.col,floor);};
      const unsupported=floors.filter((y,i)=>canFall(kindAt(i))&&!fragile(kindAt(i))&&y!==points[i].row).length;
      const support=slide&&points.length===1?'下方为空，可能下落':
        unsupported?unsupported+' 处下方悬空，可能下落':
        points.every((p,i)=>canFall(kindAt(i))||fragile(kindAt(i)))?'下方有前景支撑':'按选定坐标放置';
      note.textContent=message||'已选 '+points.length+' 个落点 · '+support;
      note.toggleAttribute('data-invalid',!!message&&!message.startsWith('请选择')&&!message.startsWith('坐标已编辑'));
      // A risk acknowledgement belongs to the exact set of points the user saw.
      if(ctx.ack){
        const key=JSON.stringify([points,plan?.spacing,message]);
        if(key!==ctx.ackKey)ctx.ack.checked=false;
        ctx.ackKey=key;
        ctx.ack.disabled=x.disabled||!!message||!!plan?.editing;
      }
      const acknowledged=!ctx.ack||ctx.ack.checked;
      if(batch)batch.render(plan,issues,floors,message,acknowledged);
      else if(manager)manager.report(issues);
      else if(!ctx.copy&&!x.disabled)ctx.button.disabled=!!message||!acknowledged;
      return message||(!acknowledged?'请先阅读并确认操作提示':'');
    }
    function choose(col,row){
      if(x.disabled||entityUI.pending||!validCell(map,{col,row}))return;
      if(batch)return batch.move({col,row});
      if(manager)return manager.translateTo({col,row});
      x.value=col;y.value=row;
      if(ctx.copy)ctx.invalidate();
      else paint();
    }
    function cursor(event){
      if(event.currentTarget===canvas)return directorCell(event,canvas,map);
      const local=directorCell(event,zoom,{width:size,height:size});
      if(!local)return null;
      const col=left+local[0],row=top+local[1];
      return validCell(map,{col,row})?[col,row]:null;
    }
    function hover(event){
      const cell=cursor(event);
      if(!cell){pos.title='';pos.textContent=w+' × '+h;return;}
      const [col,row]=cell;
      const i=batch?.free()?points.findIndex(p=>p.col===col&&p.row===row):-1;
      const issue=problem({col,row});
      const hint=issue.includes('实心支撑')?'无支撑':issue;
      pos.title=issue;
      pos.textContent='('+col+', '+row+') '+(i>=0?'#'+(i+1)+' · 再点取消':hint||'可选');
    }
    for(const view of [canvas,zoom]){
      if(manager)view.addEventListener('contextmenu',event=>{
        event.preventDefault();
        const p=cursor(event);
        if(p&&!x.disabled){manager.pan({col:p[0],row:p[1]});paint();}
      });
      view.addEventListener('pointermove',hover);
      view.addEventListener('pointerleave',()=>{pos.title='';pos.textContent=w+' × '+h;});
      view.addEventListener('click',event=>{
        const point=cursor(event);
        if(!point||entityUI.pending)return;
        if(batch){batch.click({col:point[0],row:point[1]},view===zoom);hover(event);}
        else if(manager){
          const target={col:point[0],row:point[1]};
          manager.translateTo(target,view===zoom,!problem(target));
        }else choose(...point);
      });
      view.addEventListener('keydown',event=>{
        const offset={ArrowLeft:[-1,0],ArrowRight:[1,0],ArrowUp:[0,-1],ArrowDown:[0,1]}[event.key];
        if(!offset)return;
        event.preventDefault();
        const p=batch?.current()||batch?.plan().focus||
          (manager&&!Number.isSafeInteger(x.valueAsNumber)?manager.lensFocus():null);
        choose((p?.col??(Number.isInteger(x.valueAsNumber)?x.valueAsNumber:Math.floor(w/2)))+offset[0],
               (p?.row??(Number.isInteger(y.valueAsNumber)?y.valueAsNumber:Math.floor(h/2)))+offset[1]);
      });
    }
    if(!ctx.copy)popup.addEventListener('input',()=>{if(!x.disabled)paint();});
    ctx.checkCells=paint;
    pos.textContent=w+' × '+h;
    if(ctx.isBatch){
      batch=ctx.batch=window.CTWObjectBatch.mount({
        popup,button:ctx.button,map,seed:ctx.seed,paint,problem,valid:p=>validCell(map,p),
        floor:p=>objectLanding(map,p,occupied,ctx.kind),cursor,canvas,zoom
      });
      batch.start();
    }else paint();
  }
  function openEntitySpawn(entityId, isBatch) {
    const data=resources.entities.value,kind=data?.rows?.find(o=>o.id===entityId);
    const modern=currentObjectBuild();
    if(!entityPage()||entityUI.pending||!kind||(isBatch&&!entityCanBatch(kind)))return;
    if(!entityCanSpawn(data,kind))return;
    if(modern&&!entityEditing(data))return toast('请先在特殊实体页开启地图编辑');
    const map=resources.map.value;
    const cell = modern ? (sameObjectWorld(map,data)&&validCell(map,state.mapCell)?state.mapCell:{col:'',row:''}) : state.mapCell || {};
    const countField = isBatch
      ? '<label class="field"><span>数量</span><input id="entity-count" type="number" min="1" max="16" value="4"></label>' +
        '<label class="field"><span>间距</span><input id="entity-spacing" type="number" min="1" max="12" value="2"></label>'
      : '';
    const warning=modern?objectWarning(kind):'';
    const risk=warning?'<div class="object-risk" data-entity-warning><strong>操作前请注意</strong> '+escape(warning)+
      '<label><input type="checkbox" data-entity-ack>我已了解风险，确认'+(isBatch?'这批落点':'此落点')+'</label></div>':'';
    dialog((isBatch?'批量生成 · ':'生成实体 · ')+escape(kind.name||entityId),
      (modern&&isBatch?window.CTWObjectBatch.form(placementTools()):
      (modern?'<p class="help">左侧全图选点，右侧放大微调。蓝色为已有对象，红色需换位置。可用方向键移动一格。</p>' +
        placementTools():
        '<p class="help">后端会重新校验实体支持状态、原生 Item 定义和地图边界。</p>') +
      `<div class="v2-form-grid"><label class="field"><span>列</span><input id="entity-col" type="number" min="0" value="${escape(cell.col ?? 0)}"></label>` +
      `<label class="field"><span>行</span><input id="entity-row" type="number" min="0" value="${escape(cell.row ?? 0)}"></label>${countField}</div>`)+
      risk+'<p class="help" data-entity-feedback role="status"></p>'+
      `<button class="btn primary full" data-live-entity-run="1" data-entity-id="${escape(entityId)}" data-live-batch="${isBatch ? '1' : '0'}">${isBatch?'批量生成':'生成'}${escape(kind.name||entityId)}</button>`);
    const button=document.querySelector('[data-live-entity-run]');
    entityUI.dialog={button,grid:document.getElementById('entity-grid'),
      version:epoch,modern,entityId,isBatch:!!isBatch,source:modern?data:map,seed:cell,kind,warning,
      ack:button.closest('.dialog').querySelector('[data-entity-ack]')};
    if(modern)placementPreview(entityUI.dialog,map);
  }
  function createdObjectIds(result,source,args){
    const {entity_id,count=1}=args,points=args.points||[{col:args.col,row:args.row}];
    const kind=source.rows.find(row=>row.id===entity_id);
    if(points.length!==count)return null;
    const entries=args.count===undefined?[result]:result.created;
    if(!Array.isArray(entries)||entries.length!==count||
       (args.count!==undefined&&(result.created_count!==count||
         (result.requested_count!=null&&result.requested_count!==count)||result.failures?.length)))return null;
    const ids=new Set(),addresses=new Set(),seenCells=new Set();
    const map=resources.map.value;
    if(!sameObjectWorld(source,map))return null;
    const occupied=new Set((source.occupied_cells||[]).map(([x,y])=>y*map.width+x));
    for(const [i,item] of entries.entries()){
      const o=item?.entity;
      if(item?.ok!==true||item.created!==true||item.state!=='verified'||item.pid!==source.pid||
         item.world_session!==source.world_session||(item.signature!=null&&item.signature!==source.signature)||
         o?.id!==entity_id||o.registered!==true||o.item_id!==o.id||
         !validCell(map,o)||o.col!==points[i].col||seenCells.has(o.row*map.width+o.col)||
         (o.row!==points[i].row&&(item.landed!==true||item.col!==points[i].col||item.row!==points[i].row||
           o.row!==objectLanding(map,points[i],occupied,kind)))||
         !objectSerial(o.serial)||ids.has(o.serial)||typeof o.address!=='string'||!/^0x[0-9a-f]+$/i.test(o.address)||
         /^0x0+$/i.test(o.address)||addresses.has(o.address.toLowerCase()))return null;
      ids.add(o.serial);addresses.add(o.address.toLowerCase());seenCells.add(o.row*map.width+o.col);
    }
    return [...ids];
  }
  async function submitEntitySpawn(button) {
    const ctx=entityUI.dialog;
    if(!button||button.disabled||entityUI.pending||ctx?.button!==button||!button.isConnected)return;
    const {entityId,isBatch,source,modern}=ctx;
    const live=()=>entityUI.dialog===ctx&&ctx.version===epoch&&ctx.grid?.isConnected&&entityPage()&&
      button.isConnected&&button.dataset.entityId===entityId&&button.dataset.liveBatch===(isBatch?'1':'0');
    const ready=()=>{
      const data=resources.entities.value,kind=data?.rows?.find(o=>o.id===entityId);
      return live()&&modern===currentObjectBuild()&&entityCanSpawn(data,kind)&&(!isBatch||entityCanBatch(kind))&&
        (!modern||sameObjectRules(ctx.kind,kind)&&(!ctx.warning||ctx.ack?.checked===true))&&
        sameObjectWorld(source,resources.map.value)&&(!modern||entityEditing(data)&&sameObjectWorld(source,data));
    };
    const info=button.closest('.dialog').querySelector('[data-entity-feedback]');
    if(!ready()){
      button.disabled=true;
      info.textContent=(modern&&placementProblem(resources.entities.value))||'本局、操作提示、可用状态或编辑开关已变化，请关闭后重新选择。';
      return;
    }
    if(modern&&(!ctx.checkCells||ctx.checkCells()))return;
    const exact=ctx.batch?.payload();
    if(isBatch&&modern&&!exact)return;
    const col=exact?.col??document.getElementById('entity-col')?.valueAsNumber;
    const row=exact?.row??document.getElementById('entity-row')?.valueAsNumber;
    if (!Number.isSafeInteger(col) || !Number.isSafeInteger(row) || col < 0 || row < 0) {
      toast('请输入有效的实体坐标');
      return;
    }
    const count=exact?.count??Number(document.getElementById('entity-count')?.value);
    const spacing=exact?.spacing??Number(document.getElementById('entity-spacing')?.value);
    if (isBatch && (!Number.isInteger(count) || count < 1 || count > 16 ||
        !Number.isInteger(spacing) || spacing < 1 || spacing > 12)) {
      toast('批量数量需为 1～16 的整数，间距需为 1～12 的整数');
      return;
    }
    const command = isBatch ? 'spawn_special_entity_batch' : 'spawn_special_entity';
    const session = currentMapSession(source);
    if (!session) {
      toast('当前地图缺少本局会话，请先刷新地图');
      return;
    }
    const worldSession = modern ? session : {
      expected_pid: session.expected_pid,
      expected_world_session: session.expected_world_session
    };
    const args = isBatch
      ? {entity_id: entityId, ...(exact||{col,row,count,spacing}), ...worldSession}
      : {entity_id: entityId, col, row, ...worldSession};
    const fields=button.closest('.dialog').querySelectorAll('input,select,.entity-adjust button,.bp-modes button,.bp-history button,[data-batch-convert],.bp-settings button,.bp-chips button');
    button.disabled=entityUI.pending=true;
    fields.forEach(field=>field.disabled=true);
    entityUI.receipt=null;
    paintSpecialEntities();
    let retry=false,submitted=false,latest=source;
    try{
      if(modern){
        info.textContent='正在核对本局、生成入口和落点…';
        latest=await load('entities',true);
        if(!latest||!ready())throw Error((placementProblem(latest)||'本局、对象支持状态或编辑开关已变化')+'，未提交');
        const conflict=ctx.checkCells(latest);
        if(conflict)throw Error(conflict+'，未提交');
        if(exact?JSON.stringify(exact)!==JSON.stringify(ctx.batch.payload()):
          col!==document.getElementById('entity-col')?.valueAsNumber||row!==document.getElementById('entity-row')?.valueAsNumber)
          throw Error('落点已变化，未提交');
      }
      submitted=true;
      info.textContent='正在生成并核对对象…';
      const result=await invoke(command,args);
      if(!live())return;
      if(modern&&!sameObjectWorld(source,entitySession()))throw Error('本局已变化，无法确认生成结果');
      if(result?.ok!==true){
        const completed=objectSerial(result?.created_count)&&result.created_count<=(isBatch?count:1)?result.created_count:0;
        retry=result?.retry_safe===true&&!completed&&!result?.created?.length&&result?.created!==true;
        const detail=completed?(modern?' · 返回创建数量 '+completed+' 个，待核对':' · 已确认创建 '+completed+' 个'):'';
        throw Error((result?.error||'特殊实体生成未确认')+detail);
      }
      const ids=modern?createdObjectIds(result,latest,args):null;
      if(result.pid!==session.expected_pid||result.world_session!==session.expected_world_session||
         (result.signature!=null&&result.signature!==source.signature)||
         (isBatch&&result.created_count!==count)||(modern&&!ids))
        throw Error(modern?'生成结果与本局、物品登记、编号或落点不一致':'生成结果与本局、编号或落点不一致');
      const label=resources.entities.value.rows.find(o=>o.id===entityId)?.name||entityId;
      const message='已确认创建 '+(isBatch?count+' 个 ':'')+label+(ids?' · '+ids.map((id,i)=>{
        const item=isBatch?result.created[i]:result;
        return '#'+id+(item.landed?' 落至 ':' ')+'('+item.entity.col+', '+item.entity.row+')';
      }).join('、'):'');
      if(modern){
        entityUI.receipt={pid:source.pid,signature:source.signature,world_session:source.world_session,text:message};
      }
      button.closest('.dialog-overlay')?.remove();
      toast(message);
    }catch(error){
      if(!live())return;
      const message=String(error?.message||error)+(submitted&&!retry?' · 请先刷新核对，勿直接重试':'');
      info.textContent=message;
      toast(message);
      if((retry||!submitted)&&ready()){
        button.disabled=false;
        fields.forEach(field=>field.disabled=false);
        if(modern)ctx.checkCells();
      }
    }finally{
      entityUI.pending=false;
      paintSpecialEntities();
      if(submitted&&ctx.version===epoch&&entityPage())load('entities',true);
    }
  }
  // 不把对象列表伪装成设计稿数组；旧的选择/筛选事件已由上面的入口接管。
  state.checks.clear();
  state.history = [];
  state.redo = [];
  state.itemCategory = '全部';
  const forgePanel=window.CTWCreatureForge({invoke,dialog,icon,escape,toast,mapPalette,mapViewport,
    connection:()=>connection,writable:()=>worldControlsWritable()&&connection.build===27594712,
    refresh:()=>checkConnection(true),afterChange:()=>{
      if(resources.creatures)resources.creatures.time=0;
      if(isCreaturePage()&&categoryForTab())load('creatures',true);
      load('history',true);
    },openPage:()=>navigate('creatures','forge')});
  const weatherPanel=window.CTWWeather({invoke,dialog,escape,icon,mapPalette,mapViewport,
    connection:()=>connection,writable:()=>worldControlsWritable()&&connection.build===27594712,
    refresh:()=>checkConnection(true),history:()=>load('history',true)});
  const designRender = render;
  render = function () {
    const notice=document.getElementById('shell-error');
    if(notice?.dataset.command&&notice.dataset.origin!==location.search)notice.remove();
    if (state.page!=='saves' || state.v2View!=='maps') savedGrid.reset();
    if ((state.page !== 'saves' || state.v2View !== 'inventory') && offlineCache.key) resetOffline();
    if ((state.page !== 'saves' || state.v2View) && snapshotCache.key) resetSnapshots();
    loadedPlan=null;
    resetScene();
    forgePanel.leave();
    weatherPanel.leave();
    designRender();
    weatherPanel.mount(document.getElementById('weather-control'));
    forgePanel.mount(document.getElementById('creature-forge'));
    paint();
    if (!techPage()){
      techBoard.release();
      document.querySelector('[data-live-complete-tech-confirm]')?.closest('.dialog-overlay')?.remove();
    }
    refreshActive();
  };
  window.render = render;
  window.__CTW_LIVE_VERSION = '2.2.0';
  // 提供显式刷新入口，诊断和回归验证均不需要修改 DOM 或调用游戏写入。
  window.CTWLive = Object.freeze({
    refresh: () => refreshActive(true),
    openEntitySpawn,
    submitEntitySpawn,
  });
  // 抽屉是动态挂到 #overlay-root 的，观察它才能填上真实值。
  // 注意不能靠 shell-patch 里的观察器：那是另一个 <script>，看不到这个闭包。
  (function watchOverlay() {
    const root = document.getElementById('overlay-root');
    if (!root) return;
    new MutationObserver(() => fillDwarfNameDialog()).observe(root, { childList: true, subtree: true });
  })();
  // 启动预热：WOW64 的模块快照约 2 秒，提前付掉，别让用户第一次翻页等。
  invoke('warm_up_process_cache').catch(() => {});
  enableTimeSlider();
  render();
  updater.start(window.__CTW_LIVE_VERSION);
  setInterval(() => { if (!document.hidden) refreshActive(); }, 3000);
})();
