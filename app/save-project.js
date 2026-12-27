// Combine only projects recomputed by Rust on the very same disk file.
// Toggling a checkbox never stages a state change without an explicit action.
(() => {
  'use strict';
  const hash=v=>typeof v==='string'&&/^[a-f0-9]{64}$/.test(v);
  const labels=['锁定','可研究','已完成'];
  const okState=n=>Number.isInteger(n)&&n>=0&&n<3;
  const coherent=(s,p)=>Number.isFinite(p)&&(s===0?p===0:s===1?p>=0&&p<1:s===2&&p===1);
  const pct=n=>Number((n*100).toFixed(3))+'%';
  const limit=8*1024*1024;
  const equal=(a,b)=>{
    if(a===b)return true;
    if(a==null||b==null||typeof a!=='object'||typeof b!=='object'||Array.isArray(a)!==Array.isArray(b))return false;
    return Object.keys(a).length===Object.keys(b).length&&Object.keys(a).every(k=>Object.hasOwn(b,k)&&equal(a[k],b[k]));
  };
  // Session-only clipboard. There is no file access here. A staged part must
  // still be replayed and merged by Rust against the exact same source.
  const shelf=new Map();
  const shelfKey=s=>JSON.stringify([s.profile,s.slot,s.file,s.sha256]);
  const partTypes={inventory:'ctw-inventory-copy/1',map:'ctw-map-copy/1'};
  const parts=s=>shelf.get(shelfKey(s))||{};
  window.CTWProjectPart=(source,kind,doc,quick=null)=>{
    if(!source?.profile||!source.slot||!hash(source.sha256)||!Object.hasOwn(partTypes,kind)||
      doc?.format!==partTypes[kind]||doc.file!==source.file||doc.source_sha256!==source.sha256||
      !hash(kind==='map'?doc.candidate_sha256:doc.copy_sha256)||doc.blocked||doc.picked_room||
      (kind==='map'?!doc.cells:!doc.changed))throw Error('请先核对来源和变更，只有可导出的清单能转入整合副本。');
    const key=shelfKey(source),entry=parts(source);
    entry[kind]=structuredClone({doc,quick});
    shelf.delete(key);
    shelf.set(key,entry);
    if(shelf.size>6)shelf.delete(shelf.keys().next().value);
    return '已暂存'+(kind==='inventory'?'库存 '+doc.changed+' 项':'地图 '+doc.cells+' 格')+'。在同一存档的“科技与整合副本”中点“带入暂存”。关闭工具后清空。';
  };
  window.CTWSaveProject=({slot,slotLabel,invoke,dialog,escape,isCurrent,data,basicsFirst=false,healthFirst=false,initialReview=null})=>{
    dialog('科技与整合副本',`<section id="save-project"><div id="sp-editor">
      <div class="sp-line sp-head"><strong>${escape(slotLabel(slot))} · ${escape(data.file)}</strong>
        <input id="sp-copy-file" type="file" accept=".sav" hidden>
        <button id="sp-verify" class="btn" title="选取 .sav 文件，与当前预览和原档重新核对" disabled>核对副本</button>
        <input id="sp-later-file" type="file" accept=".sav" hidden>
        <button class="btn" id="sp-compare" title="按原值、方案及所选文件三方对照，允许游戏再次保存后文件内容发生变化" disabled>对照后续存档…</button>
        <button class="btn" id="sp-import" disabled>导入清单…</button>
        <input type="file" hidden id="sp-file" accept=".json,application/json">
        <button class="btn soft" id="sp-map" disabled>地图 0 格</button>
        <button class="btn soft" id="sp-inventory" disabled>库存 0 项</button>
        <button class="btn soft" id="sp-residents" title="查看技能、装备及合计库存，可单独移除居民" hidden>居民</button>
        <button class="btn soft" id="sp-objects" title="查看手选对象及同格保留数量，可移除整份对象清单" hidden>对象</button>
      </div>
      <div class="sp-line sp-switch"><button class="btn" id="sp-basics" aria-pressed="false">基础与居民</button><button class="btn soft" id="sp-tech" aria-pressed="true">科技节点</button>
        <span class="help" id="sp-overview"></span>
        <button class="btn soft" id="sp-transfer" hidden>带入暂存…</button>
        <button class="btn soft" id="sp-trial" title="按当前方案保留整槽备份并创建独立工作档，可逐步撤销和恢复" hidden>新建副本槽</button></div>
      <div id="sp-basic-view" hidden></div>
      <div id="sp-tech-view"><div class="sp-line sp-filters">
        <input type="search" id="sp-search" placeholder="搜索科技名称或 ID" aria-label="搜索科技">
        <select id="sp-filter" aria-label="筛选节点"><option value="all">全部节点</option>
          <option value="changed">已变更</option><option value="checked">已勾选</option>
          <option value="partial">研究中</option><option value="0">原为锁定</option>
          <option value="1">原可研究</option><option value="2">原已完成</option></select>
        <button class="btn" id="sp-pick">勾选筛选结果</button><button class="btn" id="sp-clear">清除选择</button>
        <span id="sp-count" class="help"></span>
        <button class="btn soft" id="sp-training" title="按存档居民已有的技能和库存拟定培养方案">批量培养…</button></div>
      <div class="sp-scroll"><table class="v2-table"><thead><tr><th></th><th>科技节点</th><th>存档状态</th><th>进度</th><th>副本状态</th><th>进度</th></tr></thead><tbody></tbody></table></div>
      </div><div class="sp-line sp-apply"><select id="sp-target" aria-label="目标状态">
        <option value="2">已完成</option><option value="1">可研究</option><option value="0">锁定</option><option value="reset">恢复原值</option>
      </select><button id="sp-apply" class="btn soft">应用到已选</button>
        <button class="btn" id="sp-order" title="按存档中的列和序号核对范围">同列或整树…</button>
        <span id="sp-changed"></span><button class="btn" id="sp-undo">撤销</button><button class="btn" id="sp-redo">重做</button>
        <button class="btn soft" id="sp-check">核对差异</button>
        <label class="sp-keep" title="额外保留当前世界的原始 .sav，槽位轮换后仍能复核。不会备份整个槽位。">
          <input id="sp-keep" type="checkbox">保留原档</label>
        <button class="btn primary" id="sp-export">导出副本</button></div>
      <div id="sp-status" role="status"></div>
      <div class="help" id="sp-tech-help">已完成设为 100%，锁定或可研究从 0% 开始。恢复原值保留原进度。前置节点和奖励不变。可导入同一原档的地图、库存、居民、手选对象取出方案或整合清单。仅导出新文件。</div>
      <div class="help" id="sp-basic-help" hidden>金币对应库存中的 money。昼夜使用标准 620 秒周期，天数和速度不变。仅导出独立副本，游戏加载效果待确认。</div>
    </div><div id="sp-later" hidden></div><div id="sp-order-view" hidden></div></section>`);
    const host=document.getElementById('save-project'),el=k=>host.querySelector('#sp-'+k);
    const table=host.querySelector('tbody'),identity={profile:slot.profile,slot:slot.slot,file:data.file,sha256:data.sha256};
    const current=()=>host.isConnected&&isCurrent();
    const note=(s,warn=false)=>{el('status').textContent=s;el('status').classList.toggle('gold',warn);};
    const selected=new Set(),history=[],future=[];
    const peopleNames=new Map(),fieldTitles=new Map();
    const rows=Array.isArray(data.technology)?data.technology:[];
    const index=new Map(rows.map((r,i)=>[r?.id,i]));
    const initial={technology:[],inventory:null,map:null};
    let plan=initial,preview=null,busy=false,visible=[];
    if(!hash(identity.sha256)||data.slot!==slot.slot||!/^game\d+\.sav$/i.test(identity.file)||
       !Array.isArray(data.technology)||rows.length!==data.technology_count||!rows.length||
       !rows.every(r=>typeof r?.id==='string'&&r.id.length>0&&okState(r.state)&&Number.isFinite(r.progress))||
       new Set(rows.map(r=>r.id.toLowerCase())).size!==rows.length){
      for(const b of host.querySelectorAll('button,input,select'))b.disabled=true;
      note(data.technology_error||'科技表不完整或存在重名，请刷新槽位。',true);return;
    }
    const dirty=()=>plan.basics?.length||plan.technology.length||plan.inventory||plan.map||plan.residents?.length||plan.objects;
    function validPlan(p){
      if(!p||!window.CTWSaveBasics.valid(p)||!Array.isArray(p.technology)||p.technology.length>rows.length||
        new Set(p.technology.map(r=>r.id)).size!==p.technology.length)return false;
      for(const e of p.technology){
        const r=rows[index.get(e.id)];
        if(!r||!okState(e.after)||e.before!==r.state||e.progress!==r.progress||
           e.before===e.after||!coherent(e.before,e.progress))return false;
      }
      for(const [k,format,field] of [['map','ctw-map-copy/1','candidate_sha256'],['inventory','ctw-inventory-copy/1','copy_sha256']]){
        const doc=p[k];
        if(doc===null)continue;
        if(doc?.format!==format||doc.file!==identity.file||doc.source_sha256!==identity.sha256||!hash(doc[field]))return false;
      }
      return (p.objects===undefined||!!window.CTWSaveComparison.objectPlan(p.objects,identity.sha256))&&
        window.CTWSaveComparison.pairedRoom(p)&&!!window.CTWSaveComparison.residents(p,identity.file,identity.sha256);
    }
    function controls(){
      const blocked=busy||!current()||!el('order-view').hidden;
      for(const input of el('editor').querySelectorAll('button,input,select'))input.disabled=blocked;
      if(!blocked)basicPanel.controls();
      el('compare').disabled=blocked||!preview||!window.CTWSaveComparison;
      const staged=Object.keys(parts(identity)).length;
      el('transfer').hidden=!staged;
      el('transfer').textContent='带入暂存（'+staged+'）';
      el('trial').hidden=!preview;
      el('trial').disabled=blocked||!preview;
      el('undo').disabled=blocked||!history.length;el('redo').disabled=blocked||!future.length;
      el('apply').disabled=el('clear').disabled=blocked||!selected.size;
      el('pick').disabled=blocked||!visible.length;
      el('check').disabled=blocked||!dirty();el('export').disabled=blocked||!preview||preview.published;
      el('verify').disabled=blocked||!preview||!Number.isSafeInteger(data.size)||data.size<8;
      const bound=plan.map?.retained_unused_ids?.length||0;
      const variable=plan.objects||plan.residents?.some(d=>d.length_delta!==undefined);
      el('export').textContent=bound&&!variable?'导出等长副本':'导出副本';
      el('export').title=bound?'保留 '+bound+' 种零用量材质，需原档复核，游戏加载未验证。':'';
      el('map').disabled=blocked||!plan.map;el('inventory').disabled=blocked||!plan.inventory;
      for(const k of ['inventory','map'])el(k).title=plan[k]?'点击从整合清单中移除，可撤销':'用“导入清单”添加对应的副本清单';
      if(plan.map?.picked_room)el('map').title='地图和手选对象已绑定，点击一并移除，可撤销';
      for(const box of host.querySelectorAll('[data-sp-row]')){
        const r=rows[Number(box.dataset.spRow)];
        box.disabled=blocked||!coherent(r.state,r.progress);
      }
      const extra=selected.size-visible.filter(i=>selected.has(i)).length;
      el('count').textContent=visible.length+' / '+rows.length+' · 已选 '+selected.size+(extra?'（筛选外 '+extra+'）':'');
    }
    function render(){
      const changes=new Map(plan.technology.map(r=>[r.id,r.after]));
      const filter=el('filter').value,query=el('search').value.toLowerCase().trim();
      visible=[];
      table.innerHTML=rows.map((r,i)=>{
        const changed=changes.has(r.id),next=changed?changes.get(r.id):r.state;
        const progress=changed?(next===2?1:0):r.progress;
        if(!(r.id+' '+r.title).toLowerCase().includes(query))return '';
        if(filter!=='all'&&!(filter==='changed'&&changed||filter==='checked'&&selected.has(i)||
          filter==='partial'&&r.state===1&&r.progress>0&&r.progress<1||filter===String(r.state)))return '';
        visible.push(i);
        const caption=escape(r.title||r.id);
        return `<tr class="${changed?'sp-edited':''}"><td><input type="checkbox" aria-label="选择${caption}" data-sp-row="${i}" ${selected.has(i)?'checked':''}></td>
          <td><b>${caption}</b>${r.title&&r.title!==r.id?'<small>'+escape(r.id)+'</small>':''}</td>
          <td>${labels[r.state]}</td><td>${pct(r.progress)}</td>
          <td>${coherent(r.state,r.progress)?labels[next]:'原值待确认'}</td><td>${pct(progress)}</td></tr>`;
      }).join('')||'<tr><td colspan="6" class="empty-state">没有匹配的科技</td></tr>';
      el('changed').textContent='科技变更 '+changes.size+' 项';
      el('overview').textContent=plan.basics?.length?'基础 '+plan.basics.length+' 项 · 科技 '+changes.size+' 项':'';
      basicPanel.render();
      el('inventory').textContent='库存 '+(plan.inventory?.changed||0)+' 项';
      el('map').textContent='地图 '+(plan.map?.cells||0)+' 格';
      el('residents').hidden=!plan.residents?.length;
      el('residents').textContent='居民 '+(plan.residents?.length||0)+' 人';
      el('objects').hidden=!plan.objects;
      el('objects').textContent='对象 '+(plan.objects?.selected.length||0)+' 项';
      controls();
    }
    function replace(p,remember=true){
      if(remember&&!equal(plan,p)){
        history.push(plan);
        if(history.length>96)history.shift();
        future.length=0;
      }
      plan=p;preview=null;note('');render();
    }
    table.onchange=e=>{
      const box=e.target.closest('[data-sp-row]');
      if(!box||busy||!current())return;
      const i=Number(box.dataset.spRow);
      if(box.checked)selected.add(i);else selected.delete(i);
      if(el('filter').value==='checked')render();else controls();
    };
    el('search').oninput=el('filter').onchange=()=>{render();table.parentElement.scrollTop=0;};
    el('pick').onclick=()=>{
      for(const i of visible) if(coherent(rows[i].state,rows[i].progress))selected.add(i);
      render();
    };
    el('clear').onclick=()=>{selected.clear();render();};
    el('apply').onclick=()=>{
      if(!current()||busy)return;
      const value=el('target').value;
      const changes=new Map(plan.technology.map(r=>[r.id,r]));
      for(const i of selected){
        const {id,state:before,progress}=rows[i];
        if(value==='reset'||Number(value)===before)changes.delete(id);
        else changes.set(id,{id,before,progress,after:Number(value)});
      }
      const technology=rows.map(r=>changes.get(r.id)).filter(Boolean);
      replace({...plan,technology});
      note('只调整了副本草稿。请核对目标状态和研究进度。');
    };
    function transfer(){
      if(busy||!current())return;
      const items=parts(identity),viewer=el('order-view'),editor=el('editor'),prior=plan;
      const display=(key,part)=>{
        const d=part.doc,inventory=key==='inventory',exists=prior[key],same=equal(exists,d);
        const blocked=same||key==='map'&&exists?.picked_room;
        const title=inventory?'库存 '+d.changed+' 项':'地图 '+d.cells+' 格';
        const label=blocked?(same?'已带入':'当前地图已绑定对象'):exists?'替换当前清单':'追加到草稿';
        const summary=inventory?d.entries.map(r=>`<tr><td>${escape(r.id)}</td><td>${r.before}</td><td>${r.after}</td></tr>`).join(''):
          [['前景',d.front],['内层',d.inner],['水位',d.water],['探索',d.explored]].map(([title,n])=>`<tr><td>${title}</td><td colspan="2">${n} 格发生变化</td></tr>`).join('');
        return `<div class="sp-transfer"><label><input type="checkbox" data-sp-part="${key}" ${blocked?'disabled':exists?'':'checked'}> <b>${title}</b> · ${label}</label>
          <div class="sp-scroll"><table class="v2-table"><thead><tr><th>${inventory?'物品 ID':'图层'}</th>${inventory?'<th>原档</th><th>副本</th>':'<th colspan="2">净变化</th>'}</tr></thead>
          <tbody>${summary}</tbody></table></div></div>`;
      };
      viewer.innerHTML=`<div class="sp-line sp-head"><strong>本次暂存 · ${escape(identity.slot)} / ${escape(identity.file)} · ${identity.sha256.slice(0,10)}</strong><button class="btn" id="sp-transfer-back">返回草稿</button></div>
        <div class="sp-parts">${Object.entries(items).map(([k,v])=>display(k,v)).join('')}</div>
        <div class="sp-line sp-apply"><button class="btn" id="sp-transfer-clear">清空暂存</button>
        <button class="btn primary" id="sp-transfer-use">合并并核对</button></div>
        <div id="sp-transfer-hint" class="help" role="status">仅合并勾选的清单，已有同类清单须手选替换。可整组撤销，原文件不变。</div>`;
      const close=()=>{
        viewer.hidden=true;viewer.replaceChildren();editor.hidden=false;controls();
      };
      const boxes=Array.from(viewer.querySelectorAll('[data-sp-part]'));
      const selected=()=>boxes.filter(b=>b.checked&&!b.disabled).map(b=>b.dataset.spPart);
      const refresh=()=>{el('transfer-use').disabled=!current()||!selected().length;};
      for(const box of boxes)box.onchange=refresh;
      el('transfer-back').onclick=close;
      el('transfer-clear').onclick=()=>{shelf.delete(shelfKey(identity));close();note('本次暂存已清空，现有草稿未变化。');};
      el('transfer-use').onclick=async()=>{
        const keys=selected(),pending=keys.map(k=>[k,items[k]]);
        if(!current()||busy||!pending.length)return;
        const target={...prior,...Object.fromEntries(pending.map(([k,v])=>[k,v.doc]))};
        const active=()=>current()&&prior===plan&&pending.every(([k,v])=>v===parts(identity)[k]);
        const buttons=Array.from(viewer.querySelectorAll('button,input:not(:disabled)'));
        for(const b of buttons)b.disabled=true;
        busy=true;
        el('transfer-hint').textContent='正在按原档重算所选清单…';
        try{
          if(!validPlan(target))throw Error('清单来源、库存或已绑定的地图不一致。');
          for(const [,v] of pending)if(v.quick){
            const c=await invoke('preview_inventory_copy',{source:identity,changes:v.doc.entries,quick:v.quick});
            if(!c?.ok||c.read_only!==true||!c.verified_rollback||!equal(c.project,v.doc))throw Error(c?.error||'常用清单或库存已变化，请重新暂存。');
          }
          if(!active())throw Error('来源或暂存已变化，请重新打开。');
          const r=await invoke('preview_save_project',{source:identity,plan:target,document:null});
          if(!active())throw Error('来源或暂存已变化，请重新打开。');
          checkProject(r,target);
          busy=false;close();acceptReview(r,true);
          note('已合并并核对 '+keys.length+' 份清单，可整组撤销。待导出的内容以当前草稿为准。');
          controls();
        }catch(error){
          busy=false;
          if(!host.isConnected)return;
          for(const b of buttons)b.disabled=false;
          el('transfer-hint').textContent=String(error?.message||error);
          refresh();
        }
      };
      editor.hidden=true;viewer.hidden=false;refresh();
    }
    el('transfer').onclick=transfer;
    el('trial').onclick=()=>{
      if(!current()||busy||!preview||el('editor').hidden||!el('order-view').hidden)return;
      const prior=preview,viewer=el('order-view');
      el('editor').hidden=true;viewer.hidden=false;controls();
      window.CTWSlotSession({viewer,invoke,current:()=>current()&&preview===prior,
        origin:{kind:'draft',source:identity,plan,revision:prior.revision},
        expected:{slot:identity.slot,file:identity.file,source_sha256:identity.sha256,copy_sha256:prior.project.copy_sha256},
        back:()=>{viewer.hidden=true;viewer.replaceChildren();el('editor').hidden=false;controls();el('trial').focus();}});
    };
    el('inventory').onclick=()=>replace({...plan,inventory:null});
    function removeObjects(){
      const target={...plan};delete target.objects;
      const paired=!!target.map?.picked_room;
      if(paired)target.map=null;
      replace(target);el('undo').focus();
      note(paired?'已从草稿一并移除绑定的地图和对象清单，可撤销。':'已从草稿移除对象清单，可撤销。');
    }
    el('map').onclick=()=>plan.map?.picked_room?removeObjects():replace({...plan,map:null});
    function checkProject(r,target,whole=null){
      if(!r?.ok)throw Error(r?.error||'副本核对失败。');
      const p=r.project;
      if(r.read_only!==true||r.verified_rollback!==true||!hash(r.revision)||p?.format!=='ctw-save-project/1'||
        p.file!==identity.file||p.source_sha256!==identity.sha256||!hash(p.copy_sha256)||p.copy_sha256===identity.sha256||
        p.total_technology!==rows.length||p.total_inventory!==data.chain_length||
        ![p.quests,p.tiles,p.changed_bytes].every(n=>Number.isSafeInteger(n)&&n>=0)||!p.changed_bytes||!p.tiles||
        !equal(target,p.plan)||whole&&!equal(p,whole)||!window.CTWSaveComparison.joint(p))throw Error('复核结果或来源与选择不一致。');
      return p;
    }
    function acceptReview(r,save){
      for(const [key,store] of [['names',peopleNames],['fields',fieldTitles]]){
        for(const [id,label] of Object.entries(r.resident_labels?.[key]||{}))if(typeof label==='string')store.set(id,label);
      }
      if(save)replace(r.project.plan);
      preview={revision:r.revision,project:r.project,published:false};
    }
    el('training').onclick=()=>{
      if(!current()||busy||el('editor').hidden)return;
      const before=plan, viewer=el('order-view');
      const active=()=>current()&&plan===before&&!viewer.hidden&&el('editor').hidden;
      el('editor').hidden=true;viewer.hidden=false;controls();
      window.CTWSavedTraining({source:identity,invoke,viewer,escape,active,plan,validPlan,checkProject,equal,
        finish:r=>{
          if(!active())return;
          viewer.hidden=true;viewer.replaceChildren();el('editor').hidden=false;
          if(r){
            acceptReview(r,true);
            note(`已核对培养方案 · 加入 ${r.training.changed} 人，跳过 ${r.training.skipped.length} 人。可点“居民”查看明细或移除。未改原档。`);
          }
          controls();el('training').focus();
        }
      });
    };
    el('objects').onclick=()=>{
      if(!current()||busy||!plan.objects||el('editor').hidden)return;
      const saved=plan,viewer=el('order-view'),doc=saved.objects;
      const checked=window.CTWSaveComparison.objectPlan(doc,identity.sha256);
      if(!checked){note('手选对象与原档不一致，请重新导入。',true);return;}
      const proof=preview?.project.object_removal;
      const kept=proof?'同格保留 '+proof.same_cell_kept+' 条':'同格固定记录保留 '+checked.shared+' 条';
      const summary=proof?' · 对象记录减少 '+proof.removed_bytes+' 字节':'';
      viewer.innerHTML=`<div class="sp-line sp-head"><strong>手选对象 · 取出 ${doc.selected.length} 条，保留 ${checked.retained} 条</strong>
        <button class="btn" id="sp-objects-drop">移除对象清单</button>
        <button class="btn soft" id="sp-objects-back">返回整合方案</button></div>
        <div class="sp-scroll sp-objects"><table class="v2-table"><thead><tr><th>对象标识</th><th>坐标</th><th>原有</th><th>取出</th><th>同类保留</th></tr></thead>
        <tbody>${[...checked.targets.values()].map(o=>`<tr data-sp-object><td>${escape(o.id)}</td><td>${o.col}, ${o.row}</td>
          <td>${o.before}</td><td>${o.before-o.expected}</td><td>${o.expected}</td></tr>`).join('')}</tbody></table></div>
        <div class="help">${kept}${summary}。仅取出手选记录，不推断结构归属。要更换其中的记录，请在存档对象页重新勾选并导入。</div>`;
      const room=saved.map?.picked_room;
      if(room){
        el('objects-drop').textContent='移除地图和对象';
        viewer.querySelector('.help').textContent='已绑定 '+room.label+' · 前景 '+room.selection.front+' 层、内层 '+room.selection.inner+
          ' 层，含手选对象腾出的 '+room.released_layers+' 层。'+kept+'。地图和对象须一并保留或移除。结构归属未确认。';
        if(room.intersection)viewer.querySelector('.help').textContent+=' '+window.CTWRoomIntersection.summary(room.intersection);
      }
      el('editor').hidden=true;viewer.hidden=false;controls();
      const back=()=>{
        viewer.hidden=true;viewer.replaceChildren();el('editor').hidden=false;controls();el('objects').focus();
      };
      el('objects-back').onclick=back;
      el('objects-drop').onclick=()=>{
        if(!current()||busy||saved!==plan||viewer.hidden)return;
        back();removeObjects();
      };
      el('objects-back').focus();
    };
    el('residents').onclick=()=>{
      if(!current()||busy||!plan.residents?.length)return;
      const saved=plan,viewer=el('order-view');
      const {stock}=window.CTWSaveComparison.residents(saved,identity.file,identity.sha256);
      const items=new Map((data.entries||[]).map(r=>[r.id.toLowerCase(),r.title]));
      const display=id=>id?(items.get(id)||id):'空';
      const edits=doc=>[
        ...doc.changes.map(c=>(fieldTitles.get(c.id)||'技能 '+c.id)+' · '+(c.before??'无')+' → '+(c.after??'无')),
        ...(doc.equipment||[]).map(c=>(fieldTitles.get(c.key)||'装备 '+c.key)+' · '+display(c.before)+' → '+display(c.after))
      ].map(s=>'<div>'+escape(s)+'</div>').join('');
      viewer.innerHTML=`<div class="sp-line sp-head"><strong>居民清单 · ${saved.residents.length} 人</strong>
        <button class="btn" id="sp-people-back">返回整合方案</button></div>
        <div class="sp-scroll sp-people"><table class="v2-table"><thead><tr><th>居民</th><th>技能和装备</th><th>库存变化</th><th>操作</th></tr></thead>
        <tbody>${saved.residents.map((d,i)=>`<tr><td>${escape(peopleNames.get(String(d.serial))||'')}<small>#${d.serial}</small></td><td>${edits(d)}</td><td>${(d.inventory||[]).map(s=>
          '<div>'+escape(display(s.id))+' '+(s.after>s.before?'+':'')+(s.after-s.before)+'</div>').join('')||'无'}</td>
          <td><button class="btn" data-sp-remove-person="${i}">移除</button></td></tr>`).join('')}</tbody></table></div>
        <div class="help sp-people-stock">换装合计 · ${stock.map(s=>escape(display(s.id))+' '+s.before+' → '+s.after).join('，')||'库存不变'}</div>`;
      el('editor').hidden=true;viewer.hidden=false;controls();
      const back=()=>{
        viewer.hidden=true;viewer.replaceChildren();el('editor').hidden=false;controls();el('residents').focus();
      };
      el('people-back').onclick=back;
      for(const remove of viewer.querySelectorAll('[data-sp-remove-person]'))remove.onclick=()=>{
        if(!current()||busy||plan!==saved)return;
        const target={...saved,residents:saved.residents.filter((_,i)=>i!==Number(remove.dataset.spRemovePerson))};
        if(!target.residents.length)delete target.residents;
        back();
        if(!validPlan(target)){note('移除后其他居民的换装库存不足，请先核对装备。',true);return;}
        replace(target);note('已从草稿移除这份居民清单，可撤销。');
      };
    };
    el('undo').onclick=()=>{if(history.length){future.push(plan);replace(history.pop(),false);}};
    el('redo').onclick=()=>{if(future.length){history.push(plan);replace(future.pop(),false);}};

    // Confirm a separate proposal against the order recorded in this save.
    // Neither positions nor gaps are interpreted as unlock dependencies.
    function verifyOrder(result,prior){
      if(!result?.ok)throw Error(result?.error||'科技排列不可用。');
      const report=result.report,entries=report?.rows;
      if(result.read_only!==true||result.source_sha256!==identity.sha256||result.file!==identity.file||
        !Array.isArray(entries)||entries.length!==rows.length||!rows.every(r=>coherent(r.state,r.progress)))
        throw Error('科技记录与原档不一致。');
      const changes=new Map(prior.technology.map(r=>[r.id,r]));
      const used=new Set(),ends=new Map(),targets=new Set();
      for(const e of entries){
        const n=index.get(e?.id),r=rows[n],last=used.size?entries[used.size-1]:null;
        const current=changes.get(e?.id)?.after??r?.state;
        if(!r||used.has(e.id)||e.selected!==selected.has(n)||e.state!==current||
          e.overridden!==(current!==r.state&&current!==2)||e.library!==e.id.toLowerCase().startsWith('library_')||
          !Number.isInteger(e.group)||!Number.isInteger(e.position)||e.group<0||e.group>=64||e.position<0||e.position>=512||
          last&&(last.group>e.group||last.group===e.group&&last.position>=e.position)||
          e.gap!==(e.position!==(e.group===last?.group?last.position+1:0)))throw Error('科技序号或当前选择不一致。');
        used.add(e.id);
        if(!e.library&&e.selected)ends.set(e.group,e.position);
      }
      for(const e of entries){
        if(e.column!==(e.selected||(!e.library&&(ends.get(e.group)??-1)>=e.position)))
          throw Error('同列范围与当前勾选不一致。');
        if(e.column)targets.add(e.id);
      }
      for(const mode of ['columns','whole']){
        const expected=rows.map(r=>mode==='whole'||targets.has(r.id)?
          r.state===2?null:{id:r.id,before:r.state,progress:r.progress,after:2}:changes.get(r.id)).filter(Boolean);
        if(!equal(expected,report[mode]))throw Error('科技批量方案与预期选择不一致。');
      }
      const definitions=result.definitions,links=new Map();
      if(definitions){
        const nodes=definitions.nodes, ordinary=new Set(entries.filter(r=>!r.library).map(r=>r.id.toLowerCase()));
        if(!Number.isSafeInteger(definitions.matches)||definitions.matches<0||!Array.isArray(nodes)||
          (definitions.matches===1?nodes.length!==ordinary.size||!['local','embedded'].includes(definitions.source)||
          typeof definitions.file!=='string'||!definitions.file:nodes.length!==0))throw Error('科技来源与原档不一致。');
        for(const n of nodes){
          if(typeof n?.id!=='string'||!ordinary.delete(n.id.toLowerCase())||
            !(n.level==null||Number.isSafeInteger(n.level)&&n.level>=0)||!Array.isArray(n.recipes)||
            !n.recipes.every(x=>typeof x?.id==='string'&&x.id&&typeof x.title==='string'))throw Error('科技关联配方与原档不一致。');
          links.set(n.id.toLowerCase(),n);
        }
      }
      return {...report,links,definitions};
    }
    function showOrder(report,prior,stage){
      const viewer=el('order-view'),editor=el('editor');
      const currentOrder=()=>current()&&plan===prior&&stage===preview;
      viewer.innerHTML=`<div class="sp-line sp-head"><strong>按存档序号完成科技</strong>
        <button class="btn" id="sp-back">返回草稿</button></div>
        <div class="sp-line sp-filters">
          <select id="sp-range" aria-label="完成范围">
            <option value="columns" ${selected.size?'':'disabled'}>已选与同列前序</option>
            <option value="whole">整树（含图书馆）</option>
          </select>
          <select id="sp-show" aria-label="显示节点">
            <option value="target">范围内全部</option><option value="changes">仅本次变化</option>
            <option value="overrides">覆盖草稿</option><option value="all">全部节点</option>
          </select><label class="sp-definition" ${report.links.size?'':'hidden'}><input type="checkbox" id="sp-recipes"> 显示关联配方</label><span id="sp-stats"></span>
        </div>
        <div class="sp-scroll"><table class="v2-table"><thead><tr><th>列 / 序</th><th>科技</th>
          <th>存档进度</th><th>草稿状态</th><th>完成后</th><th>范围</th></tr></thead><tbody></tbody></table></div>
        <div id="sp-warning" class="help"></div>
        <div class="sp-line sp-apply"><div id="sp-totals" role="status"></div>
          <button class="btn primary" id="sp-stage">加入草稿</button></div>`;
      const close=()=>{
        viewer.replaceChildren();viewer.hidden=true;editor.hidden=false;
        controls();el('order').focus();
      };
      const filtered=()=>{
        const whole=el('range').value==='whole';
        const inside=e=>whole||e.column;
        const targets=report.rows.filter(inside);
        const delta=targets.filter(e=>e.state!==2);
        const override=delta.filter(e=>e.overridden).length;
        const partial=delta.filter(e=>{
          const r=rows[index.get(e.id)];
          return e.state===1&&r.state===1&&r.progress>0;
        }).length;
        const gaps=report.rows.filter(e=>e.gap).length;
        const filter=el('show').value;
        const visible=report.rows.filter(e=>filter==='all'||inside(e)&&(filter==='target'||
          filter==='changes'&&e.state!==2||filter==='overrides'&&e.overridden));
        viewer.querySelector('tbody').innerHTML=visible.map(e=>{
          const r=rows[index.get(e.id)],change=inside(e)&&e.state!==2;
          const def=el('recipes').checked&&report.links.get(e.id.toLowerCase());
          const recipes=def?'<small class="sp-links">'+(def.level!=null?'等级 '+def.level+' · ':'')+
            (def.recipes.map(r=>'<span title="'+escape(r.id)+'">'+escape(r.title||r.id)+'</span>').join('、')||'无关联配方')+'</small>':'';
          const reason=!inside(e)?'未选':e.overridden?'覆盖草稿':e.selected?'已勾选':e.library?'图书馆':whole?'整树':'同列前序';
          return `<tr data-so-id="${escape(e.id)}" class="${change?'sp-edited':''}">
            <td>${e.group+1} / ${e.position}${e.gap?'<small class="gold">跳号</small>':''}</td>
            <td><b>${escape(r.title||r.id)}</b><small>${escape(r.id)}</small>${recipes}</td>
            <td>${pct(r.progress)}</td><td>${labels[e.state]}</td><td>${labels[change?2:e.state]}</td>
            <td>${reason}</td></tr>`;
        }).join('')||'<tr><td colspan="6">此筛选没有节点</td></tr>';
        el('stats').textContent=`范围 ${targets.length} / ${rows.length}　显示 ${visible.length} 项`;
        el('totals').textContent=`完成 ${delta.length} 项，其中研究中 ${partial} 项，覆盖草稿 ${override} 项`;
        const def=report.definitions;
        const noVisibleLink=el('recipes').checked&&report.links.size&&
          !visible.some(e=>report.links.has(e.id.toLowerCase()));
        const source=!def?'':def.matches===1?(def.source==='local'?'本地':'内嵌')+'定义 '+def.file+'。':
          def.matches?'有 '+def.matches+' 份定义排列相同，配方未关联。':'未找到排列一致的科技表，配方未关联。';
        el('warning').textContent=(noVisibleLink?'当前列表没有关联定义，请切换到“全部节点”。':'')+
          source+(whole?'整树包含所有已记录节点和图书馆，不受列表筛选影响。':
          '包含勾选项和同列序号更小的节点。图书馆需单独勾选。')+
          (gaps?`本档有 ${gaps} 处跳号，只处理已记录的节点。`:'')+
          '排列顺序仅供参考，不代表实际解锁条件。只将列出的目标设为 100%，不发放奖励。';
        el('stage').textContent=delta.length?'加入草稿（'+delta.length+'）':'无新增变化';
        el('stage').disabled=!currentOrder()||!delta.length;
        viewer.querySelector('.sp-scroll').scrollTop=0;
      };
      el('range').value=selected.size?'columns':'whole';
      el('range').onchange=el('show').onchange=el('recipes').onchange=filtered;
      el('stage').onclick=()=>{
        if(!currentOrder()||el('stage').disabled)return;
        const technology=report[el('range').value];
        close();replace({...prior,technology});
        note('批量方案已加入草稿，可整组撤销。请核对差异后再导出。');
      };
      el('back').onclick=()=>{
        close();
        if(!currentOrder())note('槽位已变化，请重新打开。',true);
      };
      editor.hidden=true;viewer.hidden=false;filtered();el('range').focus();
    }
    el('order').onclick=async()=>{
      if(!current()||busy)return;
      const prior=plan,stage=preview;
      const ids=rows.filter((_,i)=>selected.has(i)).map(r=>r.id);
      busy=true;controls();
      const last=el('status').textContent,warn=el('status').classList.contains('gold');
      note('正在读取存档中的科技序号并核对草稿…');
      try{
        const r=await invoke('review_technology_order',{source:identity,plan:{technology:prior.technology,selected:ids}});
        if(!current()||plan!==prior||preview!==stage)return;
        const report=verifyOrder(r,prior);
        note(last,warn);showOrder(report,prior,stage);
      }catch(e){if(current())note(String(e?.message||e),true);}
      finally{
        busy=false;
        if(host.isConnected){
          if(!current())note('槽位或读取状态已改变，请重新打开。',true);
          controls();
        }
      }
    };
    async function run(file,exporting=false,chosen=null){
      if(busy||!current()||el('editor').hidden||exporting&&(!preview||preview.published)||chosen&&!preview)return;
      const previous=preview;
      busy=true;preview=null;controls();
      note(chosen?'正在核对文件与原档…':exporting?'正在重读文件并导出副本…':'正在核对基础数值、图层、库存、科技、居民、对象和任务…');
      try{
        if(chosen){
          try{await window.CTWCopyDigest(chosen,data.size+(previous.project.length_delta??0),identity.sha256,previous.project.copy_sha256);}
          catch(e){preview=previous;throw e;}
          if(!current())return;
        }
        let target=plan,document=null,whole=null;
        if(file){
          if(file.size>limit)throw Error('清单超过 8 MB');
          const raw=await file.text();
          if(!current())return;
          let doc;
          try{doc=JSON.parse(raw);}catch(_){throw Error('请选择正确的 JSON 清单。');}
          const objects=doc?.format==='ctw-save-object-plan/1';
          if(doc?.source_sha256!==identity.sha256||!objects&&doc.file!==identity.file)throw Error('清单与所选存档不一致。');
          if(objects){
            if(doc.projection?.action?.kind!=='remove')throw Error('复制对象仅供演练，请导入手选对象的取出方案。');
            if(plan.objects)throw Error('已有对象清单，请先点“对象”移除旧清单。');
            if(!window.CTWSaveComparison.objectPlan(doc,identity.sha256))throw Error('手选对象的顺序、位置或保留记录不一致。');
            target={...plan,objects:doc};
          }
          else if(doc.format==='ctw-inventory-copy/1')target={...plan,inventory:doc};
          else if(['ctw-resident-copy/1','ctw-resident-copy/2','ctw-resident-copy/3'].includes(doc.format)){
            if(plan.residents?.some(p=>p.serial===doc.serial))throw Error('已经导入这名居民，请先点“居民”移除旧清单。');
            target={...plan,residents:[...(plan.residents||[]),doc]};
          }
          else if(doc.format==='ctw-map-copy/1'){
            if(doc.picked_room!==undefined)throw Error('该地图已绑定手选对象，请导入完整的 save-project.json。');
            if(plan.map?.picked_room)throw Error('请先点“地图”移除已绑定的地图与对象。');
            if(!hash(doc.candidate_sha256)||doc.blocked)throw Error(doc.blocked||'此地图仅支持保留草稿。');
            target={...plan,map:doc};
          }else if(doc.format==='ctw-save-project/1'){
            document=raw;whole=doc;target=doc.plan;
          }else throw Error('请选择地图、库存、居民、手选对象或整合清单。');
        }
        if(!validPlan(target))throw Error(target?.map?.picked_room!==undefined?
          '清单不一致，请检查结构范围、图层和手选对象。':'清单不一致，请检查来源、换装总库存和重复物品。');
        const args={source:identity,plan:target};
        const keep=exporting&&el('keep').checked;
        if(keep)args.keep_original=true;
        const r=exporting?await invoke('export_save_project',{...args,revision:previous.revision}):
          await invoke('preview_save_project',{...args,plan:document?null:target,document});
        if(!current())return;
        const p=checkProject(r,target,whole);
        if(chosen){
          if(previous.revision!==r.revision||!equal(previous.project,p))
            throw Error('原档或方案已变化，请重新核对差异。');
          preview=previous;
          note(`已核对 ${chosen.name}，SHA-256 与当前方案一致。${plan.basics?.length?'基础 '+plan.basics.length+' 项、':''}科技 ${plan.technology.length} 项、库存 ${(plan.inventory?.changed||0)+(p.resident_stock?.length||0)} 项、地图 ${plan.map?.cells||0} 格${plan.residents?'、居民 '+plan.residents.length+' 人':''}${p.object_removal?'、手选对象 '+p.object_removal.removed+' 条':''}。游戏加载未验证。`);
          return;
        }
        if(exporting){
          if(!window.CTWCopyFilesMatch(r,identity.file,'save-project.json',keep)||
             r.revision!==previous.revision||!equal(previous.project,p))
            throw Error('导出与之前的预览不一致。');
          preview={...previous,published:true};
          note('已导出 · '+r.save_path+' · 同目录 save-project.json'+(keep?' · 已保留原档，可从存档页复核':''));return;
        }
        acceptReview(r,!!file);
        note((file?'已导入并核对':'已核对')+' · '+p.tiles+' 格地图 · '+p.total_inventory+' 项库存 · '+
          p.total_technology+' 项科技 · '+(plan.basics?.length?'基础 '+plan.basics.length+' 项 · ':'')+(plan.residents?'居民 '+plan.residents.length+' 人，换装库存净变动 '+p.resident_stock.length+' 种 · ':'')+
          (p.object_removal?'手选取出 '+p.object_removal.removed+' 条，同格保留 '+p.object_removal.same_cell_kept+' 条 · ':'')+p.quests+' 条任务未变 · 逐字节回退通过'+
          (p.plan.map?.retained_unused_ids?.length?'。'+el('export').title:''),!!p.plan.map?.retained_unused_ids?.length);
      }catch(e){if(current())note(String(e?.message||e),true);}
      finally{
        busy=false;
        if(host.isConnected){
          if(!current())note('槽位或读取状态已改变，请重新打开。',true);
          controls();
        }
      }
    }
    el('check').onclick=()=>run(null);
    el('export').onclick=()=>run(null,true);
    el('verify').onclick=()=>el('copy-file').click();
    el('copy-file').onchange=()=>{
      const chosen=el('copy-file').files?.[0];el('copy-file').value='';
      if(chosen)run(null,false,chosen);
    };
    el('compare').onclick=()=>el('later-file').click();
    el('later-file').onchange=async()=>{
      const file=el('later-file').files?.[0];el('later-file').value='';
      if(!file||busy||!preview||!current())return;
      const pending=preview;
      const valid=()=>current()&&preview===pending;
      busy=true;controls();note('正在核对原档、方案与所选文件中的字段…');
      try{
        const result=await window.CTWSaveComparison.load(file,identity,pending,invoke,valid);
        if(!valid()||!result)return;
        const viewer=el('later'),editor=el('editor');
        window.CTWSaveComparison.show(viewer,file,result,escape,()=>{
          viewer.hidden=true;viewer.replaceChildren();editor.hidden=false;
          if(!current())note('原槽位已变化，请关闭后重新读取。',true);
          controls();el('compare').focus();
        });
        editor.hidden=true;viewer.hidden=false;
        note('已对照 '+file.name+'。仅核对文件读数，未验证游戏实际载入。');
      }catch(e){
        if(valid())note(String(e?.message||e),true);
      }finally{
        busy=false;
        if(host.isConnected){
          if(!current())note('槽位或读取状态已改变，请重新打开。',true);
          controls();
        }
      }
    };
    const basicPanel=window.CTWSaveBasics.panel({
      host:el('basic-view'),source:identity,plan:()=>plan,invoke,escape,active:()=>current()&&!el('basic-view').hidden,
      note,commit:replace,lock:on=>{busy=on;controls();if(!current())note('存档已切换，请重新打开。',true);}
    });
    function mode(basic,health=false){
      if(busy||!current())return;
      for(const k of ['target','apply','order','changed','tech-view','tech-help'])el(k).hidden=basic;
      el('basic-help').hidden=el('basic-view').hidden=!basic;
      for(const [key,on] of [['basics',basic],['tech',!basic]]){
        el(key).classList.toggle('soft',on);
        el(key).setAttribute('aria-pressed',String(on));
      }
      if(basic)basicPanel.open(health);
      controls();
    }
    el('basics').onclick=()=>mode(true);
    el('tech').onclick=()=>mode(false);
    el('import').onclick=()=>el('file').click();
    el('file').onchange=()=>{const file=el('file').files?.[0];el('file').value='';if(file)run(file);};
    render();
    if(initialReview&&current()){
      try{
        const draft=initialReview.project?.plan;
        if(!validPlan(draft))throw Error('带入的存档方案与所选世界不符。');
        checkProject(initialReview,draft);
        acceptReview(initialReview,true);controls();
        note('已按所选存档核对。可整组撤销、创建独立副本槽或继续编辑。');
      }catch(e){note(String(e?.message||e),true);return;}
    }
    if(basicsFirst||healthFirst)mode(true,healthFirst);
  };
})();
